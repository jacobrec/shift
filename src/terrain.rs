use crate::player::Player;
use platformer::{Collision, IRect, Solid, Solids};
use level_format::{behavior_of, direction_vector, BED_TILES, CHAIR_TILES, CLOUD_TILES, Entity, is_slippery, is_soft, Behavior, Overrides, Room, Season, TileLayer};

pub const PIXELS_PER_TILE: i32 = 8;
pub const BOUNCE_TOP_GAP: f32 = 0.375;
const ICE_TOP_GAP: f32 = 0.625;
pub type Rect = (f32, f32, f32, f32);

const CHAIR_HALF_PX: i32 = CHAIR_TILES.0 * PIXELS_PER_TILE / 2;

pub fn chair_platform(room_height: i32, x: i32, y: i32) -> IRect {
    IRect::new(x * PIXELS_PER_TILE + CHAIR_HALF_PX, (room_height - y - 1) * PIXELS_PER_TILE, CHAIR_HALF_PX, PLATFORM_THICKNESS_PX)
}

pub fn chair_backrest(room_height: i32, x: i32, y: i32) -> IRect {
    let seat = chair_platform(room_height, x, y);
    IRect::new((x - 1) * PIXELS_PER_TILE, seat.pos[1] - (CHAIR_TILES.1 - 1) * PIXELS_PER_TILE, CHAIR_HALF_PX, (CHAIR_TILES.1 - 1) * PIXELS_PER_TILE)
}

const BED_MATTRESS_TOP_PX: i32 = 7;
const BED_MATTRESS_INSET_PX: i32 = 2;

pub fn bed_platform(room_height: i32, x: i32, y: i32) -> IRect {
    IRect::new(
        x * PIXELS_PER_TILE + BED_MATTRESS_INSET_PX,
        (room_height - y - BED_TILES.1) * PIXELS_PER_TILE + BED_MATTRESS_TOP_PX,
        BED_TILES.0 * PIXELS_PER_TILE - 2 * BED_MATTRESS_INSET_PX,
        PLATFORM_THICKNESS_PX,
    )
}

const CLOUD_HITBOX_PX: (i32, i32, i32, i32) = (4, 8, 24, 8);
pub const CLOUD_SPRITE_OFFSET_PX: (i32, i32) = (CLOUD_HITBOX_PX.0, CLOUD_HITBOX_PX.1);
const MIN_CLOUD_INTERVAL: f32 = 0.2;
const PLATFORM_THICKNESS_PX: i32 = 2;

