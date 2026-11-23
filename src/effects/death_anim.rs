use rand::RngExt;
use raylib::prelude::*;

pub const FRAMES: usize = 24;
pub const CANVAS_SCALE: i32 = 4;
const DURATION: f32 = 1.2;
const MIN_SPEED: f32 = 30.0;
const MAX_SPEED: f32 = 120.0;
const SPREAD: f32 = 0.6;
const LIFT: f32 = 0.5;
const DRAG: f32 = 2.5;
const GRAVITY: f32 = 40.0;
const FADE_START: f32 = 0.3;

pub fn render_frames(rl: &mut RaylibHandle, thread: &RaylibThread, source: &Texture2D, momentum: Vector2) -> Vec<Texture2D> {
    let image = source.load_image().expect("idle frame readable");
    let size = image.width;
    let half = size as f32 / 2.0;
    let mut rng = rand::rng();
    let pixels: Vec<(Vector2, Color, Vector2)> = image
        .get_image_data()
        .iter()
        .enumerate()
        .filter(|(_, c)| c.a > 0)
        .map(|(i, c)| {
            let at = Vector2::new((i as i32 % size) as f32, (i as i32 / size) as f32);
            let angle = (at.y + 0.5 - half).atan2(at.x + 0.5 - half) + rng.random_range(-SPREAD..SPREAD);
            let speed = rng.random_range(MIN_SPEED..MAX_SPEED);
            (at, *c, Vector2::new(angle.cos(), angle.sin() - LIFT) * speed + momentum)
        })
        .collect();
    let canvas = size * CANVAS_SCALE;
    let margin = Vector2::one() * ((canvas - size) / 2) as f32;
    (0..FRAMES)
        .map(|f| {
            let t = f as f32 / (FRAMES - 1) as f32;
            let age = t * DURATION;
            let travel = (1.0 - (-DRAG * age).exp()) / DRAG;
            let sag = Vector2::new(0.0, 0.5 * GRAVITY * age * age);
            let alpha = 1.0 - (t - FADE_START).max(0.0) / (1.0 - FADE_START);
            let mut frame = Image::gen_image_color(canvas, canvas, Color::BLANK);
            for (at, c, v) in &pixels {
                let p = *at + *v * travel + sag + margin;
                frame.draw_pixel(p.x.round() as i32, p.y.round() as i32, Color::new(c.r, c.g, c.b, (c.a as f32 * alpha) as u8));
            }
            rl.load_texture_from_image(thread, &frame).expect("death frame uploads")
        })
        .collect()
}
