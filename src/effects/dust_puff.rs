use raylib::prelude::*;

const LIFETIME: f32 = 0.2;
const PARTICLES: usize = 10;
const START_RADIUS: f32 = 0.15;
const END_RADIUS: f32 = 1.0;
const RING_SQUASH: f32 = 0.3;
const START_SIZE: f32 = 0.3;
const END_SIZE: f32 = 0.1;
const PIXEL: f32 = 8.0;

#[derive(Clone, Debug)]
pub struct DustPuff {
    center: Vector2,
    color: Color,
    age: f32,
}

impl DustPuff {
    pub fn new(center: Vector2, color: Color) -> Self {
        DustPuff { center, color, age: 0.0 }
    }

    pub fn update(&mut self, dt: f32) {
        self.age += dt;
    }

    pub fn finished(&self) -> bool {
        self.age >= LIFETIME
    }

    pub fn draw(&self, d: &mut impl RaylibDraw, pixels_per_world_unit: f32) {
        let t = (self.age / LIFETIME).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - t) * (1.0 - t);
        let radius = START_RADIUS + (END_RADIUS - START_RADIUS) * eased;
        let size = START_SIZE + (END_SIZE - START_SIZE) * t;
        let alpha = ((1.0 - t) * self.color.a as f32) as u8;
        let color = Color::new(self.color.r, self.color.g, self.color.b, alpha);
        let snap = pixels_per_world_unit / PIXEL;
        let px = (size * pixels_per_world_unit / snap).round().max(1.0) * snap;
        for i in 0..PARTICLES {
            let angle = i as f32 / PARTICLES as f32 * std::f32::consts::TAU;
            let x = self.center.x + angle.cos() * radius;
            let y = self.center.y + angle.sin() * radius * RING_SQUASH;
            let sx = ((x * pixels_per_world_unit) / snap).round() * snap - px / 2.0;
            let sy = ((y * pixels_per_world_unit) / snap).round() * snap - px / 2.0;
            d.draw_rectangle(sx as i32, sy as i32, px as i32, px as i32, color);
        }
    }
}
