use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Season {
    Summer,
    Winter,
}

impl Season {
    pub const ALL: [Season; 2] = [Season::Summer, Season::Winter];
    pub fn other(self) -> Season {
        match self {
            Season::Summer => Season::Winter,
            Season::Winter => Season::Summer,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Season::Summer => "summer",
            Season::Winter => "winter",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Cell {
    Auto(String),
    Fixed(String, i32, i32),
    Rotated(String, i32, i32, u8),
}

impl Cell {
    pub fn tileset(&self) -> &str {
        match self {
            Cell::Auto(t) | Cell::Fixed(t, _, _) | Cell::Rotated(t, _, _, _) => t,
        }
    }

    pub fn fixed_pos(&self) -> Option<(i32, i32)> {
        match self {
            Cell::Auto(_) => None,
            Cell::Fixed(_, c, r) | Cell::Rotated(_, c, r, _) => Some((*c, *r)),
        }
    }

    pub fn rotation(&self) -> u8 {
        match self {
            Cell::Rotated(_, _, _, q) => *q % 4,
            _ => 0,
        }
    }

    pub fn fixed(id: String, col: i32, row: i32, quarter_turns: u8) -> Cell {
        match quarter_turns % 4 {
            0 => Cell::Fixed(id, col, row),
            q => Cell::Rotated(id, col, row, q),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TileGrid {
    pub width: i32,
    pub height: i32,
    pub cells: Vec<Option<Cell>>,
    pub legend_hint: BTreeMap<Cell, char>,
}

impl TileGrid {
    pub fn new(width: i32, height: i32) -> Self {
        let n = (width.max(0) * height.max(0)) as usize;
        TileGrid { width, height, cells: vec![None; n], legend_hint: BTreeMap::new() }
    }
    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.width && y < self.height
    }
    fn idx(&self, x: i32, y: i32) -> usize {
        (y * self.width + x) as usize
    }
    pub fn get(&self, x: i32, y: i32) -> Option<&Cell> {
        if !self.in_bounds(x, y) {
            return None;
        }
        self.cells[self.idx(x, y)].as_ref()
    }
    pub fn set(&mut self, x: i32, y: i32, cell: Option<Cell>) {
        if self.in_bounds(x, y) {
            let i = self.idx(x, y);
            self.cells[i] = cell;
        }
    }
    pub fn is_empty(&self) -> bool {
        self.cells.iter().all(|c| c.is_none())
    }
    pub fn resized(&self, new_w: i32, new_h: i32, dx: i32, dy: i32) -> TileGrid {
        let mut g = TileGrid::new(new_w, new_h);
        g.legend_hint = self.legend_hint.clone();
        for y in 0..self.height {
            for x in 0..self.width {
                if let Some(c) = self.get(x, y) {
                    g.set(x + dx, y + dy, Some(c.clone()));
                }
            }
        }
        g
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Layered<T> {
    Shared(T),
    PerSeason { summer: T, winter: T },
}

impl<T: Clone> Layered<T> {
    pub fn get(&self, season: Season) -> &T {
        match self {
            Layered::Shared(v) => v,
            Layered::PerSeason { summer, winter } => match season {
                Season::Summer => summer,
                Season::Winter => winter,
            },
        }
    }
    pub fn get_mut(&mut self, season: Season) -> &mut T {
        match self {
            Layered::Shared(v) => v,
            Layered::PerSeason { summer, winter } => match season {
                Season::Summer => summer,
                Season::Winter => winter,
            },
        }
    }
    pub fn is_shared(&self) -> bool {
        matches!(self, Layered::Shared(_))
    }
    pub fn make_per_season(&mut self) {
        if let Layered::Shared(v) = self {
            let v = v.clone();
            *self = Layered::PerSeason { summer: v.clone(), winter: v };
        }
    }
    pub fn make_shared(&mut self, keep: Season) {
        if !self.is_shared() {
            let v = self.get(keep).clone();
            *self = Layered::Shared(v);
        }
    }
    pub fn for_each_mut(&mut self, mut f: impl FnMut(&mut T)) {
        match self {
            Layered::Shared(v) => f(v),
            Layered::PerSeason { summer, winter } => {
                f(summer);
                f(winter);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TileLayer {
    Background,
    Midground,
    Decoration,
    Foreground,
}

impl TileLayer {
    pub const ALL: [TileLayer; 4] =
        [TileLayer::Background, TileLayer::Midground, TileLayer::Decoration, TileLayer::Foreground];
    pub fn index(self) -> usize {
        self as usize
    }
    pub fn name(self) -> &'static str {
        match self {
            TileLayer::Background => "background",
            TileLayer::Midground => "midground",
            TileLayer::Decoration => "decoration",
            TileLayer::Foreground => "foreground",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Trigger {
    Edge,
    Door,
}

pub const CLOUD_TILES: (i32, i32) = (4, 2);
pub const CHAIR_TILES: (i32, i32) = (3, 3);
pub const BED_TILES: (i32, i32) = (5, 2);
pub const TV_TILES: (i32, i32) = (3, 3);
pub const DIRECTION_NAMES: [&str; 4] = ["Up", "Right", "Down", "Left"];

pub fn direction_vector(direction: u8) -> (i32, i32) {
    [(0, -1), (1, 0), (0, 1), (-1, 0)][direction as usize % 4]
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Entity {
    Spawn { id: String, x: i32, y: i32 },
    Carrot { id: String, x: i32, y: i32 },
    Bowtie { id: String, x: i32, y: i32 },
    DoubleJumpBowtie { id: String, x: i32, y: i32 },
    Jumpshroom { id: String, x: i32, y: i32 },
    Decoration { id: String, image: String, x: i32, y: i32, w: i32, h: i32 },
    Birds { id: String, x: i32, y: i32 },
    Frogs { id: String, x: i32, y: i32 },
    Smoke { id: String, x: i32, y: i32 },
    Bounceshroom {
        id: String,
        x: i32,
        y: i32,
        #[serde(default)]
        rotation: u8,
    },
    Hideshroom {
        id: String,
        x: i32,
        y: i32,
        #[serde(default)]
        rotation: u8,
    },
    Cloud { id: String, x: i32, y: i32, direction: u8, interval: f32, speed: f32 },
    Chair { id: String, x: i32, y: i32 },
    Bed { id: String, x: i32, y: i32 },
    Tv { id: String, x: i32, y: i32 },
    PicnicBasket { id: String, x: i32, y: i32 },
    Lady { id: String, x: i32, y: i32 },
    Exit { id: String, trigger: Trigger, x: i32, y: i32, w: i32, h: i32, to_room: String, to_exit: String },
}

impl Entity {
    pub fn id(&self) -> &str {
        match self {
            Entity::Spawn { id, .. }
            | Entity::Carrot { id, .. }
            | Entity::Bowtie { id, .. }
            | Entity::DoubleJumpBowtie { id, .. }
            | Entity::Jumpshroom { id, .. }
            | Entity::Decoration { id, .. }
            | Entity::Bounceshroom { id, .. }
            | Entity::Hideshroom { id, .. }
            | Entity::Birds { id, .. }
            | Entity::Frogs { id, .. }
            | Entity::Smoke { id, .. }
            | Entity::Cloud { id, .. }
            | Entity::Chair { id, .. }
            | Entity::Bed { id, .. }
            | Entity::Tv { id, .. }
            | Entity::PicnicBasket { id, .. }
            | Entity::Lady { id, .. }
            | Entity::Exit { id, .. } => id,
        }
    }
    pub fn pos(&self) -> (i32, i32) {
        match *self {
            Entity::Spawn { x, y, .. }
            | Entity::Carrot { x, y, .. }
            | Entity::Bowtie { x, y, .. }
            | Entity::DoubleJumpBowtie { x, y, .. }
            | Entity::Jumpshroom { x, y, .. }
            | Entity::Decoration { x, y, .. }
            | Entity::Bounceshroom { x, y, .. }
            | Entity::Hideshroom { x, y, .. }
            | Entity::Birds { x, y, .. }
            | Entity::Frogs { x, y, .. }
            | Entity::Smoke { x, y, .. }
            | Entity::Cloud { x, y, .. }
            | Entity::Chair { x, y, .. }
            | Entity::Bed { x, y, .. }
            | Entity::Tv { x, y, .. }
            | Entity::PicnicBasket { x, y, .. }
            | Entity::Lady { x, y, .. }
            | Entity::Exit { x, y, .. } => (x, y),
        }
    }
    pub fn set_pos(&mut self, nx: i32, ny: i32) {
        match self {
            Entity::Spawn { x, y, .. }
            | Entity::Carrot { x, y, .. }
            | Entity::Bowtie { x, y, .. }
            | Entity::DoubleJumpBowtie { x, y, .. }
            | Entity::Jumpshroom { x, y, .. }
            | Entity::Decoration { x, y, .. }
            | Entity::Bounceshroom { x, y, .. }
            | Entity::Hideshroom { x, y, .. }
            | Entity::Birds { x, y, .. }
            | Entity::Frogs { x, y, .. }
            | Entity::Smoke { x, y, .. }
            | Entity::Cloud { x, y, .. }
            | Entity::Chair { x, y, .. }
            | Entity::Bed { x, y, .. }
            | Entity::Tv { x, y, .. }
            | Entity::PicnicBasket { x, y, .. }
            | Entity::Lady { x, y, .. }
            | Entity::Exit { x, y, .. } => {
                *x = nx;
                *y = ny;
            }
        }
    }
    pub fn size(&self) -> (i32, i32) {
        match *self {
            Entity::Spawn { .. } | Entity::Bounceshroom { .. } | Entity::Hideshroom { .. } | Entity::Bowtie { .. } | Entity::DoubleJumpBowtie { .. } | Entity::PicnicBasket { .. } => (2, 2),
            Entity::Cloud { .. } => (CLOUD_TILES.0, CLOUD_TILES.1),
            Entity::Chair { .. } => CHAIR_TILES,
            Entity::Bed { .. } => BED_TILES,
            Entity::Tv { .. } => TV_TILES,
            Entity::Lady { .. } => (4, 4),
            Entity::Carrot { .. } | Entity::Jumpshroom { .. } | Entity::Birds { .. } | Entity::Frogs { .. } | Entity::Smoke { .. } => (1, 1),
            Entity::Decoration { w, h, .. } | Entity::Exit { w, h, .. } => (w, h),
        }
    }
    pub fn rect(&self) -> (i32, i32, i32, i32) {
        let (x, y) = self.pos();
        let (w, h) = self.size();
        (x, y, w, h)
    }
    pub fn is_exit(&self) -> bool {
        matches!(self, Entity::Exit { .. })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    pub width: i32,
    pub height: i32,
    pub name: String,
    pub ambient: bool,
    pub backdrop: String,
    pub layers: [Layered<TileGrid>; 4],
    pub entities: Layered<Vec<Entity>>,
}

impl Room {
    pub fn new(width: i32, height: i32) -> Self {
        let l = || Layered::Shared(TileGrid::new(width, height));
        Room { width, height, name: String::new(), ambient: true, backdrop: String::new(), layers: [l(), l(), l(), l()], entities: Layered::Shared(Vec::new()) }
    }
    pub fn layer(&self, l: TileLayer) -> &Layered<TileGrid> {
        &self.layers[l.index()]
    }
    pub fn layer_mut(&mut self, l: TileLayer) -> &mut Layered<TileGrid> {
        &mut self.layers[l.index()]
    }
    pub fn resize(&mut self, new_w: i32, new_h: i32, anchor_x: i32, anchor_y: i32) {
        let off = |anchor: i32, old: i32, new: i32| match anchor {
            0 => 0,
            1 => (new - old).div_euclid(2),
            _ => new - old,
        };
        let dx = off(anchor_x, self.width, new_w);
        let dy = off(anchor_y, self.height, new_h);
        for layer in self.layers.iter_mut() {
            layer.for_each_mut(|g| *g = g.resized(new_w, new_h, dx, dy));
        }
        self.entities.for_each_mut(|es| {
            for e in es.iter_mut() {
                let (x, y) = e.pos();
                e.set_pos(x + dx, y + dy);
            }
        });
        self.width = new_w;
        self.height = new_h;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Level {
    pub name: String,
    pub start_room: String,
    pub start_spawn: String,
    pub start_season: Season,
}

impl Default for Level {
    fn default() -> Self {
        Level { name: String::new(), start_room: String::new(), start_spawn: String::new(), start_season: Season::Summer }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Overview {
    pub positions: BTreeMap<String, (f32, f32)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LevelData {
    pub dir: PathBuf,
    pub level: Level,
    pub rooms: BTreeMap<String, Room>,
    pub overview: Overview,
}
