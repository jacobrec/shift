use super::birds::find_ground;
use crate::terrain::Terrain;
use crate::TextureManager;
use rand::RngExt;
use raylib::prelude::*;

const FROGS_PER_GROUP: usize = 2;
const WANDER_RADIUS: f32 = 2.5;
const FLEE_RADIUS: f32 = 6.0;
const HOP_TIME: f32 = 0.28;
const HOP_HEIGHT: f32 = 0.8;
const HOP_REACH: f32 = 1.4;
const STEP_UP: i32 = 2;
const STEP_DOWN: i32 = 3;
const IDLE_MIN: f32 = 0.5;
const IDLE_MAX: f32 = 2.0;
const FLEE_HOP_TIME: f32 = 0.24;
const FLEE_HOP_HEIGHT: f32 = 1.1;
const FLEE_HOP_REACH_MIN: f32 = 1.6;
const FLEE_HOP_REACH_MAX: f32 = 2.5;
const FLEE_DURATION: f32 = 1.6;
const FLEE_STAGGER: f32 = 0.14;

#[derive(Clone, Copy, Debug)]
enum State {
    Idle { timer: f32 },
    Hop { t: f32, from: Vector2, to: Vector2 },
    Startled { delay: f32, away: f32 },
    FleeHop { age: f32, t: f32, from: Vector2, to: Vector2, away: f32 },
    Gone,
}

#[derive(Clone, Debug)]
struct Frog {
    pos: Vector2,
    ground_y: f32,
    facing: f32,
    state: State,
}

#[derive(Clone, Debug)]
pub struct FrogGroup {
    home: Vector2,
    frogs: Vec<Frog>,
}

fn next_flee_hop(terrain: &Terrain, from: Vector2, away: f32, age: f32, rng: &mut impl rand::Rng) -> State {
    let to_x = from.x + away * rng.random_range(FLEE_HOP_REACH_MIN..FLEE_HOP_REACH_MAX);
    let to_y = find_ground(terrain, to_x, from.y, STEP_UP, STEP_DOWN + 2).unwrap_or(from.y + 1.5);
    State::FleeHop { age, t: 0.0, from, to: Vector2::new(to_x, to_y), away }
}

fn hop_arc(from: Vector2, to: Vector2, t: f32, height: f32) -> Vector2 {
    let rise = (from.y - to.y).max(0.0);
    let arc = (t * std::f32::consts::PI).sin() * (height + rise);
    Vector2::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t - arc)
}

impl FrogGroup {
    pub fn new(home: Vector2, terrain: &Terrain) -> Self {
        let mut rng = rand::rng();
        let frogs = (0..FROGS_PER_GROUP)
            .map(|i| {
                let offset = (i as f32 - 0.5) * 1.1 + rng.random_range(-0.25..0.25);
                let x = home.x + offset;
                let ground_y = find_ground(terrain, x, home.y, 2, 6).unwrap_or(home.y);
                Frog {
                    pos: Vector2::new(x, ground_y),
                    ground_y,
                    facing: if rng.random_bool(0.5) { -1.0 } else { 1.0 },
                    state: State::Idle { timer: rng.random_range(0.0..IDLE_MAX) },
                }
            })
            .collect();
        FrogGroup { home, frogs }
    }

    pub fn gone(&self) -> bool {
        self.frogs.iter().all(|f| matches!(f.state, State::Gone))
    }

    pub fn count(&self) -> usize {
        self.frogs.len()
    }

