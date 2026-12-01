use super::actions::ActionId;
use super::layout::INSPECTOR;
use super::ops::{self, LinkStatus};
use super::ui::{self, rect, text, TextEvent, AMBER, RED, TEXT, TEXT_DIM};
use super::*;
use level_format::{Entity, Room, Trigger, DIRECTION_NAMES};

const ID_FIELD: u32 = 2001;
const ROOM_NAME_FIELD: u32 = 2020;
const X_FIELD: u32 = 2002;
const Y_FIELD: u32 = 2003;
const W_FIELD: u32 = 2004;
const H_FIELD: u32 = 2005;
const TO_ROOM_DD: u32 = 2010;
const TO_EXIT_DD: u32 = 2011;
const DIRECTION_DD: u32 = 2012;
const BACKDROP_DD: u32 = 2013;
const INTERVAL_FIELD: u32 = 2006;
const SPEED_FIELD: u32 = 2007;

impl Editor {
    pub(super) fn draw_inspector(&mut self, d: &mut RaylibDrawHandle, env: &mut Env) {
        d.draw_rectangle_rec(INSPECTOR, ui::PANEL_BG);
        d.draw_rectangle_lines_ex(INSPECTOR, 1.0, Color::new(150, 150, 150, 255));
        let season = self.season;
        let selected = self.selected.clone();
        let Some(room) = env.ws.level.rooms.get(&self.room_id) else {
            text(d, "INSPECTOR", INSPECTOR.x + 8.0, INSPECTOR.y + 8.0, TEXT);
            return;
        };
        let idx = selected.as_deref().and_then(|id| ops::find_entity(room, season, id));
        match idx {
            None if self.multi.len() > 1 && self.entity_mode() => self.inspect_multi(d, env),
            None if self.selection_counts(env).is_some() => self.inspect_tiles(d, env),
            None => {
                let room = room.clone();
                self.inspect_room(d, env, &room);
            }
            Some(i) => {
                let e = room.entities.get(season)[i].clone();
                let shared = room.entities.is_shared();
                let dup = ops::id_taken(room, season, e.id(), Some(i));
                self.inspect_entity(d, env, &e, shared, dup);
            }
        }
    }

