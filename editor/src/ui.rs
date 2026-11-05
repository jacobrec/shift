use level_format::Season;
use raylib::prelude::*;
use std::ffi::CString;

pub const FONT: i32 = 12;

pub const AMBER: Color = Color::new(232, 160, 40, 255);
pub const WINTER_BLUE: Color = Color::new(80, 140, 235, 255);
pub const TEXT: Color = Color::new(40, 40, 40, 255);
pub const TEXT_DIM: Color = Color::new(130, 130, 130, 255);
pub const PANEL_BG: Color = Color::new(236, 236, 236, 255);
pub const RED: Color = Color::new(200, 40, 40, 255);

pub fn season_label(season: Season) -> &'static str {
    match season {
        Season::Summer => "Summer",
        Season::Winter => "Winter",
    }
}

pub fn sky(season: Season) -> Color {
    match season {
        Season::Summer => Color::new(135, 206, 235, 255),
        Season::Winter => Color::new(170, 190, 215, 255),
    }
}

pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rectangle {
    Rectangle::new(x, y, w, h)
}

pub fn contains(r: Rectangle, p: Vector2) -> bool {
    p.x >= r.x && p.y >= r.y && p.x < r.x + r.width && p.y < r.y + r.height
}

fn cstr(s: &str) -> CString {
    CString::new(s.replace('\0', " ")).unwrap_or_default()
}

pub fn text_width(s: &str, size: i32) -> i32 {
    unsafe { raylib::ffi::MeasureText(cstr(s).as_ptr(), size) }
}

pub fn clip(r: Rectangle) {
    unsafe { raylib::ffi::BeginScissorMode(r.x as i32, r.y as i32, r.width as i32, r.height as i32) }
}

pub fn unclip() {
    unsafe { raylib::ffi::EndScissorMode() }
}

pub fn text<D: RaylibDraw>(d: &mut D, s: &str, x: f32, y: f32, color: Color) {
    d.draw_text(&s.replace('\0', " "), x as i32, y as i32, FONT, color);
}

pub fn fit_text(s: &str, max_w: f32) -> String {
    if text_width(s, FONT) as f32 <= max_w {
        return s.to_owned();
    }
    let mut out: String = s.to_owned();
    while !out.is_empty() && text_width(&format!("{out}.."), FONT) as f32 > max_w {
        out.pop();
    }
    format!("{out}..")
}

#[derive(Clone, Default)]
pub struct Input {
    pub mouse: Vector2,
    pub delta: Vector2,
    pub wheel: f32,
    pub l_press: bool,
    pub l_down: bool,
    pub r_press: bool,
    pub r_down: bool,
    pub m_press: bool,
    pub m_down: bool,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub space_down: bool,
    pub keys: Vec<KeyboardKey>,
    pub chars: Vec<char>,
    pub backspace: bool,
    pub delete: bool,
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub home: bool,
    pub end: bool,
    pub enter: bool,
    pub esc: bool,
    pub tab: bool,
    pub arrows: Vector2,
    pub time: f64,
    pub dt: f32,
}

impl Input {
    pub fn poll(rl: &mut RaylibHandle) -> Input {
        use KeyboardKey::*;
        let mut keys = Vec::new();
        while let Some(k) = rl.get_key_pressed() {
            keys.push(k);
        }
        let mut chars = Vec::new();
        while let Some(c) = rl.get_char_pressed() {
            chars.push(c);
        }
        let rep = |rl: &RaylibHandle, k: KeyboardKey| rl.is_key_pressed(k) || rl.is_key_pressed_repeat(k);
        let down = |rl: &RaylibHandle, k: KeyboardKey| rl.is_key_down(k);
        let axis = |rl: &RaylibHandle, neg: KeyboardKey, pos: KeyboardKey| down(rl, pos) as i32 as f32 - down(rl, neg) as i32 as f32;
        let arrows = Vector2::new(axis(rl, KEY_LEFT, KEY_RIGHT), axis(rl, KEY_UP, KEY_DOWN));
        use MouseButton::*;
        Input {
            mouse: rl.get_mouse_position(),
            delta: rl.get_mouse_delta(),
            wheel: rl.get_mouse_wheel_move(),
            l_press: rl.is_mouse_button_pressed(MOUSE_BUTTON_LEFT),
            l_down: rl.is_mouse_button_down(MOUSE_BUTTON_LEFT),
            r_press: rl.is_mouse_button_pressed(MOUSE_BUTTON_RIGHT),
            r_down: rl.is_mouse_button_down(MOUSE_BUTTON_RIGHT),
            m_press: rl.is_mouse_button_pressed(MOUSE_BUTTON_MIDDLE),
            m_down: rl.is_mouse_button_down(MOUSE_BUTTON_MIDDLE),
            ctrl: down(rl, KEY_LEFT_CONTROL)
                || down(rl, KEY_RIGHT_CONTROL)
                || down(rl, KEY_LEFT_SUPER)
                || down(rl, KEY_RIGHT_SUPER),
            shift: down(rl, KEY_LEFT_SHIFT) || down(rl, KEY_RIGHT_SHIFT),
            alt: down(rl, KEY_LEFT_ALT) || down(rl, KEY_RIGHT_ALT),
            space_down: down(rl, KEY_SPACE),
            keys,
            chars,
            backspace: rep(rl, KEY_BACKSPACE),
            delete: rep(rl, KEY_DELETE),
            left: rep(rl, KEY_LEFT),
            right: rep(rl, KEY_RIGHT),
            up: rep(rl, KEY_UP),
            down: rep(rl, KEY_DOWN),
            home: rl.is_key_pressed(KEY_HOME),
            end: rl.is_key_pressed(KEY_END),
            enter: rl.is_key_pressed(KEY_ENTER) || rl.is_key_pressed(KEY_KP_ENTER),
            esc: rl.is_key_pressed(KEY_ESCAPE),
            tab: rl.is_key_pressed(KEY_TAB),
            arrows,
            time: rl.get_time(),
            dt: rl.get_frame_time(),
        }
    }

