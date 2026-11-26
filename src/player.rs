use crate::terrain::PIXELS_PER_TILE;
use platformer::Tuning;
use raylib::prelude::Vector2;

pub use platformer::Player;

const TILE: f32 = PIXELS_PER_TILE as f32;
pub const MAX_AIR_JUMPS: i32 = 1;

pub fn spawn(x: f32, y: f32) -> Player {
    Player::new([x, y].map(|v| (v * TILE).round() as i32), Tuning::default())
}

pub trait TileSpace {
    fn position_at(&self, alpha: f32) -> Vector2;
    fn size(&self) -> Vector2;

    fn position(&self) -> Vector2 {
        self.position_at(1.0)
    }

    fn center(&self) -> Vector2 {
        self.position() + self.size() / 2.0
    }

    fn tile_rect(&self) -> (f32, f32, f32, f32) {
        let (p, s) = (self.position(), self.size());
        (p.x, p.y, s.x, s.y)
    }
}

impl TileSpace for Player {
    fn position_at(&self, alpha: f32) -> Vector2 {
        let p = Player::render_position(self, alpha);
        Vector2::new(p.x, p.y) / TILE
    }

    fn size(&self) -> Vector2 {
        let [w, h] = self.rect().size;
        Vector2::new(w as f32, h as f32) / TILE
    }
}
