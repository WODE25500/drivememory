use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VolumeSummary {
    pub id: i64,
    pub volume_key: String,
    pub label: String,
    pub file_system: String,
    pub last_seen_mount: PathBuf,
    pub online_mount: Option<PathBuf>,
    pub last_seen_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SourceSummary {
    pub id: i64,
    pub volume_key: String,
    pub root_relative: String,
    pub last_seen_mount: PathBuf,
    pub online_path: Option<PathBuf>,
    pub file_count: u64,
    pub last_scan_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FileMatch {
    pub id: i64,
    pub name: String,
    pub relative_path: String,
    pub extension: String,
    pub size_bytes: u64,
    pub modified_at: Option<i64>,
    pub volume_key: String,
    pub volume_label: String,
    pub source_relative: String,
    pub volume_online: bool,
    pub open_path: Option<PathBuf>,
    pub last_seen_path: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScanReport {
    pub source_id: i64,
    pub volume_key: String,
    pub root: PathBuf,
    pub files_seen: u64,
    pub files_removed: u64,
    pub directories_seen: u64,
    pub warning_count: u64,
    pub warnings: Vec<String>,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct CatalogStats {
    pub volumes: u64,
    pub sources: u64,
    pub files: u64,
    pub total_size_bytes: u64,
}
