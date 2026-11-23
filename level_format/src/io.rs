use crate::model::*;
use ron::ser::PrettyConfig;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub const FORMAT_VERSION: u32 = 1;

#[derive(Serialize, Deserialize, Default)]
#[serde(rename = "Tiles")]
struct TilesFile {
    #[serde(default)]
    legend: BTreeMap<char, Cell>,
    #[serde(default)]
    rows: Vec<String>,
}

type LayerFile = Layered<TilesFile>;

fn empty_layer() -> LayerFile {
    Layered::Shared(TilesFile::default())
}
fn layer_is_omittable(l: &LayerFile) -> bool {
    matches!(l, Layered::Shared(t) if t.legend.is_empty() && t.rows.is_empty())
}
fn empty_entities() -> Layered<Vec<Entity>> {
    Layered::Shared(Vec::new())
}
fn entities_omittable(e: &Layered<Vec<Entity>>) -> bool {
    matches!(e, Layered::Shared(v) if v.is_empty())
}

fn default_true() -> bool {
    true
}

fn is_true(b: &bool) -> bool {
    *b
}

#[derive(Serialize, Deserialize)]
#[serde(rename = "Room")]
struct RoomFile {
    version: u32,
    width: i32,
    height: i32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    name: String,
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    ambient: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    backdrop: String,
    #[serde(default = "empty_layer", skip_serializing_if = "layer_is_omittable")]
    background: LayerFile,
    #[serde(default = "empty_layer", skip_serializing_if = "layer_is_omittable")]
    midground: LayerFile,
    #[serde(default = "empty_layer", skip_serializing_if = "layer_is_omittable")]
    decoration: LayerFile,
    #[serde(default = "empty_layer", skip_serializing_if = "layer_is_omittable")]
    foreground: LayerFile,
    #[serde(default = "empty_entities", skip_serializing_if = "entities_omittable")]
    entities: Layered<Vec<Entity>>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename = "Level")]
struct LevelFile {
    version: u32,
    name: String,
    start_room: String,
    start_spawn: String,
    start_season: Season,
}

#[derive(Serialize, Deserialize)]
#[serde(rename = "Overview")]
struct OverviewFile {
    version: u32,
    #[serde(default)]
    positions: BTreeMap<String, (f32, f32)>,
}

fn pretty() -> PrettyConfig {
    PrettyConfig::new().struct_names(true)
}

fn to_ron<T: Serialize>(v: &T) -> Result<String, String> {
    let mut s = ron::ser::to_string_pretty(v, pretty()).map_err(|e| e.to_string())?;
    s.push('\n');
    Ok(s)
}

fn check_version(v: u32) -> Result<(), String> {
    if v != FORMAT_VERSION {
        return Err(format!("unsupported version {v} (expected {FORMAT_VERSION})"));
    }
    Ok(())
}

fn legend_char_ok(c: char) -> bool {
    !matches!(c, '.' | '"' | '\'' | '\\' | ' ') && !c.is_control()
}

const PUNCT_POOL: &str = "#%&@*+=~^$!?<>/|:;-_";

fn candidates(cell: &Cell) -> impl Iterator<Item = char> {
    let mut first = Vec::new();
    if let Cell::Auto(id) = cell {
        let stem = id.rsplit('/').next().unwrap_or(id);
        if let Some(c) = stem.chars().next() {
            first.extend(c.to_lowercase());
            first.extend(c.to_uppercase());
        }
    }
    first
        .into_iter()
        .chain(PUNCT_POOL.chars())
        .chain('a'..='z')
        .chain('A'..='Z')
        .chain('0'..='9')
        .chain((0xC0u32..0x11_0000).filter_map(char::from_u32).filter(|c| c.is_alphabetic()))
        .filter(|c| legend_char_ok(*c))
}

