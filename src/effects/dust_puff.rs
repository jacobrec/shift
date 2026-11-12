use super::{Canvas, Effect, PIXEL};
use raylib::prelude::*;

pub const LIFETIME: f32 = 0.2;
pub const PARTICLES: usize = 20;
const START_RADIUS: f32 = 0.15;
const END_RADIUS: f32 = 1.0;
const RING_SQUASH: f32 = 0.3;

#[derive(Clone, Debug)]
pub struct DustPuff {
    center: Vector2,
    color: Color,
    scale: f32,
    lifetime: f32,
    particles: usize,
    age: f32,
}

impl DustPuff {
    pub fn new(center: Vector2, color: Color, scale: f32, lifetime: f32, particles: usize) -> Self {
        DustPuff { center, color, scale, lifetime, particles, age: 0.0 }
    }
}

impl Effect for DustPuff {
    fn update(&mut self, dt: f32) {
        self.age += dt;
    }

    fn finished(&self) -> bool {
        self.age >= self.lifetime
    }

    fn draw(&self, d: &mut Canvas, pixels_per_world_unit: f32) {
        let t = (self.age / self.lifetime).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - t) * (1.0 - t);
        let radius = (START_RADIUS + (END_RADIUS - START_RADIUS) * eased) * self.scale;
        let alpha = ((1.0 - t) * self.color.a as f32) as u8;
        let color = Color::new(self.color.r, self.color.g, self.color.b, alpha);
        let snap = pixels_per_world_unit / PIXEL;
        let px = snap;
        for i in 0..self.particles {
            let angle = i as f32 / self.particles as f32 * std::f32::consts::TAU;
            let x = self.center.x + angle.cos() * radius;
            let y = self.center.y + angle.sin() * radius * RING_SQUASH;
            let sx = ((x * pixels_per_world_unit) / snap).round() * snap - px / 2.0;
            let sy = ((y * pixels_per_world_unit) / snap).round() * snap - px / 2.0;
            d.draw_rectangle(sx as i32, sy as i32, px as i32, px as i32, color);
        }
    }
}
