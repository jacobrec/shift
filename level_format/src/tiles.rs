use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Behavior {
    #[default]
    Solid,
    Spike,
    None,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TilesetOverride {
    #[serde(default)]
    pub behavior: Behavior,
}

pub type Overrides = BTreeMap<String, TilesetOverride>;

pub fn load_overrides(path: &Path) -> Result<Overrides, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    ron::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn behavior_of(overrides: &Overrides, tileset_id: &str) -> Behavior {
    overrides.get(tileset_id).map(|o| o.behavior).unwrap_or_default()
}
