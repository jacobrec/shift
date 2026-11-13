use crate::controller::Controller;
use crate::terrain::Terrain;
use raylib::prelude::*;

pub const ACCEL: f32 = 50.0;
pub const SPEED: f32 = 10.0;
pub const MIN_SPEED: f32 = 2.0;
pub const JUMP_VELOCITY: f32 = -14.0;
pub const TERMINAL_VELOCITY: f32 = 35.0;
pub const GRAVITY: f32 = 40.625;
pub const JUMP_GRAVITY_REDUCTION: f32 = 0.85;
pub const JUMP_RELEASE_REDUCTION: f32 = 0.1;
pub const JUMP_COYOTE_TIME: f32 = 0.20;
pub const JUMP_BUFFER_TIME: f32 = 0.1;
pub const WALLJUMP_EFFECT_STRENGTH: f32 = 0.15;
pub const WALLJUMP_EFFECT_TIME: f32 = 0.4;
pub const WALLJUMP_LOCK_TIME: f32 = 0.1;
pub const WALLJUMP_X_RELATIVE_STRENGTH: f32 = 1.0;
pub const WALLSLIDE_FRICTION: f32 = 0.85;
pub const ACTION_COOLDOWN: f32 = 0.075;
pub const CORNER_CORRECTION_AMOUNT: i32 = 5;
pub const WALLJUMP_DETECT_DISTANCE: f32 = 0.125;

pub const ICE_WALLSLIDE_FRICTION: f32 = 0.999;
pub const ICE_WALLJUMP_REDUCTION: f32 = 0.2;
pub const ICE_ACCEL_FACTOR: f32 = 0.2;
pub const ICE_FRICTION_FACTOR: f32 = 0.03;

pub const BASE_HEIGHT: f32 = 2.0;
pub const BASE_WIDTH: f32 = 1.75;

pub const MAX_AIR_JUMPS: i32 = 1;

#[derive(Clone)]
pub struct Player {
    pub position: Vector2,
    pub velocity: Vector2,
    pub height: f32,
    pub width: f32,
    pub facing_dir: i32,

    pub on_ground: bool,
    pub is_jumping: bool,
    pub is_sliding: bool,
    pub just_landed: bool,

    pub last_on_ground: f32,
    pub try_jumped_at: f32,
    pub wall_jumped_at: f32,
    pub last_action_at: f32,
    pub time: f32,

    pub air_jumps: i32,
    pub air_jumped: bool,
    pub jumped: bool,
    pub on_ice: bool,
    pub has_move_input: bool,
    pub idle_time: f32,

    pub gravity_reduction: f32,

    pub landing_speed: Vector2,
    pub last_velocity: Vector2,
}

impl Player {
    pub fn new(x: f32, y: f32) -> Self {
        Player {
            position: Vector2::new(x, y),
            velocity: Vector2::zero(),
            height: BASE_HEIGHT,
            width: BASE_WIDTH,
            facing_dir: -1,

            on_ground: false,
            is_jumping: false,
            is_sliding: false,
            just_landed: false,

            last_on_ground: -999.0,
            try_jumped_at: -999.0,
            wall_jumped_at: -999.0,
            last_action_at: -999.0,
            time: 0.0,

            air_jumps: 0,
            air_jumped: false,
            jumped: false,
            on_ice: false,
            has_move_input: false,
            idle_time: 0.0,

            gravity_reduction: 1.0,
            landing_speed: Vector2::zero(),
            last_velocity: Vector2::zero(),
        }
    }

    pub fn launch(&mut self, velocity: Vector2) {
        self.velocity = velocity;
        self.on_ground = false;
        self.is_jumping = false;
        self.air_jumps = MAX_AIR_JUMPS;
        self.wall_jumped_at = self.time;
        self.last_action_at = self.time;
    }