fn encode_grid(g: &mut TileGrid, omit_if_empty: bool) -> TilesFile {
    if omit_if_empty && g.is_empty() {
        g.legend_hint.clear();
        return TilesFile::default();
    }
    let used: BTreeSet<Cell> = g.cells.iter().flatten().cloned().collect();
    let mut assigned: BTreeMap<Cell, char> = BTreeMap::new();
    let mut taken: BTreeSet<char> = BTreeSet::new();
    for c in &used {
        if let Some(&ch) = g.legend_hint.get(c) {
            if legend_char_ok(ch) && taken.insert(ch) {
                assigned.insert(c.clone(), ch);
            }
        }
    }
    for c in &used {
        if !assigned.contains_key(c) {
            let ch = candidates(c).find(|ch| !taken.contains(ch)).expect("legend chars exhausted");
            taken.insert(ch);
            assigned.insert(c.clone(), ch);
        }
    }
    let mut rows = Vec::with_capacity(g.height.max(0) as usize);
    for y in (0..g.height).rev() {
        let row: String = (0..g.width)
            .map(|x| g.get(x, y).map(|c| assigned[c]).unwrap_or('.'))
            .collect();
        rows.push(row);
    }
    let legend = assigned.iter().map(|(c, ch)| (*ch, c.clone())).collect();
    g.legend_hint = assigned;
    TilesFile { legend, rows }
}

fn decode_grid(t: &TilesFile, w: i32, h: i32, what: &str) -> Result<TileGrid, String> {
    if t.legend.is_empty() && t.rows.is_empty() {
        return Ok(TileGrid::new(w, h));
    }
    if t.legend.contains_key(&'.') {
        return Err(format!("{what}: '.' must not appear in the legend"));
    }
    if t.rows.len() != h.max(0) as usize {
        return Err(format!("{what}: expected {h} rows, found {}", t.rows.len()));
    }
    let mut g = TileGrid::new(w, h);
    for (i, row) in t.rows.iter().enumerate() {
        let n = row.chars().count();
        if n != w.max(0) as usize {
            return Err(format!("{what}: row {} has {n} chars, expected {w}", i + 1));
        }
        let y = h - 1 - i as i32;
        for (x, ch) in row.chars().enumerate() {
            if ch == '.' {
                continue;
            }
            match t.legend.get(&ch) {
                Some(c) => g.set(x as i32, y, Some(c.clone())),
                None => {
                    return Err(format!("{what}: row {} col {}: legend char {ch:?} is not defined", i + 1, x + 1))
                }
            }
        }
    }
    g.legend_hint = t.legend.iter().map(|(ch, c)| (c.clone(), *ch)).collect();
    Ok(g)
}

fn encode_layer(l: &mut Layered<TileGrid>) -> LayerFile {
    match l {
        Layered::Shared(g) => Layered::Shared(encode_grid(g, true)),
        Layered::PerSeason { summer, winter } => Layered::PerSeason {
            summer: encode_grid(summer, false),
            winter: encode_grid(winter, false),
        },
    }
}

fn decode_layer(l: &LayerFile, w: i32, h: i32, name: &str) -> Result<Layered<TileGrid>, String> {
    Ok(match l {
        Layered::Shared(t) => Layered::Shared(decode_grid(t, w, h, name)?),
        Layered::PerSeason { summer, winter } => Layered::PerSeason {
            summer: decode_grid(summer, w, h, &format!("{name} (summer)"))?,
            winter: decode_grid(winter, w, h, &format!("{name} (winter)"))?,
        },
    })
}

pub fn room_to_string(room: &mut Room) -> Result<String, String> {
    let (w, h) = (room.width, room.height);
    let [b, m, d, f] = &mut room.layers;
    let file = RoomFile {
        version: FORMAT_VERSION,
        width: w,
        height: h,
        name: room.name.clone(),
        ambient: room.ambient,
        backdrop: room.backdrop.clone(),
        background: encode_layer(b),
        midground: encode_layer(m),
        decoration: encode_layer(d),
        foreground: encode_layer(f),
        entities: room.entities.clone(),
    };
    to_ron(&file)
}

