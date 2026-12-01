pub mod ambient;
pub mod birds;
pub mod burst;
pub mod death_anim;
pub mod dust_puff;
pub mod frogs;
pub mod parallax;
pub mod pollen;
pub mod smoke;
pub mod snowfall;
pub mod sprinkles;

use raylib::prelude::*;

pub const PIXEL: f32 = 8.0;

pub use ambient::Ambient;
pub use birds::BirdFlock;
pub use burst::DirectionalBurst;
pub use dust_puff::DustPuff;
pub use frogs::FrogGroup;
pub use parallax::{Layer, View};
pub use pollen::Pollen;
pub use smoke::Smoke;
pub use snowfall::Snowfall;
pub use sprinkles::{Sprinkles, CARROT_PALETTE};

pub type Canvas<'a, 'b> = RaylibMode2D<'a, RaylibDrawHandle<'b>>;

pub trait Effect {
    fn update(&mut self, dt: f32);
    fn finished(&self) -> bool;
    fn draw(&self, d: &mut Canvas, pixels_per_world_unit: f32);
}
