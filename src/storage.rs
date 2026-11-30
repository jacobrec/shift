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
