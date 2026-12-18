use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use alacritty_terminal::event::VoidListener;
use alacritty_terminal::term::{Config as TermConfig, Term, test::TermSize};
use alacritty_terminal::vte::ansi::Processor;
use bytes::Bytes;
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;

use crate::error::PtyError;
use crate::job::ProcessTreeGuard;
use crate::snapshot::{ViewportSnapshot, extract_viewport_snapshot, serialize_term_snapshot};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PtySpawnConfig {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub env: Vec<(String, String)>,
    pub cols: u16,
    pub rows: u16,
    pub scrollback_lines: usize,
}

impl Default for PtySpawnConfig {
    fn default() -> Self {
        Self {
            program: String::new(),
            args: Vec::new(),
            cwd: PathBuf::from("."),
            env: Vec::new(),
            cols: 120,
            rows: 36,
            scrollback_lines: 5000,
        }
    }
}

pub struct PtySessionHandle {
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    master: Arc<Mutex<Box<dyn MasterPty + Send>>>,
    child: Arc<Mutex<Box<dyn Child + Send + Sync>>>,
    job: Arc<ProcessTreeGuard>,
    term: Arc<Mutex<Term<VoidListener>>>,
    output_tx: broadcast::Sender<Bytes>,
    alive: Arc<AtomicBool>,
}

impl PtySessionHandle {
    pub fn spawn(config: PtySpawnConfig) -> Result<Self, PtyError> {
        let pty_system = native_pty_system();
        let size = PtySize {
            rows: config.rows.max(4),
            cols: config.cols.max(20),
            pixel_width: 0,
            pixel_height: 0,
        };
        let pair = pty_system
            .openpty(size)
            .map_err(|e| PtyError::SpawnFailed(e.to_string()))?;

        let mut cmd = CommandBuilder::new(&config.program);
        for arg in &config.args {
            cmd.arg(arg);
        }
        cmd.cwd(&config.cwd);
        for (k, v) in &config.env {
            cmd.env(k, v);
        }

        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| PtyError::SpawnFailed(e.to_string()))?;
        let pid = child.process_id();
        let job = Arc::new(ProcessTreeGuard::attach(pid)?);

        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| PtyError::SpawnFailed(e.to_string()))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|e| PtyError::SpawnFailed(e.to_string()))?;

        let term_config = TermConfig {
            scrolling_history: config.scrollback_lines,
            ..TermConfig::default()
        };
        let term_size = TermSize::new(size.cols as usize, size.rows as usize);
        let term = Arc::new(Mutex::new(Term::new(term_config, &term_size, VoidListener)));

        let (output_tx, _) = broadcast::channel::<Bytes>(512);
        let alive = Arc::new(AtomicBool::new(true));

        let term_bg = Arc::clone(&term);
        let tx_bg = output_tx.clone();
        let alive_bg = Arc::clone(&alive);

        std::thread::Builder::new()
            .name("one-pty-reader".into())
            .spawn(move || {
                let mut parser: Processor = Processor::new();
                let mut buf = [0u8; 8192];
                loop {
                    match reader.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            let chunk = &buf[..n];
                            {
                                if let Ok(mut guard) = term_bg.lock() {
                                    parser.advance(&mut *guard, chunk);
                                }
                            }
                            let _ = tx_bg.send(Bytes::copy_from_slice(chunk));
                        }
                        Err(_) => break,
                    }
                }
                alive_bg.store(false, Ordering::SeqCst);
            })
            .map_err(|e| PtyError::SpawnFailed(format!("reader thread failed: {e}")))?;

        Ok(Self {
            writer: Arc::new(Mutex::new(writer)),
            master: Arc::new(Mutex::new(pair.master)),
            child: Arc::new(Mutex::new(child)),
            job,
            term,
            output_tx,
            alive,
        })
    }

    pub fn write_bytes(&self, data: &[u8]) -> Result<(), PtyError> {
        let mut w = self
            .writer
            .lock()
            .map_err(|_| PtyError::WriteFailed("writer lock poisoned".into()))?;
        w.write_all(data)?;
        w.flush()?;
        Ok(())
    }

    pub fn send_interrupt(&self) -> Result<(), PtyError> {
        self.write_bytes(&[0x03])
    }

    pub fn resize(&self, cols: u16, rows: u16) -> Result<(), PtyError> {
        let cols = cols.max(20);
        let rows = rows.max(4);
        let m = self
            .master
            .lock()
            .map_err(|_| PtyError::ResizeFailed("master lock poisoned".into()))?;
        m.resize(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|e| PtyError::ResizeFailed(e.to_string()))?;

        if let Ok(mut t) = self.term.lock() {
            t.resize(TermSize::new(cols as usize, rows as usize));
        }
        Ok(())
    }

    pub fn snapshot_ansi(&self) -> Vec<u8> {
        match self.term.lock() {
            Ok(guard) => serialize_term_snapshot(&guard),
            Err(_) => Vec::new(),
        }
    }

    pub fn snapshot_lines(&self) -> ViewportSnapshot {
        match self.term.lock() {
            Ok(guard) => extract_viewport_snapshot(&guard),
            Err(_) => ViewportSnapshot {
                cols: 0,
                rows: 0,
                cursor_row: 0,
                cursor_col: 0,
                lines: Vec::new(),
            },
        }
    }

    pub fn subscribe_output(&self) -> broadcast::Receiver<Bytes> {
        self.output_tx.subscribe()
    }

    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::SeqCst)
    }

    pub async fn terminate_tree(&self) -> Result<(), PtyError> {
        let _ = self.job.terminate();
        let child = Arc::clone(&self.child);
        tokio::task::spawn_blocking(move || {
            if let Ok(mut c) = child.lock() {
                let _ = c.kill();
                let _ = c.wait();
            }
        })
        .await
        .map_err(|e| PtyError::TerminateFailed(e.to_string()))?;
        self.alive.store(false, Ordering::SeqCst);
        Ok(())
    }
}
