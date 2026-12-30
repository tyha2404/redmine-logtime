//! The app's log file.

//! `redmine-logtime.log` in the same folder as the 0.11 app: 2 MB a file, three files kept.
//! Every line has secrets blanked on the way in, whatever wrote it.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::Mutex;

use tracing_subscriber::EnvFilter;
use tracing_subscriber::prelude::*;

use crate::Paths;

const NAME: &str = "redmine-logtime";
const MAX_BYTES: u64 = 2_000_000;
const KEPT: usize = 3;
/// What follows one of these, up to the next separator, is a secret.
const MARKERS: [&str; 9] = [
    "key=",
    "api-key:",
    "bearer ",
    "basic ",
    "api_key\":",
    "refresh_token\":",
    "access_token\":",
    "client_secret\":",
    "token=",
];

/// Starts logging to stderr and to the log file. Lines of the `log` crate land there too.
pub fn init(paths: &Paths) -> io::Result<()> {
    fs::create_dir_all(&paths.logs)?;
    let file = RotatingFile::open(paths.logs.clone())?;
    // Libraries are noisy at info; keep their warnings only.
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,reqwest=warn,hyper_util=warn,gpui=warn"));
    tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer().with_writer(io::stderr))
        .with(
            tracing_subscriber::fmt::layer()
                .with_ansi(false)
                .with_writer(Mutex::new(file)),
        )
        .try_init()
        .map_err(io::Error::other)
}

struct RotatingFile {
    dir: PathBuf,
    file: File,
    size: u64,
}

impl RotatingFile {
    fn open(dir: PathBuf) -> io::Result<Self> {
        let file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join(format!("{NAME}.log")))?;
        let size = file.metadata()?.len();
        Ok(Self { dir, file, size })
    }

    fn path(&self, index: usize) -> PathBuf {
        match index {
            0 => self.dir.join(format!("{NAME}.log")),
            n => self.dir.join(format!("{NAME}.{n}.log")),
        }
    }

    /// The current file becomes `.1`, `.1` becomes `.2`, the oldest goes.
    fn rotate(&mut self) -> io::Result<()> {
        for index in (0..KEPT - 1).rev() {
            let from = self.path(index);
            if from.exists() {
                fs::rename(from, self.path(index + 1))?;
            }
        }
        *self = Self::open(self.dir.clone())?;
        Ok(())
    }
}

impl Write for RotatingFile {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let line = redact(&String::from_utf8_lossy(buf));
        if self.size > 0 && self.size + line.len() as u64 > MAX_BYTES {
            self.rotate()?;
        }
        self.file.write_all(line.as_bytes())?;
        self.size += line.len() as u64;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

/// Blanks what follows a marker, and Google tokens wherever they stand.
pub fn redact(text: &str) -> String {
    let mut out = text.to_string();
    for marker in MARKERS {
        let mut from = 0;
        // `to_ascii_lowercase` keeps every byte position.
        while let Some(found) = out.to_ascii_lowercase()[from..].find(marker) {
            let after = from + found + marker.len();
            let start = after + out[after..].len()
                - out[after..].trim_start_matches([' ', '"', '\\']).len();
            let end = start
                + out[start..]
                    .find([' ', '"', '&', ',', '\\', ')', '}', '\n'])
                    .unwrap_or(out.len() - start);
            if end > start {
                out.replace_range(start..end, "***");
            }
            from = after;
        }
    }
    for prefix in ["ya29.", "1//"] {
        while let Some(start) = out.find(prefix) {
            let end = start
                + out[start..]
                    .find([' ', '"', '&', ',', '\\', ')', '}', '\n'])
                    .unwrap_or(out.len() - start);
            out.replace_range(start..end, "***");
        }
    }
    out
}
