use super::parallax::{lerp_range, Particle, View};
use rand::RngExt;
use raylib::prelude::*;

const SPECKS: usize = 28;
const MIN_PARALLAX: f32 = 0.1;
const MAX_PARALLAX: f32 = 1.0;
const MIN_DRIFT: f32 = 0.6;
const MAX_DRIFT: f32 = 1.6;
const BOB: std::ops::Range<f32> = 0.0..0.6;
const BOB_RATE: std::ops::Range<f32> = 0.5..1.4;

#[derive(Clone, Debug)]
struct Speck {
    particle: Particle,
    drift: f32,
    alpha: f32,
}

#[derive(Clone, Debug)]
pub struct Pollen {
    specks: Vec<Speck>,
    time: f32,
}

impl Pollen {
    pub fn new() -> Self {
        let mut rng = rand::rng();
        let specks = (0..SPECKS)
            .map(|_| {
                let particle = Particle::random(&mut rng, MIN_PARALLAX..MAX_PARALLAX, BOB, BOB_RATE);
                Speck {
                    alpha: lerp_range(particle.parallax, MIN_PARALLAX, MAX_PARALLAX, 120.0, 220.0),
                    particle,
                    drift: rng.random_range(MIN_DRIFT..MAX_DRIFT),
                }
            })
            .collect();
        Pollen { specks, time: 0.0 }
    }

    pub fn update(&mut self, dt: f32) {
        self.time += dt;
    }

    pub fn draw(&self, d: &mut impl RaylibDraw, view: &View) {
        let unit = view.unit();
        let size = view.pixel_scale as i32;
        for s in &self.specks {
            let offset = Vector2::new(self.time * s.drift * unit, s.particle.wobble_at(self.time, unit));
            let pos = view.pos(&s.particle, offset);
            let twinkle = 0.65 + 0.35 * (self.time * 2.0 + s.particle.phase * 3.0).sin();
            d.draw_rectangle(pos.x as i32, pos.y as i32, size, size, Color::new(255, 232, 120, (s.alpha * twinkle) as u8));
        }
    }
}