    pub fn pressed(&self, k: KeyboardKey) -> bool {
        self.keys.contains(&k)
    }
}

pub enum TextEvent {
    None,
    Changed(String),
    Committed(String),
    Cancelled,
}

struct OpenDropdown {
    id: u32,
    popup: Rectangle,
    items: Vec<String>,
    selected: Option<usize>,
    scroll: usize,
}

const ROW_H: f32 = 20.0;
const MAX_ROWS: usize = 12;

pub struct Ui {
    pub inp: Input,
    pub locked: bool,
    pub in_dialog: bool,
    pub focus: Option<u32>,
    buf: String,
    caret: usize,
    pending_commit: Option<(u32, String)>,
    dropdown: Option<OpenDropdown>,
    dropdown_pick: Option<(u32, usize)>,
    tip_now: Option<(Rectangle, String)>,
    tip_prev: Option<Rectangle>,
    tip_since: f64,
}

impl Ui {
    pub fn new() -> Self {
        Ui {
            inp: Input { mouse: Vector2::new(-1.0, -1.0), dt: 0.016, ..Input::default() },
            locked: false,
            in_dialog: false,
            focus: None,
            buf: String::new(),
            caret: 0,
            pending_commit: None,
            dropdown: None,
            dropdown_pick: None,
            tip_now: None,
            tip_prev: None,
            tip_since: 0.0,
        }
    }

    pub fn begin_frame(&mut self, rl: &mut RaylibHandle) {
        self.inp = Input::poll(rl);
        self.tip_now = None;
    }

    pub fn active(&self) -> bool {
        self.in_dialog || (!self.locked && self.dropdown.is_none())
    }

    pub fn hover(&self, r: Rectangle) -> bool {
        self.active() && contains(r, self.inp.mouse)
    }

    pub fn popup_open(&self) -> bool {
        self.dropdown.is_some()
    }

    pub fn text_focused(&self) -> bool {
        self.focus.is_some()
    }

    pub fn blur(&mut self) {
        self.focus = None;
        self.pending_commit = None;
    }

    pub fn close_popup(&mut self) {
        self.dropdown = None;
    }

    pub fn focus_field(&mut self, id: u32, value: &str) {
        if let Some(old) = self.focus {
            if old != id {
                self.pending_commit = Some((old, std::mem::take(&mut self.buf)));
            }
        }
        self.focus = Some(id);
        self.buf = value.to_owned();
        self.caret = self.buf.len();
    }

    pub fn tip(&mut self, r: Rectangle, s: &str) {
        if self.hover(r) {
            self.tip_now = Some((r, s.to_owned()));
        }
    }

    fn gui<D: RaylibDrawGui, R>(&self, d: &mut D, enabled: bool, f: impl FnOnce(&mut D) -> R) -> R {
        let locked = enabled && !self.active();
        if !enabled {
            d.gui_disable();
        } else if locked {
            d.gui_lock();
        }
        let r = f(d);
        if !enabled {
            d.gui_enable();
        } else if locked {
            d.gui_unlock();
        }
        r
    }

    pub fn button<D: RaylibDraw>(&mut self, d: &mut D, r: Rectangle, label: &str, enabled: bool) -> bool {
        let clicked = self.gui(d, enabled, |d| d.gui_button(r, label));
        clicked && enabled && self.active()
    }

