use std::ops::{Add, Mul};

pub const STEP: f32 = 1.0 / 60.0;

pub fn move_toward(current: f32, target: f32, max_delta: f32) -> f32 {
    if (target - current).abs() <= max_delta {
        target
    } else {
        current + max_delta * (target - current).signum()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Vec2 = Vec2 { x: 0.0, y: 0.0 };

    pub fn new(x: f32, y: f32) -> Self {
        Vec2 { x, y }
    }

    pub fn normalized(self) -> Self {
        let len = (self.x * self.x + self.y * self.y).sqrt();
        if len > 0.0 { self * (1.0 / len) } else { self }
    }
}

impl Add for Vec2 {
    type Output = Vec2;
    fn add(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x + o.x, self.y + o.y)
    }
}

impl Mul<f32> for Vec2 {
    type Output = Vec2;
    fn mul(self, s: f32) -> Vec2 {
        Vec2::new(self.x * s, self.y * s)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IRect {
    pub pos: [i32; 2],
    pub size: [i32; 2],
}

impl IRect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        IRect { pos: [x, y], size: [w, h] }
    }

    pub fn from_tiles((x, y, w, h): (f32, f32, f32, f32), tile: i32) -> Self {
        let px = |v: f32| (v * tile as f32).round() as i32;
        IRect::new(px(x), px(y), px(w), px(h))
    }

    pub fn shifted(self, axis: usize, by: i32) -> Self {
        let mut pos = self.pos;
        pos[axis] += by;
        IRect { pos, ..self }
    }

    pub fn overlaps(self, other: IRect) -> bool {
        (0..2).all(|i| self.pos[i] < other.pos[i] + other.size[i] && other.pos[i] < self.pos[i] + self.size[i])
    }

    pub fn bottom(self) -> i32 {
        self.pos[1] + self.size[1]
    }

    pub fn tiles(self, tile: i32) -> impl Iterator<Item = (i32, i32)> {
        let span = move |axis: usize| self.pos[axis].div_euclid(tile)..=(self.pos[axis] + self.size[axis] - 1).div_euclid(tile);
        span(1).flat_map(move |y| span(0).map(move |x| (x, y)))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub rect: IRect,
    remainder: [f32; 2],
}

impl Body {
    pub fn new(rect: IRect) -> Self {
        Body { rect, remainder: [0.0; 2] }
    }

    pub fn advance(&mut self, axis: usize, amount: f32) -> i32 {
        self.remainder[axis] += amount;
        let pixels = self.remainder[axis].round() as i32;
        self.remainder[axis] -= pixels as f32;
        pixels
    }

    pub fn move_axis(&mut self, axis: usize, amount: f32, open: impl Fn(IRect) -> Option<IRect>) -> bool {
        let pixels = self.advance(axis, amount);
        for _ in 0..pixels.abs() {
            match open(self.rect.shifted(axis, pixels.signum())) {
                Some(rect) => self.rect = rect,
                None => {
                    self.remainder[axis] = 0.0;
                    return true;
                }
            }
        }
        false
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Solid<S> {
    pub body: Body,
    pub surface: S,
    pub collidable: bool,
    pub one_way: bool,
    pub drift: [f32; 2],
}

impl<S> Solid<S> {
    pub fn new(rect: IRect, surface: S) -> Self {
        Solid { body: Body::new(rect), surface, collidable: true, one_way: false, drift: [0.0; 2] }
    }

    pub fn platform(rect: IRect, surface: S, drift: [f32; 2]) -> Self {
        Solid { one_way: true, drift, ..Solid::new(rect, surface) }
    }
}