    fn inspect_room(&mut self, d: &mut RaylibDrawHandle, env: &mut Env, room: &Room) {
        let (x, y0) = (INSPECTOR.x + 10.0, INSPECTOR.y);
        text(d, "INSPECTOR  (Room)", INSPECTOR.x + 8.0, y0 + 8.0, TEXT);
        let mut y = y0 + 34.0;
        text(d, "ID", x, y + 6.0, TEXT);
        text(d, &ui::fit_text(&self.room_id, 130.0), x + 60.0, y + 6.0, TEXT);
        let rr = rect(x + 200.0, y, 80.0, 24.0);
        self.action_button(d, env, rr, ActionId::RenameRoom, "Rename...");
        y += 32.0;
        text(d, "Name", x, y + 6.0, TEXT);
        let nr = rect(x + 60.0, y, 220.0, 24.0);
        if let TextEvent::Committed(s) = self.ui.text_field(d, ROOM_NAME_FIELD, nr, &room.name, false, true) {
            let name = s.trim().to_owned();
            if name != room.name {
                self.edit_room(env, "room name", move |r| r.name = name.clone());
            }
        }
        if room.name.is_empty() && self.ui.focus != Some(ROOM_NAME_FIELD) {
            text(d, "(none)", nr.x + 6.0, nr.y + 6.0, TEXT_DIM);
        }
        self.ui.tip(nr, "Shown in the game when the player enters this room. Empty: nothing is shown.");
        y += 32.0;
        text(d, "Size", x, y + 6.0, TEXT);
        text(d, &format!("{} x {}", room.width, room.height), x + 60.0, y + 6.0, TEXT);
        let rz = rect(x + 200.0, y, 80.0, 24.0);
        self.action_button(d, env, rz, ActionId::ResizeRoom, "Resize...");
        y += 32.0;
        if self.ui.check(d, rect(x, y, 20.0, 20.0), "Ambient particles", room.ambient, true) {
            let on = !room.ambient;
            self.edit_room(env, "room ambient particles", move |r| r.ambient = on);
        }
        self.ui.tip(rect(x, y, 200.0, 20.0), "Show the drifting background particles in this room.");
        y += 30.0;
        text(d, "Backdrop", x, y + 6.0, TEXT);
        let items: Vec<String> = std::iter::once("(none)").chain(BACKDROPS.iter().copied()).map(str::to_owned).collect();
        let selected = items.iter().position(|b| *b == room.backdrop).unwrap_or(0);
        if let Some(i) = self.ui.dropdown(d, BACKDROP_DD, rect(x + 80.0, y, 200.0, 24.0), &items, Some(selected), "", true) {
            let backdrop = if i == 0 { String::new() } else { items[i].clone() };
            self.edit_room(env, "room backdrop", move |r| r.backdrop = backdrop.clone());
        }
        y += 32.0;
        let (mut carrots, mut exits) = (0, 0);
        for e in room.entities.get(self.season) {
            match e {
                Entity::Carrot { .. } => carrots += 1,
                Entity::Exit { .. } => exits += 1,
                Entity::Spawn { .. } | Entity::Bowtie { .. } | Entity::DoubleJumpBowtie { .. } | Entity::Jumpshroom { .. } | Entity::Decoration { .. } | Entity::Bounceshroom { .. } | Entity::Hideshroom { .. } | Entity::Birds { .. } | Entity::Frogs { .. } | Entity::Smoke { .. } | Entity::Cloud { .. } | Entity::Chair { .. } | Entity::Bed { .. } | Entity::Tv { .. } | Entity::PicnicBasket { .. } | Entity::Lady { .. } => {}
            }
        }
        let incoming = ops::incoming_exits(&env.ws.level, &self.room_id);
        text(d, &format!("In {}:", self.season.name()), x, y, TEXT_DIM);
        y += 18.0;
        for line in [
            format!("Carrots: {carrots}"),
            format!("Exits out: {exits}"),
            format!("Exits in (from other rooms): {incoming}"),
        ] {
            text(d, &line, x, y, TEXT);
            y += 18.0;
        }
        if self.dirty_rooms.contains(&self.room_id) {
            y += 6.0;
            text(d, "This room has unsaved changes", x, y, AMBER);
        }
        text(d, "Click an entity on the entity layer", x, INSPECTOR.y + INSPECTOR.height - 76.0, TEXT_DIM);
        text(d, "(layer 5) with Select to edit it.", x, INSPECTOR.y + INSPECTOR.height - 60.0, TEXT_DIM);
        let dr = rect(x, INSPECTOR.y + INSPECTOR.height - 36.0, 280.0, 26.0);
        let enabled = self.action_enabled(ActionId::DeleteRoom, env);
        d.draw_rectangle_rec(dr, if enabled { Color::new(214, 86, 86, 255) } else { Color::new(220, 200, 200, 255) });
        if self.ui.button(d, dr, "Delete room...", enabled) {
            self.queue.push(ActionId::DeleteRoom);
        }
        self.ui.tip(dr, "Delete this room (asks first; undo works until you save)");
    }

    fn inspect_multi(&mut self, d: &mut RaylibDrawHandle, env: &mut Env) {
        let (x, y0) = (INSPECTOR.x + 10.0, INSPECTOR.y);
        text(d, "INSPECTOR  (Entities)", INSPECTOR.x + 8.0, y0 + 8.0, TEXT);
        text(d, &format!("{} entities selected", self.multi.len()), x, y0 + 36.0, TEXT);
        let mut y = y0 + 60.0;
        for id in self.multi.iter().take(12) {
            text(d, &format!("  {}", ui::fit_text(id, 250.0)), x, y, TEXT_DIM);
            y += 16.0;
        }
        if self.multi.len() > 12 {
            text(d, &format!("  ... and {} more", self.multi.len() - 12), x, y, TEXT_DIM);
        }
        let dr = rect(x, INSPECTOR.y + INSPECTOR.height - 36.0, 280.0, 26.0);
        self.action_button(d, env, dr, ActionId::DeleteSelected, "Delete");
    }

