use crate::physics::Vec2;
use raylib::prelude::*;

const VERTEX: &str = include_str!("../shaders/lighting.vert");
const FRAGMENT: &str = include_str!("../shaders/lighting.frag");
const CARDINAL: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
const DIAGONAL: [(i32, i32); 4] = [(1, 1), (1, -1), (-1, 1), (-1, -1)];
const MIN_LIGHT: f32 = 0.01;

#[derive(Clone, Copy, Debug)]
pub struct Light {
    pub pos: Vec2,
    pub radius: f32,
    pub intensity: f32,
}

pub struct Lighting {
    pub lights: Vec<Light>,
    pub ambient: f32,
    range: i32,
    origin: [i32; 2],
    pixels: Vec<u8>,
    texture: Texture2D,
    shader: Shader,
    ambient_loc: i32,
}

fn dist2(a: Vec2, b: Vec2) -> f32 {
    (a.x - b.x).powi(2) + (a.y - b.y).powi(2)
}

impl Lighting {
    pub fn new(rl: &mut RaylibHandle, thread: &RaylibThread, range: i32) -> Self {
        let size = range * 2;
        let mut shader = rl.load_shader_from_memory(thread, Some(VERTEX), Some(FRAGMENT));
        let size_loc = shader.get_shader_location("textureSize");
        shader.set_shader_value(size_loc, Vector2::new(size as f32, size as f32));
        let texture = rl.load_texture_from_image(thread, &Image::gen_image_color(size, size, Color::BLACK)).expect("lighting texture");
        texture.set_texture_filter(thread, TextureFilter::TEXTURE_FILTER_BILINEAR);
        Lighting {
            lights: Vec::new(),
            ambient: 0.0,
            range,
            origin: [0; 2],
            pixels: vec![0; (size * size * 4) as usize],
            texture,
            ambient_loc: shader.get_shader_location("ambientDarkness"),
            shader,
        }
    }

    pub fn active(&self) -> bool {
        !self.lights.is_empty() || self.ambient >= MIN_LIGHT
    }

    pub fn update(&mut self, center: [i32; 2], opaque: impl Fn(i32, i32) -> bool) {
        if !self.active() {
            return;
        }
        let size = self.range * 2;
        self.origin = [center[0] - self.range, center[1] - self.range];
        let cell = |i: i32| (self.origin[0] + i % size, self.origin[1] + i / size);
        let solid: Vec<bool> = (0..size * size).map(|i| opaque(cell(i).0, cell(i).1)).collect();
        let air: Vec<f32> = (0..size * size).map(|i| if solid[i as usize] { 0.0 } else { self.light_at(cell(i), &opaque) }).collect();
        let lit = |x: i32, y: i32| if (0..size).contains(&x) && (0..size).contains(&y) { air[(y * size + x) as usize] } else { 0.0 };
        for i in 0..size * size {
            let (x, y) = (i % size, i / size);
            let near = CARDINAL.map(|(dx, dy)| lit(x + dx, y + dy));
            let far = CARDINAL.map(|(dx, dy)| lit(x + 2 * dx, y + 2 * dy) * 0.5);
            let corner = DIAGONAL.map(|(dx, dy)| if lit(x + dx, y) > MIN_LIGHT || lit(x, y + dy) > MIN_LIGHT { lit(x + dx, y + dy) } else { 0.0 });
            let i = i as usize;
            let brightness = if solid[i] { near.into_iter().chain(far).chain(corner).fold(0.0, f32::max) } else { air[i] };
            self.pixels[i * 4..i * 4 + 4].copy_from_slice(&[(brightness * 255.0) as u8, solid[i] as u8 * 255, 0, 255]);
        }
        self.texture.update_texture(&self.pixels).expect("lighting texture size");
        self.shader.set_shader_value(self.ambient_loc, self.ambient);
    }

    fn light_at(&self, (x, y): (i32, i32), opaque: impl Fn(i32, i32) -> bool) -> f32 {
        let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
        let near =self.lights.iter().filter(|l| dist2(l.pos, p) < l.radius * l.radius);
        let visible = |l: &Light| {
            let steps = dist2(l.pos, p).sqrt().ceil() as i32 * 2;
            (1..steps).all(|i| {
                let t = i as f32 / steps as f32;
                !opaque((l.pos.x + (p.x - l.pos.x) * t).floor() as i32, (l.pos.y + (p.y - l.pos.y) * t).floor() as i32)
            })
        };
        if !near.clone().any(visible) {
            return 0.0;
        }
        near.map(|l| l.intensity / (1.0 + dist2(l.pos, p) * 0.2)).sum::<f32>().min(1.0)
    }

    pub fn draw(&self, d: &mut impl RaylibDraw, tile_px: f32) {
        if !self.active() {
            return;
        }
        let size = (self.range * 2) as f32;
        let [x, y] = self.origin.map(|v| v as f32 * tile_px);
        unsafe { raylib::ffi::BeginShaderMode(*self.shader.as_ref()) };
        d.draw_texture_pro(&self.texture, Rectangle::new(0.0, 0.0, size, size), Rectangle::new(x, y, size * tile_px, size * tile_px), Vector2::zero(), 0.0, Color::WHITE);
        unsafe { raylib::ffi::EndShaderMode() };
    }
}
