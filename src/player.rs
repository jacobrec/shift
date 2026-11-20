use crate::controller::Controller;
use crate::physics::{Body, IRect, PIXELS_PER_TILE, STEP};
use crate::terrain::Terrain;
use raylib::prelude::*;

const TILE: f32 = PIXELS_PER_TILE as f32;

pub const GRAVITY: f32 = 900.0 / TILE;
pub const MAX_FALL: f32 = 160.0 / TILE;
pub const FAST_MAX_FALL: f32 = 240.0 / TILE;
pub const FAST_MAX_ACCEL: f32 = 300.0 / TILE;
pub const HALF_GRAV_THRESHOLD: f32 = 40.0 / TILE;
pub const MAX_RUN: f32 = 90.0 / TILE;
pub const RUN_ACCEL: f32 = 1000.0 / TILE;
pub const RUN_REDUCE: f32 = 400.0 / TILE;
pub const AIR_MULT: f32 = 0.65;
pub const JUMP_SPEED: f32 = -105.0 / TILE;
pub const JUMP_H_BOOST: f32 = 40.0 / TILE;
pub const VAR_JUMP_FRAMES: u32 = 12;
pub const JUMP_GRACE_FRAMES: u32 = 6;
pub const JUMP_BUFFER_FRAMES: u32 = 6;
pub const WALL_JUMP_H_SPEED: f32 = MAX_RUN + JUMP_H_BOOST;
pub const WALL_JUMP_FORCE_FRAMES: u32 = 10;
pub const WALL_SLIDE_START_MAX: f32 = 20.0 / TILE;
pub const WALL_SLIDE_TIME: f32 = 1.2;
pub const CORNER_CORRECTION_PX: i32 = 4;
pub const WALL_SLIDE_REACH_PX: i32 = 1;
pub const WALL_JUMP_REACH_PX: i32 = 3;

pub const LIFT_X_CAP: f32 = 250.0 / TILE;
pub const LIFT_UP_CAP: f32 = 130.0 / TILE;
pub const LIFT_GRACE_FRAMES: u32 = 10;

pub const LAUNCH_FRAMES: u32 = 24;
pub const LAUNCH_LOCK_FRAMES: u32 = 6;
pub const LAUNCH_CONTROL: f32 = 0.15;

pub const ICE_WALL_JUMP_REDUCTION: f32 = 0.2;
pub const ICE_ACCEL_FACTOR: f32 = 0.2;
pub const ICE_FRICTION_FACTOR: f32 = 0.03;

pub const WIDTH_PX: i32 = 14;
pub const HEIGHT_PX: i32 = 16;

pub const MAX_AIR_JUMPS: i32 = 1;

#[derive(Clone, Copy)]
struct Since(u32);

impl Since {
    const NEVER: Since = Since(u32::MAX);

    fn tick(&mut self) {
        self.0 = self.0.saturating_add(1);
    }

    fn reset(&mut self) {
        self.0 = 0;
    }

