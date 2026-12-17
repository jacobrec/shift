use platformer::Input;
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

const PAD: i32 = 0;
const STICK_DEADZONE: f32 = 0.3;

#[derive(Clone)]
pub struct Controller {
    pub jump_pressed: bool,
    pub jump_held: bool,
    pub down_pressed: bool,
    pub shift_pressed: bool,
    pub checkpoint_pressed: bool,
    pub speed_key: Option<u32>,
    pub speed_step: i32,
    pad_dir: Vector2,
    pub pause_pressed: bool,
    pub confirm_pressed: bool,
    pub menu_step: i32,
    pub menu_side: i32,
    pub click: bool,
    pub mouse_down: bool,
    pub mouse: Vector2,
    pub input_dir: Vector2,
    pub raycast_direction: Vector2,
}

impl Controller {
    pub fn new() -> Self {
        Controller {
            jump_pressed: false,
            jump_held: false,
            down_pressed: false,
            shift_pressed: false,
            checkpoint_pressed: false,
            speed_key: None,
            speed_step: 0,
            pad_dir: Vector2::zero(),
            pause_pressed: false,
            confirm_pressed: false,
            menu_step: 0,
            menu_side: 0,
            click: false,
            mouse_down: false,
            mouse: Vector2::zero(),
            input_dir: Vector2::zero(),
            raycast_direction: Vector2::zero(),
        }
    }

    pub fn update(&mut self, rl: &RaylibHandle) {
        self.jump_pressed |=
            rl.is_key_pressed(KeyboardKey::KEY_SPACE) || rl.is_key_pressed(KeyboardKey::KEY_Z);
        self.jump_held =
            rl.is_key_down(KeyboardKey::KEY_SPACE) || rl.is_key_down(KeyboardKey::KEY_Z);

        self.down_pressed |=
            rl.is_key_pressed(KeyboardKey::KEY_S) || rl.is_key_pressed(KeyboardKey::KEY_DOWN);
        self.shift_pressed |= rl.is_key_pressed(KeyboardKey::KEY_LEFT_SHIFT)
            || rl.is_key_pressed(KeyboardKey::KEY_RIGHT_SHIFT)
            || rl.is_key_pressed(KeyboardKey::KEY_X);

        self.checkpoint_pressed |= rl.is_key_pressed(KeyboardKey::KEY_C);
        if let Some(i) = SPEED_KEYS.iter().position(|&k| rl.is_key_pressed(k)) {
            self.speed_key = Some(i as u32 + 1);
        }

        let pressed = |keys: &[KeyboardKey]| keys.iter().any(|&k| rl.is_key_pressed(k));
        self.pause_pressed = pressed(&[KeyboardKey::KEY_ESCAPE]);
        self.confirm_pressed = pressed(&[KeyboardKey::KEY_ENTER, KeyboardKey::KEY_SPACE, KeyboardKey::KEY_Z]);
        self.menu_step = pressed(&[KeyboardKey::KEY_DOWN, KeyboardKey::KEY_S]) as i32 - pressed(&[KeyboardKey::KEY_UP, KeyboardKey::KEY_W]) as i32;
        self.menu_side = pressed(&[KeyboardKey::KEY_RIGHT, KeyboardKey::KEY_D]) as i32 - pressed(&[KeyboardKey::KEY_LEFT, KeyboardKey::KEY_A]) as i32;
        self.click = rl.is_mouse_button_pressed(MouseButton::MOUSE_BUTTON_LEFT);
        self.mouse_down = rl.is_mouse_button_down(MouseButton::MOUSE_BUTTON_LEFT);
        self.mouse = rl.get_mouse_position();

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

        self.read_gamepad(rl);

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

    fn read_gamepad(&mut self, rl: &RaylibHandle) {
        use GamepadButton::*;
        if !rl.is_gamepad_available(PAD) {
            self.pad_dir = Vector2::zero();
            return;
        }
        let pressed = |b| rl.is_gamepad_button_pressed(PAD, b);
        let down = |b| rl.is_gamepad_button_down(PAD, b);
        let stick = |a| {
            let v = rl.get_gamepad_axis_movement(PAD, a);
            ((v > STICK_DEADZONE) as i32 - (v < -STICK_DEADZONE) as i32) as f32
        };
        let dir = Vector2::new(stick(GamepadAxis::GAMEPAD_AXIS_LEFT_X), stick(GamepadAxis::GAMEPAD_AXIS_LEFT_Y));
        let edge = |now: f32, was: f32| if now != was { now as i32 } else { 0 };
        let (side, step) = (edge(dir.x, self.pad_dir.x), edge(dir.y, self.pad_dir.y));
        self.pad_dir = dir;

        if dir.x != 0.0 {
            self.input_dir.x = dir.x;
        }
        self.input_dir.y = (self.input_dir.y + dir.y).clamp(-1.0, 1.0);
        self.down_pressed |= step < 0;
        self.menu_step = (self.menu_step + step).clamp(-1, 1);
        self.menu_side = (self.menu_side + side).clamp(-1, 1);

        let jump = [GAMEPAD_BUTTON_RIGHT_FACE_RIGHT, GAMEPAD_BUTTON_RIGHT_FACE_DOWN];
        self.jump_pressed |= jump.iter().any(|b| pressed(*b));
        self.jump_held |= jump.iter().any(|b| down(*b));
        self.confirm_pressed |= jump.iter().any(|b| pressed(*b));
        let season = [GAMEPAD_BUTTON_RIGHT_FACE_UP, GAMEPAD_BUTTON_RIGHT_FACE_LEFT, GAMEPAD_BUTTON_LEFT_TRIGGER_1, GAMEPAD_BUTTON_RIGHT_TRIGGER_1];
        self.shift_pressed |= season.iter().any(|b| pressed(*b));
        self.checkpoint_pressed |= pressed(GAMEPAD_BUTTON_LEFT_FACE_DOWN);
        self.pause_pressed |= pressed(GAMEPAD_BUTTON_MIDDLE_RIGHT);
        self.speed_step = pressed(GAMEPAD_BUTTON_LEFT_FACE_RIGHT) as i32 - pressed(GAMEPAD_BUTTON_LEFT_FACE_LEFT) as i32;
    }

    pub fn input(&self) -> Input {
        Input {
            move_x: self.input_dir.x as i32,
            move_y: self.input_dir.y as i32,
            jump_pressed: self.jump_pressed,
            jump_held: self.jump_held,
            ..Input::default()
        }
    }

    pub fn end_step(&mut self) {
        self.jump_pressed = false;
        self.down_pressed = false;
        self.shift_pressed = false;
        self.checkpoint_pressed = false;
    }

    pub fn set_raycast_direction(&mut self, direction: Vector2) {
        self.raycast_direction = direction;
    }
}
