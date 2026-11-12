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
const MAX_SWAY: f32 = 0.8;
const MIN_SWAY_RATE: f32 = 0.6;
const MAX_SWAY_RATE: f32 = 1.6;
const PIXEL: f32 = 8.0;


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnowDepth {
    Far,
    Near,
}

#[derive(Clone, Debug)]
struct Flake {
    nx: f32,
    ny: f32,
    parallax: f32,
    fall: f32,
    sway: f32,
    sway_rate: f32,
    phase: f32,
    variant: usize,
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
                Flake {
                    nx: rng.random_range(0.0..1.0),
                    ny: rng.random_range(0.0..1.0),
                    parallax: if far {
                        rng.random_range(MIN_PARALLAX..DEPTH_SPLIT)
                    } else {
                        rng.random_range(DEPTH_SPLIT..MAX_PARALLAX)
                    },
                    fall: rng.random_range(MIN_FALL..MAX_FALL),
                    sway: rng.random_range(0.0..MAX_SWAY),
                    sway_rate: rng.random_range(MIN_SWAY_RATE..MAX_SWAY_RATE),
                    phase: rng.random_range(0.0..std::f32::consts::TAU),
                    variant: if far { FAR_VARIANT } else { rng.random_range(1..FLAKE_VARIANTS) },
                }
            })
            .collect();
        Snowfall { flakes, time: 0.0 }
    }

    pub fn update(&mut self, dt: f32) {
        self.time += dt;
    }

    pub fn draw(
        &self,
        d: &mut impl RaylibDraw,
        textures: &TextureManager,
        screen_w: f32,
        screen_h: f32,
        camera_target: Vector2,
        zoom: f32,
        pixel_scale: f32,
        depth: SnowDepth,
    ) {
        let tex = flake_textures(textures);
        let margin = PIXEL * pixel_scale;
        let (wrap_w, wrap_h) = (screen_w + margin * 2.0, screen_h + margin * 2.0);
        for f in &self.flakes {
            if (f.parallax < DEPTH_SPLIT) != (depth == SnowDepth::Far) {
                continue;
            }
            let sway = (self.time * f.sway_rate + f.phase).sin() * f.sway * PIXEL * pixel_scale;
            let x = (f.nx * wrap_w + sway - camera_target.x * zoom * f.parallax).rem_euclid(wrap_w) - margin;
            let y = (f.ny * wrap_h + self.time * f.fall * PIXEL * pixel_scale - camera_target.y * zoom * f.parallax)
                .rem_euclid(wrap_h)
                - margin;
            let t = tex[f.variant % tex.len()];
            let alpha = if f.parallax < DEPTH_SPLIT {
                110.0 + 70.0 * (f.parallax - MIN_PARALLAX) / (DEPTH_SPLIT - MIN_PARALLAX)
            } else {
                180.0 + 75.0 * (f.parallax - DEPTH_SPLIT) / (MAX_PARALLAX - DEPTH_SPLIT)
            };
            let size = PIXEL * pixel_scale;
            let dest = Rectangle::new((x / pixel_scale).round() * pixel_scale, (y / pixel_scale).round() * pixel_scale, size, size);
            d.draw_texture_pro(
                t,
                Rectangle::new(0.0, 0.0, t.width as f32, t.height as f32),
                dest,
                Vector2::zero(),
                0.0,
                Color::new(255, 255, 255, alpha as u8),
            );
        }
    }
}
