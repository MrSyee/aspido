use aspido_adapters::{SessionReader, SessionRoots};
use aspido_core::{SessionList, Timestamp};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct SessionService {
    reader: Option<SessionReader>,
}

impl SessionService {
    pub fn local() -> Self {
        Self {
            reader: SessionRoots::local().map(SessionReader::new),
        }
    }

    #[cfg(test)]
    fn under(home: &std::path::Path) -> Self {
        Self {
            reader: Some(SessionReader::new(SessionRoots::under(home))),
        }
    }

    pub fn list_at(&mut self, now: Timestamp) -> SessionList {
        self.reader.as_mut().map_or(
            SessionList {
                sessions: Vec::new(),
                unreadable_files: 0,
            },
            |reader| reader.list(now),
        )
    }
}

#[tauri::command]
pub fn list_sessions(state: tauri::State<'_, Mutex<SessionService>>) -> SessionList {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| i64::try_from(duration.as_millis()).ok())
        .unwrap_or(0);
    let mut service = state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    service.list_at(now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn missing_home_returns_an_empty_list() {
        let home = std::env::temp_dir().join(format!("aspido-missing-home-{}", std::process::id()));
        let mut service = SessionService::under(&home);
        let result = service.list_at(1_798_545_600_000);
        assert!(result.sessions.is_empty());
        assert_eq!(result.unreadable_files, 0);
        let _ = fs::remove_dir_all(home);
    }
}
