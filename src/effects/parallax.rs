use super::PIXEL;
use rand::RngExt;
use raylib::prelude::*;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Behind,
    Front,
}

#[derive(Clone, Copy, Debug)]
pub struct View {
    pub screen: Vector2,
    pub camera_target: Vector2,
    pub zoom: f32,
    pub pixel_scale: f32,
}

impl View {
    pub fn unit(&self) -> f32 {
        PIXEL * self.pixel_scale
    }

    pub fn pos(&self, p: &Particle, offset: Vector2) -> Vector2 {
        let margin = self.unit();
        let wrap = Vector2::new(self.screen.x + margin * 2.0, self.screen.y + margin * 2.0);
        let cam = self.camera_target * (self.zoom * p.parallax);
        let wrapped = |n: f32, off: f32, cam: f32, wrap: f32| (n * wrap + off - cam).rem_euclid(wrap) - margin;
        let (x, y) = (wrapped(p.n.x, offset.x, cam.x, wrap.x), wrapped(p.n.y, offset.y, cam.y, wrap.y));
        Vector2::new(self.snap(x), self.snap(y))
    }

    fn snap(&self, v: f32) -> f32 {
        (v / self.pixel_scale).round() * self.pixel_scale
    }
}

#[derive(Clone, Debug)]
pub struct Particle {
    pub n: Vector2,
    pub parallax: f32,
    pub phase: f32,
    wobble: f32,
    wobble_rate: f32,
}

impl Particle {
    pub fn random(rng: &mut impl RngExt, parallax: Range<f32>, wobble: Range<f32>, wobble_rate: Range<f32>) -> Self {
        Particle {
            n: Vector2::new(rng.random_range(0.0..1.0), rng.random_range(0.0..1.0)),
            parallax: rng.random_range(parallax),
            phase: rng.random_range(0.0..std::f32::consts::TAU),
            wobble: rng.random_range(wobble),
            wobble_rate: rng.random_range(wobble_rate),
        }
    }

    pub fn wobble_at(&self, time: f32, unit: f32) -> f32 {
        (time * self.wobble_rate + self.phase).sin() * self.wobble * unit
    }
}

pub fn lerp_range(v: f32, in_lo: f32, in_hi: f32, out_lo: f32, out_hi: f32) -> f32 {
    out_lo + (out_hi - out_lo) * (v - in_lo) / (in_hi - in_lo)
}