    pub fn update(&mut self, dt: f32, terrain: &Terrain, controller: &Controller) {
        let jump_pressed = controller.jump_pressed;
        let jump_held = controller.jump_held;
        let input_dir = controller.input_dir;

        self.time += dt;
        self.air_jumped = false;
        self.jumped = false;

        self.height = BASE_HEIGHT;
        self.width = BASE_WIDTH;

        if !self.on_ground {
            self.velocity.y += GRAVITY * self.gravity_reduction * dt;
            self.landing_speed = self.velocity;
        }
        self.velocity.y = self.velocity.y.clamp(-TERMINAL_VELOCITY, TERMINAL_VELOCITY);

        let on_wall = self.check_wall(terrain);
        self.is_sliding = false;
        if on_wall && self.velocity.y > 0.0 {
            self.is_sliding = true;
            let friction = if self.check_wall_slippery(terrain) { ICE_WALLSLIDE_FRICTION } else { WALLSLIDE_FRICTION };
            self.velocity.y *= friction;
        }

        if jump_pressed || self.within_grace(self.try_jumped_at, JUMP_BUFFER_TIME) {
            if self.on_ground
                || (self.within_grace(self.last_on_ground, JUMP_COYOTE_TIME)
                    && !self.within_grace(self.last_action_at, ACTION_COOLDOWN))
            {
                self.jump(1.0);
            } else if on_wall && !self.within_grace(self.last_action_at, ACTION_COOLDOWN) {
                self.last_action_at = self.time;
                let strength = if self.check_wall_slippery(terrain) { ICE_WALLJUMP_REDUCTION } else { 1.0 };
                self.velocity.y = JUMP_VELOCITY * strength;
                self.velocity.x =
                    JUMP_VELOCITY * self.facing_dir as f32 * WALLJUMP_X_RELATIVE_STRENGTH * strength;
                self.facing_dir *= -1;
                self.try_jumped_at = 0.0;
                self.wall_jumped_at = self.time;
                self.is_jumping = true;
                self.jumped = true;
            } else if !self.within_grace(self.try_jumped_at, JUMP_BUFFER_TIME) {
                self.try_jumped_at = self.time;
            }
        }

        let truly_in_air = !self.on_ground
            && !self.within_grace(self.last_on_ground, JUMP_COYOTE_TIME)
            && !on_wall;

        if jump_pressed
            && truly_in_air
            && self.air_jumps > 0
            && !self.within_grace(self.last_action_at, ACTION_COOLDOWN)
        {
            self.air_jumps -= 1;
            self.air_jumped = true;
            self.jump(1.0);
        }

        if !jump_held || self.velocity.y > 0.0 {
            if self.velocity.y < 0.0 && self.is_jumping {
                self.velocity.y *= JUMP_RELEASE_REDUCTION;
                self.is_jumping = false;
            }
            self.gravity_reduction = 1.50;
        }

        self.just_landed = false;
        if self.on_ground {
            if !self.within_grace(self.last_action_at, ACTION_COOLDOWN) {
                self.air_jumps = MAX_AIR_JUMPS;
            }
            self.last_on_ground = self.time;
            if !self.just_landed && self.is_jumping {
                self.just_landed = true;
            }
            self.is_jumping = false;
        }

        let mut speed = ACCEL * dt;
        if self.within_grace(self.wall_jumped_at, WALLJUMP_EFFECT_TIME) {
            speed *= WALLJUMP_EFFECT_STRENGTH;
        }

        let on_ice = self.on_ground
            && terrain.slippery_below(self.position.x, self.position.y, self.width, self.height);
        self.on_ice = on_ice;
        self.has_move_input = input_dir.x != 0.0;
        let idle = self.on_ground && !self.has_move_input && self.velocity.x == 0.0;
        self.idle_time = if idle { self.idle_time + dt } else { 0.0 };

        if !self.within_grace(self.wall_jumped_at, WALLJUMP_LOCK_TIME) {
            if input_dir.x != 0.0 {
                let accel = if on_ice { speed * ICE_ACCEL_FACTOR } else { speed };
                self.velocity.x = Self::move_toward(self.velocity.x, input_dir.x * SPEED, accel);
                if !on_ice
                    && self.velocity.x.abs() < MIN_SPEED
                    && self.velocity.x.signum() == input_dir.x.signum()
                {
                    self.velocity.x = self.velocity.x.signum() * MIN_SPEED;
                }
                self.facing_dir = input_dir.x.signum() as i32;
            } else {
                let friction = if on_ice { speed * ICE_FRICTION_FACTOR } else { speed };
                self.velocity.x = Self::move_toward(self.velocity.x, 0.0, friction);
            }
        }
        self.apply_movement_and_collision(dt, terrain);
        self.last_velocity = self.velocity;
    }