    pub fn toggle<D: RaylibDraw>(&mut self, d: &mut D, r: Rectangle, label: &str, on: bool, enabled: bool) -> bool {
        let mut v = on;
        self.gui(d, enabled, |d| d.gui_toggle(r, label, &mut v));
        enabled && self.active() && v != on
    }

    pub fn choice<D: RaylibDraw>(&mut self, d: &mut D, items: &[(Rectangle, &str)], cur: usize, enabled: bool) -> Option<usize> {
        let mut picked = None;
        for (i, (r, label)) in items.iter().enumerate() {
            if self.toggle(d, *r, label, i == cur, enabled) && i != cur {
                picked = Some(i);
            }
        }
        picked
    }

    pub fn check<D: RaylibDraw>(&mut self, d: &mut D, r: Rectangle, label: &str, on: bool, enabled: bool) -> bool {
        let mut v = on;
        self.gui(d, enabled, |d| d.gui_check_box(r, label, &mut v));
        enabled && self.active() && v != on
    }

    pub fn text_field<D: RaylibDraw>(
        &mut self,
        d: &mut D,
        id: u32,
        r: Rectangle,
        value: &str,
        invalid: bool,
        enabled: bool,
    ) -> TextEvent {
        let mut ev = TextEvent::None;
        let ascii_value: String;
        let value = if value.is_ascii() {
            value
        } else {
            ascii_value = value.chars().map(|c| if c.is_ascii() { c } else { '?' }).collect();
            &ascii_value
        };
        if matches!(&self.pending_commit, Some((pid, _)) if *pid == id) {
            if let Some((_, s)) = self.pending_commit.take() {
                ev = TextEvent::Committed(s);
            }
        }
        let hover = self.hover(r);
        if enabled && hover && self.inp.l_press && self.focus != Some(id) {
            self.focus_field(id, value);
        } else if self.focus == Some(id) && self.inp.l_press && !hover && self.active() {
            self.focus = None;
            ev = TextEvent::Committed(std::mem::take(&mut self.buf));
        }
        let focused = self.focus == Some(id) && enabled;
        if focused {
            let inp = self.inp.clone();
            let mut changed = false;
            for c in &inp.chars {
                if (' '..='~').contains(c) && self.buf.len() < 64 {
                    self.buf.insert(self.caret, *c);
                    self.caret += 1;
                    changed = true;
                }
            }
            if inp.backspace && self.caret > 0 {
                self.caret -= 1;
                self.buf.remove(self.caret);
                changed = true;
            }
            if inp.delete && self.caret < self.buf.len() {
                self.buf.remove(self.caret);
                changed = true;
            }
            if inp.left && self.caret > 0 {
                self.caret -= 1;
            }
            if inp.right && self.caret < self.buf.len() {
                self.caret += 1;
            }
            if inp.home {
                self.caret = 0;
            }
            if inp.end {
                self.caret = self.buf.len();
            }
            if changed {
                ev = TextEvent::Changed(self.buf.clone());
            }
            if inp.enter {
                self.focus = None;
                ev = TextEvent::Committed(std::mem::take(&mut self.buf));
            } else if inp.esc {
                self.focus = None;
                self.buf.clear();
                ev = TextEvent::Cancelled;
            }
        }
        let still = self.focus == Some(id) && enabled;
        let bg = if !enabled {
            Color::new(225, 225, 225, 255)
        } else if invalid {
            Color::new(255, 205, 205, 255)
        } else {
            Color::WHITE
        };
        d.draw_rectangle_rec(r, bg);
        let border = if still {
            Color::new(40, 110, 220, 255)
        } else if invalid {
            RED
        } else {
            Color::new(140, 140, 140, 255)
        };
        d.draw_rectangle_lines_ex(r, if still { 2.0 } else { 1.0 }, border);
        let shown: &str = if still { &self.buf } else { value };
        let max_w = r.width - 8.0;
        let caret = if still { self.caret.min(shown.len()) } else { shown.len() };
        let mut start = 0;
        while start < caret && text_width(&shown[start..caret], FONT) as f32 > max_w - 2.0 {
            start += 1;
        }
        clip(rect(r.x + 1.0, r.y, r.width - 2.0, r.height));
        let ty = r.y + (r.height - FONT as f32) / 2.0;
        text(d, &shown[start..], r.x + 4.0, ty, if enabled { TEXT } else { TEXT_DIM });
        if still && ((self.inp.time * 2.0) as i64) % 2 == 0 {
            let cx = r.x + 4.0 + text_width(&shown[start..caret], FONT) as f32;
            d.draw_rectangle(cx as i32, (r.y + 4.0) as i32, 1, (r.height - 8.0) as i32, TEXT);
        }
        unclip();
        ev
    }