    pub fn update(&mut self, dt: f32, player_center: Vector2, terrain: &Terrain) {
        let scared = self.frogs.iter().any(|f| {
            matches!(f.state, State::Idle { .. } | State::Hop { .. }) && (f.pos - player_center).length() < FLEE_RADIUS
        });
        if scared {
            for (i, f) in self.frogs.iter_mut().enumerate() {
                if matches!(f.state, State::Idle { .. } | State::Hop { .. }) {
                    f.pos.y = f.ground_y;
                    let away = if f.pos.x >= player_center.x { 1.0 } else { -1.0 };
                    f.state = State::Startled { delay: i as f32 * FLEE_STAGGER, away };
                }
            }
        }

        let home = self.home;
        let mut rng = rand::rng();
        for f in &mut self.frogs {
            match f.state {
                State::Idle { timer } => {
                    let timer = timer - dt;
                    if timer > 0.0 {
                        f.state = State::Idle { timer };
                        continue;
                    }
                    let mut dir = if rng.random_bool(0.5) { -1.0 } else { 1.0 };
                    if (f.pos.x - home.x).abs() > WANDER_RADIUS {
                        dir = (home.x - f.pos.x).signum();
                    }
                    let to_x = f.pos.x + dir * rng.random_range(HOP_REACH * 0.5..HOP_REACH);
                    f.facing = dir;
                    f.state = match find_ground(terrain, to_x, f.ground_y, STEP_UP, STEP_DOWN) {
                        Some(to_y) => State::Hop { t: 0.0, from: Vector2::new(f.pos.x, f.ground_y), to: Vector2::new(to_x, to_y) },
                        None => State::Idle { timer: rng.random_range(IDLE_MIN..IDLE_MAX) },
                    };
                }
                State::Hop { t, from, to } => {
                    let t = t + dt / HOP_TIME;
                    if t >= 1.0 {
                        f.pos = to;
                        f.ground_y = to.y;
                        f.state = State::Idle { timer: rng.random_range(IDLE_MIN..IDLE_MAX) };
                    } else {
                        f.pos = hop_arc(from, to, t, HOP_HEIGHT);
                        f.state = State::Hop { t, from, to };
                    }
                }
                State::Startled { delay, away } => {
                    let delay = delay - dt;
                    if delay > 0.0 {
                        f.state = State::Startled { delay, away };
                        continue;
                    }
                    f.facing = away;
                    f.state = next_flee_hop(terrain, Vector2::new(f.pos.x, f.ground_y), away, 0.0, &mut rng);
                }
                State::FleeHop { age, t, from, to, away } => {
                    let age = age + dt;
                    if age >= FLEE_DURATION {
                        f.state = State::Gone;
                        continue;
                    }
                    let t = t + dt / FLEE_HOP_TIME;
                    if t >= 1.0 {
                        f.pos = to;
                        f.ground_y = to.y;
                        f.state = next_flee_hop(terrain, to, away, age, &mut rng);
                    } else {
                        f.pos = hop_arc(from, to, t, FLEE_HOP_HEIGHT);
                        f.state = State::FleeHop { age, t, from, to, away };
                    }
                }
                State::Gone => {}
            }
        }
    }

    pub fn draw(&self, d: &mut impl RaylibDraw, textures: &TextureManager, pixels_per_world_unit: f32) {
        for f in &self.frogs {
            let (tex, alpha) = match f.state {
                State::Gone => continue,
                State::Idle { .. } | State::Startled { .. } => (&textures.entities.frog[0], 255),
                State::Hop { .. } => (&textures.entities.frog[1], 255),
                State::FleeHop { age, .. } => {
                    let a = ((1.0 - age / FLEE_DURATION).clamp(0.0, 1.0) * 255.0) as u8;
                    (&textures.entities.frog[1], a)
                }
            };
            let (tw, th) = (tex.width as f32, tex.height as f32);
            let src = Rectangle::new(0.0, 0.0, if f.facing > 0.0 { tw } else { -tw }, th);
            let size = pixels_per_world_unit * tw / 8.0;
            let px = pixels_per_world_unit / 8.0;
            let dest = Rectangle::new(
                ((f.pos.x * pixels_per_world_unit - size / 2.0) / px).round() * px,
                ((f.pos.y * pixels_per_world_unit - size) / px).round() * px,
                size,
                size * th / tw,
            );
            d.draw_texture_pro(tex, src, dest, Vector2::zero(), 0.0, Color::new(255, 255, 255, alpha));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frogs_wander_then_flee_and_fade() {
        let terrain = Terrain::empty(20, 10);
        let mut group = FrogGroup::new(Vector2::new(10.0, 5.0), &terrain);
        assert_eq!(group.count(), 2);

        let far = Vector2::new(50.0, 5.0);
        for _ in 0..180 {
            group.update(1.0 / 60.0, far, &terrain);
        }
        assert!(!group.gone());

        let close = Vector2::new(10.0, 5.0);
        for _ in 0..180 {
            group.update(1.0 / 60.0, close, &terrain);
        }
        assert!(group.gone());
    }
}
