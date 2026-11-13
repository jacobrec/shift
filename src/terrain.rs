use level_format::{behavior_of, Entity, is_slippery, is_soft, Behavior, Overrides, Room, Season, TileLayer};

pub const BOUNCE_TOP_GAP: f32 = 0.375;
const ICE_TOP_GAP: f32 = 0.625;
pub type Rect = (f32, f32, f32, f32);

fn rects_intersect(a: Rect, b: Rect) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

pub fn shroom_rect(x: i32, y: i32, rotation: u8, room_height: i32, top_gap: f32) -> Rect {
    let (x, y) = (x as f32, (room_height - y - 2) as f32);
    let (cx, cy) = (x + 1.0, y + 1.0);
    let mut pts = [(x, y + top_gap), (x + 2.0, y + 2.0)].map(|(px, py)| (px - cx, py - cy));
    for _ in 0..rotation % 4 {
        pts = pts.map(|(dx, dy)| (-dy, dx));
    }
    let (x0, x1) = (pts[0].0.min(pts[1].0), pts[0].0.max(pts[1].0));
    let (y0, y1) = (pts[0].1.min(pts[1].1), pts[0].1.max(pts[1].1));
    (cx + x0, cy + y0, x1 - x0, y1 - y0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tile {
    Air,
    Solid,
    Spike,
}

pub struct Terrain {
    width: i32,
    height: i32,
    tiles: Vec<Tile>,
    slippery: Vec<bool>,
    soft: Vec<bool>,
    blocks: Vec<Rect>,
}

impl Terrain {
    pub fn empty(width: i32, height: i32) -> Self {
        Terrain {
            width,
            height,
            tiles: vec![Tile::Air; (width.max(0) * height.max(0)) as usize],
            slippery: vec![false; (width.max(0) * height.max(0)) as usize],
            soft: vec![false; (width.max(0) * height.max(0)) as usize],
            blocks: Vec::new(),
        }
    }

    pub fn from_room(room: &Room, season: Season, overrides: &Overrides) -> Self {
        let mut terrain = Terrain::empty(room.width, room.height);
        let grid = room.layer(TileLayer::Midground).get(season);
        for ry in 0..room.height {
            for rx in 0..room.width {
                let Some(cell) = grid.get(rx, ry) else { continue };
                let tile = match behavior_of(overrides, cell.tileset()) {
                    Behavior::Solid => Tile::Solid,
                    Behavior::Spike => Tile::Spike,
                    Behavior::None => Tile::Air,
                };
                let gy = room.height - 1 - ry;
                terrain.tiles[(gy * room.width + rx) as usize] = tile;
                terrain.slippery[(gy * room.width + rx) as usize] = is_slippery(overrides, cell.tileset());
                terrain.soft[(gy * room.width + rx) as usize] = is_soft(overrides, cell.tileset());
            }
        }
        if season == Season::Winter {
            terrain.blocks = room
                .entities
                .get(season)
                .iter()
                .filter_map(|e| match e {
                    Entity::Bounceshroom { x, y, rotation, .. } => Some(shroom_rect(*x, *y, *rotation, room.height, ICE_TOP_GAP)),
                    _ => None,
                })
                .collect();
        }
        terrain
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    pub fn at(&self, x: i32, y: i32) -> Tile {
        if y >= self.height && x >= 0 && x < self.width {
            return Tile::Air;
        }
        if x < 0 || x >= self.width || y < 0 || y >= self.height {
            return Tile::Solid;
        }
        self.tiles[(y * self.width + x) as usize]
    }

    fn block_hit(&self, x: f32, y: f32, w: f32, h: f32) -> Option<Rect> {
        self.blocks.iter().copied().find(|b| rects_intersect((x, y, w, h), *b))
    }

    pub fn firm_below(&self, x: f32, y: f32, w: f32, h: f32) -> bool {
        let inset = 0.125;
        let cy = (y + h + 0.1).floor() as i32;
        let (x0, x1) = ((x + inset).floor() as i32, (x + w - inset).floor() as i32);
        (x0..=x1).any(|cx| {
            self.solid_terrain_at(cx, cy)
                && !(cx >= 0 && cx < self.width && cy >= 0 && cy < self.height && self.soft[(cy * self.width + cx) as usize])
        }) || self.block_hit(x + inset, y + h, w - inset * 2.0, 0.2).is_some()
    }

    pub fn slippery_below(&self, x: f32, y: f32, w: f32, h: f32) -> bool {
        let inset = 0.125;
        let cy = (y + h + 0.1).floor() as i32;
        let (x0, x1) = ((x + inset).floor() as i32, (x + w - inset).floor() as i32);
        (x0..=x1).any(|cx| {
            cx >= 0
                && cx < self.width
                && cy >= 0
                && cy < self.height
                && self.slippery[(cy * self.width + cx) as usize]
                && self.tiles[(cy * self.width + cx) as usize] == Tile::Solid
        }) || self.block_hit(x + inset, y + h, w - inset * 2.0, 0.2).is_some()
    }

    pub fn overlaps_slippery(&self, x: f32, y: f32, w: f32, h: f32) -> bool {
        let (x1, y1) = (x + w, y + h);
        for cy in y.floor() as i32..=y1.floor() as i32 {
            for cx in x.floor() as i32..=x1.floor() as i32 {
                if cx >= 0
                    && cx < self.width
                    && cy >= 0
                    && cy < self.height
                    && self.slippery[(cy * self.width + cx) as usize]
                    && self.tiles[(cy * self.width + cx) as usize] == Tile::Solid
                {
                    return true;
                }
            }
        }
        self.block_hit(x, y, w, h).is_some()
    }

    pub fn solid_terrain_at(&self, x: i32, y: i32) -> bool {
        self.at(x, y) == Tile::Solid
    }

    pub fn spike_at(&self, x: i32, y: i32) -> bool {
        self.at(x, y) == Tile::Spike
    }

    pub fn collides_with_solid_terrain(
        &self,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) -> Option<Rect> {
        let left = x.floor() as i32;
        let right = (x + width).floor() as i32;
        let top = y.floor() as i32;
        let bottom = (y + height).floor() as i32;

        for check_y in top..=bottom {
            for check_x in left..=right {
                if self.solid_terrain_at(check_x, check_y) {
                    return Some((check_x as f32, check_y as f32, 1.0, 1.0));
                }
            }
        }

        self.block_hit(x, y, width, height)
    }

    fn overlaps(&self, x: f32, y: f32, w: f32, h: f32, pred: impl Fn(Tile) -> bool) -> bool {
        let (x1, y1) = (x + w, y + h);
        for cy in y.floor() as i32..y1.ceil() as i32 {
            for cx in x.floor() as i32..x1.ceil() as i32 {
                if pred(self.at(cx, cy)) {
                    return true;
                }
            }
        }
        false
    }

    pub fn overlaps_solid(&self, x: f32, y: f32, w: f32, h: f32) -> bool {
        self.overlaps(x, y, w, h, |t| t == Tile::Solid) || self.block_hit(x, y, w, h).is_some()
    }

    pub fn overlaps_spike(&self, x: f32, y: f32, w: f32, h: f32) -> bool {
        self.overlaps(x, y, w, h, |t| t == Tile::Spike)
    }
}
