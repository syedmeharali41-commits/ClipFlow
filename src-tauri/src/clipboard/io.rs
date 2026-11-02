use std::sync::{Mutex, MutexGuard, TryLockError};

pub struct IoGate {
    operation: Mutex<()>,
}
impl Default for IoGate {
    fn default() -> Self {
        Self::new()
    }
}
impl IoGate {
    pub const fn new() -> Self {
        Self {
            operation: Mutex::new(()),
        }
    }
    pub fn write(&self) -> Result<MutexGuard<'_, ()>, String> {
        self.operation
            .lock()
            .map_err(|_| "Clipboard I/O lock poisoned".into())
    }
    pub fn try_capture(&self) -> Result<Option<MutexGuard<'_, ()>>, String> {
        match self.operation.try_lock() {
            Ok(guard) => Ok(Some(guard)),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Poisoned(_)) => Err("Clipboard I/O lock poisoned".into()),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::{mpsc, Arc},
        time::Duration,
    };
    #[test]
    fn owner_callback_defers_capture_without_waiting_for_the_active_writer() {
        let gate = Arc::new(IoGate::new());
        let writing = gate.write().unwrap();
        let reader_gate = gate.clone();
        let (tx, rx) = mpsc::channel();
        let reader = std::thread::spawn(move || {
            tx.send(reader_gate.try_capture().unwrap().is_none())
                .unwrap()
        });
        let deferred = rx.recv_timeout(Duration::from_secs(1));
        drop(writing);
        reader.join().unwrap();
        assert!(deferred.unwrap());
        assert!(gate.try_capture().unwrap().is_some());
    }
}
