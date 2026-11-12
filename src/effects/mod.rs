pub mod birds;
pub mod dust_puff;
pub mod pollen;
pub mod snowfall;
pub mod sprinkles;

use raylib::prelude::*;

pub use birds::BirdFlock;
pub use dust_puff::DustPuff;
pub use pollen::Pollen;
pub use snowfall::{SnowDepth, Snowfall};
pub use sprinkles::{Sprinkles, CARROT_PALETTE};

pub type Canvas<'a, 'b> = RaylibMode2D<'a, RaylibDrawHandle<'b>>;

pub trait Effect {
    fn update(&mut self, dt: f32);
    fn finished(&self) -> bool;
    fn draw(&self, d: &mut Canvas, pixels_per_world_unit: f32);
}
