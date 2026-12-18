use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::WorktreeError;
use crate::git::run_git;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileChangeKind {
    Added,
    Modified,
    Deleted,
    Renamed,
    Untracked,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangedFile {
    pub path: String,
    pub status: FileChangeKind,
    pub additions: u32,
    pub deletions: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileDiff {
    pub path: String,
    pub diff: String,
    pub truncated: bool,
}

pub fn list_changes(
    worktree_path: &Path,
    base_commit_sha: &str,
) -> Result<Vec<ChangedFile>, WorktreeError> {
    let mut map: BTreeMap<String, ChangedFile> = BTreeMap::new();

    // 1. Tracked changes relative to base_commit_sha (including working tree & index)
    let name_status = run_git(worktree_path, &["diff", "--name-status", base_commit_sha])?;
    for line in name_status.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split('\t');
        let code = parts.next().unwrap_or("");
        let (kind, path) = if code.starts_with('R') {
            let _old = parts.next();
            let new_path = parts.next().unwrap_or("").to_string();
            (FileChangeKind::Renamed, new_path)
        } else {
            let p = parts.next().unwrap_or("").to_string();
            let kind = match code.chars().next().unwrap_or('M') {
                'A' => FileChangeKind::Added,
                'D' => FileChangeKind::Deleted,
                _ => FileChangeKind::Modified,
            };
            (kind, p)
        };
        if !path.is_empty() {
            map.insert(
                path.clone(),
                ChangedFile {
                    path,
                    status: kind,
                    additions: 0,
                    deletions: 0,
                },
            );
        }
    }

    // 2. Populate additions/deletions from numstat
    let numstat = run_git(worktree_path, &["diff", "--numstat", base_commit_sha])?;
    for line in numstat.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() >= 3 {
            let additions = parts[0].parse::<u32>().unwrap_or(0);
            let deletions = parts[1].parse::<u32>().unwrap_or(0);
            let path = parts.last().copied().unwrap_or("").to_string();
            if let Some(entry) = map.get_mut(&path) {
                entry.additions = additions;
                entry.deletions = deletions;
            }
        }
    }

    // 3. Untracked files
    let untracked = run_git(
        worktree_path,
        &["ls-files", "--others", "--exclude-standard"],
    )?;
    for rel in untracked.lines() {
        let rel = rel.trim();
        if rel.is_empty() {
            continue;
        }
        let full = worktree_path.join(rel);
        let line_count = fs::read_to_string(&full)
            .map(|c| c.lines().count() as u32)
            .unwrap_or(0);
        map.entry(rel.to_string()).or_insert(ChangedFile {
            path: rel.to_string(),
            status: FileChangeKind::Untracked,
            additions: line_count,
            deletions: 0,
        });
    }

    Ok(map.into_values().collect())
}

fn validate_rel_path(rel_path: &str) -> Result<(), WorktreeError> {
    let p = Path::new(rel_path);
    if rel_path.trim().is_empty() || p.is_absolute() {
        return Err(WorktreeError::InvalidPath(rel_path.to_string()));
    }
    for comp in p.components() {
        if matches!(
            comp,
            std::path::Component::ParentDir
                | std::path::Component::RootDir
                | std::path::Component::Prefix(_)
        ) {
            return Err(WorktreeError::InvalidPath(rel_path.to_string()));
        }
    }
    Ok(())
}

pub fn file_diff(
    worktree_path: &Path,
    base_commit_sha: &str,
    rel_path: &str,
    max_bytes: usize,
) -> Result<FileDiff, WorktreeError> {
    validate_rel_path(rel_path)?;
    let mut raw = run_git(worktree_path, &["diff", base_commit_sha, "--", rel_path])?;

    if raw.is_empty() {
        // Check if untracked file
        let full = worktree_path.join(rel_path);
        if full.is_file() {
            let content = fs::read_to_string(&full).unwrap_or_else(|_| "<binary file>".to_string());
            let mut synth = format!("--- /dev/null\n+++ b/{rel_path}\n");
            for line in content.lines() {
                synth.push('+');
                synth.push_str(line);
                synth.push('\n');
            }
            raw = synth;
        }
    }

    let truncated = raw.len() > max_bytes;
    let diff = if truncated {
        let mut end = max_bytes;
        while end > 0 && !raw.is_char_boundary(end) {
            end -= 1;
        }
        raw[..end].to_string()
    } else {
        raw
    };

    Ok(FileDiff {
        path: rel_path.to_string(),
        diff,
        truncated,
    })
}
