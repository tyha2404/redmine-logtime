use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Mutex;

use redmine_client::CustomField;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::Result;
use crate::model::{Batch, Op, OpPayload, OpStatus};

/// Version of the database layout (`PRAGMA user_version`); the 0.11 app left it at 0.
const SCHEMA_VERSION: i64 = 1;

const SCHEMA: &str = "
-- The review queue of earlier versions; writes now go straight to Redmine.
DROP TABLE IF EXISTS draft;
CREATE TABLE IF NOT EXISTS batches (
    id          INTEGER PRIMARY KEY,
    created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    label       TEXT NOT NULL,
    redmine_url TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS ops (
    id        INTEGER PRIMARY KEY,
    batch_id  INTEGER NOT NULL REFERENCES batches(id),
    seq       INTEGER NOT NULL,
    payload   TEXT NOT NULL,
    status    TEXT NOT NULL,
    result_id INTEGER,
    error     TEXT
);
CREATE INDEX IF NOT EXISTS ops_batch ON ops(batch_id, seq);
CREATE TABLE IF NOT EXISTS kv (
    key  TEXT PRIMARY KEY,
    json TEXT NOT NULL
);
-- Sub-tasks this app created, keyed by SubtaskDraft::key (idempotency).
CREATE TABLE IF NOT EXISTS subtasks (
    key      TEXT PRIMARY KEY,
    issue_id INTEGER NOT NULL,
    batch_id INTEGER
);
";

/// Local SQLite store: write batches (the audit trail used by undo and retry).
pub struct Store {
    conn: Mutex<Connection>,
}

/// An op that has not got through, with what a later write needs to know.
pub(crate) struct UnfinishedOp {
    pub batch_id: i64,
    pub redmine_url: String,
    /// Its request may have reached Redmine all the same.
    pub uncertain: bool,
    pub op: Op,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self> {
        // Before anything writes: a newer app's data is left exactly as it is.
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version > SCHEMA_VERSION {
            return Err(crate::Error::Newer);
        }
        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")?;
        conn.execute_batch(SCHEMA)?;
        migrate(&conn)?;
        conn.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    /// Small JSON documents (Redmine profile, last report…).
    pub fn get_json<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let raw: Option<String> = self
            .conn
            .lock()
            .unwrap()
            .query_row("SELECT json FROM kv WHERE key = ?1", params![key], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(raw.map(|r| serde_json::from_str(&r)).transpose()?)
    }

    pub fn set_json<T: Serialize>(&self, key: &str, value: &T) -> Result<()> {
        self.conn.lock().unwrap().execute(
            "INSERT INTO kv (key, json) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET json = excluded.json",
            params![key, serde_json::to_string(value)?],
        )?;
        Ok(())
    }

    pub fn create_batch(&self, label: &str, redmine_url: &str, ops: &[OpPayload]) -> Result<i64> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO batches (label, redmine_url) VALUES (?1, ?2)",
            params![label, redmine_url],
        )?;
        let batch_id = tx.last_insert_rowid();
        for (seq, op) in ops.iter().enumerate() {
            tx.execute(
                "INSERT INTO ops (batch_id, seq, payload, status) VALUES (?1, ?2, ?3, 'pending')",
                params![batch_id, seq as i64, serde_json::to_string(op)?],
            )?;
        }
        tx.commit()?;
        Ok(batch_id)
    }

    pub fn batch(&self, id: i64) -> Result<Batch> {
        let conn = self.conn.lock().unwrap();
        let mut batch = conn.query_row(
            "SELECT id, created_at, label, redmine_url FROM batches WHERE id = ?1",
            params![id],
            |r| {
                Ok(Batch {
                    id: r.get(0)?,
                    created_at: r.get(1)?,
                    label: r.get(2)?,
                    redmine_url: r.get(3)?,
                    ops: Vec::new(),
                })
            },
        )?;
        batch.ops = load_ops(&conn, id)?;
        Ok(batch)
    }

    /// Most recent batches first.
    pub fn list_batches(&self, limit: u32) -> Result<Vec<Batch>> {
        let ids: Vec<i64> = {
            let conn = self.conn.lock().unwrap();
            let mut stmt = conn.prepare("SELECT id FROM batches ORDER BY id DESC LIMIT ?1")?;
            stmt.query_map(params![limit], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?
        };
        ids.into_iter().map(|id| self.batch(id)).collect()
    }

    pub fn set_op(
        &self,
        op_id: i64,
        status: OpStatus,
        result_id: Option<u32>,
        error: Option<&str>,
    ) -> Result<()> {
        self.conn.lock().unwrap().execute(
            "UPDATE ops SET status = ?2, result_id = COALESCE(?3, result_id), error = ?4 WHERE id = ?1",
            params![op_id, status.as_str(), result_id, error],
        )?;
        Ok(())
    }

    /// Records that a failed request may still have reached Redmine (lost
    /// connection, timeout, 5xx), so a retry must look before creating.
    pub fn mark_uncertain(&self, op_id: i64) -> Result<()> {
        self.conn
            .lock()
            .unwrap()
            .execute("UPDATE ops SET uncertain = 1 WHERE id = ?1", params![op_id])?;
        Ok(())
    }

    /// Puts a batch's failed ops back so they can run again. Ops whose
    /// failure was uncertain come back as interrupted (`running`): the next
    /// run adopts what Redmine already has instead of creating it twice.
    pub fn reset_failed(&self, batch_id: i64) -> Result<usize> {
        Ok(self.conn.lock().unwrap().execute(
            "UPDATE ops SET status = CASE WHEN uncertain = 1 THEN 'running' ELSE 'pending' END, error = NULL
             WHERE batch_id = ?1 AND status = 'failed'",
            params![batch_id],
        )?)
    }

    /// Every op of every batch that is still to retry or resume, latest first.
    pub(crate) fn unfinished_ops(&self) -> Result<Vec<UnfinishedOp>> {
        let found: Vec<(i64, i64, bool)> = {
            let conn = self.conn.lock().unwrap();
            let mut stmt = conn.prepare(
                "SELECT batch_id, id, uncertain = 1 OR status = 'running' FROM ops
                 WHERE status IN ('failed', 'pending', 'running') ORDER BY id DESC",
            )?;
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<rusqlite::Result<_>>()?
        };
        let mut batches: HashMap<i64, Batch> = HashMap::new();
        let mut ops = Vec::new();
        for (batch_id, op_id, uncertain) in found {
            let batch = match batches.entry(batch_id) {
                Entry::Occupied(e) => e.into_mut(),
                Entry::Vacant(e) => e.insert(self.batch(batch_id)?),
            };
            if let Some(op) = batch.ops.iter().find(|o| o.id == op_id) {
                ops.push(UnfinishedOp {
                    batch_id,
                    redmine_url: batch.redmine_url.clone(),
                    uncertain,
                    op: op.clone(),
                });
            }
        }
        Ok(ops)
    }

    /// The op and its batch, if it exists.
    pub(crate) fn op(&self, op_id: i64) -> Result<Option<(Batch, Op)>> {
        let batch_id: Option<i64> = self
            .conn
            .lock()
            .unwrap()
            .query_row(
                "SELECT batch_id FROM ops WHERE id = ?1",
                params![op_id],
                |r| r.get(0),
            )
            .optional()?;
        let Some(batch_id) = batch_id else {
            return Ok(None);
        };
        let batch = self.batch(batch_id)?;
        let op = batch.ops.iter().find(|o| o.id == op_id).cloned();
        Ok(op.map(|op| (batch, op)))
    }

    /// Time entries this app has put on Redmine.
    pub(crate) fn written_entries(&self) -> Result<HashSet<u32>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT result_id FROM ops WHERE status = 'done' AND result_id IS NOT NULL
             AND json_extract(payload, '$.op') = 'create_time_entry'",
        )?;
        Ok(stmt
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    }

    /// Sets the custom fields of a batch's failed sub-tasks (by
    /// `SubtaskDraft::key`), before a retry.
    pub fn set_subtask_fields(
        &self,
        batch_id: i64,
        fields: &HashMap<String, Vec<CustomField>>,
    ) -> Result<()> {
        for op in self.batch(batch_id)?.ops {
            let OpPayload::CreateSubtask(mut sub) = op.payload else {
                continue;
            };
            let Some(values) = fields.get(&sub.key) else {
                continue;
            };
            if op.status != OpStatus::Failed {
                continue;
            }
            sub.custom_fields = values.clone();
            self.conn.lock().unwrap().execute(
                "UPDATE ops SET payload = ?2 WHERE id = ?1",
                params![
                    op.id,
                    serde_json::to_string(&OpPayload::CreateSubtask(sub))?
                ],
            )?;
        }
        Ok(())
    }

    pub fn subtask_issue(&self, key: &str) -> Result<Option<u32>> {
        Ok(self
            .conn
            .lock()
            .unwrap()
            .query_row(
                "SELECT issue_id FROM subtasks WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn save_subtask(&self, key: &str, issue_id: u32, batch_id: i64) -> Result<()> {
        self.conn.lock().unwrap().execute(
            "INSERT OR REPLACE INTO subtasks (key, issue_id, batch_id) VALUES (?1, ?2, ?3)",
            params![key, issue_id, batch_id],
        )?;
        Ok(())
    }
}

/// Columns added after the first release.
fn migrate(conn: &Connection) -> Result<()> {
    let has_uncertain = conn
        .prepare("SELECT 1 FROM pragma_table_info('ops') WHERE name = 'uncertain'")?
        .exists([])?;
    if !has_uncertain {
        conn.execute_batch("ALTER TABLE ops ADD COLUMN uncertain INTEGER NOT NULL DEFAULT 0")?;
    }
    Ok(())
}

fn load_ops(conn: &Connection, batch_id: i64) -> Result<Vec<Op>> {
    let mut stmt = conn.prepare(
        "SELECT id, seq, payload, status, result_id, error FROM ops WHERE batch_id = ?1 ORDER BY seq",
    )?;
    let rows = stmt.query_map(params![batch_id], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, i64>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, Option<u32>>(4)?,
            r.get::<_, Option<String>>(5)?,
        ))
    })?;
    let mut ops = Vec::new();
    for row in rows {
        let (id, seq, payload, status, result_id, error) = row?;
        ops.push(Op {
            id,
            seq,
            payload: serde_json::from_str(&payload)?,
            status: OpStatus::parse(&status),
            result_id,
            error,
        });
    }
    Ok(ops)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn database_from_the_first_release_gains_the_uncertain_column() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE ops (id INTEGER PRIMARY KEY, batch_id INTEGER NOT NULL, seq INTEGER NOT NULL,
                               payload TEXT NOT NULL, status TEXT NOT NULL, result_id INTEGER, error TEXT);
             INSERT INTO ops (batch_id, seq, payload, status) VALUES (1, 0, '{}', 'failed');",
        )
        .unwrap();
        let store = Store::init(conn).unwrap();
        let conn = store.conn.lock().unwrap();
        let uncertain: i64 = conn
            .query_row("SELECT uncertain FROM ops", [], |r| r.get(0))
            .unwrap();
        assert_eq!(uncertain, 0);
        // Opening again does not try to add it twice.
        migrate(&conn).unwrap();
    }

    #[test]
    fn a_newer_database_is_left_alone() {
        let path = std::env::temp_dir().join(format!("rl-newer-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        Connection::open(&path)
            .unwrap()
            .execute_batch("PRAGMA user_version = 2; CREATE TABLE later (x);")
            .unwrap();
        let before = std::fs::read(&path).unwrap();

        assert!(matches!(Store::open(&path), Err(crate::Error::Newer)));
        assert_eq!(
            std::fs::read(&path).unwrap(),
            before,
            "not a byte may change"
        );
        std::fs::remove_file(&path).unwrap();
    }
}
