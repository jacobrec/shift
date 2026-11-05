use raylib::prelude::*;

pub const TILE_SIZE: i32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AutotileKind {
    J11,
    J7,
}

impl AutotileKind {
    pub const fn suffix(self) -> &'static str {
        match self {
            AutotileKind::J11 => "j11",
            AutotileKind::J7 => "j7",
        }
    }

    pub fn from_file_stem(file_stem: &str) -> Option<Self> {
        [AutotileKind::J11, AutotileKind::J7]
            .into_iter()
            .find(|kind| file_stem.ends_with(&format!(".{}", kind.suffix())))
    }

    pub const fn grid_size(self) -> i32 {
        match self {
            AutotileKind::J11 => 11,
            AutotileKind::J7 => 7,
        }
    }

    pub const fn pixel_size(self) -> i32 {
        self.grid_size() * TILE_SIZE
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TileSeason {
    Summer,
    Winter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutotileSheetInfo {
    pub id: &'static str,
    pub kind: AutotileKind,
}

pub trait Autotile {
    fn kind(&self) -> AutotileKind;
    fn texture(&self) -> &Texture2D;
    fn get_tile_rect(&self, x: i32, y: i32, neighbors: &Neighbors) -> Rectangle;

    fn grid_size(&self) -> i32 {
        self.kind().grid_size()
    }
}

fn position_hash(x: i32, y: i32) -> usize {
    ((x + y) * (x + y + 1) / 2 + x).abs() as usize
}

fn sheet_rect(col: i32, row: i32) -> Rectangle {
    Rectangle::new(
        (col * TILE_SIZE) as f32,
        (row * TILE_SIZE) as f32,
        TILE_SIZE as f32,
        TILE_SIZE as f32,
    )
}

pub struct J11TileSet {
    texture: Texture2D,
    tile_size: i32,
}

pub struct Neighbors {
    pub up: bool,
    pub up_right: bool,
    pub right: bool,
    pub down_right: bool,
    pub down: bool,
    pub down_left: bool,
    pub left: bool,
    pub up_left: bool,
}

impl J11TileSet {
    pub fn new(texture: Texture2D) -> Self {
        J11TileSet {
            texture,
            tile_size: 8,
        }
    }

    #[rustfmt::skip]
    pub fn get_tile_rect(&self, x: i32, y: i32, neighbors: &Neighbors) -> Rectangle {
        let hash = position_hash(x, y);
        let v0000 = [(0,0), (0,1), (1,0), (1,1)];
        let v0001 = [(0, 4),(0, 5),(0, 6),(0, 7),(0, 8),(0, 9),(0, 10)];
        let v0010 = [(2, 4),(2, 5),(2, 6),(2, 7),(2, 8),(2, 9),(2, 10)];
        let v0011 = [(1, 4),(1, 5),(1, 6),(1, 7),(1, 8),(1, 9),(1, 10)];
        let v0100 = [(4, 0),(5, 0),(6, 0),(7, 0),(8, 0),(9, 0),(10, 0)];
        let v0101 = [(3, 3), (4, 3), (5, 3), (4, 4), (3, 4), (3, 5)];
        let v0110 = [(8, 3), (9, 3), (10, 3), (9, 4), (10, 4), (10, 5)];
        let v0111 = [(5, 4), (6, 4), (7, 4), (8, 4)];
        let v1000 = [(4, 2),(5, 2),(6, 2),(7, 2),(8, 2),(9, 2),(10, 2)];
        let v1001 = [(3, 10), (4, 10), (5, 10), (4, 9), (3, 9), (3, 8)];
        let v1010 = [(8, 10), (9, 10), (10, 10), (9, 9), (10, 9), (10, 8)];
        let v1011 = [(5, 9), (6, 9), (7, 9), (8, 9)];
        let v1100 = [(4, 1),(5, 1),(6, 1),(7, 1),(8, 1),(9, 1),(10, 1)];
        let v1101 = [(4, 5), (4, 6), (4, 7), (4, 8)];
        let v1110 = [(9, 5), (9, 6), (9, 7), (9, 8)];
        let v1111 = [(5,5),(5,6),(5,7),(5,8),(6,5),(6,6),(6,7),(6,8),(7,5),(7,6),(7,7),(7,8),(8,5),(8,6),(8,7),(8,8),(6,6),(6,7),(7,6),(7,7),(6,6),(6,7),(7,6),(7,7)];

        let loc = match (neighbors.up, neighbors.down, neighbors.left, neighbors.right, neighbors.up_left, neighbors.up_right, neighbors.down_left, neighbors.down_right) {
            (true, true, true, true, true, false, false, true) => (2, 3),
            (true, true, true, true, false, true, true, false) => (3, 2),
            (true, true, true, true, false, false, false, false) => (2, 2),

            (true, true, true, true, true, true, true, false) => (0, 2),
            (true, true, true, true, true, true, false, true) => (1, 2),
            (true, true, true, true, true, false, true, true) => (0, 3),
            (true, true, true, true, false, true, true, true) => (1, 3),

            (true, true, true, true, true, false, true, false) => [(10, 6), (10, 7)][hash % 2],
            (true, true, true, true, false, true, false, true) => [(3,6), (3,7)][hash % 2],
            (true, true, true, true, true, true, false, false) => [(6,10), (7,10)][hash % 2],
            (true, true, true, true, false, false, true, true) => [(6,3), (7,3)][hash % 2],

            (true, true, true, true, false, false, false, true) => (3, 1),
            (true, true, true, true, false, false, true, false) => (2, 1),
            (true, true, true, true, false, true, false, false) => (3, 0),
            (true, true, true, true, true, false, false, false) => (2, 0),

            (false, false, false, false, _, _, _, _) => v0000[hash % v0000.len()],
            (false, false, false, true, _, _, _, _)  => v0001[hash % v0001.len()],
            (false, false, true, false, _, _, _, _)  => v0010[hash % v0010.len()],
            (false, false, true, true, _, _, _, _)   => v0011[hash % v0011.len()],

            (false, true, false, false, _, _, _, _)  => v0100[hash % v0100.len()],
            (false, true, false, true, _, _, _, _)   => v0101[hash % v0101.len()],
            (false, true, true, false, _, _, _, _)   => v0110[hash % v0110.len()],
            (false, true, true, true, _, _, _, _)    => v0111[hash % v0111.len()],

            (true, false, false, false, _, _, _, _)  => v1000[hash % v1000.len()],
            (true, false, false, true, _, _, _, _)   => v1001[hash % v1001.len()],
            (true, false, true, false, _, _, _, _)   => v1010[hash % v1010.len()],
            (true, false, true, true, _, _, _, _)    => v1011[hash % v1011.len()],

            (true, true, false, false, _, _, _, _)   => v1100[hash % v1100.len()],
            (true, true, false, true, _, _, _, _)    => v1101[hash % v1101.len()],
            (true, true, true, false, _, _, _, _)    => v1110[hash % v1110.len()],
            (true, true, true, true, _, _, _, _)     => v1111[hash % v1111.len()],
        };

        Rectangle::new((loc.0 * self.tile_size) as f32, (loc.1 * self.tile_size) as f32, self.tile_size as f32, self.tile_size as f32)
    }

    pub fn texture(&self) -> &Texture2D {
        &self.texture
    }
}

impl Autotile for J11TileSet {
    fn kind(&self) -> AutotileKind {
        AutotileKind::J11
    }

    fn texture(&self) -> &Texture2D {
        J11TileSet::texture(self)
    }

    fn get_tile_rect(&self, x: i32, y: i32, neighbors: &Neighbors) -> Rectangle {
        J11TileSet::get_tile_rect(self, x, y, neighbors)
    }
}

pub struct J7TileSet {
    texture: Texture2D,
}

impl J7TileSet {
    pub fn new(texture: Texture2D) -> Self {
        J7TileSet { texture }
    }

    #[rustfmt::skip]
    pub fn tile_coords(x: i32, y: i32, n: &Neighbors) -> (i32, i32) {
        let hash = position_hash(x, y);
        let up_left = n.up_left && n.up && n.left;
        let up_right = n.up_right && n.up && n.right;
        let down_left = n.down_left && n.down && n.left;
        let down_right = n.down_right && n.down && n.right;

        match (n.up, n.down, n.left, n.right, up_left, up_right, down_left, down_right) {
            (true , true , true , true , true , true , true , true ) => [(2, 2), (6, 0), (0, 6)][hash % 3],
            (true , true , true , true , true , true , true , false) => (3, 2),
            (true , true , true , true , true , true , false, true ) => (5, 3),
            (true , true , true , true , true , false, true , true ) => (3, 5),
            (true , true , true , true , false, true , true , true ) => (3, 1),
            (true , true , true , true , true , true , false, false) => (2, 3),
            (true , true , true , true , true , false, true , false) => (4, 1),
            (true , true , true , true , false, true , true , false) => (1, 3),
            (true , true , true , true , true , false, false, true ) => (4, 2),
            (true , true , true , true , false, true , false, true ) => (1, 2),
            (true , true , true , true , false, false, true , true ) => (2, 1),
            (true , true , true , true , true , false, false, false) => (1, 4),
            (true , true , true , true , false, true , false, false) => (5, 4),
            (true , true , true , true , false, false, true , false) => (4, 5),
            (true , true , true , true , false, false, false, true ) => (2, 4),
            (true , true , true , true , false, false, false, false) => (5, 5),

            (true , true , true , false, true , false, true , false) => (6, 3),
            (true , true , true , false, true , false, false, false) => (6, 4),
            (true , true , true , false, false, false, true , false) => (6, 2),
            (true , true , true , false, false, false, false, false) => (6, 5),
            (true , true , false, true , false, true , false, true ) => (2, 5),
            (true , true , false, true , false, true , false, false) => (0, 4),
            (true , true , false, true , false, false, false, true ) => (0, 3),
            (true , true , false, true , false, false, false, false) => (0, 2),
            (true , false, true , true , true , true , false, false) => (3, 6),
            (true , false, true , true , true , false, false, false) => (4, 6),
            (true , false, true , true , false, true , false, false) => (2, 6),
            (true , false, true , true , false, false, false, false) => (5, 6),
            (false, true , true , true , false, false, true , true ) => (5, 2),
            (false, true , true , true , false, false, true , false) => (4, 0),
            (false, true , true , true , false, false, false, true ) => (3, 0),
            (false, true , true , true , false, false, false, false) => (2, 0),

            (true , true , false, false, false, false, false, false) => (1, 5),
            (true , false, true , false, true , false, false, false) => (3, 3),
            (true , false, true , false, false, false, false, false) => (6, 6),
            (false, true , true , false, false, false, true , false) => (3, 4),
            (false, true , true , false, false, false, false, false) => (6, 1),
            (true , false, false, true , false, true , false, false) => (4, 3),
            (true , false, false, true , false, false, false, false) => (1, 6),
            (false, true , false, true , false, false, false, true ) => (1, 1),
            (false, true , false, true , false, false, false, false) => (4, 4),
            (false, false, true , true , false, false, false, false) => (5, 1),

            (true , false, false, false, false, false, false, false) => (0, 5),
            (false, true , false, false, false, false, false, false) => (0, 1),
            (false, false, true , false, false, false, false, false) => (5, 0),
            (false, false, false, true , false, false, false, false) => (1, 0),

            (false, false, false, false, false, false, false, false) => (0, 0),

            _ => unreachable!("diagonal set without both adjacent edges"),
        }
    }

    pub fn get_tile_rect(&self, x: i32, y: i32, neighbors: &Neighbors) -> Rectangle {
        let (col, row) = J7TileSet::tile_coords(x, y, neighbors);
        sheet_rect(col, row)
    }

    pub fn texture(&self) -> &Texture2D {
        &self.texture
    }
}

impl Autotile for J7TileSet {
    fn kind(&self) -> AutotileKind {
        AutotileKind::J7
    }

    fn texture(&self) -> &Texture2D {
        J7TileSet::texture(self)
    }

    fn get_tile_rect(&self, x: i32, y: i32, neighbors: &Neighbors) -> Rectangle {
        J7TileSet::get_tile_rect(self, x, y, neighbors)
    }
}
