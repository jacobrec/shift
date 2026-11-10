use super::actions::{self, ActionId};
use super::ops::{self, LayerSel};
use super::room_ops;
use super::ui::{self, rect, text, TextEvent, AMBER, RED, TEXT, TEXT_DIM};
use super::*;
use level_format::validate_room;

#[derive(Clone)]
pub enum Dialog {
    Help,
    RoomPicker { search: String, sel: usize, rooms: Vec<RoomRow> },
    NewRoom { id: String, w: String, h: String, error: Option<String>, first: bool, link: Option<(String, String)>, do_link: bool },
    Rename { new: String, error: Option<String>, first: bool },
    Resize { w: String, h: String, ax: i32, ay: i32, error: Option<String>, first: bool },
    DeleteRoom,
    Unsaved { quit: bool },
    Convert { sel: LayerSel, keep: Season, loss: usize },
}

#[derive(Clone)]
pub struct RoomRow {
    pub id: String,
    pub w: i32,
    pub h: i32,
    pub issues: usize,
}

impl Dialog {
    pub fn new_room_for(size: (i32, i32), link: Option<(String, String)>) -> Dialog {
        let do_link = link.is_some();
        Dialog::NewRoom { id: String::new(), w: size.0.to_string(), h: size.1.to_string(), error: None, first: true, link, do_link }
    }

    pub fn rename(current: &str) -> Dialog {
        Dialog::Rename { new: current.to_owned(), error: None, first: true }
    }

    pub fn resize(w: i32, h: i32) -> Dialog {
        Dialog::Resize { w: w.to_string(), h: h.to_string(), ax: 0, ay: 0, error: None, first: true }
    }

    pub fn room_picker(env: &Env) -> Dialog {
        let rooms = env
            .ws
            .level
            .rooms
            .iter()
            .map(|(id, r)| RoomRow {
                id: id.clone(),
                w: r.width,
                h: r.height,
                issues: validate_room(&env.ws.level, id, &env.ws.tilesets, &env.ws.overrides).len(),
            })
            .collect();
        Dialog::RoomPicker { search: String::new(), sel: 0, rooms }
    }
}

const F_ID: u32 = 3001;
const F_W: u32 = 3002;
const F_H: u32 = 3003;
const F_SEARCH: u32 = 3004;
const F_RENAME: u32 = 3101;
const F_RW: u32 = 3102;
const F_RH: u32 = 3103;


