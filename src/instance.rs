//! One GUI/audio engine per user configuration. A second launcher asks the
//! primary to reveal itself without creating a second worker.
use std::{
    fs::{self, File, OpenOptions, TryLockError},
    io,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    Show,
    Settings,
}

pub struct Primary {
    _lock: File,
    pub request: PathBuf,
}

/// Hold the OS lock for the lifetime of the process, not a PID file that can
/// become stale. No network listener, privilege escalation or audio changes.
pub fn acquire(dir: &Path, request: Option<Request>) -> io::Result<Option<Primary>> {
    fs::create_dir_all(dir)?;
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("instance.lock"))?;
    let request_file = dir.join("instance.request");
    match lock.try_lock() {
        Ok(()) => Ok(Some(Primary {
            _lock: lock,
            request: request_file,
        })),
        Err(TryLockError::WouldBlock) => {
            if let Some(request) = request {
                let tmp = dir.join(format!("instance-{}.tmp", std::process::id()));
                fs::write(
                    &tmp,
                    if request == Request::Settings {
                        "settings"
                    } else {
                        "show"
                    },
                )?;
                fs::rename(tmp, request_file)?;
            }
            Ok(None)
        }
        Err(TryLockError::Error(err)) => Err(err),
    }
}

pub fn take_request(file: &Path) -> Option<Request> {
    let text = fs::read_to_string(file).ok()?;
    let _ = fs::remove_file(file);
    match text.as_str() {
        "show" => Some(Request::Show),
        "settings" => Some(Request::Settings),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn second_launcher_requests_existing_window() {
        let dir = std::env::temp_dir().join(format!("soundaven-instance-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let primary = acquire(&dir, None).unwrap().unwrap();
        assert!(acquire(&dir, None).unwrap().is_none());
        assert_eq!(take_request(&primary.request), None);
        assert!(acquire(&dir, Some(Request::Settings)).unwrap().is_none());
        assert_eq!(take_request(&primary.request), Some(Request::Settings));
        assert_eq!(take_request(&primary.request), None);
        drop(primary);
        assert!(acquire(&dir, None).unwrap().is_some());
        fs::remove_dir_all(dir).unwrap();
    }
}