    fn inspect_tiles(&mut self, d: &mut RaylibDrawHandle, env: &mut Env) {
        let Some((b, auto, fixed)) = self.selection_counts(env) else { return };
        let (x, y0) = (INSPECTOR.x + 10.0, INSPECTOR.y);
        text(d, "INSPECTOR  (Tiles)", INSPECTOR.x + 8.0, y0 + 8.0, TEXT);
        let mut y = y0 + 34.0;
        for (k, v) in [
            ("Size", format!("{} x {}  at ({}, {})", b.width(), b.height(), b.x0, b.y0)),
            ("Layer", self.active.label().to_owned()),
            ("Auto", format!("{auto} cell(s)  (the terrain brush; sub-tile follows neighbors)")),
            ("Fixed", format!("{fixed} cell(s)  (one exact sub-tile each)")),
        ] {
            text(d, k, x, y, TEXT_DIM);
            text(d, &ui::fit_text(&v, 220.0), x + 50.0, y, TEXT);
            y += 18.0;
        }
        y += 8.0;
        let (w, h) = (136.0, 26.0);
        let cols = [x, x + w + 8.0];
        let buttons: [(ActionId, &str); 6] = [
            (ActionId::Bake, "Bake"),
            (ActionId::Unbake, "Unbake"),
            (ActionId::Copy, "Copy"),
            (ActionId::Cut, "Cut"),
            (ActionId::DeleteSelected, "Clear"),
            (ActionId::Paste, "Paste"),
        ];
        for (i, (id, label)) in buttons.into_iter().enumerate() {
            let r = rect(cols[i % 2], y + (i / 2) as f32 * 32.0, w, h);
            self.action_button(d, env, r, id, label);
        }
        y += 3.0 * 32.0 + 10.0;
        for line in [
            "Bake: auto cells become fixed, keeping the",
            "sub-tile they show now. Unbake: fixed cells of",
            "autotile sheets become auto again.",
            "Paste: a floating copy follows the cursor.",
            "Click to drop it, Esc to cancel. Works",
            "across rooms.",
        ] {
            text(d, line, x, y, TEXT_DIM);
            y += 15.0;
        }
        if self.active.tile().is_some_and(|l| env.ws.level.rooms.get(&self.room_id).is_some_and(|r| r.layer(l).is_shared())) {
            text(d, "Shared layer: edits affect both seasons", x, y + 8.0, AMBER);
        }
    }