    fn within(self, frames: u32) -> bool {
        self.0 < frames
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Jump {
    Normal,
    Air,
    Wall { side: i32, slippery: bool },
}

#[derive(Clone)]
pub struct Player {
    pub body: Body,
    previous: [i32; 2],
    pub velocity: Vector2,
    pub facing_dir: i32,

    pub on_ground: bool,
    pub is_sliding: bool,
    pub on_ice: bool,
    pub has_move_input: bool,

    since_ground: Since,
    since_jump_try: Since,
    since_action: Since,
    var_jump_frames: u32,
    var_jump_speed: f32,
    force_frames: u32,
    force_dir: i32,
    launch_frames: u32,
    lift: Vector2,
    lift_frames: u32,
    was_on_ground: bool,
    max_fall: f32,
    wall_slide_time: f32,

    pub time: f32,
    pub idle_time: f32,
    pub air_jumps: i32,
    pub max_air_jumps: i32,
}

impl Player {
    pub fn new(x: f32, y: f32) -> Self {
        let px = |v: f32| (v * TILE).round() as i32;
        let rect = IRect::new(px(x), px(y), WIDTH_PX, HEIGHT_PX);
        Player {
            body: Body::new(rect),
            previous: rect.pos,
            velocity: Vector2::zero(),
            facing_dir: -1,

            on_ground: false,
            is_sliding: false,
            on_ice: false,
            has_move_input: false,

            since_ground: Since::NEVER,
            since_jump_try: Since::NEVER,
            since_action: Since::NEVER,
            var_jump_frames: 0,
            var_jump_speed: 0.0,
            force_frames: 0,
            force_dir: 0,
            launch_frames: 0,
            lift: Vector2::zero(),
            lift_frames: 0,
            was_on_ground: false,
            max_fall: MAX_FALL,
            wall_slide_time: WALL_SLIDE_TIME,

            time: 0.0,
            idle_time: 0.0,
            air_jumps: 0,
            max_air_jumps: MAX_AIR_JUMPS,
        }
    }

    pub fn rect(&self) -> IRect {
        self.body.rect
    }

    pub fn size(&self) -> Vector2 {
        Vector2::new(WIDTH_PX as f32, HEIGHT_PX as f32) / TILE
    }

    pub fn position(&self) -> Vector2 {
        self.render_position(1.0)
    }

    pub fn render_position(&self, alpha: f32) -> Vector2 {
        let at = |i: usize| {
            let (from, to) = (self.previous[i] as f32, self.body.rect.pos[i] as f32);
            (from + (to - from) * alpha) / TILE
        };
        Vector2::new(at(0), at(1))
    }

    pub fn tile_rect(&self) -> (f32, f32, f32, f32) {
        let (p, s) = (self.position(), self.size());
        (p.x, p.y, s.x, s.y)
    }

    pub fn center(&self) -> Vector2 {
        self.position() + self.size() / 2.0
    }

    pub fn is_walking(&self) -> bool {
        self.on_ground && self.velocity.x != 0.0 && !(self.on_ice && !self.has_move_input)
    }

    pub fn is_riding(&self, solid: IRect) -> bool {
        self.on_ground && self.body.rect.shifted(1, 1).overlaps(solid)
    }

    pub fn ride(&mut self, drift: [f32; 2]) {
        self.lift = Vector2::new(drift[0], drift[1]);
        self.lift_frames = LIFT_GRACE_FRAMES;
    }

    fn lift_boost(&self) -> Vector2 {
        Vector2::new(self.lift.x.clamp(-LIFT_X_CAP, LIFT_X_CAP), self.lift.y.clamp(-LIFT_UP_CAP, 0.0))
    }

    pub fn launch(&mut self, velocity: Vector2) {
        self.velocity = velocity;
        self.on_ground = false;
        self.air_jumps = self.max_air_jumps;
        self.var_jump_frames = 0;
        self.force_frames = 0;
        self.launch_frames = LAUNCH_FRAMES;
        self.since_action.reset();
    }

    pub fn update(&mut self, terrain: &Terrain, controller: &Controller) -> Option<Jump> {
        let jump_pressed = controller.jump_pressed;
        let jump_held = controller.jump_held;
        let input_dir = controller.input_dir;

        self.previous = self.body.rect.pos;
        self.air_jumps = self.air_jumps.min(self.max_air_jumps);
        self.time += STEP;
        for since in [&mut self.since_ground, &mut self.since_jump_try, &mut self.since_action] {
            since.tick();
        }
        self.lift_frames = self.lift_frames.saturating_sub(1);
        if self.lift_frames == 0 {
            self.lift = Vector2::zero();
        }
        let walked_off = self.was_on_ground && !self.on_ground;
        self.was_on_ground = self.on_ground;
        if walked_off && self.velocity.y >= 0.0 && self.lift_boost().y < 0.0 {
            self.velocity.y = self.lift_boost().y;
        }
        self.var_jump_frames = self.var_jump_frames.saturating_sub(1);
        self.launch_frames = self.launch_frames.saturating_sub(1);
        if self.is_sliding {
            self.wall_slide_time = (self.wall_slide_time - STEP).max(0.0);
        }
        self.is_sliding = false;
        if self.on_ground {
            self.wall_slide_time = WALL_SLIDE_TIME;
            self.air_jumps = self.max_air_jumps;
            self.since_ground.reset();
        }

        let move_x = if self.force_frames > 0 {
            self.force_frames -= 1;
            self.force_dir
        } else {
            input_dir.x as i32
        };
        if move_x != 0 {
            self.facing_dir = move_x;
        }
        self.has_move_input = input_dir.x != 0.0;
        self.on_ice = self.on_ground && terrain.slippery(self.body.rect.shifted(1, 1));
        self.idle_time = if self.on_ground && !self.has_move_input && self.velocity.x == 0.0 { self.idle_time + STEP } else { 0.0 };

        if self.launch_frames <= LAUNCH_FRAMES - LAUNCH_LOCK_FRAMES {
            self.run(move_x);
        }

        let fast_fall = input_dir.y > 0.0 && self.velocity.y >= MAX_FALL;
        let max_fall_target = if fast_fall { FAST_MAX_FALL } else { MAX_FALL };
        self.max_fall = Self::move_toward(self.max_fall, max_fall_target, FAST_MAX_ACCEL * STEP);
        if !self.on_ground {
            self.fall(terrain, move_x, input_dir.y, jump_held);
        }

        if self.var_jump_frames > 0 {
            if jump_held {
                self.velocity.y = self.velocity.y.min(self.var_jump_speed);
            } else {
                self.var_jump_frames = 0;
            }
        }

        let jump = if jump_pressed && input_dir.y > 0.0 && self.on_ground && terrain.drop_through(self.body.rect) {
            self.body.rect = self.body.rect.shifted(1, 1);
            self.on_ground = false;
            self.since_ground = Since::NEVER;
            None
        } else {
            self.try_jump(terrain, move_x, jump_pressed)
        };
        self.apply_movement(terrain);
        jump
    }

    fn run(&mut self, move_x: i32) {
        let mut rate = if self.velocity.x.abs() > MAX_RUN && self.velocity.x.signum() as i32 == move_x {
            RUN_REDUCE
        } else {
            RUN_ACCEL
        };
        if !self.on_ground {
            rate *= AIR_MULT;
        }
        if self.on_ice {
            rate *= if move_x != 0 { ICE_ACCEL_FACTOR } else { ICE_FRICTION_FACTOR };
        }
        if self.launch_frames > 0 {
            rate *= LAUNCH_CONTROL;
        }
        self.velocity.x = Self::move_toward(self.velocity.x, MAX_RUN * move_x as f32, rate * STEP);
    }

    fn fall(&mut self, terrain: &Terrain, move_x: i32, input_down: f32, jump_held: bool) {
        let mut max = self.max_fall;
        let wall = self.probe(self.facing_dir, WALL_SLIDE_REACH_PX);
        self.is_sliding = move_x == self.facing_dir
            && input_down <= 0.0
            && self.velocity.y >= 0.0
            && self.wall_slide_time > 0.0
            && terrain.blocked(wall);
        if self.is_sliding && !terrain.slippery(wall) {
            max = MAX_FALL + (WALL_SLIDE_START_MAX - MAX_FALL) * (self.wall_slide_time / WALL_SLIDE_TIME);
        }
        let scale = if jump_held && self.velocity.y.abs() < HALF_GRAV_THRESHOLD { 0.5 } else { 1.0 };
        self.velocity.y = Self::move_toward(self.velocity.y, max, GRAVITY * scale * STEP);
    }

    fn try_jump(&mut self, terrain: &Terrain, move_x: i32, jump_pressed: bool) -> Option<Jump> {
        let buffered = self.since_jump_try.within(JUMP_BUFFER_FRAMES);
        let wall = [1, -1].into_iter().find(|&dir| terrain.blocked(self.probe(dir, WALL_JUMP_REACH_PX)));
        let mut jump = None;
        if jump_pressed || buffered {
            if self.since_ground.within(JUMP_GRACE_FRAMES) {
                self.start_jump(Vector2::new(self.velocity.x + JUMP_H_BOOST * move_x as f32, JUMP_SPEED));
                jump = Some(Jump::Normal);
            } else if let Some(wall) = wall {
                let slippery = terrain.slippery(self.probe(wall, WALL_JUMP_REACH_PX));
                let strength = if slippery { ICE_WALL_JUMP_REDUCTION } else { 1.0 };
                self.start_jump(Vector2::new(-WALL_JUMP_H_SPEED * wall as f32, JUMP_SPEED) * strength);
                self.facing_dir = -wall;
                if move_x != 0 {
                    self.force_dir = -wall;
                    self.force_frames = WALL_JUMP_FORCE_FRAMES;
                }
                jump = Some(Jump::Wall { side: wall, slippery });
            } else if !buffered {
                self.since_jump_try.reset();
            }
        }
        if jump.is_none() && jump_pressed && wall.is_none() && !self.since_ground.within(JUMP_GRACE_FRAMES) && self.air_jumps > 0 {
            self.air_jumps -= 1;
            self.start_jump(Vector2::new(self.velocity.x + JUMP_H_BOOST * move_x as f32, JUMP_SPEED));
            jump = Some(Jump::Air);
        }
        jump
    }

    fn apply_movement(&mut self, terrain: &Terrain) {
        let open = |rect: IRect| (!terrain.blocked(rect)).then_some(rect);
        let rising = self.velocity.y < 0.0;
        let falling = self.velocity.y > 0.0;
        let slip_past_corner = |rect: IRect| {
            if falling && terrain.one_way_below(rect.shifted(1, -1)) {
                return None;
            }
            open(rect).or_else(|| {
                rising
                    .then(|| {
                        (1..=CORNER_CORRECTION_PX)
                            .flat_map(|offset| [offset, -offset])
                            .map(|offset| rect.shifted(0, offset))
                            .find(|nudged| !terrain.blocked(*nudged))
                    })
                    .flatten()
            })
        };
        if self.velocity.x != 0.0 && terrain.blocked(self.probe(self.velocity.x.signum() as i32, 1)) {
            self.velocity.x = 0.0;
        }
        let per_step = PIXELS_PER_TILE as f32 * STEP;
        if self.body.move_axis(0, self.velocity.x * per_step, &open) {
            self.velocity.x = 0.0;
        }
        if self.body.move_axis(1, self.velocity.y * per_step, slip_past_corner) {
            self.velocity.y = 0.0;
        }
        self.on_ground = terrain.standable(self.body.rect);
    }

    fn probe(&self, dir: i32, reach: i32) -> IRect {
        self.body.rect.shifted(0, dir * reach)
    }

    fn start_jump(&mut self, velocity: Vector2) {
        self.velocity = velocity + self.lift_boost();
        self.lift = Vector2::zero();
        self.var_jump_speed = self.velocity.y;
        self.var_jump_frames = VAR_JUMP_FRAMES;
        self.wall_slide_time = WALL_SLIDE_TIME;
        self.since_ground = Since::NEVER;
        self.since_jump_try = Since::NEVER;
        self.since_action.reset();
    }

    pub fn air_time(&self) -> f32 {
        self.since_ground.0.min(self.since_action.0) as f32 * STEP
    }

    fn move_toward(current: f32, target: f32, max_delta: f32) -> f32 {
        if (target - current).abs() <= max_delta {
            target
        } else {
            current + max_delta * (target - current).signum()
        }
    }
}
