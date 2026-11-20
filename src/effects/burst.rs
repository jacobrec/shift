use super::{Canvas, Effect, PIXEL};
use rand::RngExt;
use raylib::prelude::*;

#[derive(Clone, Debug)]
pub struct DirectionalBurst {
    origin: Vector2,
    color: Color,
    lifetime: f32,
    age: f32,
    particles: Vec<Vector2>,
}

impl DirectionalBurst {
    pub fn new(origin: Vector2, direction: Vector2, color: Color, count: usize, spread: f32, reach: f32, lifetime: f32) -> Self {
        let base = direction.y.atan2(direction.x);
        let mut rng = rand::rng();
        let particles = (0..count)
            .map(|_| {
                let angle = base + rng.random_range(-spread..=spread);
                Vector2::new(angle.cos(), angle.sin()) * reach * rng.random_range(0.4..=1.0)
            })
            .collect();
        DirectionalBurst { origin, color, lifetime, age: 0.0, particles }
    }
}

impl Effect for DirectionalBurst {
    fn update(&mut self, dt: f32) {
        self.age += dt;
    }

    fn finished(&self) -> bool {
        self.age >= self.lifetime
    }

    fn draw(&self, d: &mut Canvas, pixels_per_world_unit: f32) {
        let t = (self.age / self.lifetime).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - t) * (1.0 - t);
        let color = Color::new(self.color.r, self.color.g, self.color.b, ((1.0 - t) * self.color.a as f32) as u8);
        let snap = pixels_per_world_unit / PIXEL;
        for offset in &self.particles {
            let p = (self.origin + *offset * eased) * pixels_per_world_unit;
            let (x, y) = ((p.x / snap).round() * snap - snap / 2.0, (p.y / snap).round() * snap - snap / 2.0);
            d.draw_rectangle(x as i32, y as i32, snap as i32, snap as i32, color);
        }
    }
}
