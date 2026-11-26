use crate::collision::{Collision, Surface};
use crate::physics::{move_toward, Body, IRect, Vec2, STEP};

#[derive(Clone, Copy, Debug)]
pub struct Tuning {
    pub size: [i32; 2],
    pub gravity: f32,
    pub max_fall: f32,
    pub fast_max_fall: f32,
    pub fast_max_accel: f32,
    pub half_grav_threshold: f32,
    pub max_run: f32,
    pub run_accel: f32,
    pub run_reduce: f32,
    pub air_mult: f32,
    pub jump_speed: f32,
    pub jump_h_boost: f32,
    pub var_jump_frames: u32,
    pub jump_grace_frames: u32,
    pub jump_buffer_frames: u32,
    pub wall_jump_h_speed: f32,
    pub wall_jump_force_frames: u32,
    pub wall_slide_start_max: f32,
    pub wall_slide_frames: u32,
    pub wall_slide_reach: i32,
    pub wall_jump_reach: i32,
    pub corner_correction: i32,
    pub lift_cap: Vec2,
    pub lift_grace_frames: u32,
    pub launch_frames: u32,
    pub launch_lock_frames: u32,
    pub launch_control: f32,
    pub ice_wall_jump: f32,
    pub ice_accel: f32,
    pub ice_friction: f32,
    pub step_frames: u32,
    pub climb_speed: f32,
    pub climb_stamina_frames: u32,
    pub climb_topout: f32,
    pub ladder_speed: f32,
    pub swim_speed: f32,
    pub swim_accel: f32,
    pub swim_buoyancy: f32,
    pub swim_drag: f32,
    pub swim_jump: f32,
    pub swim_exit_frames: u32,
    pub dash_speed: f32,
    pub dash_frames: u32,
    pub dash_size: [i32; 2],
    pub glide_max_fall: f32,
}