impl Editor {
    pub(super) fn draw_dialog(&mut self, d: &mut RaylibDrawHandle, env: &mut Env) -> Outcome {
        let Some(mut dlg) = self.dialog.take() else { return Outcome::Stay };
        d.draw_rectangle(0, 0, 1600, 900, Color::new(0, 0, 0, 120));
        self.ui.in_dialog = true;
        if self.dialog_fresh {
            self.dialog_fresh = false;
            let i = &mut self.ui.inp;
            i.keys.clear();
            i.chars.clear();
            i.enter = false;
            i.esc = false;
            i.tab = false;
        }
        let inp = self.ui.inp.clone();
        let mut outcome = Outcome::Stay;
        let keep_open = match &mut dlg {
            Dialog::Help => {
                let r = self.dialog_box(d, 1000.0, 640.0, "Help: shortcuts");
                self.draw_help(d, r);
                let close = self.dlg_btn(d, r, 1, "Close");
                !(inp.esc || inp.enter || inp.pressed(KeyboardKey::KEY_F1) || close)
            }
            Dialog::RoomPicker { search, sel, rooms } => {
                let r = self.dialog_box(d, 520.0, 560.0, "Rooms");
                if !self.ui.text_focused() {
                    self.ui.focus_field(F_SEARCH, search);
                }
                let sr = rect(r.x + 12.0, r.y + 36.0, r.width - 24.0, 26.0);
                let cur = search.clone();
                if let TextEvent::Changed(s) = self.ui.text_field(d, F_SEARCH, sr, &cur, false, true) {
                    *search = s;
                    *sel = 0;
                }
                let needle = search.to_lowercase();
                let shown: Vec<&RoomRow> = rooms.iter().filter(|x| needle.is_empty() || x.id.to_lowercase().contains(&needle)).collect();
                if inp.down && *sel + 1 < shown.len() {
                    *sel += 1;
                }
                if inp.up && *sel > 0 {
                    *sel -= 1;
                }
                *sel = (*sel).min(shown.len().saturating_sub(1));
                for (label, dx) in [("Room", 16.0), ("Size", 300.0), ("Issues", 400.0)] {
                    text(d, label, r.x + dx, r.y + 72.0, TEXT_DIM);
                }
                let mut chosen: Option<String> = None;
                let first = (*sel).saturating_sub(19);
                for (row, (i, x)) in shown.iter().enumerate().skip(first).take(20).map(|(i, x)| (i, *x)).enumerate() {
                    let rr = rect(r.x + 10.0, r.y + 90.0 + row as f32 * 22.0, r.width - 20.0, 22.0);
                    let hover = ui::contains(rr, inp.mouse);
                    if i == *sel || hover {
                        d.draw_rectangle_rec(rr, if hover { Color::new(190, 215, 250, 255) } else { Color::new(222, 230, 245, 255) });
                    }
                    let mark = if x.id == self.room_id { "* " } else { "  " };
                    text(d, &format!("{mark}{}", ui::fit_text(&x.id, 260.0)), rr.x + 6.0, rr.y + 5.0, TEXT);
                    text(d, &format!("{} x {}", x.w, x.h), rr.x + 290.0, rr.y + 5.0, TEXT);
                    text(d, &x.issues.to_string(), rr.x + 392.0, rr.y + 5.0, if x.issues > 0 { AMBER } else { TEXT_DIM });
                    if hover && inp.l_press {
                        chosen = Some(x.id.clone());
                    }
                }
                if shown.is_empty() {
                    text(d, "No rooms match", r.x + 16.0, r.y + 96.0, TEXT_DIM);
                }
                if inp.enter {
                    chosen = shown.get(*sel).map(|x| x.id.clone());
                }
                let cancel = self.dlg_btn(d, r, 1, "Cancel");
                match chosen {
                    Some(id) => {
                        self.goto_room(env, &id, None);
                        false
                    }
                    None => !(inp.esc || cancel),
                }
            }
            Dialog::Rename { new, error, first } => {
                let r = self.dialog_box(d, 440.0, 250.0, "Rename room");
                if std::mem::take(first) {
                    self.ui.focus_field(F_RENAME, new);
                }
                text(d, &format!("Current ID: {}", self.room_id), r.x + 16.0, r.y + 40.0, TEXT);
                text(d, "New ID", r.x + 16.0, r.y + 71.0, TEXT);
                self.field(d, F_RENAME, rect(r.x + 90.0, r.y + 64.0, 330.0, 26.0), new, error);
                let (exits, rooms) = room_ops::count_references(&env.ws.level, &self.room_id);
                let plural = |n: usize| if n == 1 { "" } else { "s" };
                let msg = format!("{exits} exit{} in {rooms} room{} will be updated", plural(exits), plural(rooms));
                text(d, &msg, r.x + 16.0, r.y + 104.0, if exits > 0 { AMBER } else { TEXT_DIM });
                text(d, "The room file is renamed when you save. Undo cancels it.", r.x + 16.0, r.y + 124.0, TEXT_DIM);
                if env.ws.level.level.start_room == self.room_id {
                    text(d, "level.ron's start_room follows the rename.", r.x + 16.0, r.y + 142.0, TEXT_DIM);
                }
                if let Some(e) = error {
                    text(d, &ui::fit_text(e, 400.0), r.x + 16.0, r.y + 164.0, RED);
                }
                let go = self.dlg_btn(d, r, 0, "Rename") || inp.enter;
                let cancel = self.dlg_btn(d, r, 1, "Cancel") || inp.esc;
                let mut keep = !cancel;
                if go {
                    match self.rename_current_room(env, &new.clone()) {
                        Ok(()) => keep = false,
                        Err(e) => *error = Some(e),
                    }
                }
                keep
            }
            Dialog::Resize { w, h, ax, ay, error, first } => 'resize: {
                let r = self.dialog_box(d, 560.0, 380.0, "Resize room");
                let Some(room) = env.ws.level.rooms.get(&self.room_id).cloned() else { break 'resize false };
                if std::mem::take(first) {
                    self.ui.focus_field(F_RW, w);
                }
                text(d, &format!("{}: now {} x {}", self.room_id, room.width, room.height), r.x + 16.0, r.y + 38.0, TEXT);
                for (i, (label, fid, val)) in [("Width", F_RW, &mut *w), ("Height", F_RH, &mut *h)].into_iter().enumerate() {
                    let y = r.y + 62.0 + 36.0 * i as f32;
                    text(d, label, r.x + 16.0, y + 7.0, TEXT);
                    self.field(d, fid, rect(r.x + 80.0, y, 90.0, 26.0), val, error);
                }
                if inp.tab {
                    self.tab_next(&[(F_RW, w.as_str()), (F_RH, h.as_str())]);
                }
                text(d, "Anchor: this part of the room stays put", r.x + 220.0, r.y + 38.0, TEXT);
                for row in 0..3 {
                    for col in 0..3 {
                        let (cx, cy) = (col, 2 - row);
                        let br = rect(r.x + 260.0 + col as f32 * 40.0, r.y + 62.0 + row as f32 * 32.0, 38.0, 30.0);
                        let on = (*ax, *ay) == (cx, cy);
                        if self.ui.toggle(d, br, if on { "#112#" } else { "" }, on, true) {
                            (*ax, *ay) = (cx, cy);
                        }
                    }
                }
                let (nw, nh) = (w.trim().parse::<i32>().ok(), h.trim().parse::<i32>().ok());
                let list_y = r.y + 168.0;
                match (nw, nh) {
                    (Some(nw), Some(nh)) if ops::valid_size(nw, nh).is_ok() => {
                        let outside = room_ops::entities_outside_after_resize(&room, nw, nh, *ax, *ay);
                        if outside.is_empty() {
                            text(d, "Every entity stays inside the room.", r.x + 16.0, list_y, TEXT_DIM);
                        } else {
                            let n = outside.len();
                            text(d, &format!("{n} entit{} would end up outside the room:", if n == 1 { "y" } else { "ies" }), r.x + 16.0, list_y, AMBER);
                            for (i, id) in outside.iter().take(8).enumerate() {
                                text(d, &format!("  {id}"), r.x + 16.0 + (i / 4) as f32 * 260.0, list_y + 20.0 + (i % 4) as f32 * 16.0, TEXT);
                            }
                            if n > 8 {
                                text(d, &format!("  ... and {} more", n - 8), r.x + 16.0, list_y + 88.0, TEXT_DIM);
                            }
                            text(d, "They are kept (validation flags them); move or delete them afterwards.", r.x + 16.0, list_y + 108.0, TEXT_DIM);
                        }
                        text(d, "Tiles outside the new size are dropped. Undo restores them.", r.x + 16.0, list_y + 130.0, TEXT_DIM);
                    }
                    _ => text(d, "Width and height must be numbers between 4 and 512", r.x + 16.0, list_y, RED),
                }
                if let Some(e) = error {
                    text(d, &ui::fit_text(e, 520.0), r.x + 16.0, r.y + r.height - 62.0, RED);
                }
                let go = self.dlg_btn(d, r, 0, "Resize") || inp.enter;
                let cancel = self.dlg_btn(d, r, 1, "Cancel") || inp.esc;
                let mut keep = !cancel;
                if go {
                    match (nw, nh) {
                        (Some(nw), Some(nh)) => match self.resize_current_room(env, nw, nh, *ax, *ay) {
                            Ok(()) => keep = false,
                            Err(e) => *error = Some(e),
                        },
                        _ => *error = Some("Width and height must be numbers".into()),
                    }
                }
                keep
            }
            Dialog::DeleteRoom => self.draw_delete_dialog(d, env),
            Dialog::NewRoom { id, w, h, error, first, link, do_link } => {
                let r = self.dialog_box(d, 400.0, if link.is_some() { 282.0 } else { 250.0 }, "New room");
                if std::mem::take(first) {
                    self.ui.focus_field(F_ID, id);
                }
                let mut y = r.y + 40.0;
                for (label, fid, val) in [("Room ID", F_ID, &mut *id), ("Width", F_W, &mut *w), ("Height", F_H, &mut *h)] {
                    text(d, label, r.x + 16.0, y + 7.0, TEXT);
                    self.field(d, fid, rect(r.x + 110.0, y, 270.0, 26.0), val, error);
                    y += 36.0;
                }
                if inp.tab {
                    self.tab_next(&[(F_ID, id.as_str()), (F_W, w.as_str()), (F_H, h.as_str())]);
                }
                if let Some((from_room, from_exit)) = link.as_ref() {
                    let label = format!("Link to selected exit {from_room} / {from_exit}");
                    if self.ui.check(d, rect(r.x + 16.0, y + 2.0, 16.0, 16.0), &label, *do_link, true) {
                        *do_link = !*do_link;
                    }
                    y += 26.0;
                }
                if let Some(e) = error {
                    text(d, &ui::fit_text(e, 370.0), r.x + 16.0, y + 2.0, RED);
                }
                let create = self.dlg_btn(d, r, 0, "Create") || inp.enter;
                let cancel = self.dlg_btn(d, r, 1, "Cancel") || inp.esc;
                let mut keep = !cancel;
                if create {
                    match (w.trim().parse::<i32>(), h.trim().parse::<i32>()) {
                        (Ok(wv), Ok(hv)) => {
                            let linked = if *do_link { link.clone() } else { None };
                            match self.create_room_linked(env, id.trim(), wv, hv, linked) {
                                Ok(()) => keep = false,
                                Err(e) => *error = Some(e),
                            }
                        }
                        _ => *error = Some("Width and height must be numbers".into()),
                    }
                }
                keep
            }
            Dialog::Unsaved { quit } => {
                let r = self.dialog_box(d, 440.0, 170.0, "Unsaved changes");
                let n = self.dirty_rooms.len();
                text(d, &format!("{n} room(s) have changes that are not saved."), r.x + 16.0, r.y + 44.0, TEXT);
                text(d, "Save them before leaving?", r.x + 16.0, r.y + 64.0, TEXT);
                let y = r.y + r.height - 40.0;
                let save = self.ui.button(d, rect(r.x + 16.0, y, 120.0, 28.0), "Save", true) || inp.enter;
                let discard = self.ui.button(d, rect(r.x + 150.0, y, 120.0, 28.0), "Discard", true);
                let cancel = self.ui.button(d, rect(r.x + 284.0, y, 120.0, 28.0), "Cancel", true) || inp.esc;
                if save {
                    if self.save(env) && *quit {
                        outcome = Outcome::Quit;
                    }
                } else if discard && *quit {
                    outcome = Outcome::Quit;
                }
                !(save || discard || cancel)
            }
            Dialog::Convert { sel, keep, loss } => {
                let r = self.dialog_box(d, 440.0, 210.0, "Convert to shared");
                text(d, &format!("Make {} shared between seasons.", sel.label()), r.x + 16.0, r.y + 44.0, TEXT);
                text(d, "One season's data is discarded. You can undo this.", r.x + 16.0, r.y + 62.0, TEXT_DIM);
                let items = [(rect(r.x + 16.0, r.y + 88.0, 190.0, 28.0), "Keep Summer"), (rect(r.x + 214.0, r.y + 88.0, 190.0, 28.0), "Keep Winter")];
                if let Some(i) = self.ui.choice(d, &items, (*keep == Season::Winter) as usize, true) {
                    *keep = Season::ALL[i];
                }
                let unit = if *sel == LayerSel::Entities { "entities" } else { "cells" };
                text(d, &format!("{loss} {unit} differ between the seasons"), r.x + 16.0, r.y + 126.0, if *loss > 0 { AMBER } else { TEXT_DIM });
                let go = self.dlg_btn(d, r, 2, "Convert") || inp.enter;
                let cancel = self.dlg_btn(d, r, 3, "Cancel") || inp.esc;
                if go {
                    let (sel, keep) = (*sel, *keep);
                    self.edit_room(env, format!("{} shared (keep {})", sel.label(), keep.name()), |room| ops::convert_to_shared(room, sel, keep));
                    self.say(&format!("{} is now shared (kept {})", sel.label(), keep.name()));
                }
                !(go || cancel)
            }
        };
        self.ui.in_dialog = false;
        if keep_open {
            self.dialog = Some(dlg);
        } else {
            self.ui.blur();
        }
        outcome
    }