    fn inspect_entity(&mut self, d: &mut RaylibDrawHandle, env: &mut Env, e: &Entity, shared: bool, dup: bool) {
        let (x, y0) = (INSPECTOR.x + 10.0, INSPECTOR.y);
        let title = if e.is_exit() { "Exit" } else { "Entity" };
        text(d, &format!("INSPECTOR  ({title})"), INSPECTOR.x + 8.0, y0 + 8.0, TEXT);
        let id = e.id().to_owned();
        let fx = x + 76.0;
        let mut y = y0 + 32.0;
        let row = 28.0;
        text(d, "Type", x, y + 6.0, TEXT);
        text(d, ops::entity_type_name(e), fx, y + 6.0, TEXT);
        y += row;

        text(d, "ID", x, y + 6.0, TEXT);
        let invalid = self.inspector_id_invalid || dup;
        match self.ui.text_field(d, ID_FIELD, rect(fx, y, 204.0, 24.0), &id, invalid, true) {
            TextEvent::Changed(s) => {
                let taken = env
                    .ws
                    .level
                    .rooms
                    .get(&self.room_id)
                    .is_some_and(|r| ops::id_taken(r, self.season, s.trim(), ops::find_entity(r, self.season, &id)));
                self.inspector_id_invalid = taken || s.trim().is_empty();
            }
            TextEvent::Committed(s) => {
                self.inspector_id_invalid = false;
                if s.trim() != id {
                    self.rename_selected(env, &id, &s);
                }
            }
            TextEvent::Cancelled => self.inspector_id_invalid = false,
            TextEvent::None => {}
        }
        if invalid {
            text(d, "ID already used in this room", fx, y + 26.0, RED);
        }
        y += row + if invalid { 12.0 } else { 0.0 };

        let (ex, ey) = e.pos();
        text(d, "X", x, y + 6.0, TEXT);
        if let Some(v) = self.int_field(d, X_FIELD, rect(fx, y, 60.0, 24.0), ex) {
            self.set_entity_rect(env, &id, Some((v, ey)), None);
        }
        text(d, "Y", fx + 82.0, y + 6.0, TEXT);
        if let Some(v) = self.int_field(d, Y_FIELD, rect(fx + 96.0, y, 60.0, 24.0), ey) {
            self.set_entity_rect(env, &id, Some((ex, v)), None);
        }
        y += row;

        text(d, "Scope", x, y + 6.0, TEXT);
        let scope = if shared {
            "Shared (both seasons)".to_owned()
        } else {
            format!("{} only", ui::season_label(self.season))
        };
        text(d, &scope, fx, y + 6.0, TEXT);
        y += row;

        if let Entity::Cloud { direction, interval, speed, .. } = e {
            text(d, "Direction", x, y + 6.0, TEXT);
            let names = DIRECTION_NAMES.map(str::to_owned);
            if let Some(i) = self.ui.dropdown(d, DIRECTION_DD, rect(fx, y, 204.0, 24.0), &names, Some(*direction as usize % 4), "", true) {
                self.edit_cloud(env, &id, move |dir, _, _| *dir = i as u8);
            }
            y += row;
            text(d, "Every (s)", x, y + 6.0, TEXT);
            if let Some(v) = self.float_field(d, INTERVAL_FIELD, rect(fx, y, 100.0, 24.0), *interval) {
                self.edit_cloud(env, &id, move |_, every, _| *every = v);
            }
            y += row;
            text(d, "Speed", x, y + 6.0, TEXT);
            if let Some(v) = self.float_field(d, SPEED_FIELD, rect(fx, y, 100.0, 24.0), *speed) {
                self.edit_cloud(env, &id, move |_, _, tiles_per_second| *tiles_per_second = v);
            }
            text(d, "tiles/s", fx + 110.0, y + 6.0, TEXT_DIM);
        }

        if let Entity::Exit { trigger, w, h, to_room, to_exit, .. } = e {
            text(d, "Trigger", x, y + 6.0, TEXT);
            let (er, dr) = (rect(fx, y, 100.0, 24.0), rect(fx + 100.0, y, 100.0, 24.0));
            let is_edge = *trigger == Trigger::Edge;
            if self.ui.toggle(d, er, "Edge", is_edge, true) && !is_edge {
                self.set_trigger(env, &id, Trigger::Edge);
            }
            if self.ui.toggle(d, dr, "Door", !is_edge, true) && is_edge {
                self.set_trigger(env, &id, Trigger::Door);
            }
            y += row;
            text(d, "W", x, y + 6.0, TEXT);
            if let Some(v) = self.int_field(d, W_FIELD, rect(fx, y, 60.0, 24.0), *w) {
                self.set_entity_rect(env, &id, None, Some((v, *h)));
            }
            text(d, "H", fx + 82.0, y + 6.0, TEXT);
            if let Some(v) = self.int_field(d, H_FIELD, rect(fx + 96.0, y, 60.0, 24.0), *h) {
                self.set_entity_rect(env, &id, None, Some((*w, v)));
            }
            y += row;

            let rooms = ops::room_ids(&env.ws.level);
            let mut room_items = vec!["(none)".to_owned()];
            room_items.extend(rooms.iter().cloned());
            let room_sel = if to_room.is_empty() { Some(0) } else { rooms.iter().position(|r| r == to_room).map(|i| i + 1) };
            text(d, "To room", x, y + 6.0, TEXT);
            let placeholder = if to_room.is_empty() { "(none)" } else { to_room.as_str() };
            if let Some(i) = self.ui.dropdown(d, TO_ROOM_DD, rect(fx, y, 204.0, 24.0), &room_items, room_sel, placeholder, true) {
                let new_room = if i == 0 { String::new() } else { rooms[i - 1].clone() };
                self.set_exit_target(env, &id, new_room, None);
            }
            y += row;
            let exits = ops::exit_ids(&env.ws.level, to_room, self.season);
            let exit_sel = exits.iter().position(|x| x == to_exit);
            text(d, "To exit", x, y + 6.0, TEXT);
            let placeholder = if to_room.is_empty() {
                "(choose a room first)"
            } else if to_exit.is_empty() {
                "(none)"
            } else {
                to_exit.as_str()
            };
            if let Some(i) = self.ui.dropdown(d, TO_EXIT_DD, rect(fx, y, 204.0, 24.0), &exits, exit_sel, placeholder, !to_room.is_empty()) {
                let room = to_room.clone();
                self.set_exit_target(env, &id, room, Some(exits[i].clone()));
            }
            y += row;
            let (msg, col) = match ops::link_status(&env.ws.level, &self.room_id, e, self.season) {
                LinkStatus::Both => ("Linked both ways", Color::new(30, 130, 50, 255)),
                LinkStatus::OneWay => ("One-way (target does not point back)", AMBER),
                LinkStatus::TargetMissing => ("Target missing", RED),
                LinkStatus::Unset => ("Not linked yet", TEXT_DIM),
            };
            text(d, msg, x, y + 4.0, col);
            y += 22.0;
            let can_go = env.ws.level.rooms.contains_key(to_room);
            let gr = rect(x, y, 280.0, 24.0);
            if self.ui.button(d, gr, "Go to target", can_go) {
                self.pending_goto = Some((to_room.clone(), (!to_exit.is_empty()).then(|| to_exit.clone())));
            }
            self.ui.tip(gr, "Open the target room and select the target exit");
            y += 28.0;
            let cr = rect(x, y, 280.0, 24.0);
            self.action_button(d, env, cr, ActionId::CreateReturnExit, "Create return exit");
            self.ui.tip(cr, "Open the target room with Place armed and the link back pre-filled");
        }
        self.action_button(d, env, rect(x, INSPECTOR.y + INSPECTOR.height - 36.0, 280.0, 26.0), ActionId::DeleteSelected, "Delete");
    }

