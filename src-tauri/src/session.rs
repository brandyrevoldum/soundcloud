//! Small JSON file (in the app config dir) that remembers things between launches:
//! the last SoundCloud page, the theme choice and, if the app was quit while in
//! mini-player mode, the normal window bounds to return to.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

const FILE_NAME: &str = "session.json";

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub last_url: Option<String>,
    pub dark_theme: bool,
    pub auto_theme: bool,
    pub launch_mini: bool,
    pub always_on_top: bool,
    pub notifications: bool,
    pub accent: String,
    /// Set while the mini player is open: the bounds of the normal window.
    pub mini_restore: Option<Bounds>,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            last_url: None,
            dark_theme: true,
            auto_theme: false,
            launch_mini: false,
            always_on_top: false,
            notifications: true,
            accent: "#ff5500".into(),
            mini_restore: None,
        }
    }
}

pub struct SessionStore {
    path: Option<PathBuf>,
    data: Mutex<Session>,
}

impl SessionStore {
    pub fn load(app: &AppHandle) -> Self {
        let path = app
            .path()
            .app_config_dir()
            .ok()
            .map(|dir| dir.join(FILE_NAME));
        let data = path
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            path,
            data: Mutex::new(data),
        }
    }

    pub fn get(&self) -> Session {
        self.data.lock().unwrap().clone()
    }

    /// Applies `change` and writes the file if anything changed.
    pub fn update(&self, change: impl FnOnce(&mut Session)) {
        let mut data = self.data.lock().unwrap();
        let before = serde_json::to_vec(&*data).ok();
        change(&mut data);
        if serde_json::to_vec(&*data).ok() == before {
            return;
        }
        let bytes = serde_json::to_vec_pretty(&*data).ok();
        if let (Some(path), Some(bytes)) = (&self.path, bytes) {
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            // Replace the session atomically. A force-quit or machine restart
            // during a direct write should not leave the next launch with a
            // truncated JSON file.
            let temporary = path.with_extension("json.tmp");
            if let Err(error) = std::fs::write(&temporary, bytes) {
                log::warn!("could not stage session save: {error}");
            } else if let Err(error) = std::fs::rename(&temporary, path) {
                log::warn!("could not commit session save: {error}");
            }
        }
    }
}
