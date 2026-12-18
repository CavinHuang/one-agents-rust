pub mod error;
pub mod job;
pub mod session;
pub mod snapshot;

pub use error::PtyError;
pub use session::{PtySessionHandle, PtySpawnConfig};

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use tempfile::TempDir;

    #[tokio::test]
    async fn spawns_pty_captures_ansi_snapshot_and_terminates_cleanly() {
        let tmp = TempDir::new().unwrap();
        #[cfg(windows)]
        let (program, args) = ("cmd.exe".to_string(), vec!["/C".into(), "echo ONERUST_PTY_OK & ping -n 5 127.0.0.1 >nul".into()]);
        #[cfg(not(windows))]
        let (program, args) = ("sh".to_string(), vec!["-c".into(), "printf '\\033[32mONERUST_PTY_OK\\033[0m\\n'; sleep 5".into()]);

        let handle = PtySessionHandle::spawn(PtySpawnConfig {
            program,
            args,
            cwd: tmp.path().to_path_buf(),
            env: vec![],
            cols: 80,
            rows: 24,
            scrollback_lines: 500,
        })
        .unwrap();

        let mut rx = handle.subscribe_output();
        // Wait briefly for initial output to hit both broadcast and Term grid
        let _ = tokio::time::timeout(Duration::from_secs(2), rx.recv()).await;
        tokio::time::sleep(Duration::from_millis(150)).await;

        let snap = String::from_utf8_lossy(&handle.snapshot_ansi()).into_owned();
        assert!(
            snap.contains("ONERUST_PTY_OK"),
            "snapshot did not contain marker; got: {snap:?}"
        );

        handle.terminate_tree().await.unwrap();
        assert!(!handle.is_alive());
    }
}
