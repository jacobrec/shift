use crate::physics::{IRect, Solid, PIXELS_PER_TILE, STEP};
use crate::player::Player;
use level_format::{behavior_of, direction_vector, CHAIR_TILES, CLOUD_TILES, Entity, is_slippery, is_soft, Behavior, Overrides, Room, Season, TileLayer};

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
    slippery: Vec<bool>,
    soft: Vec<bool>,
    platforms: Vec<IRect>,
    backrests: Vec<IRect>,
    pub solids: Vec<Solid>,
    spawners: Vec<CloudSpawner>,
}

impl Terrain {
    pub fn empty(width: i32, height: i32) -> Self {
        Terrain {
            width,
            height,
            tiles: vec![Tile::Air; (width.max(0) * height.max(0)) as usize],
            slippery: vec![false; (width.max(0) * height.max(0)) as usize],
            soft: vec![false; (width.max(0) * height.max(0)) as usize],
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
                terrain.slippery[(gy * room.width + rx) as usize] = is_slippery(overrides, cell.tileset());
                terrain.soft[(gy * room.width + rx) as usize] = is_soft(overrides, cell.tileset());
            }
        }
        terrain.platforms = room
            .entities
            .get(season)
            .iter()
            .filter_map(|e| match e {
                Entity::Chair { x, y, .. } => Some(chair_platform(room.height, *x, *y)),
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
                    let origin = IRect::from_tiles((*x as f32, (room.height - y - CLOUD_TILES.1) as f32, 0.0, 0.0));
                    let (ox, oy, w, h) = CLOUD_HITBOX_PX;
                    Some(CloudSpawner {
                        id: id.clone(),
                        hitbox: IRect::new(origin.pos[0] + ox, origin.pos[1] + oy, w, h),
                        drift: [dx as f32 * speed, dy as f32 * speed],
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
                    Entity::Bounceshroom { x, y, rotation, .. } => Some(Solid::new(IRect::from_tiles(shroom_rect(*x, *y, *rotation, room.height, ICE_TOP_GAP)), true)),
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

    fn flag(&self, flags: &[bool], x: i32, y: i32) -> bool {
        x >= 0 && x < self.width && y >= 0 && y < self.height && flags[(y * self.width + x) as usize]
    }

    fn hits(&self, rect: IRect, tile: impl Fn(i32, i32) -> bool, solid: impl Fn(&Solid) -> bool) -> bool {
        rect.tile_span(1).any(|y| rect.tile_span(0).any(|x| tile(x, y)))
            || self.solids.iter().any(|s| solid(s) && s.body.rect.overlaps(rect))
    }

    pub fn blocked(&self, rect: IRect) -> bool {
        self.hits(rect, |x, y| self.solid_terrain_at(x, y), |s| s.collidable && !s.one_way)
            || self.backrests.iter().any(|b| b.overlaps(rect) && rect.pos[0] == b.pos[0] + b.size[0] - 1 && rect.pos[1] + rect.size[1] == b.pos[1] + b.size[1])
    }

    fn platform_rects(&self, rect: IRect) -> impl Iterator<Item = IRect> + '_ {
        rect.tile_span(1).flat_map(move |y| {
            rect.tile_span(0)
                .filter(move |&x| self.at(x, y) == Tile::Platform)
                .map(move |x| IRect::new(x * PIXELS_PER_TILE, y * PIXELS_PER_TILE, PIXELS_PER_TILE, PLATFORM_THICKNESS_PX))
        })
    }

    pub fn one_way_below(&self, rect: IRect) -> bool {
        let below = rect.shifted(1, 1);
        self.platform_rects(below)
            .chain(self.solids.iter().filter(|s| s.one_way).map(|s| s.body.rect))
            .chain(self.platforms.iter().copied().filter(|_| !self.backrests.iter().any(|b| b.overlaps(rect))))
            .any(|p| p.overlaps(below) && !p.overlaps(rect))
    }

    pub fn standable(&self, rect: IRect) -> bool {
        self.blocked(rect.shifted(1, 1)) || self.one_way_below(rect)
    }

    pub fn drop_through(&self, rect: IRect) -> bool {
        self.one_way_below(rect) && !self.blocked(rect.shifted(1, 1))
    }

    pub fn firm(&self, rect: IRect) -> bool {
        self.hits(rect, |x, y| self.solid_terrain_at(x, y) && !self.flag(&self.soft, x, y), |s| s.collidable)
    }

    pub fn slippery(&self, rect: IRect) -> bool {
        self.hits(rect, |x, y| self.solid_terrain_at(x, y) && self.flag(&self.slippery, x, y), |s| s.slippery)
    }

    pub fn spiked(&self, rect: IRect) -> bool {
        self.hits(rect, |x, y| self.spike_at(x, y), |_| false)
    }

    pub fn solid_terrain_at(&self, x: i32, y: i32) -> bool {
        self.at(x, y) == Tile::Solid
    }

    pub fn spike_at(&self, x: i32, y: i32) -> bool {
        self.at(x, y) == Tile::Spike
    }

    pub fn move_solid(&mut self, index: usize, delta: [f32; 2], player: &mut Player) -> bool {
        let mut squished = false;
        for axis in 0..2 {
            let riding = player.is_riding(self.solids[index].body.rect);
            self.solids[index].collidable = false;
            let pixels = self.solids[index].body.advance(axis, delta[axis]);
            self.solids[index].body.rect = self.solids[index].body.rect.shifted(axis, pixels);
            let solid = self.solids[index].body.rect;
            let one_way = self.solids[index].one_way;
            let above = player.body.rect.pos[1] + player.body.rect.size[1] <= solid.pos[1] - pixels;
            let pushed = pixels != 0
                && solid.overlaps(player.body.rect)
                && (!one_way || (axis == 1 && pixels < 0 && above));
            if pushed || (pixels != 0 && riding) {
                let amount = match (pushed, pixels > 0) {
                    (false, _) => pixels,
                    (true, true) => solid.pos[axis] + solid.size[axis] - player.body.rect.pos[axis],
                    (true, false) => solid.pos[axis] - player.body.rect.pos[axis] - player.body.rect.size[axis],
                };
                squished |= player.body.move_axis(axis, amount as f32, |r| (!self.blocked(r)).then_some(r)) && pushed && !one_way;
            }
            self.solids[index].collidable = true;
        }
        squished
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
            spawner.timer -= STEP;
            if spawner.timer <= 0.0 {
                spawner.timer += spawner.interval;
                self.solids.push(Solid::cloud(spawner.hitbox, spawner.drift));
            }
        }
        let per_step = PIXELS_PER_TILE as f32 * STEP;
        let mut squished = false;
        for index in 0..self.solids.len() {
            let [dx, dy] = self.solids[index].drift;
            if dx != 0.0 || dy != 0.0 {
                if player.is_riding(self.solids[index].body.rect) {
                    player.ride([dx, dy]);
                }
                squished |= self.move_solid(index, [dx * per_step, dy * per_step], player);
            }
        }
        let solids = std::mem::take(&mut self.solids);
        self.solids = solids.into_iter().filter(|s| !self.expired(s)).collect();
        squished
    }

    fn expired(&self, solid: &Solid) -> bool {
        let rect = solid.body.rect;
        solid.drift != [0.0; 2]
            && (rect.pos[1] >= self.height * PIXELS_PER_TILE
                || self.hits(rect, |x, y| self.solid_terrain_at(x, y), |_| false))
    }
}
