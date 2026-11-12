use super::parallax::{Layer, View};
use super::{Pollen, Snowfall};
use crate::TextureManager;
use level_format::Season;
use raylib::prelude::*;

#[derive(Clone, Debug)]
pub struct Ambient {
    snow: Snowfall,
    pollen: Pollen,
}

impl Ambient {
    pub fn new() -> Self {
        Ambient { snow: Snowfall::new(), pollen: Pollen::new() }
    }

    pub fn update(&mut self, dt: f32, season: Season) {
        match season {
            Season::Winter => self.snow.update(dt),
            Season::Summer => self.pollen.update(dt),
        }
    }

    pub fn draw(&self, d: &mut impl RaylibDraw, textures: &TextureManager, view: &View, layer: Layer, season: Season) {
        match (season, layer) {
            (Season::Winter, _) => self.snow.draw(d, textures, view, layer),
            (Season::Summer, Layer::Behind) => self.pollen.draw(d, view),
            (Season::Summer, Layer::Front) => {}
        }
    }
}