pub fn room_from_str(text: &str) -> Result<Room, String> {
    let f: RoomFile = ron::from_str(text).map_err(|e| e.to_string())?;
    check_version(f.version)?;
    if f.width < 0 || f.height < 0 {
        return Err("negative room size".into());
    }
    let (w, h) = (f.width, f.height);
    Ok(Room {
        width: w,
        height: h,
        name: f.name,
        ambient: f.ambient,
        backdrop: f.backdrop,
        layers: [
            decode_layer(&f.background, w, h, "background")?,
            decode_layer(&f.midground, w, h, "midground")?,
            decode_layer(&f.decoration, w, h, "decoration")?,
            decode_layer(&f.foreground, w, h, "foreground")?,
        ],
        entities: f.entities,
    })
}

pub fn room_path(dir: &Path, id: &str) -> PathBuf {
    dir.join("rooms").join(format!("{id}.ron"))
}

pub fn load_room(path: &Path) -> Result<Room, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    room_from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn atomic_write(path: &Path, text: &str) -> Result<(), String> {
    let err = |e: std::io::Error| format!("{}: {e}", path.display());
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(err)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, text).map_err(err)?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        err(e)
    })
}

pub fn save_room(dir: &Path, id: &str, room: &mut Room) -> Result<(), String> {
    let text = room_to_string(room)?;
    atomic_write(&room_path(dir, id), &text)
}

pub fn delete_room_file(dir: &Path, id: &str) -> Result<(), String> {
    let p = room_path(dir, id);
    std::fs::remove_file(&p).map_err(|e| format!("{}: {e}", p.display()))
}

pub fn rename_room_file(dir: &Path, from: &str, to: &str) -> Result<(), String> {
    let (a, b) = (room_path(dir, from), room_path(dir, to));
    if b.exists() {
        return Err(format!("{}: already exists", b.display()));
    }
    std::fs::rename(&a, &b).map_err(|e| format!("{}: {e}", a.display()))
}

pub fn save_level(dir: &Path, level: &Level) -> Result<(), String> {
    let f = LevelFile {
        version: FORMAT_VERSION,
        name: level.name.clone(),
        start_room: level.start_room.clone(),
        start_spawn: level.start_spawn.clone(),
        start_season: level.start_season,
    };
    atomic_write(&dir.join("level.ron"), &to_ron(&f)?)
}

pub fn save_overview(dir: &Path, overview: &Overview) -> Result<(), String> {
    let f = OverviewFile { version: FORMAT_VERSION, positions: overview.positions.clone() };
    atomic_write(&dir.join("overview.ron"), &to_ron(&f)?)
}

fn load_level_file(path: &Path) -> Result<Level, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let f: LevelFile = ron::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    check_version(f.version).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Level { name: f.name, start_room: f.start_room, start_spawn: f.start_spawn, start_season: f.start_season })
}

fn load_overview_file(path: &Path) -> Result<Overview, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let f: OverviewFile = ron::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    check_version(f.version).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Overview { positions: f.positions })
}

pub struct LevelLoad {
    pub data: LevelData,
    pub errors: Vec<(PathBuf, String)>,
}

pub fn load_level(dir: &Path) -> LevelLoad {
    let mut data = LevelData { dir: dir.to_path_buf(), ..Default::default() };
    let mut errors = Vec::new();

    let lp = dir.join("level.ron");
    match load_level_file(&lp) {
        Ok(l) => data.level = l,
        Err(e) => errors.push((lp, e)),
    }

    let op = dir.join("overview.ron");
    if op.exists() {
        match load_overview_file(&op) {
            Ok(o) => data.overview = o,
            Err(e) => errors.push((op, e)),
        }
    }

    if let Ok(rd) = std::fs::read_dir(dir.join("rooms")) {
        let mut paths: Vec<PathBuf> = rd
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "ron"))
            .collect();
        paths.sort();
        for p in paths {
            let Some(id) = p.file_stem().and_then(|s| s.to_str()).map(str::to_owned) else { continue };
            match load_room(&p) {
                Ok(r) => {
                    data.rooms.insert(id, r);
                }
                Err(e) => errors.push((p, e)),
            }
        }
    }
    LevelLoad { data, errors }
}
