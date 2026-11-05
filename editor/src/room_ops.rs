use super::ops::{self, EntityKind, LayerSel};
use super::*;
use level_format::{along_edge_len, exit_edge, Edge, LevelData, Room, Trigger};

pub fn count_references(data: &LevelData, room_id: &str) -> (usize, usize) {
    let counts = data.rooms.values().map(|r| ops::exits_to(r, room_id).count());
    (counts.clone().sum(), counts.filter(|n| *n > 0).count())
}

pub fn referencing_rooms(data: &LevelData, room_id: &str) -> Vec<String> {
    data.rooms.iter().filter(|(_, r)| ops::exits_to(r, room_id).next().is_some()).map(|(id, _)| id.clone()).collect()
}

pub fn rename_room(data: &mut LevelData, old: &str, new: &str) -> Result<(), String> {
    ops::valid_room_id(new)?;
    if old == new {
        return Err("That is already the room's ID".into());
    }
    if data.rooms.contains_key(new) {
        return Err(format!("A room named \"{new}\" already exists"));
    }
    let Some(room) = data.rooms.remove(old) else { return Err(format!("Room \"{old}\" does not exist")) };
    data.rooms.insert(new.to_owned(), room);
    for room in data.rooms.values_mut() {
        room.entities.for_each_mut(|l| {
            for e in l.iter_mut() {
                if let Entity::Exit { to_room, .. } = e {
                    if to_room == old {
                        *to_room = new.to_owned();
                    }
                }
            }
        });
    }
    if data.level.start_room == old {
        data.level.start_room = new.to_owned();
    }
    if let Some(p) = data.overview.positions.remove(old) {
        data.overview.positions.insert(new.to_owned(), p);
    }
    Ok(())
}

pub fn broken_by_delete(data: &LevelData, room_id: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (rid, room) in data.rooms.iter().filter(|(rid, _)| rid.as_str() != room_id) {
        for e in ops::exits_to(room, room_id) {
            let pair = (rid.clone(), e.id().to_owned());
            if !out.contains(&pair) {
                out.push(pair);
            }
        }
    }
    out
}

pub fn delete_room(data: &mut LevelData, room_id: &str) -> Result<(), String> {
    if data.level.start_room == room_id {
        return Err("This is the level's start room".into());
    }
    if data.rooms.remove(room_id).is_none() {
        return Err(format!("Room \"{room_id}\" does not exist"));
    }
    data.overview.positions.remove(room_id);
    Ok(())
}

