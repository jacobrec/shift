pub const PIXELS_PER_TILE: i32 = 8;
pub const STEP: f32 = 1.0 / 60.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IRect {
    pub pos: [i32; 2],
    pub size: [i32; 2],
}

impl IRect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        IRect { pos: [x, y], size: [w, h] }
    }

    pub fn from_tiles((x, y, w, h): (f32, f32, f32, f32)) -> Self {
        let px = |v: f32| (v * PIXELS_PER_TILE as f32).round() as i32;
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

    pub fn tile_span(self, axis: usize) -> std::ops::RangeInclusive<i32> {
        self.pos[axis].div_euclid(PIXELS_PER_TILE)..=(self.pos[axis] + self.size[axis] - 1).div_euclid(PIXELS_PER_TILE)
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
pub struct Solid {
    pub body: Body,
    pub collidable: bool,
    pub slippery: bool,
    pub one_way: bool,
    pub drift: [f32; 2],
}

impl Solid {
    pub fn new(rect: IRect, slippery: bool) -> Self {
        Solid { body: Body::new(rect), collidable: true, slippery, one_way: false, drift: [0.0; 2] }
    }

    pub fn cloud(rect: IRect, drift: [f32; 2]) -> Self {
        Solid { one_way: true, drift, ..Solid::new(rect, false) }
    }
}
