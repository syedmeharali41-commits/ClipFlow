use crate::db::Database;
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicIsize, AtomicU32},
        Arc, Mutex,
    },
};

pub struct RuntimeState {
    pub db: Arc<Database>,
    pub base: PathBuf,
    pub paused: AtomicBool,
    pub target: AtomicIsize,
    pub target_pid: AtomicU32,
    pub own_sequence: AtomicU32,
    pub hotkey: Mutex<String>,
    pub direct_shortcuts: Mutex<Vec<usize>>,
    pub settings_lock: Mutex<()>,
    pub paste_lock: Mutex<()>,
    pub queue: Mutex<Vec<i64>>,
    pub capture_error: Mutex<Option<String>>,
}
impl RuntimeState {
    pub fn new(db: Arc<Database>, base: PathBuf, paused: bool) -> Self {
        Self {
            db,
            base,
            paused: AtomicBool::new(paused),
            target: AtomicIsize::new(0),
            target_pid: AtomicU32::new(0),
            own_sequence: AtomicU32::new(0),
            hotkey: Mutex::new(String::new()),
            direct_shortcuts: Mutex::new(Vec::new()),
            settings_lock: Mutex::new(()),
            paste_lock: Mutex::new(()),
            queue: Mutex::new(Vec::new()),
            capture_error: Mutex::new(None),
        }
    }
}