    fn dlg_btn(&mut self, d: &mut RaylibDrawHandle, r: Rectangle, slot: usize, label: &str) -> bool {
        let (col, dy) = (slot % 2, if slot >= 2 { 40.0 } else { 38.0 });
        self.ui.button(d, rect(r.x + r.width - 220.0 + 110.0 * col as f32, r.y + r.height - dy, 100.0, 28.0), label, true)
    }

    fn field(&mut self, d: &mut RaylibDrawHandle, id: u32, r: Rectangle, val: &mut String, error: &mut Option<String>) {
        let cur = val.clone();
        if let TextEvent::Changed(s) = self.ui.text_field(d, id, r, &cur, false, true) {
            *val = s;
            *error = None;
        }
    }

    fn tab_next(&mut self, fields: &[(u32, &str)]) {
        let at = fields.iter().position(|(id, _)| Some(*id) == self.ui.focus).unwrap_or(fields.len() - 1);
        let (id, val) = fields[(at + 1) % fields.len()];
        self.ui.focus_field(id, val);
    }

    fn draw_delete_dialog(&mut self, d: &mut RaylibDrawHandle, env: &mut Env) -> bool {
        let inp = self.ui.inp.clone();
        let id = self.room_id.clone();
        let is_start = env.ws.level.level.start_room == id;
        let broken = room_ops::broken_by_delete(&env.ws.level, &id);
        let h = if is_start { 190.0 } else { 150.0 + 16.0 * broken.len().min(10) as f32 + 60.0 };
        let r = self.dialog_box(d, 480.0, h, "Delete room");
        if is_start {
            text(d, &format!("\"{id}\" is the level's start room, so it can't be deleted."), r.x + 16.0, r.y + 44.0, RED);
            text(d, "Pick another start room in level.ron (start_room and", r.x + 16.0, r.y + 70.0, TEXT);
            text(d, "start_spawn), then delete this room.", r.x + 16.0, r.y + 86.0, TEXT);
            let close = self.dlg_btn(d, r, 1, "Close");
            return !(inp.esc || inp.enter || close);
        }
        text(d, &format!("Delete room \"{id}\"? The room file is removed when you save."), r.x + 16.0, r.y + 40.0, TEXT);
        text(d, "You can undo this before saving.", r.x + 16.0, r.y + 58.0, TEXT_DIM);
        if broken.is_empty() {
            text(d, "No exits point at this room.", r.x + 16.0, r.y + 86.0, TEXT_DIM);
        } else {
            text(d, &format!("{} exit(s) will become broken links:", broken.len()), r.x + 16.0, r.y + 86.0, AMBER);
            for (i, (room, exit)) in broken.iter().take(10).enumerate() {
                text(d, &format!("  {room} / {exit}"), r.x + 16.0, r.y + 106.0 + i as f32 * 16.0, TEXT);
            }
            if broken.len() > 10 {
                text(d, &format!("  ... and {} more", broken.len() - 10), r.x + 16.0, r.y + 106.0 + 160.0, TEXT_DIM);
            }
        }
        let br = rect(r.x + r.width - 250.0, r.y + r.height - 38.0, 130.0, 28.0);
        let hover = self.ui.hover(br);
        d.draw_rectangle_rec(br, if hover { Color::new(230, 75, 75, 255) } else { Color::new(205, 55, 55, 255) });
        d.draw_rectangle_lines_ex(br, 1.0, Color::new(110, 20, 20, 255));
        text(d, "Delete room", br.x + 30.0, br.y + 8.0, Color::WHITE);
        let cancel = self.dlg_btn(d, r, 1, "Cancel") || inp.esc;
        let mut keep = !cancel;
        if hover && inp.l_press {
            match self.delete_current_room(env) {
                Ok(()) => keep = false,
                Err(e) => self.say(&e),
            }
        }
        keep
    }