pub fn entities_outside_after_resize(room: &Room, new_w: i32, new_h: i32, ax: i32, ay: i32) -> Vec<String> {
    let mut r = room.clone();
    r.resize(new_w, new_h, ax, ay);
    let mut out: Vec<String> = Vec::new();
    for e in ops::all_entities(&r) {
        let (x, y, w, h) = e.rect();
        if (x < 0 || y < 0 || x + w > new_w || y + h > new_h) && !out.iter().any(|o| o == e.id()) {
            out.push(e.id().to_owned());
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExitSuggestion {
    pub trigger: Trigger,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

pub fn return_exit_suggestion(src: &Room, exit: &Entity, target: &Room) -> Option<ExitSuggestion> {
    let Entity::Exit { trigger, x, y, w, h, .. } = exit else { return None };
    let clampx = |x: i32, w: i32| x.clamp(0, (target.width - w).max(0));
    let clampy = |y: i32, h: i32| y.clamp(0, (target.height - h).max(0));
    if *trigger == Trigger::Edge {
        if let Some(edge) = exit_edge(src.width, src.height, exit) {
            let len = along_edge_len(edge, exit);
            return Some(match edge {
                Edge::Right | Edge::Left => {
                    let len = len.min(target.height).max(1);
                    let tx = if edge == Edge::Right { 0 } else { target.width - 1 };
                    ExitSuggestion { trigger: *trigger, x: tx, y: clampy(*y, len), w: 1, h: len }
                }
                Edge::Top | Edge::Bottom => {
                    let len = len.min(target.width).max(1);
                    let ty = if edge == Edge::Top { 0 } else { target.height - 1 };
                    ExitSuggestion { trigger: *trigger, x: clampx(*x, len), y: ty, w: len, h: 1 }
                }
            });
        }
    }
    let (w, h) = ((*w).min(target.width).max(1), (*h).min(target.height).max(1));
    Some(ExitSuggestion { trigger: *trigger, x: clampx(*x, w), y: clampy(*y, h), w, h })
}

pub fn link_exit(room: &mut Room, season: Season, from_id: &str, to_room: &str, to_exit: &str) {
    if let Some(i) = super::ops::find_entity(room, season, from_id) {
        if let Entity::Exit { to_room: tr, to_exit: te, .. } = &mut room.entities.get_mut(season)[i] {
            *tr = to_room.to_owned();
            *te = to_exit.to_owned();
        }
    }
}

impl Editor {
    pub(super) fn room_id_available(&self, env: &Env, id: &str) -> Result<(), String> {
        ops::valid_room_id(id)?;
        let taken = env.ws.level.rooms.contains_key(id)
            || self.failed_rooms.contains(id)
            || (room_path(&env.ws.level.dir, id).exists() && !self.dirty_rooms.contains(id));
        if taken {
            Err(format!("A room named \"{id}\" already exists"))
        } else {
            Ok(())
        }
    }

    pub fn rename_current_room(&mut self, env: &mut Env, new: &str) -> Result<(), String> {
        let old = self.room_id.clone();
        let new = new.trim();
        if new == old {
            return Err("That is already the room's ID".into());
        }
        self.room_id_available(env, new)?;
        let refs = room_ops::referencing_rooms(&env.ws.level, &old);
        self.begin_edit(env, format!("rename room {old} to {new}"));
        self.touch(env, &old);
        self.touch(env, new);
        for r in &refs {
            self.touch(env, r);
        }
        self.touch_meta(env);
        self.note_rename(&old, new);
        if let Err(e) = room_ops::rename_room(&mut env.ws.level, &old, new) {
            self.rec = None;
            return Err(e);
        }
        self.room_id = new.to_owned();
        self.commit_edit(env, true);
        if env.ws.room_id == old {
            env.ws.room_id = new.to_owned();
        }
        if env.ws.checkpoint.room == old {
            env.ws.checkpoint.room = new.to_owned();
        }
        self.tsel = None;
        self.say(&format!("Renamed {old} to {new}"));
        Ok(())
    }

    pub fn resize_current_room(&mut self, env: &mut Env, w: i32, h: i32, ax: i32, ay: i32) -> Result<(), String> {
        ops::valid_size(w, h)?;
        let id = self.room_id.clone();
        self.edit_room(env, format!("resize {id} to {w} x {h}"), |r| r.resize(w, h, ax, ay));
        self.tsel = None;
        self.say(&format!("Resized {id} to {w} x {h}"));
        Ok(())
    }

    pub fn delete_current_room(&mut self, env: &mut Env) -> Result<(), String> {
        let id = self.room_id.clone();
        if env.ws.level.level.start_room == id {
            return Err("This is the level's start room".into());
        }
        self.begin_edit(env, format!("delete room {id}"));
        self.touch(env, &id);
        self.touch_meta(env);
        if let Err(e) = room_ops::delete_room(&mut env.ws.level, &id) {
            self.rec = None;
            return Err(e);
        }
        self.commit_edit(env, true);
        let next = {
            let start = env.ws.level.level.start_room.clone();
            if env.ws.level.rooms.contains_key(&start) {
                Some(start)
            } else {
                env.ws.level.rooms.keys().next().cloned()
            }
        };
        match next {
            Some(n) => self.goto_room(env, &n, None),
            None => self.room_id.clear(),
        }
        self.say(&format!("Deleted room {id}"));
        Ok(())
    }

    pub fn arm_return_exit(&mut self, from_room: String, from_exit: String, suggestion: Option<room_ops::ExitSuggestion>) {
        self.activate_layer(LayerSel::Entities.index());
        self.set_tool(Tool::Brush);
        self.selected = None;
        self.multi.clear();
        self.entity_kind = match suggestion.map(|s| s.trigger) {
            Some(Trigger::Door) => EntityKind::DoorExit,
            _ => EntityKind::EdgeExit,
        };
        self.armed_link = Some(ArmedLink { from_room: from_room.clone(), from_exit, suggestion });
        self.say(&format!("Place the return exit to {from_room}: click for the suggested spot, or drag to size it"));
    }

    pub fn create_return_exit(&mut self, env: &mut Env) {
        let Some(room) = env.ws.level.rooms.get(&self.room_id) else { return };
        let Some(idx) = self.selected.as_deref().and_then(|id| ops::find_entity(room, self.season, id)) else { return };
        let exit = room.entities.get(self.season)[idx].clone();
        let Entity::Exit { id, to_room, .. } = &exit else { return };
        let Some(target) = env.ws.level.rooms.get(to_room) else {
            self.say("Choose an existing target room first");
            return;
        };
        let suggestion = room_ops::return_exit_suggestion(room, &exit, target);
        let (from_room, from_exit, to_room) = (self.room_id.clone(), id.clone(), to_room.clone());
        self.goto_room(env, &to_room, None);
        self.arm_return_exit(from_room, from_exit, suggestion);
    }
}
