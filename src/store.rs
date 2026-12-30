//! Saving and loading of the complete state.

use crate::model::State;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};

pub struct Store {
    file: PathBuf,
    tx: Sender<(u64, State)>,
    /// Number of the newest state on disk; older ones never overwrite it.
    last: Arc<Mutex<u64>>,
    seq: u64,
}

fn write(file: &Path, last: &Mutex<u64>, seq: u64, st: &State) -> Result<(), String> {
    let mut last = last.lock().map_err(|_| "storage unavailable")?;
    if seq <= *last {
        return Ok(());
    }
    let data = serde_json::to_vec(st).map_err(|e| e.to_string())?;
    if file.exists() {
        let _ = std::fs::copy(file, file.with_extension("bak"));
    }
    crate::net::write_atomic(file, &data).map_err(|e| e.to_string())?;
    *last = seq;
    Ok(())
}

impl Store {
    pub fn open(dir: &Path) -> (Self, State) {
        let _ = std::fs::create_dir_all(dir);
        let file = dir.join("state.json");
        let read = |p: &Path| std::fs::read(p).ok().and_then(|d| serde_json::from_slice::<State>(&d).ok());
        let mut st = read(&file);
        if st.is_none() {
            if file.exists() {
                // Unreadable: keep it for inspection and use the previous one.
                let _ = std::fs::rename(&file, dir.join("state.unreadable.json"));
            }
            st = read(&file.with_extension("bak"));
        }
        let mut st = st.unwrap_or_default();
        st.repair();
        let (tx, rx) = channel::<(u64, State)>();
        let last = Arc::new(Mutex::new(0));
        let (f, l) = (file.clone(), last.clone());
        std::thread::spawn(move || {
            while let Ok(mut job) = rx.recv() {
                while let Ok(newer) = rx.try_recv() {
                    job = newer;
                }
                let _ = write(&f, &l, job.0, &job.1);
            }
        });
        (Self { file, tx, last, seq: 0 }, st)
    }

    /// Writes in the background.
    pub fn save(&mut self, st: &State) {
        self.seq += 1;
        let _ = self.tx.send((self.seq, st.clone()));
    }

    /// Writes before returning; used when the program ends.
    pub fn save_now(&mut self, st: &State) -> Result<(), String> {
        self.seq += 1;
        write(&self.file, &self.last, self.seq, st)
    }
}
