use level_format::{behavior_of, is_slippery, is_soft, Behavior, Overrides, Room, Season, TileLayer};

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
}

impl Terrain {
    pub fn empty(width: i32, height: i32) -> Self {
        Terrain {
            width,
            height,
            tiles: vec![Tile::Air; (width.max(0) * height.max(0)) as usize],
            slippery: vec![false; (width.max(0) * height.max(0)) as usize],
            soft: vec![false; (width.max(0) * height.max(0)) as usize],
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

    pub fn firm_below(&self, x: f32, y: f32, w: f32, h: f32) -> bool {
        let inset = 0.125;
        let cy = (y + h + 0.1).floor() as i32;
        let (x0, x1) = ((x + inset).floor() as i32, (x + w - inset).floor() as i32);
        (x0..=x1).any(|cx| {
            self.solid_terrain_at(cx, cy)
                && !(cx >= 0 && cx < self.width && cy >= 0 && cy < self.height && self.soft[(cy * self.width + cx) as usize])
        })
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
        })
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
        false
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
    ) -> Option<(f32, f32)> {
        let left = x.floor() as i32;
        let right = (x + width).floor() as i32;
        let top = y.floor() as i32;
        let bottom = (y + height).floor() as i32;

        for check_y in top..=bottom {
            for check_x in left..=right {
                if self.solid_terrain_at(check_x, check_y) {
                    return Some((check_x as f32, check_y as f32));
                }
            }
        }

        None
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
        self.overlaps(x, y, w, h, |t| t == Tile::Solid)
    }

    pub fn overlaps_spike(&self, x: f32, y: f32, w: f32, h: f32) -> bool {
        self.overlaps(x, y, w, h, |t| t == Tile::Spike)
    }
}