impl Default for Tuning {
    fn default() -> Self {
        Tuning {
            size: [14, 16],
            gravity: 900.0,
            max_fall: 160.0,
            fast_max_fall: 240.0,
            fast_max_accel: 300.0,
            half_grav_threshold: 40.0,
            max_run: 90.0,
            run_accel: 1000.0,
            run_reduce: 400.0,
            air_mult: 0.65,
            jump_speed: -105.0,
            jump_h_boost: 40.0,
            var_jump_frames: 12,
            jump_grace_frames: 6,
            jump_buffer_frames: 6,
            wall_jump_h_speed: 130.0,
            wall_jump_force_frames: 10,
            wall_slide_start_max: 20.0,
            wall_slide_frames: 72,
            wall_slide_reach: 1,
            wall_jump_reach: 3,
            corner_correction: 4,
            lift_cap: Vec2::new(250.0, 130.0),
            lift_grace_frames: 10,
            launch_frames: 24,
            launch_lock_frames: 6,
            launch_control: 0.15,
            ice_wall_jump: 0.2,
            ice_accel: 0.2,
            ice_friction: 0.03,
            step_frames: 24,
            climb_speed: 25.0,
            climb_stamina_frames: 240,
            climb_topout: 80.0,
            ladder_speed: 25.0,
            swim_speed: 64.0,
            swim_accel: 400.0,
            swim_buoyancy: -80.0,
            swim_drag: 0.9,
            swim_jump: 0.7,
            swim_exit_frames: 6,
            dash_speed: 160.0,
            dash_frames: 18,
            dash_size: [8, 8],
            glide_max_fall: 40.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    pub move_x: i32,
    pub move_y: i32,
    pub jump_pressed: bool,
    pub jump_held: bool,
    pub climb_held: bool,
    pub glide_held: bool,
    pub dash: Option<Vec2>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Jump {
    Ground,
    Air,
    Wall { side: i32 },
    Swim,
    Ladder,
}

#[derive(Clone, Debug)]
pub enum Event<S> {
    Jumped { kind: Jump, surface: Option<S> },
    Landed { speed: f32, surface: Option<S> },
    Stepped { surface: Option<S> },
    Bonked { surface: Option<S> },
    DroppedThrough,
    Dashed { dir: Vec2 },
    EnteredWater,
    LeftWater,
}

#[derive(Clone, Copy, Debug)]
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

#[derive(Clone, Debug)]
pub struct Player {
    pub tuning: Tuning,
    pub body: Body,
    previous: [i32; 2],
    pub velocity: Vec2,
    pub facing_dir: i32,

    pub on_ground: bool,
    pub on_ice: bool,
    pub on_ladder: bool,
    pub in_water: bool,
    pub is_sliding: bool,
    pub is_climbing: bool,
    pub is_gliding: bool,
    pub has_move_input: bool,

    since_ground: Since,
    since_jump_try: Since,
    since_action: Since,
    since_water: Since,
    var_jump_frames: u32,
    var_jump_speed: f32,
    force_frames: u32,
    force_dir: i32,
    launch_frames: u32,
    lift: Vec2,
    lift_frames: u32,
    was_on_ground: bool,
    max_fall: f32,
    wall_slide_frames: u32,
    step_frames: u32,
    dash_frames: u32,
    dash_dir: Vec2,

    pub time: f32,
    pub idle_time: f32,
    pub stamina: u32,
    pub air_jumps: i32,
    pub max_air_jumps: i32,
    pub dashes: i32,
    pub max_dashes: i32,
}

impl Player {
    pub fn new(pos: [i32; 2], tuning: Tuning) -> Self {
        let rect = IRect { pos, size: tuning.size };
        Player {
            tuning,
            body: Body::new(rect),
            previous: pos,
            velocity: Vec2::ZERO,
            facing_dir: -1,

            on_ground: false,
            on_ice: false,
            on_ladder: false,
            in_water: false,
            is_sliding: false,
            is_climbing: false,
            is_gliding: false,
            has_move_input: false,

            since_ground: Since::NEVER,
            since_jump_try: Since::NEVER,
            since_action: Since::NEVER,
            since_water: Since::NEVER,
            var_jump_frames: 0,
            var_jump_speed: 0.0,
            force_frames: 0,
            force_dir: 0,
            launch_frames: 0,
            lift: Vec2::ZERO,
            lift_frames: 0,
            was_on_ground: false,
            max_fall: tuning.max_fall,
            wall_slide_frames: tuning.wall_slide_frames,
            step_frames: 0,
            dash_frames: 0,
            dash_dir: Vec2::ZERO,

            time: 0.0,
            idle_time: 0.0,
            stamina: tuning.climb_stamina_frames,
            air_jumps: 0,
            max_air_jumps: 1,
            dashes: 0,
            max_dashes: 0,
        }
    }

    pub fn rect(&self) -> IRect {
        self.body.rect
    }

    pub fn render_position(&self, alpha: f32) -> Vec2 {
        let at = |i: usize| {
            let (from, to) = (self.previous[i] as f32, self.body.rect.pos[i] as f32);
            from + (to - from) * alpha
        };
        Vec2::new(at(0), at(1))
    }

    pub fn is_walking(&self) -> bool {
        self.on_ground && self.velocity.x != 0.0 && !(self.on_ice && !self.has_move_input)
    }

    pub fn is_dashing(&self) -> bool {
        self.dash_frames > 0
    }

    pub fn is_swimming(&self) -> bool {
        self.since_water.within(self.tuning.swim_exit_frames)
    }

    pub fn is_riding(&self, solid: IRect) -> bool {
        self.on_ground && self.body.rect.shifted(1, 1).overlaps(solid)
    }

    pub fn ride(&mut self, drift: [f32; 2]) {
        self.lift = Vec2::new(drift[0], drift[1]);
        self.lift_frames = self.tuning.lift_grace_frames;
    }

    pub fn launch(&mut self, velocity: Vec2) {
        self.velocity = velocity;
        self.on_ground = false;
        self.air_jumps = self.max_air_jumps;
        self.var_jump_frames = 0;
        self.force_frames = 0;
        self.dash_frames = 0;
        self.launch_frames = self.tuning.launch_frames;
        self.since_action.reset();
    }

    pub fn air_time(&self) -> f32 {
        self.since_ground.0.min(self.since_action.0) as f32 * STEP
    }

    fn lift_boost(&self) -> Vec2 {
        let cap = self.tuning.lift_cap;
        Vec2::new(self.lift.x.clamp(-cap.x, cap.x), self.lift.y.clamp(-cap.y, 0.0))
    }

    fn refill(&mut self) {
        self.air_jumps = self.max_air_jumps;
        self.stamina = self.tuning.climb_stamina_frames;
        if !self.is_dashing() {
            self.dashes = self.max_dashes;
        }
    }

    pub fn update<W: Collision>(&mut self, world: &W, input: Input) -> Vec<Event<W::Surface>> {
        let t = self.tuning;
        let mut events = Vec::new();
        let impact = self.velocity.y;
        self.previous = self.body.rect.pos;
        self.air_jumps = self.air_jumps.min(self.max_air_jumps);
        self.time += STEP;
        for since in [&mut self.since_ground, &mut self.since_jump_try, &mut self.since_action, &mut self.since_water] {
            since.tick();
        }
        self.lift_frames = self.lift_frames.saturating_sub(1);
        if self.lift_frames == 0 {
            self.lift = Vec2::ZERO;
        }
        let walked_off = self.was_on_ground && !self.on_ground;
        self.was_on_ground = self.on_ground;
        if walked_off && self.velocity.y >= 0.0 && self.lift_boost().y < 0.0 {
            self.velocity.y = self.lift_boost().y;
        }
        self.var_jump_frames = self.var_jump_frames.saturating_sub(1);
        self.launch_frames = self.launch_frames.saturating_sub(1);
        if self.is_sliding {
            self.wall_slide_frames = self.wall_slide_frames.saturating_sub(1);
        }
        self.is_sliding = false;
        self.is_gliding = false;
        if self.on_ground {
            self.wall_slide_frames = t.wall_slide_frames;
            self.since_ground.reset();
            self.refill();
        }

        let in_water = world.water(self.body.rect);
        if in_water != self.in_water {
            self.in_water = in_water;
            events.push(if in_water { Event::EnteredWater } else { Event::LeftWater });
        }
        if in_water {
            self.since_water.reset();
        }
        self.on_ladder = world.ladder(self.body.rect);
        if in_water || self.on_ladder {
            self.refill();
        }

        let move_x = if self.force_frames > 0 {
            self.force_frames -= 1;
            self.force_dir
        } else {
            input.move_x
        };
        if move_x != 0 {
            self.facing_dir = move_x;
        }
        self.has_move_input = input.move_x != 0;
        self.on_ice = self.on_ground && world.slippery(self.body.rect.shifted(1, 1));
        self.idle_time = if self.on_ground && !self.has_move_input && self.velocity.x == 0.0 { self.idle_time + STEP } else { 0.0 };

        if let Some(dir) = input.dash.filter(|_| self.dashes > 0 && !self.is_dashing()) {
            self.start_dash(dir);
            events.push(Event::Dashed { dir: self.dash_dir });
        }

        if self.is_dashing() {
            self.dash_frames -= 1;
            self.velocity = self.dash_dir * t.dash_speed;
            if self.dash_frames == 0 {
                self.launch_frames = t.launch_frames - t.launch_lock_frames;
            }
        } else if self.is_swimming() {
            self.swim(input);
        } else {
            self.walk(world, move_x, input);
        }

        if self.var_jump_frames > 0 {
            if input.jump_held {
                self.velocity.y = self.velocity.y.min(self.var_jump_speed);
            } else {
                self.var_jump_frames = 0;
            }
        }

        if input.jump_pressed && input.move_y > 0 && self.on_ground && world.drop_through(self.body.rect) {
            self.body.rect = self.body.rect.shifted(1, 1);
            self.on_ground = false;
            self.since_ground = Since::NEVER;
            events.push(Event::DroppedThrough);
        } else if let Some((kind, surface)) = self.try_jump(world, move_x, input.jump_pressed) {
            self.dash_frames = 0;
            events.push(Event::Jumped { kind, surface });
        }
        if !self.is_dashing() && self.body.rect.size != t.size {
            self.resize(world, t.size);
        }
        self.apply_movement(world, &mut events, impact);
        events
    }

    fn start_dash(&mut self, dir: Vec2) {
        let mut dir = if dir == Vec2::ZERO { Vec2::new(self.facing_dir as f32, 0.0) } else { dir };
        if self.on_ground {
            dir.y = dir.y.min(0.0);
        }
        self.dashes -= 1;
        self.dash_dir = dir.normalized();
        self.dash_frames = self.tuning.dash_frames;
        self.var_jump_frames = 0;
        self.since_action.reset();
        let r = self.body.rect;
        let [w, h] = self.tuning.dash_size;
        self.body.rect = IRect::new(r.pos[0] + (r.size[0] - w) / 2, r.bottom() - h, w, h);
    }

    fn resize<W: Collision>(&mut self, world: &W, [w, h]: [i32; 2]) {
        let r = self.body.rect;
        let rect = IRect::new(r.pos[0] + (r.size[0] - w) / 2, r.bottom() - h, w, h);
        if let Some(open) = (0..=h).flat_map(|d| [(1, -d), (1, d), (0, -d), (0, d)]).map(|(axis, d)| rect.shifted(axis, d)).find(|r| !world.blocked(*r)) {
            self.body.rect = open;
        }
    }

    fn swim(&mut self, input: Input) {
        let t = self.tuning;
        self.velocity.y += t.swim_buoyancy * STEP;
        self.velocity = self.velocity * t.swim_drag;
        let toward = |v: f32, dir: i32| if dir != 0 { move_toward(v, dir as f32 * t.swim_speed, t.swim_accel * STEP) } else { v };
        self.velocity = Vec2::new(toward(self.velocity.x, input.move_x), toward(self.velocity.y, input.move_y));
    }

    fn walk<W: Collision>(&mut self, world: &W, move_x: i32, input: Input) {
        let t = self.tuning;
        if self.launch_frames <= t.launch_frames - t.launch_lock_frames {
            self.run(move_x);
        }
        let fast_fall = input.move_y > 0 && self.velocity.y >= t.max_fall;
        self.max_fall = move_toward(self.max_fall, if fast_fall { t.fast_max_fall } else { t.max_fall }, t.fast_max_accel * STEP);

        let wall = world.blocked(self.probe(self.facing_dir, t.wall_slide_reach));
        let climbing = input.climb_held && self.stamina > 0 && wall;
        if self.is_climbing && !climbing && !wall && self.velocity.y < 0.0 {
            self.velocity.x = self.facing_dir as f32 * t.climb_topout;
        }
        self.is_climbing = climbing;
        if climbing {
            self.stamina -= 1;
            self.velocity.y = input.move_y as f32 * t.climb_speed;
        } else if self.on_ladder {
            self.velocity.y = if input.move_y != 0 { input.move_y as f32 * t.ladder_speed } else { self.velocity.y.min(0.0) };
        } else if !self.on_ground {
            self.fall(world, move_x, input);
        }
    }

    fn run(&mut self, move_x: i32) {
        let t = self.tuning;
        let mut rate = if self.velocity.x.abs() > t.max_run && self.velocity.x.signum() as i32 == move_x { t.run_reduce } else { t.run_accel };
        if !self.on_ground {
            rate *= t.air_mult;
        }
        if self.on_ice {
            rate *= if move_x != 0 { t.ice_accel } else { t.ice_friction };
        }
        if self.launch_frames > 0 {
            rate *= t.launch_control;
        }
        self.velocity.x = move_toward(self.velocity.x, t.max_run * move_x as f32, rate * STEP);
    }

    fn fall<W: Collision>(&mut self, world: &W, move_x: i32, input: Input) {
        let t = self.tuning;
        let mut max = self.max_fall;
        let wall = self.probe(self.facing_dir, t.wall_slide_reach);
        self.is_sliding = move_x == self.facing_dir && input.move_y <= 0 && self.velocity.y >= 0.0 && self.wall_slide_frames > 0 && world.blocked(wall);
        if self.is_sliding && !world.slippery(wall) {
            max = t.max_fall + (t.wall_slide_start_max - t.max_fall) * (self.wall_slide_frames as f32 / t.wall_slide_frames as f32);
        }
        let scale = if input.jump_held && self.velocity.y.abs() < t.half_grav_threshold { 0.5 } else { 1.0 };
        self.velocity.y = move_toward(self.velocity.y, max, t.gravity * scale * STEP);
        self.is_gliding = input.glide_held && self.velocity.y > 0.0;
        if self.is_gliding {
            self.velocity.y = self.velocity.y.min(t.glide_max_fall);
        }
    }

    fn try_jump<W: Collision>(&mut self, world: &W, move_x: i32, jump_pressed: bool) -> Option<(Jump, Option<W::Surface>)> {
        let t = self.tuning;
        let buffered = self.since_jump_try.within(t.jump_buffer_frames);
        let wall = [1, -1].into_iter().find(|&dir| world.blocked(self.probe(dir, t.wall_jump_reach)));
        let grounded = self.since_ground.within(t.jump_grace_frames);
        let normal = Vec2::new(self.velocity.x + t.jump_h_boost * move_x as f32, t.jump_speed);
        if jump_pressed || buffered {
            if self.is_swimming() {
                self.start_jump(Vec2::new(self.velocity.x, t.jump_speed * t.swim_jump));
                return Some((Jump::Swim, None));
            }
            if self.on_ladder {
                self.start_jump(normal);
                return Some((Jump::Ladder, None));
            }
            if grounded {
                self.start_jump(normal);
                return Some((Jump::Ground, world.surface(self.body.rect.shifted(1, 1))));
            }
            if let Some(side) = wall {
                let surface = world.surface(self.probe(side, t.wall_jump_reach));
                let strength = if surface.as_ref().is_some_and(|s| s.slippery()) { t.ice_wall_jump } else { 1.0 };
                self.start_jump(Vec2::new(-t.wall_jump_h_speed * side as f32, t.jump_speed) * strength);
                self.facing_dir = -side;
                if move_x != 0 {
                    self.force_dir = -side;
                    self.force_frames = t.wall_jump_force_frames;
                }
                return Some((Jump::Wall { side }, surface));
            }
            if !buffered {
                self.since_jump_try.reset();
            }
        }
        if jump_pressed && wall.is_none() && !grounded && self.air_jumps > 0 {
            self.air_jumps -= 1;
            self.start_jump(normal);
            return Some((Jump::Air, None));
        }
        None
    }

    fn apply_movement<W: Collision>(&mut self, world: &W, events: &mut Vec<Event<W::Surface>>, impact: f32) {
        let t = self.tuning;
        let open = |rect: IRect| (!world.blocked(rect)).then_some(rect);
        let rising = self.velocity.y < 0.0;
        let falling = self.velocity.y > 0.0;
        let slip_past_corner = |rect: IRect| {
            if falling && world.one_way_below(rect.shifted(1, -1)) {
                return None;
            }
            open(rect).or_else(|| {
                rising
                    .then(|| {
                        (1..=t.corner_correction)
                            .flat_map(|offset| [offset, -offset])
                            .map(|offset| rect.shifted(0, offset))
                            .find(|nudged| !world.blocked(*nudged))
                    })
                    .flatten()
            })
        };
        if self.velocity.x != 0.0 && world.blocked(self.probe(self.velocity.x.signum() as i32, 1)) {
            self.velocity.x = 0.0;
        }
        if self.body.move_axis(0, self.velocity.x * STEP, &open) {
            self.velocity.x = 0.0;
        }
        let grounded = self.on_ground;
        if self.body.move_axis(1, self.velocity.y * STEP, slip_past_corner) {
            if impact < 0.0 {
                events.push(Event::Bonked { surface: world.surface(self.body.rect.shifted(1, -1)) });
            }
            self.velocity.y = 0.0;
        }
        self.on_ground = world.standable(self.body.rect);
        let below = || world.surface(self.body.rect.shifted(1, 1));
        if self.on_ground && !grounded {
            events.push(Event::Landed { speed: impact, surface: below() });
        }
        if !self.is_walking() {
            self.step_frames = 0;
        } else {
            if self.step_frames == 0 {
                events.push(Event::Stepped { surface: below() });
                self.step_frames = t.step_frames;
            }
            self.step_frames -= 1;
        }
    }

    fn probe(&self, dir: i32, reach: i32) -> IRect {
        self.body.rect.shifted(0, dir * reach)
    }

    fn start_jump(&mut self, velocity: Vec2) {
        self.velocity = velocity + self.lift_boost();
        self.lift = Vec2::ZERO;
        self.var_jump_speed = self.velocity.y;
        self.var_jump_frames = self.tuning.var_jump_frames;
        self.wall_slide_frames = self.tuning.wall_slide_frames;
        self.since_ground = Since::NEVER;
        self.since_jump_try = Since::NEVER;
        self.since_action.reset();
    }
}
