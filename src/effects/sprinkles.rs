use rand::RngExt;
use super::{Canvas, Effect};
use raylib::prelude::*;

const LIFETIME: f32 = 0.5;
const PARTICLES: usize = 49;
const MIN_SPEED: f32 = 0.1;
const MAX_SPEED: f32 = 9.0;
const DRAG: f32 = 4.5;
const GRAVITY: f32 = 16.0;
const FADE_START: f32 = 0.5;
const PIXEL: f32 = 8.0;

#[derive(Clone, Debug)]
pub struct Sprinkles {
    center: Vector2,
    particles: Vec<(Vector2, Color)>,
    age: f32,
}

impl Sprinkles {
    pub fn new(center: Vector2, colors: &[Color]) -> Self {
        let mut rng = rand::rng();
        let particles = (0..PARTICLES)
            .map(|i| {
                let angle = (i as f32 + rng.random_range(0.0..0.8)) / PARTICLES as f32 * std::f32::consts::TAU;
                let speed = rng.random_range(MIN_SPEED..MAX_SPEED);
                let color = if colors.is_empty() { Color::WHITE } else { colors[i % colors.len()] };
                (Vector2::new(angle.cos() * speed, angle.sin() * speed), color)
            })
            .collect();
        Self { center, particles, age: 0.0 }
    }

}

impl Effect for Sprinkles {
    fn update(&mut self, dt: f32) {
        self.age += dt;
    }

    fn finished(&self) -> bool {
        self.age >= LIFETIME
    }

    fn draw(&self, d: &mut Canvas, pixels_per_world_unit: f32) {
        let age = self.age;
        let t = (age / LIFETIME).clamp(0.0, 1.0);
        let travel = (1.0 - (-DRAG * age).exp()) / DRAG;
        let sag = 0.5 * GRAVITY * age * age;
        let fade = if t < FADE_START { 1.0 } else { 1.0 - (t - FADE_START) / (1.0 - FADE_START) };
        let snap = pixels_per_world_unit / PIXEL;
        let px = snap;
        for (v, base) in &self.particles {
            let color = Color::new(base.r, base.g, base.b, (fade * base.a as f32) as u8);
            let x = self.center.x + v.x * travel;
            let y = self.center.y + v.y * travel + sag;
            let sx = ((x * pixels_per_world_unit) / snap).round() * snap - px / 2.0;
            let sy = ((y * pixels_per_world_unit) / snap).round() * snap - px / 2.0;
            d.draw_rectangle(sx as i32, sy as i32, px as i32, px as i32, color);
        }
    }
}

pub const CARROT_PALETTE: [Color; 4] = [
    Color::new(255, 137, 51, 255),
    Color::new(207, 117, 43, 255),
    Color::new(171, 81, 48, 255),
    Color::new(99, 171, 63, 255),
];
