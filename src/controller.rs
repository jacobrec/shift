use raylib::prelude::*;

const SPEED_KEYS: [KeyboardKey; 8] = [
    KeyboardKey::KEY_ONE,
    KeyboardKey::KEY_TWO,
    KeyboardKey::KEY_THREE,
    KeyboardKey::KEY_FOUR,
    KeyboardKey::KEY_FIVE,
    KeyboardKey::KEY_SIX,
    KeyboardKey::KEY_SEVEN,
    KeyboardKey::KEY_EIGHT,
];

#[derive(Clone)]
pub struct Controller {
    pub jump_pressed: bool,
    pub jump_held: bool,
    pub up_pressed: bool,
    pub shift_pressed: bool,
    pub checkpoint_pressed: bool,
    pub speed_key: Option<u32>,
    pub input_dir: Vector2,
    pub raycast_direction: Vector2,
}

impl Controller {
    pub fn new() -> Self {
        Controller {
            jump_pressed: false,
            jump_held: false,
            up_pressed: false,
            shift_pressed: false,
            checkpoint_pressed: false,
            speed_key: None,
            input_dir: Vector2::zero(),
            raycast_direction: Vector2::zero(),
        }
    }

    pub fn update(&mut self, rl: &RaylibHandle) {
        self.jump_pressed |=
            rl.is_key_pressed(KeyboardKey::KEY_SPACE) || rl.is_key_pressed(KeyboardKey::KEY_Z);
        self.jump_held =
            rl.is_key_down(KeyboardKey::KEY_SPACE) || rl.is_key_down(KeyboardKey::KEY_Z);

        self.up_pressed |=
            rl.is_key_pressed(KeyboardKey::KEY_W) || rl.is_key_pressed(KeyboardKey::KEY_UP);
        self.shift_pressed |= rl.is_key_pressed(KeyboardKey::KEY_LEFT_SHIFT)
            || rl.is_key_pressed(KeyboardKey::KEY_RIGHT_SHIFT)
            || rl.is_key_pressed(KeyboardKey::KEY_X);

        self.checkpoint_pressed |= rl.is_key_pressed(KeyboardKey::KEY_C);
        if let Some(i) = SPEED_KEYS.iter().position(|&k| rl.is_key_pressed(k)) {
            self.speed_key = Some(i as u32 + 1);
        }

        self.input_dir = Vector2::new(0.0, 0.0);
        if rl.is_key_down(KeyboardKey::KEY_W) || rl.is_key_down(KeyboardKey::KEY_UP) {
            self.input_dir.y -= 1.0;
        }
        if rl.is_key_down(KeyboardKey::KEY_S) || rl.is_key_down(KeyboardKey::KEY_DOWN) {
            self.input_dir.y += 1.0;
        }
        if rl.is_key_down(KeyboardKey::KEY_A) || rl.is_key_down(KeyboardKey::KEY_LEFT) {
            self.input_dir.x = -1.0;
        }
        if rl.is_key_down(KeyboardKey::KEY_D) || rl.is_key_down(KeyboardKey::KEY_RIGHT) {
            self.input_dir.x = 1.0;
        }

        let mouse_pixel = rl.get_mouse_position();
        let screen_width = rl.get_screen_width() as f32;
        let screen_height = rl.get_screen_height() as f32;

        let screen_center_x = screen_width / 2.0;
        let screen_center_y = screen_height / 2.0;

        let dx = mouse_pixel.x - screen_center_x;
        let dy = mouse_pixel.y - screen_center_y;
        let distance = (dx * dx + dy * dy).sqrt();

        if distance > 0.0001 {
            self.raycast_direction = Vector2::new(dx / distance, dy / distance);
        } else {
            self.raycast_direction = Vector2::new(1.0, 0.0);
        }
    }

    pub fn end_step(&mut self) {
        self.jump_pressed = false;
        self.up_pressed = false;
        self.shift_pressed = false;
        self.checkpoint_pressed = false;
    }

    pub fn set_raycast_direction(&mut self, direction: Vector2) {
        self.raycast_direction = direction;
    }
}
