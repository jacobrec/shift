use crate::terrain::{Terrain, Tile};
use crate::TextureManager;
use raylib::prelude::*;

const BIRDS_PER_FLOCK: usize = 3;
const WANDER_RADIUS: f32 = 2.5;
const FLEE_RADIUS: f32 = 6.0;
const HOP_TIME: f32 = 0.26;
const HOP_HEIGHT: f32 = 0.7;
const HOP_REACH: f32 = 1.2;
const STEP_UP: i32 = 2;
const STEP_DOWN: i32 = 3;
const IDLE_MIN: f32 = 0.5;
const IDLE_MAX: f32 = 2.2;
const FLY_TIME: f32 = 2.5;
const FLAP_TIME: f32 = 0.08;
const FLEE_STAGGER: f32 = 0.18;

struct Rng(u32);

impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 % 10_000) as f32 / 10_000.0
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next()
    }
}

#[derive(Clone, Copy, Debug)]
enum State {
    Idle { timer: f32 },
    Hop { t: f32, from: Vector2, to: Vector2 },
    Startled { delay: f32 },
    Fly { age: f32, vel: Vector2 },
    Gone,
}

#[derive(Clone, Debug)]
struct Bird {
    pos: Vector2,
    ground_y: f32,
    facing: f32,
    flap: f32,
    state: State,
}

#[derive(Clone, Debug)]
pub struct BirdFlock {
    home: Vector2,
    birds: Vec<Bird>,
    rng: Rng,
}

impl Clone for Rng {
    fn clone(&self) -> Self {
        Rng(self.0)
    }
}

impl std::fmt::Debug for Rng {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Rng")
    }
}

fn find_ground(terrain: &Terrain, x: f32, from_y: f32, up: i32, down: i32) -> Option<f32> {
    let col = x.floor() as i32;
    let row = from_y.round() as i32;
    (row - up..=row + down)
        .filter(|&r| terrain.at(col, r) == Tile::Solid && terrain.at(col, r - 1) == Tile::Air)
        .min_by_key(|r| (r - row).abs())
        .map(|r| r as f32)
}

impl BirdFlock {
    pub fn new(home: Vector2, terrain: &Terrain) -> Self {
        let seed = (home.x * 73.0 + home.y * 151.0) as i32 as u32 ^ 0x9E37_79B9;
        let mut rng = Rng(seed | 1);
        let birds = (0..BIRDS_PER_FLOCK)
            .map(|i| {
                let offset = (i as f32 - 1.0) * 1.1 + rng.range(-0.3, 0.3);
                let x = home.x + offset;
                let ground_y = find_ground(terrain, x, home.y, 2, 6).unwrap_or(home.y);
                Bird {
                    pos: Vector2::new(x, ground_y),
                    ground_y,
                    facing: if rng.next() < 0.5 { -1.0 } else { 1.0 },
                    flap: 0.0,
                    state: State::Idle { timer: rng.range(0.0, IDLE_MAX) },
                }
            })
            .collect();
        BirdFlock { home, birds, rng }
    }

    pub fn gone(&self) -> bool {
        self.birds.iter().all(|b| matches!(b.state, State::Gone))
    }

    pub fn update(&mut self, dt: f32, player_center: Vector2, terrain: &Terrain) {
        let scared = self.birds.iter().any(|b| {
            matches!(b.state, State::Idle { .. } | State::Hop { .. }) && (b.pos - player_center).length() < FLEE_RADIUS
        });
        if scared {
            for (i, b) in self.birds.iter_mut().enumerate() {
                if matches!(b.state, State::Idle { .. } | State::Hop { .. }) {
                    b.pos.y = b.ground_y;
                    b.state = State::Startled { delay: i as f32 * FLEE_STAGGER };
                }
            }
        }

        let home = self.home;
        for b in &mut self.birds {
            match b.state {
                State::Idle { timer } => {
                    let timer = timer - dt;
                    if timer > 0.0 {
                        b.state = State::Idle { timer };
                        continue;
                    }
                    let mut dir = if self.rng.next() < 0.5 { -1.0 } else { 1.0 };
                    if (b.pos.x - home.x).abs() > WANDER_RADIUS {
                        dir = (home.x - b.pos.x).signum();
                    }
                    let to_x = b.pos.x + dir * self.rng.range(HOP_REACH * 0.5, HOP_REACH);
                    b.facing = dir;
                    b.state = match find_ground(terrain, to_x, b.ground_y, STEP_UP, STEP_DOWN) {
                        Some(to_y) => State::Hop { t: 0.0, from: Vector2::new(b.pos.x, b.ground_y), to: Vector2::new(to_x, to_y) },
                        None => State::Idle { timer: self.rng.range(IDLE_MIN, IDLE_MAX) },
                    };
                }
                State::Hop { t, from, to } => {
                    let t = t + dt / HOP_TIME;
                    if t >= 1.0 {
                        b.pos = to;
                        b.ground_y = to.y;
                        b.state = State::Idle { timer: self.rng.range(IDLE_MIN, IDLE_MAX) };
                    } else {
                        let rise = (from.y - to.y).max(0.0);
                        let arc = (t * std::f32::consts::PI).sin() * (HOP_HEIGHT + rise);
                        b.pos = Vector2::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t - arc);
                        b.state = State::Hop { t, from, to };
                    }
                }
                State::Startled { delay } => {
                    let delay = delay - dt;
                    if delay > 0.0 {
                        b.state = State::Startled { delay };
                        continue;
                    }
                    let away = if b.pos.x >= player_center.x { 1.0 } else { -1.0 };
                    b.facing = away;
                    let vel = Vector2::new(away * self.rng.range(3.0, 6.0), -self.rng.range(6.0, 9.0));
                    b.state = State::Fly { age: 0.0, vel };
                }
                State::Fly { age, vel } => {
                    let age = age + dt;
                    b.pos += vel * dt;
                    b.flap += dt;
                    b.state = if age >= FLY_TIME { State::Gone } else { State::Fly { age, vel } };
                }
                State::Gone => {}
            }
        }
    }

    pub fn draw(&self, d: &mut impl RaylibDraw, textures: &TextureManager, pixels_per_world_unit: f32) {
        let frames = &textures.entities.bird;
        for b in &self.birds {
            let tex = match b.state {
                State::Gone => continue,
                State::Idle { .. } | State::Startled { .. } => &textures.entities.bird_idle,
                State::Hop { .. } => frames.first().unwrap_or(&textures.entities.bird_idle),
                State::Fly { .. } => {
                    let i = (b.flap / FLAP_TIME) as usize % frames.len().max(1);
                    frames.get(i).unwrap_or(&textures.entities.bird_idle)
                }
            };
            let (tw, th) = (tex.width as f32, tex.height as f32);
            let src = Rectangle::new(0.0, 0.0, if b.facing > 0.0 { tw } else { -tw }, th);
            let size = pixels_per_world_unit * tw / 8.0;
            let dest = Rectangle::new(
                ((b.pos.x * pixels_per_world_unit - size / 2.0) / (pixels_per_world_unit / 8.0)).round() * (pixels_per_world_unit / 8.0),
                ((b.pos.y * pixels_per_world_unit - size) / (pixels_per_world_unit / 8.0)).round() * (pixels_per_world_unit / 8.0),
                size,
                size * th / tw,
            );
            d.draw_texture_pro(tex, src, dest, Vector2::zero(), 0.0, Color::WHITE);
        }
    }
}
