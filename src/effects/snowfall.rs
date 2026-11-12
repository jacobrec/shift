use super::parallax::{lerp_range, Layer, Particle, View};
use crate::TextureManager;
use rand::RngExt;
use raylib::prelude::*;

const FLAKES: usize = 140;
const MIN_PARALLAX: f32 = 0.1;
const DEPTH_SPLIT: f32 = 1.0;
const MAX_PARALLAX: f32 = 3.0;
const FAR_SHARE: f32 = 0.75;
const FLAKE_VARIANTS: usize = 7;
const FAR_VARIANT: usize = 0;
const MIN_FALL: f32 = 2.5;
const MAX_FALL: f32 = 5.0;
const SWAY: std::ops::Range<f32> = 0.0..0.8;
const SWAY_RATE: std::ops::Range<f32> = 0.6..1.6;

#[derive(Clone, Debug)]
struct Flake {
    particle: Particle,
    fall: f32,
    variant: usize,
    far: bool,
    alpha: u8,
}

#[derive(Clone, Debug)]
pub struct Snowfall {
    flakes: Vec<Flake>,
    time: f32,
}

fn flake_textures(t: &TextureManager) -> [&Texture2D; FLAKE_VARIANTS] {
    let e = &t.effects;
    [
        &e.snow_particles1,
        &e.snow_particles2,
        &e.snow_particles3,
        &e.snow_particles4,
        &e.snow_particles5,
        &e.snow_particles6,
        &e.snow_particles7,
    ]
}

impl Snowfall {
    pub fn new() -> Self {
        let mut rng = rand::rng();
        let flakes = (0..FLAKES)
            .map(|_| {
                let far = rng.random_range(0.0..1.0) < FAR_SHARE;
                let parallax = if far { MIN_PARALLAX..DEPTH_SPLIT } else { DEPTH_SPLIT..MAX_PARALLAX };
                let particle = Particle::random(&mut rng, parallax, SWAY, SWAY_RATE);
                let alpha = if far {
                    lerp_range(particle.parallax, MIN_PARALLAX, DEPTH_SPLIT, 110.0, 180.0)
                } else {
                    lerp_range(particle.parallax, DEPTH_SPLIT, MAX_PARALLAX, 180.0, 255.0)
                };
                Flake {
                    particle,
                    fall: rng.random_range(MIN_FALL..MAX_FALL),
                    variant: if far { FAR_VARIANT } else { rng.random_range(1..FLAKE_VARIANTS) },
                    far,
                    alpha: alpha as u8,
                }
            })
            .collect();
        Snowfall { flakes, time: 0.0 }
    }

    pub fn update(&mut self, dt: f32) {
        self.time += dt;
    }

    pub fn draw(&self, d: &mut impl RaylibDraw, textures: &TextureManager, view: &View, layer: Layer) {
        let tex = flake_textures(textures);
        let unit = view.unit();
        for f in self.flakes.iter().filter(|f| f.far == (layer == Layer::Behind)) {
            let offset = Vector2::new(f.particle.wobble_at(self.time, unit), self.time * f.fall * unit);
            let pos = view.pos(&f.particle, offset);
            let t = tex[f.variant];
            d.draw_texture_pro(
                t,
                Rectangle::new(0.0, 0.0, t.width as f32, t.height as f32),
                Rectangle::new(pos.x, pos.y, unit, unit),
                Vector2::zero(),
                0.0,
                Color::new(255, 255, 255, f.alpha),
            );
        }
    }
}
