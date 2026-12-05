use serde::{Deserialize, Serialize};
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Finding {
    pub id: String,
    pub title: String,
    pub path: String,
    pub line: usize,
    pub evidence: String,
    pub severity: String,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewResult {
    pub version: u32,
    pub snapshot: String,
    pub module: String,
    pub reviewer: String,
    pub reviewed_files: Vec<String>,
    pub findings: Vec<Finding>,
    pub limitations: Vec<String>,
}
