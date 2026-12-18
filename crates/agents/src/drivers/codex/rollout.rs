use std::fs::File;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::error::AgentError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RolloutRecord {
    SessionMeta {
        thread_id: String,
        cwd: Option<String>,
        cli_version: Option<String>,
    },
    TurnEvent {
        event_type: String,
        payload: Value,
    },
}

/// Incremental byte-offset reader for Codex rollout JSONL files.
pub struct RolloutTailer {
    path: PathBuf,
    offset: u64,
}

impl RolloutTailer {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            offset: 0,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn offset(&self) -> u64 {
        self.offset
    }

    /// Reads any newly appended complete JSONL lines since the last poll.
    pub fn poll_new(&mut self) -> Result<Vec<RolloutRecord>, AgentError> {
        if !self.path.exists() {
            return Ok(Vec::new());
        }
        let mut file = File::open(&self.path)?;
        let len = file.metadata()?.len();
        if len <= self.offset {
            return Ok(Vec::new());
        }

        file.seek(SeekFrom::Start(self.offset))?;
        let mut reader = BufReader::new(file);
        let mut records = Vec::new();
        let mut line = String::new();

        loop {
            line.clear();
            let bytes = reader.read_line(&mut line)?;
            if bytes == 0 {
                break;
            }
            if !line.ends_with('\n') {
                break;
            }
            self.offset += bytes as u64;

            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Ok(val) = serde_json::from_str::<Value>(trimmed) else {
                continue;
            };

            let rec_type = val
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("unknown");

            if rec_type == "session_meta" {
                let meta = val.get("payload").unwrap_or(&val);
                if let Some(id) = meta.get("id").and_then(Value::as_str) {
                    records.push(RolloutRecord::SessionMeta {
                        thread_id: id.to_string(),
                        cwd: meta.get("cwd").and_then(Value::as_str).map(str::to_string),
                        cli_version: meta
                            .get("cli_version")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                    });
                }
            } else {
                records.push(RolloutRecord::TurnEvent {
                    event_type: rec_type.to_string(),
                    payload: val,
                });
            }
        }

        Ok(records)
    }
}

/// Scans `codex_home/sessions` recursively and returns the most recently modified
/// rollout `.jsonl` file, if one exists.
pub fn find_latest_rollout_file(codex_home: &Path) -> Option<PathBuf> {
    let sessions_dir = codex_home.join("sessions");
    if !sessions_dir.is_dir() {
        return None;
    }
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    collect_jsonl_recursive(&sessions_dir, &mut best);
    best.map(|(_, path)| path)
}

fn collect_jsonl_recursive(dir: &Path, best: &mut Option<(std::time::SystemTime, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_jsonl_recursive(&path, best);
        } else if path.extension().and_then(|e| e.to_str()) == Some("jsonl") {
            let modified = entry
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            let is_newer = match best {
                Some((prev, _)) => modified >= *prev,
                None => true,
            };
            if is_newer {
                *best = Some((modified, path));
            }
        }
    }
}
