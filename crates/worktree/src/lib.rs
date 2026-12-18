pub mod diff;
pub mod error;
pub mod git;

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub use diff::{ChangedFile, FileChangeKind, FileDiff, file_diff, list_changes};
pub use error::WorktreeError;
pub use git::git_version;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitRepoInfo {
    pub root_path: PathBuf,
    pub current_branch: String,
    pub head_sha: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeSpec {
    pub project_id_short: String,
    pub session_id_short: String,
    pub repo_root: PathBuf,
    pub base_root: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreatedWorktree {
    pub path: PathBuf,
    pub branch: String,
    pub base_branch: String,
    pub base_commit_sha: String,
}

/// Validates that `path` is inside a Git working tree with at least one commit.
pub fn validate_git_repo(path: &Path) -> Result<GitRepoInfo, WorktreeError> {
    let inside = git::run_git(path, &["rev-parse", "--is-inside-work-tree"])
        .map_err(|_| WorktreeError::NotAGitRepository(path.to_path_buf()))?;
    if inside.trim() != "true" {
        return Err(WorktreeError::NotAGitRepository(path.to_path_buf()));
    }

    let root = git::run_git(path, &["rev-parse", "--show-toplevel"])
        .map_err(|_| WorktreeError::NotAGitRepository(path.to_path_buf()))?;
    let head_sha = git::run_git(path, &["rev-parse", "HEAD"])
        .map_err(|_| WorktreeError::EmptyRepository(path.to_path_buf()))?;
    let current_branch = git::run_git(path, &["rev-parse", "--abbrev-ref", "HEAD"])
        .unwrap_or_else(|_| "HEAD".to_string());

    Ok(GitRepoInfo {
        root_path: PathBuf::from(root.trim()),
        current_branch: current_branch.trim().to_string(),
        head_sha: head_sha.trim().to_string(),
    })
}

/// Creates a dedicated worktree under `<base_root>/<project_id_short>/<session_id_short>`
/// on a new branch `onerust/<session_id_short>`.
pub fn create_worktree(spec: &WorktreeSpec) -> Result<CreatedWorktree, WorktreeError> {
    let info = validate_git_repo(&spec.repo_root)?;
    let branch = format!("onerust/{}", spec.session_id_short);
    let target_path = spec
        .base_root
        .join(&spec.project_id_short)
        .join(&spec.session_id_short);

    if let Some(parent) = target_path.parent() {
        fs::create_dir_all(parent)?;
    }

    let target_str = target_path.to_string_lossy().into_owned();
    git::run_git(
        &info.root_path,
        &["worktree", "add", "-b", &branch, &target_str, "HEAD"],
    )?;

    Ok(CreatedWorktree {
        path: target_path,
        branch,
        base_branch: info.current_branch,
        base_commit_sha: info.head_sha,
    })
}

/// Removes a managed worktree cleanly and optionally deletes its branch.
pub fn remove_worktree(
    repo_root: &Path,
    worktree_path: &Path,
    branch: Option<&str>,
    delete_branch: bool,
) -> Result<(), WorktreeError> {
    let wt_str = worktree_path.to_string_lossy().into_owned();
    if worktree_path.exists() {
        git::run_git(repo_root, &["worktree", "remove", "--force", &wt_str])?;
    }
    let _ = git::run_git(repo_root, &["worktree", "prune"]);

    if delete_branch {
        if let Some(branch_name) = branch {
            let _ = git::run_git(repo_root, &["branch", "-D", branch_name]);
        }
    }
    Ok(())
}

/// Scans `<base_root>/<project>/<session>` directories and returns those not in `known_paths`.
pub fn scan_orphans(
    base_root: &Path,
    known_paths: &HashSet<PathBuf>,
) -> Result<Vec<PathBuf>, WorktreeError> {
    let mut orphans = Vec::new();
    if !base_root.exists() {
        return Ok(orphans);
    }

    let normalized_known: HashSet<PathBuf> = known_paths
        .iter()
        .map(|p| fs::canonicalize(p).unwrap_or_else(|_| p.clone()))
        .collect();

    for proj_entry in fs::read_dir(base_root)? {
        let proj_path = proj_entry?.path();
        if !proj_path.is_dir() {
            continue;
        }
        for sess_entry in fs::read_dir(&proj_path)? {
            let sess_path = sess_entry?.path();
            if !sess_path.is_dir() {
                continue;
            }
            let canon = fs::canonicalize(&sess_path).unwrap_or_else(|_| sess_path.clone());
            if !normalized_known.contains(&canon) {
                orphans.push(sess_path);
            }
        }
    }

    orphans.sort();
    Ok(orphans)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn init_sample_repo() -> TempDir {
        let dir = TempDir::new().unwrap();
        git::run_git(dir.path(), &["init"]).unwrap();
        git::run_git(dir.path(), &["config", "user.name", "Test"]).unwrap();
        git::run_git(dir.path(), &["config", "user.email", "test@example.com"]).unwrap();
        fs::write(dir.path().join("README.md"), "hello\n").unwrap();
        git::run_git(dir.path(), &["add", "."]).unwrap();
        git::run_git(dir.path(), &["commit", "-m", "initial"]).unwrap();
        dir
    }

    #[test]
    fn rejects_non_git_directory() {
        let dir = TempDir::new().unwrap();
        let err = validate_git_repo(dir.path()).unwrap_err();
        assert!(matches!(err, WorktreeError::NotAGitRepository(_)));
    }

    #[test]
    fn concurrent_worktrees_are_isolated_and_cleanable() {
        let repo = init_sample_repo();
        let base_root = TempDir::new().unwrap();

        let wt1 = create_worktree(&WorktreeSpec {
            project_id_short: "projA".into(),
            session_id_short: "sess1".into(),
            repo_root: repo.path().to_path_buf(),
            base_root: base_root.path().to_path_buf(),
        })
        .unwrap();

        let wt2 = create_worktree(&WorktreeSpec {
            project_id_short: "projA".into(),
            session_id_short: "sess2".into(),
            repo_root: repo.path().to_path_buf(),
            base_root: base_root.path().to_path_buf(),
        })
        .unwrap();

        // Both sessions modify README.md independently + wt1 adds a new untracked file
        fs::write(wt1.path.join("README.md"), "hello from sess1\n").unwrap();
        fs::write(wt1.path.join("notes.txt"), "line1\nline2\n").unwrap();
        fs::write(wt2.path.join("README.md"), "hello from sess2\n").unwrap();

        // Main repo untouched
        assert_eq!(fs::read_to_string(repo.path().join("README.md")).unwrap(), "hello\n");

        let changes1 = list_changes(&wt1.path, &wt1.base_commit_sha).unwrap();
        assert_eq!(changes1.len(), 2);
        assert!(changes1.iter().any(|c| c.path == "README.md" && c.status == FileChangeKind::Modified));
        assert!(changes1.iter().any(|c| c.path == "notes.txt" && c.status == FileChangeKind::Untracked && c.additions == 2));

        let diff1 = file_diff(&wt1.path, &wt1.base_commit_sha, "README.md", 4096).unwrap();
        assert!(diff1.diff.contains("+hello from sess1"));
        assert!(!diff1.truncated);

        // Orphan scan detects wt2 if only wt1 is known
        let mut known = HashSet::new();
        known.insert(wt1.path.clone());
        let orphans = scan_orphans(base_root.path(), &known).unwrap();
        assert_eq!(orphans.len(), 1);
        assert_eq!(orphans[0], wt2.path);

        // Remove wt1; wt2 and main repo remain intact
        remove_worktree(repo.path(), &wt1.path, Some(&wt1.branch), true).unwrap();
        assert!(!wt1.path.exists());
        assert_eq!(fs::read_to_string(wt2.path.join("README.md")).unwrap(), "hello from sess2\n");
    }

    #[test]
    fn rejects_empty_git_repository() {
        let dir = TempDir::new().unwrap();
        git::run_git(dir.path(), &["init"]).unwrap();
        let err = validate_git_repo(dir.path()).unwrap_err();
        assert!(matches!(err, WorktreeError::EmptyRepository(_)));
    }

    #[test]
    fn file_diff_rejects_traversal_and_truncates_safely() {
        let repo = init_sample_repo();
        let head = validate_git_repo(repo.path()).unwrap().head_sha;

        assert!(matches!(
            file_diff(repo.path(), &head, "../secret.txt", 1024).unwrap_err(),
            WorktreeError::InvalidPath(_)
        ));
        assert!(matches!(
            file_diff(repo.path(), &head, "/etc/passwd", 1024).unwrap_err(),
            WorktreeError::InvalidPath(_)
        ));

        fs::write(repo.path().join("README.md"), "你好世界".repeat(40)).unwrap();
        let truncated = file_diff(repo.path(), &head, "README.md", 120).unwrap();
        assert!(truncated.truncated);
        assert!(truncated.diff.len() <= 120);
    }
}
