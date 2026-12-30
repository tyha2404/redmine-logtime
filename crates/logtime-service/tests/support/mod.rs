//! The Docker Redmine that `scripts/redmine-test.sh` starts and seeds.

#![allow(dead_code)]

use std::path::Path;

pub const REDMINE_URL: &str = "http://localhost:3000";

/// dev1's API key, as written by the seed script.
pub fn api_key() -> String {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docker/.data/api_key");
    std::fs::read_to_string(&file)
        .expect("chạy scripts/redmine-test.sh trước (bật Redmine trong Docker và ghi API key)")
        .trim()
        .to_string()
}