struct CloudSpawner {
    id: String,
    hitbox: IRect,
    drift: [f32; 2],
    interval: f32,
    timer: f32,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Surface {
    Soft,
    #[default]
    Ground,
    Ice,
}

impl platformer::Surface for Surface {
    fn slippery(&self) -> bool {
        *self == Surface::Ice
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tile {
    Air,
    Solid,
    Spike,
    Platform,
}

pub struct Terrain {
    width: i32,
    height: i32,
    tiles: Vec<Tile>,
    surfaces: Vec<Surface>,
    platforms: Vec<IRect>,
    backrests: Vec<IRect>,
    pub solids: Vec<Solid<Surface>>,
    spawners: Vec<CloudSpawner>,
}

impl Terrain {
    pub fn empty(width: i32, height: i32) -> Self {
        Terrain {
            width,
            height,
            tiles: vec![Tile::Air; (width.max(0) * height.max(0)) as usize],
            surfaces: vec![Surface::Ground; (width.max(0) * height.max(0)) as usize],
            platforms: Vec::new(),
            backrests: Vec::new(),
            solids: Vec::new(),
            spawners: Vec::new(),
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
                    Behavior::Platform => Tile::Platform,
                    Behavior::None => Tile::Air,
                };
                let gy = room.height - 1 - ry;
                terrain.tiles[(gy * room.width + rx) as usize] = tile;
                terrain.surfaces[(gy * room.width + rx) as usize] = match (is_slippery(overrides, cell.tileset()), is_soft(overrides, cell.tileset())) {
                    (true, _) => Surface::Ice,
                    (_, true) => Surface::Soft,
                    _ if tile == Tile::Platform => Surface::Soft,
                    _ => Surface::Ground,
                };
            }
        }
        terrain.platforms = room
            .entities
            .get(season)
            .iter()
            .filter_map(|e| match e {
                Entity::Chair { x, y, .. } => Some(chair_platform(room.height, *x, *y)),
                Entity::Bed { x, y, .. } => Some(bed_platform(room.height, *x, *y)),
                _ => None,
            })
            .collect();
        terrain.backrests = room
            .entities
            .get(season)
            .iter()
            .filter_map(|e| match e {
                Entity::Chair { x, y, .. } => Some(chair_backrest(room.height, *x, *y)),
                _ => None,
            })
            .collect();
        terrain.spawners = room
            .entities
            .get(season)
            .iter()
            .filter_map(|e| match e {
                Entity::Cloud { id, x, y, direction, interval, speed, .. } => {
                    let (dx, dy) = direction_vector(*direction);
                    let origin = IRect::from_tiles((*x as f32, (room.height - y - CLOUD_TILES.1) as f32, 0.0, 0.0), PIXELS_PER_TILE);
                    let (ox, oy, w, h) = CLOUD_HITBOX_PX;
                    Some(CloudSpawner {
                        id: id.clone(),
                        hitbox: IRect::new(origin.pos[0] + ox, origin.pos[1] + oy, w, h),
                        drift: [dx, dy].map(|d| d as f32 * speed * PIXELS_PER_TILE as f32),
                        interval: interval.max(MIN_CLOUD_INTERVAL),
                        timer: 0.0,
                    })
                }
                _ => None,
            })
            .collect();
        if season == Season::Winter {
            terrain.solids = room
                .entities
                .get(season)
                .iter()
                .filter_map(|e| match e {
                    Entity::Bounceshroom { x, y, rotation, .. } => Some(Solid::new(IRect::from_tiles(shroom_rect(*x, *y, *rotation, room.height, ICE_TOP_GAP), PIXELS_PER_TILE), Surface::Ice)),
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

    fn surface_at(&self, x: i32, y: i32) -> Surface {
        let inside = x >= 0 && x < self.width && y >= 0 && y < self.height;
        if inside { self.surfaces[(y * self.width + x) as usize] } else { Surface::Ground }
    }

    fn hits(&self, rect: IRect, tile: impl Fn(i32, i32) -> bool, solid: impl Fn(&Solid<Surface>) -> bool) -> bool {
        rect.tiles(PIXELS_PER_TILE).any(|(x, y)| tile(x, y))
            || self.solids.iter().any(|s| solid(s) && s.body.rect.overlaps(rect))
    }

    fn platform_rects(&self, rect: IRect) -> impl Iterator<Item = IRect> + '_ {
        rect.tiles(PIXELS_PER_TILE)
            .filter(|&(x, y)| self.at(x, y) == Tile::Platform)
            .map(|(x, y)| IRect::new(x * PIXELS_PER_TILE, y * PIXELS_PER_TILE, PIXELS_PER_TILE, PLATFORM_THICKNESS_PX))
    }

    pub fn firm(&self, rect: IRect) -> bool {
        self.hits(rect, |x, y| self.solid_terrain_at(x, y) && self.surface_at(x, y) != Surface::Soft, |s| s.collidable)
    }

    pub fn soft_ground_under(&self, rect: IRect) -> bool {
        rect.shifted(1, 1).tiles(PIXELS_PER_TILE).any(|(x, y)| self.solid_terrain_at(x, y) && self.surface_at(x, y) == Surface::Soft)
    }

    pub fn solid_terrain_at(&self, x: i32, y: i32) -> bool {
        self.at(x, y) == Tile::Solid
    }

    pub fn spike_at(&self, x: i32, y: i32) -> bool {
        self.at(x, y) == Tile::Spike
    }

    pub fn keep_clouds_of(&mut self, old: Terrain) {
        for spawner in &mut self.spawners {
            if let Some(previous) = old.spawners.iter().find(|p| p.id == spawner.id) {
                spawner.timer = previous.timer;
            }
        }
        self.solids.extend(old.solids.into_iter().filter(|s| s.one_way));
    }

    pub fn step_clouds(&mut self, player: &mut Player) -> bool {
        for spawner in &mut self.spawners {
            spawner.timer -= platformer::STEP;
            if spawner.timer <= 0.0 {
                spawner.timer += spawner.interval;
                self.solids.push(Solid::platform(spawner.hitbox, Surface::Soft, spawner.drift));
            }
        }
        let squished = self.step_solids(player);
        let solids = std::mem::take(&mut self.solids);
        self.solids = solids.into_iter().filter(|s| !self.expired(s)).collect();
        squished
    }

    fn expired(&self, solid: &Solid<Surface>) -> bool {
        let rect = solid.body.rect;
        solid.drift != [0.0; 2]
            && (rect.pos[1] >= self.height * PIXELS_PER_TILE
                || self.hits(rect, |x, y| self.solid_terrain_at(x, y), |_| false))
    }
}

impl Collision for Terrain {
    type Surface = Surface;

    fn blocked(&self, rect: IRect) -> bool {
        self.hits(rect, |x, y| self.solid_terrain_at(x, y), |s| s.collidable && !s.one_way)
            || self.backrests.iter().any(|b| b.overlaps(rect) && rect.pos[0] == b.pos[0] + b.size[0] - 1 && rect.bottom() == b.bottom())
    }

    fn surface(&self, rect: IRect) -> Option<Surface> {
        let tiles = rect.tiles(PIXELS_PER_TILE).filter(|&(x, y)| matches!(self.at(x, y), Tile::Solid | Tile::Platform)).map(|(x, y)| self.surface_at(x, y));
        let solids = self.solids.iter().map(|s| (s.body.rect, s.surface));
        let platforms = self.platforms.iter().map(|&p| (p, Surface::Soft));
        tiles.chain(solids.chain(platforms).filter(|(r, _)| r.overlaps(rect)).map(|(_, s)| s)).max()
    }

    fn one_way_below(&self, rect: IRect) -> bool {
        let below = rect.shifted(1, 1);
        self.platform_rects(below)
            .chain(self.solids.iter().filter(|s| s.one_way).map(|s| s.body.rect))
            .chain(self.platforms.iter().copied().filter(|_| !self.backrests.iter().any(|b| b.overlaps(rect))))
            .any(|p| p.overlaps(below) && !p.overlaps(rect))
    }
}

impl Solids for Terrain {
    fn solids_mut(&mut self) -> &mut Vec<Solid<Surface>> {
        &mut self.solids
    }
}
