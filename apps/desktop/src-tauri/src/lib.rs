mod sessions;

use std::sync::{Arc, Mutex};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(Arc::new(Mutex::new(sessions::SessionService::local())))
        .invoke_handler(tauri::generate_handler![sessions::list_sessions])
        .run(tauri::generate_context!())
        .expect("failed to run Aspido");
}