    fn apply_movement_and_collision(&mut self, dt: f32, terrain: &Terrain) {
        let buffer = 0.125;
        let little_buffer = 0.0001;
        let double_buffer = buffer * 2.0;
        let step_size = 1.0 / 8.0;

        let target_x = self.position.x + self.velocity.x * dt;
        let mut dx = self.position.x;
        let mut ox;
        while dx != target_x {
            ox = dx;
            dx = Self::move_toward(dx, target_x, step_size);
            if let Some((tx, _, tw, _)) = terrain.collides_with_solid_terrain(
                dx,
                self.position.y + buffer,
                self.width,
                self.height - double_buffer,
            ) {
                if target_x > self.position.x {
                    dx = tx - self.width;
                } else {
                    dx = tx + tw;
                }
                if let Some(_) = terrain.collides_with_solid_terrain(
                    dx + little_buffer,
                    self.position.y + buffer,
                    self.width - little_buffer * 2.0,
                    self.height - double_buffer,
                ) {
                    dx = ox;
                }
                self.velocity.x = 0.0;
                break;
            }
        }
        self.position.x = dx;

        let target_y = self.position.y + self.velocity.y * dt;
        let mut dy = self.position.y;
        let mut oy;
        while dy != target_y {
            oy = dy;
            dy = Self::move_toward(dy, target_y, step_size);
            if let Some((_, ty, _, th)) = terrain.collides_with_solid_terrain(
                self.position.x + buffer,
                dy,
                self.width - double_buffer,
                self.height,
            ) {
                if target_y > self.position.y {
                    self.on_ground = true;
                    dy = ty - self.height;
                } else {
                    dy = ty + th;
                }
                if let Some(_) = terrain.collides_with_solid_terrain(
                    dx + buffer,
                    dy + little_buffer,
                    self.width - double_buffer,
                    self.height - little_buffer * 2.0,
                ) {
                    dy = oy;
                }
                self.velocity.y = 0.0;
                break;
            }
        }
        self.position.y = dy;

        if self.on_ground {
            if let None = terrain.collides_with_solid_terrain(
                self.position.x + buffer,
                self.position.y + step_size,
                self.width - double_buffer,
                self.height,
            ) {
                self.on_ground = false
            }
        }

        self.apply_corner_correction(terrain);
    }

    fn apply_corner_correction(&mut self, _terrain: &Terrain) {
        let do_cc = false;
        if self.velocity.y >= 0.0 && do_cc {
            for _i in 0..CORNER_CORRECTION_AMOUNT {
            }
            return;
        }
    }

    fn check_wall(&self, terrain: &Terrain) -> bool {
        let buffer = WALLJUMP_DETECT_DISTANCE;
        let y_buf = 0.0001;
        terrain
            .collides_with_solid_terrain(
                self.position.x + buffer * self.facing_dir as f32,
                self.position.y - y_buf,
                self.width,
                self.height - 2.0 * y_buf,
            )
            .is_some()
    }

    fn check_wall_slippery(&self, terrain: &Terrain) -> bool {
        let buffer = WALLJUMP_DETECT_DISTANCE;
        let y_buf = 0.0001;
        terrain.overlaps_slippery(
            self.position.x + buffer * self.facing_dir as f32,
            self.position.y - y_buf,
            self.width,
            self.height - 2.0 * y_buf,
        )
    }

    fn jump(&mut self, strength_mod: f32) {
        self.last_action_at = self.time;
        self.velocity.y = JUMP_VELOCITY * strength_mod;
        self.gravity_reduction = JUMP_GRAVITY_REDUCTION;
        self.try_jumped_at = 0.0;
        self.is_jumping = true;
        self.jumped = true;
    }

    pub fn air_time(&self) -> f32 {
        self.time - self.last_on_ground.max(self.last_action_at)
    }

    pub fn within_grace(&self, time: f32, period: f32) -> bool {
        time + period > self.time
    }

    fn move_toward(current: f32, target: f32, max_delta: f32) -> f32 {
        if (target - current).abs() <= max_delta {
            target
        } else {
            current + max_delta * (target - current).signum()
        }
    }
}