    pub fn dropdown<D: RaylibDraw>(
        &mut self,
        d: &mut D,
        id: u32,
        r: Rectangle,
        items: &[String],
        selected: Option<usize>,
        placeholder: &str,
        enabled: bool,
    ) -> Option<usize> {
        let mut result = None;
        if matches!(self.dropdown_pick, Some((pid, _)) if pid == id) {
            result = self.dropdown_pick.take().map(|(_, i)| i);
        }
        let cur = selected.and_then(|i| items.get(i)).map(String::as_str).unwrap_or(placeholder);
        let label = fit_text(cur, r.width - 22.0);
        let is_open = matches!(&self.dropdown, Some(o) if o.id == id);
        let clicked = self.gui(d, enabled, |d| d.gui_button(r, &label));
        let ax = r.x + r.width - 12.0;
        let ay = r.y + r.height / 2.0;
        let c = if enabled { TEXT } else { TEXT_DIM };
        d.draw_triangle(Vector2::new(ax - 4.0, ay - 2.0), Vector2::new(ax, ay + 3.0), Vector2::new(ax + 4.0, ay - 2.0), c);
        if clicked && enabled && self.active() && !is_open {
            let rows = items.len().min(MAX_ROWS) as f32;
            let h = rows * ROW_H + 2.0;
            let below = r.y + r.height + 1.0;
            let y = if below + h > 896.0 { (r.y - h - 1.0).max(0.0) } else { below };
            self.dropdown = Some(OpenDropdown {
                id,
                popup: rect(r.x, y, r.width.max(140.0), h),
                items: items.to_vec(),
                selected,
                scroll: selected.map_or(0, |s| s.saturating_sub(MAX_ROWS - 1)).min(items.len().saturating_sub(MAX_ROWS)),
            });
        }
        result
    }

    pub fn end_frame<D: RaylibDraw>(&mut self, d: &mut D) {
        let inp = self.inp.clone();
        if let Some(open) = &mut self.dropdown {
            let mut close = inp.esc;
            let mut pick = None;
            let inside = contains(open.popup, inp.mouse);
            if inside && inp.wheel != 0.0 {
                let max = open.items.len().saturating_sub(MAX_ROWS);
                open.scroll = if inp.wheel > 0.0 { open.scroll.saturating_sub(1) } else { (open.scroll + 1).min(max) };
            }
            d.draw_rectangle_rec(open.popup, Color::new(250, 250, 250, 255));
            d.draw_rectangle_lines_ex(open.popup, 1.0, Color::new(60, 60, 60, 255));
            let end = (open.scroll + MAX_ROWS).min(open.items.len());
            for (row, i) in (open.scroll..end).enumerate() {
                let rr = rect(open.popup.x + 1.0, open.popup.y + 1.0 + row as f32 * ROW_H, open.popup.width - 2.0, ROW_H);
                let hot = contains(rr, inp.mouse);
                if hot {
                    d.draw_rectangle_rec(rr, Color::new(190, 215, 250, 255));
                } else if open.selected == Some(i) {
                    d.draw_rectangle_rec(rr, Color::new(225, 235, 250, 255));
                }
                text(d, &fit_text(&open.items[i], rr.width - 10.0), rr.x + 5.0, rr.y + 4.0, TEXT);
                if hot && inp.l_press {
                    pick = Some(i);
                }
            }
            if inp.l_press && pick.is_none() && !inside {
                close = true;
            }
            let id = open.id;
            if let Some(i) = pick {
                self.dropdown_pick = Some((id, i));
                self.dropdown = None;
            } else if close {
                self.dropdown = None;
            }
        }
        match &self.tip_now {
            Some((r, s)) if self.dropdown.is_none() => {
                let same = self.tip_prev.is_some_and(|p| p.x == r.x && p.y == r.y && p.width == r.width);
                if !same {
                    self.tip_since = inp.time;
                    self.tip_prev = Some(*r);
                } else if inp.time - self.tip_since > 0.5 {
                    let w = text_width(s, FONT) as f32 + 10.0;
                    let x = (inp.mouse.x + 12.0).min(1600.0 - w - 2.0);
                    let y = (inp.mouse.y + 18.0).min(900.0 - 22.0);
                    d.draw_rectangle(x as i32, y as i32, w as i32, 20, Color::new(255, 252, 215, 255));
                    d.draw_rectangle_lines(x as i32, y as i32, w as i32, 20, Color::new(80, 80, 80, 255));
                    text(d, s, x + 5.0, y + 4.0, TEXT);
                }
            }
            _ => self.tip_prev = None,
        }
    }
}
