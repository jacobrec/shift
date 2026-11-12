use rand::RngExt;
use raylib::prelude::*;

const SPECKS: usize = 28;
const MIN_PARALLAX: f32 = 0.1;
const MAX_PARALLAX: f32 = 1.0;
const MIN_DRIFT: f32 = 0.6;
const MAX_DRIFT: f32 = 1.6;
const MAX_BOB: f32 = 0.6;
const MIN_BOB_RATE: f32 = 0.5;
const MAX_BOB_RATE: f32 = 1.4;
const PIXEL: f32 = 8.0;
const COLOR: Color = Color::new(255, 232, 120, 255);

#[derive(Clone, Debug)]
struct Speck {
    nx: f32,
    ny: f32,
    parallax: f32,
    drift: f32,
    bob: f32,
    bob_rate: f32,
    phase: f32,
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
            .map(|_| Speck {
                nx: rng.random_range(0.0..1.0),
                ny: rng.random_range(0.0..1.0),
                parallax: rng.random_range(MIN_PARALLAX..MAX_PARALLAX),
                drift: rng.random_range(MIN_DRIFT..MAX_DRIFT),
                bob: rng.random_range(0.0..MAX_BOB),
                bob_rate: rng.random_range(MIN_BOB_RATE..MAX_BOB_RATE),
                phase: rng.random_range(0.0..std::f32::consts::TAU),
            })
            .collect();
        Pollen { specks, time: 0.0 }
    }

    pub fn update(&mut self, dt: f32) {
        self.time += dt;
    }

    pub fn draw(&self, d: &mut impl RaylibDraw, screen_w: f32, screen_h: f32, camera_target: Vector2, zoom: f32, pixel_scale: f32) {
        let margin = PIXEL * pixel_scale;
        let (wrap_w, wrap_h) = (screen_w + margin * 2.0, screen_h + margin * 2.0);
        for s in &self.specks {
            let x = (s.nx * wrap_w + self.time * s.drift * PIXEL * pixel_scale - camera_target.x * zoom * s.parallax)
                .rem_euclid(wrap_w)
                - margin;
            let bob = (self.time * s.bob_rate + s.phase).sin() * s.bob * PIXEL * pixel_scale;
            let y = (s.ny * wrap_h + bob - camera_target.y * zoom * s.parallax).rem_euclid(wrap_h) - margin;
            let twinkle = 0.65 + 0.35 * (self.time * 2.0 + s.phase * 3.0).sin();
            let alpha = (120.0 + 100.0 * (s.parallax - MIN_PARALLAX) / (MAX_PARALLAX - MIN_PARALLAX)) * twinkle;
            let color = Color::new(COLOR.r, COLOR.g, COLOR.b, alpha as u8);
            d.draw_rectangle(
                ((x / pixel_scale).round() * pixel_scale) as i32,
                ((y / pixel_scale).round() * pixel_scale) as i32,
                pixel_scale as i32,
                pixel_scale as i32,
                color,
            );
        }
    }
}