    fn int_field(&mut self, d: &mut RaylibDrawHandle, id: u32, r: Rectangle, value: i32) -> Option<i32> {
        match self.ui.text_field(d, id, r, &value.to_string(), false, true) {
            TextEvent::Committed(s) => match s.trim().parse::<i32>() {
                Ok(v) if v != value => Some(v),
                Ok(_) => None,
                Err(_) => {
                    self.say("Not a number");
                    None
                }
            },
            _ => None,
        }
    }

    fn float_field(&mut self, d: &mut RaylibDrawHandle, id: u32, r: Rectangle, value: f32) -> Option<f32> {
        match self.ui.text_field(d, id, r, &value.to_string(), false, true) {
            TextEvent::Committed(s) => match s.trim().parse::<f32>() {
                Ok(v) if v > 0.0 && v != value => Some(v),
                Ok(_) => None,
                Err(_) => {
                    self.say("Not a positive number");
                    None
                }
            },
            _ => None,
        }
    }

    fn edit_cloud(&mut self, env: &mut Env, id: &str, f: impl FnOnce(&mut u8, &mut f32, &mut f32)) {
        let season = self.season;
        self.edit_entity(env, format!("edit {id}"), id, move |r, i| {
            if let Entity::Cloud { direction, interval, speed, .. } = &mut r.entities.get_mut(season)[i] {
                f(direction, interval, speed);
            }
        });
    }

    fn edit_entity(&mut self, env: &mut Env, label: String, id: &str, f: impl FnOnce(&mut Room, usize)) {
        let (season, id) = (self.season, id.to_owned());
        self.edit_room(env, label, move |r| {
            if let Some(i) = ops::find_entity(r, season, &id) {
                f(r, i);
            }
        });
    }

    fn rename_selected(&mut self, env: &mut Env, old: &str, new: &str) {
        let (season, new) = (self.season, new.trim().to_owned());
        let Some(mut probe) = env.ws.level.rooms.get(&self.room_id).cloned() else { return };
        let Some(i) = ops::find_entity(&probe, season, old) else { return };
        match ops::rename_entity(&mut probe, season, i, &new) {
            Err(e) => self.say(&e),
            Ok(()) => {
                let ns = new.clone();
                self.edit_entity(env, format!("rename {old}"), old, move |r, i| {
                    let _ = ops::rename_entity(r, season, i, &ns);
                });
                self.selected = Some(new);
            }
        }
    }

    fn set_entity_rect(&mut self, env: &mut Env, id: &str, pos: Option<(i32, i32)>, size: Option<(i32, i32)>) {
        let season = self.season;
        self.edit_entity(env, format!("edit {id}"), id, move |r, i| {
            if let Some((x, y)) = pos {
                ops::move_entity(r, season, i, x, y);
            }
            if let Some((w, h)) = size {
                let (x, y) = r.entities.get(season)[i].pos();
                ops::set_exit_rect(r, season, i, x, y, w, h);
            }
        });
    }

    fn set_trigger(&mut self, env: &mut Env, id: &str, t: Trigger) {
        let season = self.season;
        self.edit_entity(env, format!("set trigger of {id}"), id, move |r, i| {
            if let Entity::Exit { trigger, .. } = &mut r.entities.get_mut(season)[i] {
                *trigger = t;
            }
        });
    }

    fn set_exit_target(&mut self, env: &mut Env, id: &str, to_room: String, to_exit: Option<String>) {
        let season = self.season;
        let exits = ops::exit_ids(&env.ws.level, &to_room, season);
        self.edit_entity(env, format!("link {id}"), id, move |r, i| {
            if let Entity::Exit { to_room: tr, to_exit: te, .. } = &mut r.entities.get_mut(season)[i] {
                *tr = to_room;
                *te = match to_exit {
                    Some(x) => x,
                    None if exits.contains(te) => te.clone(),
                    None => String::new(),
                };
            }
        });
    }
}
