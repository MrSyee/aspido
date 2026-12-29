use aspido_adapters::{SessionReader, SessionRoots};
use aspido_core::{SessionList, Timestamp};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

pub type SharedSessionService = Arc<Mutex<SessionService>>;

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

async fn run_blocking<T, F>(task: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(task)
        .await
        .map_err(|_| "세션 목록을 불러오지 못했어요.".to_owned())
}

async fn list_in_background(service: SharedSessionService) -> Result<SessionList, String> {
    run_blocking(move || {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|duration| i64::try_from(duration.as_millis()).ok())
            .unwrap_or(0);
        let mut service = service
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        service.list_at(now)
    })
    .await
}

#[tauri::command]
pub async fn list_sessions(
    state: tauri::State<'_, SharedSessionService>,
) -> Result<SessionList, String> {
    list_in_background(Arc::clone(state.inner())).await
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

    #[test]
    fn blocking_work_runs_on_a_different_thread() {
        let caller = std::thread::current().id();
        let worker =
            tauri::async_runtime::block_on(run_blocking(move || std::thread::current().id()))
                .expect("blocking task");
        assert_ne!(worker, caller);
    }
}
