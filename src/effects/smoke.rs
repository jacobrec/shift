use super::PIXEL;
use rand::RngExt;
use raylib::prelude::*;

const SPAWN_INTERVAL: f32 = 0.45;
const LIFETIME: f32 = 3.2;
const RISE_SPEED: f32 = 0.9;
const SWAY: f32 = 0.35;
const SWAY_RATE: f32 = 1.3;
const START_SIZE: f32 = 1.0;
const END_SIZE: f32 = 3.0;
const MAX_ALPHA: f32 = 90.0;
const PREWARM: f32 = LIFETIME;

#[derive(Clone, Debug)]
struct Puff {
    age: f32,
    x_jitter: f32,
    phase: f32,
}

#[derive(Clone, Debug)]
pub struct Smoke {
    origin: Vector2,
    puffs: Vec<Puff>,
    timer: f32,
}

impl Smoke {
    pub fn new(origin: Vector2) -> Self {
        let mut smoke = Smoke { origin, puffs: Vec::new(), timer: 0.0 };
        let step = 1.0 / 30.0;
        let mut t = 0.0;
        while t < PREWARM {
            smoke.update(step);
            t += step;
        }
        smoke
    }

    pub fn update(&mut self, dt: f32) {
        for p in &mut self.puffs {
            p.age += dt;
        }
        self.puffs.retain(|p| p.age < LIFETIME);
        self.timer -= dt;
        if self.timer <= 0.0 {
            let mut rng = rand::rng();
            self.timer += SPAWN_INTERVAL * rng.random_range(0.7..1.3);
            self.puffs.push(Puff { age: 0.0, x_jitter: rng.random_range(-0.15..0.15), phase: rng.random_range(0.0..std::f32::consts::TAU) });
        }
    }

    pub fn draw(&self, d: &mut impl RaylibDraw, ppw: f32) {
        let snap = ppw / PIXEL;
        for p in &self.puffs {
            let t = p.age / LIFETIME;
            let fade_in = (t / 0.15).min(1.0);
            let alpha = (1.0 - t) * fade_in * MAX_ALPHA;
            let size = (START_SIZE + (END_SIZE - START_SIZE) * t).round() * snap;
            let sway = (p.age * SWAY_RATE + p.phase).sin() * SWAY * t;
            let x = self.origin.x + p.x_jitter + sway;
            let y = self.origin.y - p.age * RISE_SPEED;
            let sx = ((x * ppw) / snap).round() * snap - size / 2.0;
            let sy = ((y * ppw) / snap).round() * snap - size / 2.0;
            let shade = (235.0 - 70.0 * t) as u8;
            d.draw_rectangle(sx as i32, sy as i32, size as i32, size as i32, Color::new(shade, shade, shade, alpha as u8));
        }
    }
}
