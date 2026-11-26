use crate::physics::{IRect, Solid, STEP};
use crate::player::Player;

pub trait Surface: Clone {
    fn slippery(&self) -> bool {
        false
    }
}

pub trait Collision {
    type Surface: Surface;

    fn blocked(&self, rect: IRect) -> bool;

    fn surface(&self, rect: IRect) -> Option<Self::Surface>;

    fn one_way_below(&self, _rect: IRect) -> bool {
        false
    }

    fn ladder(&self, _rect: IRect) -> bool {
        false
    }

    fn water(&self, _rect: IRect) -> bool {
        false
    }

    fn standable(&self, rect: IRect) -> bool {
        self.blocked(rect.shifted(1, 1)) || self.one_way_below(rect)
    }

    fn drop_through(&self, rect: IRect) -> bool {
        self.one_way_below(rect) && !self.blocked(rect.shifted(1, 1))
    }

    fn slippery(&self, rect: IRect) -> bool {
        self.surface(rect).is_some_and(|s| s.slippery())
    }
}

pub trait Solids: Collision + Sized {
    fn solids_mut(&mut self) -> &mut Vec<Solid<Self::Surface>>;

    fn move_solid(&mut self, index: usize, delta: [f32; 2], player: &mut Player) -> bool {
        let mut squished = false;
        for axis in 0..2 {
            let solid = &mut self.solids_mut()[index];
            let riding = player.is_riding(solid.body.rect);
            solid.collidable = false;
            let pixels = solid.body.advance(axis, delta[axis]);
            solid.body.rect = solid.body.rect.shifted(axis, pixels);
            let (rect, one_way) = (solid.body.rect, solid.one_way);
            let body = player.body.rect;
            let above = body.bottom() <= rect.pos[1] - pixels;
            let pushed = pixels != 0 && rect.overlaps(body) && (!one_way || (axis == 1 && pixels < 0 && above));
            if pushed || (pixels != 0 && riding) {
                let amount = match (pushed, pixels > 0) {
                    (false, _) => pixels,
                    (true, true) => rect.pos[axis] + rect.size[axis] - body.pos[axis],
                    (true, false) => rect.pos[axis] - body.pos[axis] - body.size[axis],
                };
                squished |= player.body.move_axis(axis, amount as f32, |r| (!self.blocked(r)).then_some(r)) && pushed && !one_way;
            }
            self.solids_mut()[index].collidable = true;
        }
        squished
    }

    fn step_solids(&mut self, player: &mut Player) -> bool {
        let mut squished = false;
        for index in 0..self.solids_mut().len() {
            let solid = &self.solids_mut()[index];
            let [dx, dy] = solid.drift;
            if dx != 0.0 || dy != 0.0 {
                if player.is_riding(solid.body.rect) {
                    player.ride([dx, dy]);
                }
                squished |= self.move_solid(index, [dx * STEP, dy * STEP], player);
            }
        }
        squished
    }
}
