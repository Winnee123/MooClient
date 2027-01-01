//! Short-lived opt-in for the Java bridge. A saved HUD config is not enough
//! to run gameplay modules after MooClient is closed or deselected.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::mpsc::{self, RecvTimeoutError, Sender},
    thread::{self, JoinHandle},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const HEARTBEAT: Duration = Duration::from_millis(400);

pub struct SessionLease {
    stop: Sender<()>,
    worker: Option<JoinHandle<()>>,
    path: PathBuf,
    pid: u32,
}

impl SessionLease {
    pub fn start() -> io::Result<Self> {
        let root = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "LOCALAPPDATA is unavailable"))?;
        Self::start_at(root.join("MooClient").join("session.status"), std::process::id())
    }

    fn start_at(path: PathBuf, pid: u32) -> io::Result<Self> {
        write_state(&path, pid, true)?;
        let (stop, receiver) = mpsc::channel();
        let worker_path = path.clone();
        let worker = match thread::Builder::new().name("moo-session-lease".into()).spawn(move || {
            loop {
                match receiver.recv_timeout(HEARTBEAT) {
                    Err(RecvTimeoutError::Timeout) => {
                        // A second MooClient process may take ownership.
                        if !owned_by(&worker_path, pid) {
                            break;
                        }
                        let _ = write_state(&worker_path, pid, true);
                    }
                    Ok(()) | Err(RecvTimeoutError::Disconnected) => break,
                }
            }
        }) {
            Ok(worker) => worker,
            Err(error) => {
                let _ = write_inactive_if_owned(&path, pid);
                return Err(error);
            }
        };
        Ok(Self {
            stop,
            worker: Some(worker),
            path,
            pid,
        })
    }
}

impl Drop for SessionLease {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        let _ = write_inactive_if_owned(&self.path, self.pid);
    }
}

fn epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_millis().min(u64::MAX as u128) as u64)
}

fn write_state(path: &Path, pid: u32, active: bool) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = path.with_file_name(format!("session.{pid}.tmp"));
    fs::write(
        &temporary,
        format!(
            "active={}\npid={pid}\nupdated_ms={}\n",
            if active { 1 } else { 0 },
            epoch_ms()
        ),
    )?;
    fs::rename(temporary, path)
}

fn owned_by(path: &Path, pid: u32) -> bool {
    fs::read_to_string(path).is_ok_and(|content| {
        content.lines().any(|line| line == "active=1")
            && content.lines().any(|line| line == format!("pid={pid}"))
    })
}

fn write_inactive_if_owned(path: &Path, pid: u32) -> io::Result<()> {
    if owned_by(path, pid) {
        write_state(path, pid, false)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lease_stays_fresh_then_disables_on_drop() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("MooClient/session.status");
        let lease = SessionLease::start_at(path.clone(), 42).unwrap();
        let first = fs::read_to_string(&path).unwrap();
        assert!(first.contains("active=1\npid=42\nupdated_ms="));
        thread::sleep(Duration::from_millis(520));
        let second = fs::read_to_string(&path).unwrap();
        assert_ne!(first, second, "session heartbeat did not advance");
        drop(lease);
        assert!(fs::read_to_string(&path).unwrap().starts_with("active=0\npid=42\n"));
    }

    #[test]
    fn older_process_cannot_disable_new_owner() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("MooClient/session.status");
        let older = SessionLease::start_at(path.clone(), 41).unwrap();
        let newer = SessionLease::start_at(path.clone(), 42).unwrap();
        thread::sleep(Duration::from_millis(520));
        drop(older);
        assert!(fs::read_to_string(&path).unwrap().starts_with("active=1\npid=42\n"));
        drop(newer);
        assert!(fs::read_to_string(&path).unwrap().starts_with("active=0\npid=42\n"));
    }
}
