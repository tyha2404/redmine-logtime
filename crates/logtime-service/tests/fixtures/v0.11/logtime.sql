-- The database of the 0.11 app: user_version 0. Made-up data.
CREATE TABLE batches (
    id          INTEGER PRIMARY KEY,
    created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    label       TEXT NOT NULL,
    redmine_url TEXT NOT NULL
);
CREATE TABLE ops (
    id        INTEGER PRIMARY KEY,
    batch_id  INTEGER NOT NULL REFERENCES batches(id),
    seq       INTEGER NOT NULL,
    payload   TEXT NOT NULL,
    status    TEXT NOT NULL,
    result_id INTEGER,
    error     TEXT,
    uncertain INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX ops_batch ON ops(batch_id, seq);
CREATE TABLE kv (key TEXT PRIMARY KEY, json TEXT NOT NULL);
CREATE TABLE subtasks (key TEXT PRIMARY KEY, issue_id INTEGER NOT NULL, batch_id INTEGER);

INSERT INTO batches (id, created_at, label, redmine_url)
VALUES (1, '2026-10-28T10:00:00Z', '1 logtime, 28/10', 'https://redmine.example.test');
INSERT INTO ops (batch_id, seq, payload, status, result_id)
VALUES (1, 0, '{"op":"create_time_entry","id":"a","date":"2026-10-28","target":{"type":"issue","issue_id":42,"label":"#42 Họp daily"},"hours":0.25,"activity_id":9,"comments":"daily","kind":"work"}', 'done', 901);

INSERT INTO kv VALUES ('task_memory', '{"entries":[{"text":"Sửa feedback công nợ","parent_id":10,"parent_subject":"Quản lý công nợ","subtask_id":12,"subtask_subject":"[FE] Công nợ","project_hint":"","comment":"","uses":2,"last_used":"2026-10-28"}]}');
INSERT INTO kv VALUES ('profile', '{"parent_rule":{"tracker_ids":[2],"tracker_names":["Feature"],"author_ids":[],"author_names":[],"role_names":[],"description":"Task cha là Feature"},"subtask_tracker_id":2,"leave_issue_id":null,"projects":[],"naming":"","summary":"","user_notes":"ghi chú giả","generated_at":null}');
INSERT INTO kv VALUES ('last_report', '{"text":"- Sửa feedback công nợ","day":null,"view":null}');
