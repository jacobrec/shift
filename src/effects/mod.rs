pub mod birds;
pub mod sprinkles;
pub mod dust_puff;

use raylib::prelude::*;

pub use birds::BirdFlock;
pub use sprinkles::{Sprinkles, CARROT_PALETTE};
pub use dust_puff::DustPuff;

#[derive(Clone, Debug)]
pub enum Effect {
    DustPuff(DustPuff),
    Sprinkles(Sprinkles),
}

impl Effect {
    pub fn update(&mut self, dt: f32) {
        match self {
            Effect::DustPuff(e) => e.update(dt),
            Effect::Sprinkles(e) => e.update(dt),
        }
    }

    pub fn finished(&self) -> bool {
        match self {
            Effect::DustPuff(e) => e.finished(),
            Effect::Sprinkles(e) => e.finished(),
        }
    }

    pub fn draw(&self, d: &mut impl RaylibDraw, pixels_per_world_unit: f32) {
        match self {
            Effect::DustPuff(e) => e.draw(d, pixels_per_world_unit),
            Effect::Sprinkles(e) => e.draw(d, pixels_per_world_unit),
        }
    }
}

impl From<DustPuff> for Effect {
    fn from(e: DustPuff) -> Self {
        Effect::DustPuff(e)
    }
}

impl From<Sprinkles> for Effect {
    fn from(e: Sprinkles) -> Self {
        Effect::Sprinkles(e)
    }
}
