use crate::finish::RunRecord;
use std::fs;
use std::path::PathBuf;

const RUNS_KEY: &str = "runs.json";

pub trait Storage {
    fn read(&self, key: &str) -> Option<String>;
    fn write(&self, key: &str, value: &str) -> std::io::Result<()>;
}

pub struct FileStorage {
    dir: PathBuf,
}

impl FileStorage {
    pub fn new() -> Self {
        FileStorage { dir: dirs::data_dir().unwrap_or_default().join("shift") }
    }
}

impl Storage for FileStorage {
    fn read(&self, key: &str) -> Option<String> {
        fs::read_to_string(self.dir.join(key)).ok()
    }

    fn write(&self, key: &str, value: &str) -> std::io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let path = self.dir.join(key);
        let temp = path.with_extension("tmp");
        fs::write(&temp, value)?;
        fs::rename(temp, path)
    }
}

#[cfg(target_os = "emscripten")]
extern "C" {
    fn shift_storage_get(key: *const u8, key_len: usize, out: *mut u8, capacity: usize) -> i32;
    fn shift_storage_set(key: *const u8, key_len: usize, value: *const u8, value_len: usize) -> i32;
}

#[cfg(target_os = "emscripten")]
pub struct WebStorage;

#[cfg(target_os = "emscripten")]
impl Storage for WebStorage {
    fn read(&self, key: &str) -> Option<String> {
        let get = |out: *mut u8, capacity| unsafe { shift_storage_get(key.as_ptr(), key.len(), out, capacity) };
        let size = usize::try_from(get(std::ptr::null_mut(), 0)).ok()?;
        let mut buffer = vec![0u8; size + 1];
        get(buffer.as_mut_ptr(), size);
        buffer.truncate(size);
        String::from_utf8(buffer).ok()
    }

    fn write(&self, key: &str, value: &str) -> std::io::Result<()> {
        match unsafe { shift_storage_set(key.as_ptr(), key.len(), value.as_ptr(), value.len()) } {
            0 => Ok(()),
            _ => Err(std::io::Error::other("localStorage unavailable")),
        }
    }
}

#[cfg(target_os = "emscripten")]
pub fn platform() -> Box<dyn Storage> {
    Box::new(WebStorage)
}

#[cfg(not(target_os = "emscripten"))]
pub fn platform() -> Box<dyn Storage> {
    Box::new(FileStorage::new())
}

pub fn load_runs(storage: &dyn Storage) -> Vec<RunRecord> {
    storage.read(RUNS_KEY).and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

pub fn save_run(storage: &dyn Storage, run: RunRecord) {
    let mut runs = load_runs(storage);
    runs.push(run);
    let saved = serde_json::to_string_pretty(&runs).map_err(std::io::Error::other).and_then(|text| storage.write(RUNS_KEY, &text));
    if let Err(e) = saved {
        eprintln!("Warning: failed to save run: {e}");
    }
}

pub fn best_runs(storage: &dyn Storage, count: usize) -> Vec<RunRecord> {
    let mut runs = load_runs(storage);
    runs.sort_by(|a, b| b.ratings.overall.cmp(&a.ratings.overall).then(a.seconds.total_cmp(&b.seconds)));
    runs.truncate(count);
    runs
}