    pub(super) fn dialog_box(&mut self, d: &mut RaylibDrawHandle, w: f32, h: f32, title: &str) -> Rectangle {
        let r = rect(((1600.0 - w) / 2.0).floor(), ((900.0 - h) / 2.0).floor(), w, h);
        d.draw_rectangle(r.x as i32 + 4, r.y as i32 + 4, w as i32, h as i32, Color::new(0, 0, 0, 80));
        self.ui.in_dialog = true;
        d.gui_window_box(r, title);
        r
    }

    fn draw_help(&mut self, d: &mut RaylibDrawHandle, r: Rectangle) {
        let col_w = 316.0;
        let groups = actions::GROUPS;
        for (gi, g) in groups.iter().enumerate() {
            let (cx, mut y) = (r.x + 16.0 + (gi % 3) as f32 * col_w, r.y + 40.0 + (gi / 3) as f32 * 215.0);
            text(d, g, cx, y, TEXT);
            d.draw_line(cx as i32, (y + 16.0) as i32, (cx + col_w - 24.0) as i32, (y + 16.0) as i32, Color::new(150, 150, 150, 255));
            y += 24.0;
            for a in actions::ACTIONS.iter().filter(|a| a.group == *g) {
                let (label, keys) = match a.id {
                    ActionId::LayerActivate(0) => ("Activate layer (bottom to top)".to_owned(), "1-5".to_owned()),
                    ActionId::LayerToggleVisible(0) => ("Show / hide layer".to_owned(), "Shift+1-5".to_owned()),
                    ActionId::LayerActivate(_) | ActionId::LayerToggleVisible(_) => continue,
                    _ => (a.label.to_owned(), a.keys.iter().map(|k| k.text()).collect::<Vec<_>>().join(" / ")),
                };
                let (keys, col) = if keys.is_empty() { ("button".to_owned(), TEXT_DIM) } else { (keys, Color::new(30, 80, 170, 255)) };
                text(d, &ui::fit_text(&label, 170.0), cx, y, TEXT);
                text(d, &keys, cx + 180.0, y, col);
                y += 17.0;
            }
        }
        let mut y = r.y + 40.0 + 2.0 * 215.0;
        let mx = r.x + 16.0 + col_w;
        text(d, "Mouse", mx, y, TEXT);
        y += 22.0;
        for line in [
            "Left: tool (paint / box-select / place)   Right: erase / flood clear / clear rectangle",
            "Middle-drag or Space+drag: pan   Wheel / Q: rotate tile   Alt+click: eyedropper   Zoom: bottom bar",
            "Shift+click with Brush: straight line from the last painted cell",
            "Select tool: drag a box to select tiles, or entities on the entity layer",
            "Ctrl+V: a floating copy follows the cursor; click drops it, Esc cancels",
            "Entity layer: Select moves entities, drags exit handles; Place + drag sizes an exit",
            "Overview (M): drag rooms to arrange, double-click one to open it",
        ] {
            text(d, line, mx, y, TEXT);
            y += 17.0;
        }
        text(d, "Ctrl means Cmd on macOS. Single-key shortcuts are off while a text box has focus.", mx, y + 6.0, TEXT_DIM);
        text(d, "Room commands (Rename, Resize, Delete, Create return exit) are buttons in the Inspector.", mx, y + 24.0, TEXT_DIM);
    }
}
