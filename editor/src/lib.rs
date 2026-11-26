use game::render::RoomRenderCache;
use game::world::Checkpoint;
use game::{TextureManager, WorldState, AUTOTILE_SHEETS, BACKDROPS, SINGLE_TILES};
use level_format::{
    delete_room_file, room_path, save_level, save_overview, save_room, validate_level, validate_room, Issue, Season,
    Severity, rename_room_file, Entity,
};
use raylib::prelude::*;
use std::collections::BTreeSet;

pub mod actions;
mod app;
mod canvas;
mod dialogs;
pub mod history;
mod inspector;
pub mod ops;
mod overview;
mod palette;
mod panels;
pub mod room_ops;
pub mod tile_ops;
pub mod ui;

use actions::ActionId;
use dialogs::Dialog;
use history::{EditRecorder, History};
use ops::{EntityKind, LayerSel};
use room_ops::ExitSuggestion;
use tile_ops::{Clip, TileBox};
use ui::Ui;

pub use app::run;

pub mod layout {
    use raylib::prelude::Rectangle;
    pub const TOP_BAR: Rectangle = Rectangle { x: 0.0, y: 0.0, width: 1600.0, height: 40.0 };
    pub const TOOL_STRIP: Rectangle = Rectangle { x: 0.0, y: 40.0, width: 44.0, height: 836.0 };
    pub const PALETTE: Rectangle = Rectangle { x: 44.0, y: 40.0, width: 280.0, height: 836.0 };
    pub const CANVAS: Rectangle = Rectangle { x: 324.0, y: 40.0, width: 976.0, height: 836.0 };
    pub const LAYERS: Rectangle = Rectangle { x: 1300.0, y: 40.0, width: 300.0, height: 290.0 };
    pub const INSPECTOR: Rectangle = Rectangle { x: 1300.0, y: 330.0, width: 300.0, height: 546.0 };
    pub const STATUS_BAR: Rectangle = Rectangle { x: 0.0, y: 876.0, width: 1600.0, height: 24.0 };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Stay,
    Play,
    Quit,
}

pub struct Env<'a> {
    pub ws: &'a mut WorldState,
    pub textures: &'a TextureManager,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Brush,
    Rect,
    Fill,
    Eyedropper,
    Erase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaintMode {
    Terrain,
    Tile,
}

pub struct TilesetEntry {
    pub id: String,
    pub name: String,
    pub folder: String,
    pub autotile_grid: Option<i32>,
    pub cols: i32,
    pub rows: i32,
    pub swatch: Vec<Option<game::render::ResolvedTile>>,
}

impl TilesetEntry {
    pub fn kind_tag(&self) -> &'static str {
        let seasonal = self.is_seasonal();
        match (self.autotile_grid, seasonal) {
            (Some(11), false) => "J11",
            (Some(11), true) => "J11 seasonal",
            (Some(7), false) => "J7",
            (Some(7), true) => "J7 seasonal",
            (Some(_), false) => "AUTO",
            (Some(_), true) => "AUTO seasonal",
            (None, false) => "Single",
            (None, true) => "Single seasonal",
        }
    }

    pub fn is_seasonal(&self) -> bool {
        game::SEASONAL_TILESETS.contains(&self.id.as_str())
    }
}

#[derive(Clone, Debug)]
pub enum Drag {
    None,
    Pan { middle: bool },
    Stroke { right: bool, erase: bool, last: (i32, i32) },
    Place { kind: EntityKind, anchor: (i32, i32) },
    Move { id: String, grab: (i32, i32) },
    MovePlayer { grab: (f32, f32) },
    Resize { id: String, hx: i32, hy: i32 },
    Box { anchor: (i32, i32), entities: bool, press: (f32, f32) },
    Rect { anchor: (i32, i32), erase: bool },
}

#[derive(Clone, Debug)]
pub struct ArmedLink {
    pub from_room: String,
    pub from_exit: String,
    pub suggestion: Option<ExitSuggestion>,
}

pub struct Clipboard {
    pub clip: Clip,
    pub preview: Vec<Option<game::render::ResolvedTile>>,
}

#[derive(Clone, PartialEq)]
pub(crate) struct PreviewKey {
    cell: (i32, i32),
    size: i32,
    erase: bool,
    version: u64,
    paint: Option<level_format::Cell>,
    layer: LayerSel,
    season: Season,
    room: String,
}

pub(crate) struct Preview {
    key: PreviewKey,
    tiles: Vec<(i32, i32, Option<game::render::ResolvedTile>)>,
}

pub struct Editor {
    pub ui: Ui,
    pub room_id: String,
    pub season: Season,
    pub active: LayerSel,
    pub layer_visible: [bool; 5],
    pub layer_locked: [bool; 5],
    pub show_grid: bool,
    pub show_hazards: bool,
    pub tool: Tool,
    prev_tool: Option<Tool>,
    pub paint_mode: PaintMode,
    pub tile_rotation: u8,
    pub entity_rotation: u8,
    pub brush_size_idx: usize,

    pub tilesets: Vec<TilesetEntry>,
    pub terrain_sel: Option<String>,
    pub tile_sheet: usize,
    pub tile_sel: Option<(i32, i32)>,
    pub tile_sel_size: (i32, i32),
    pub tile_sel_drag: Option<(i32, i32)>,
    pub entity_kind: EntityKind,
    pub decoration_image: String,
    pub palette_search: String,
    pub palette_scroll: f32,

    pub view_cx: f32,
    pub view_cy: f32,
    pub zoom: f32,
    pub cursor_cell: Option<(i32, i32)>,
    pub drag: Drag,
    last_stroke_cell: Option<(i32, i32)>,
    preview: Option<Preview>,
    pub selected: Option<String>,
    pub player_selected: bool,
    pub test_spawn: Option<(String, i32, i32)>,
    pub both_seasons: bool,
    pub multi: Vec<String>,
    pub tsel: Option<TileBox>,
    pub clipboard: Option<Clipboard>,
    pub pasting: bool,
    pub recent: Vec<(String, i32, i32)>,
    pub armed_link: Option<ArmedLink>,
    hazards: Option<(u64, Season, String, Vec<(i32, i32)>)>,
    cache: Option<RoomRenderCache>,
    cache_dirty: bool,

    pub history: History,
    rec: Option<EditRecorder>,
    pub dirty_rooms: BTreeSet<String>,
    pub level_dirty: bool,
    pub overview_dirty: bool,
    failed_rooms: BTreeSet<String>,
    pub version: u64,
    pub issues: Vec<Issue>,
    pub level_counts: (usize, usize),
    pub pending_renames: Vec<(String, String)>,
    pub ov_open: bool,
    pub(crate) ov: overview::OverviewState,
    pub last_new_size: (i32, i32),

    pub dialog: Option<Dialog>,
    pub queue: Vec<ActionId>,
    message: Option<(String, f64)>,
    pub(crate) inspector_id_invalid: bool,
    pub(crate) pending_goto: Option<(String, Option<String>)>,
    dialog_fresh: bool,
}

pub const BRUSH_SIZES: [i32; 4] = [1, 2, 3, 5];

impl Editor {
    pub fn new(env: &mut Env) -> Self {
        let tilesets = palette::discover_tilesets(env);
        let terrain_sel = tilesets
            .iter()
            .find(|t| t.autotile_grid.is_some() && t.id.ends_with("stone_tile"))
            .or_else(|| tilesets.iter().find(|t| t.autotile_grid.is_some()))
            .map(|t| t.id.clone());
        let failed_rooms = failed_room_ids(env);
        let note = (!failed_rooms.is_empty()).then(|| {
            format!("{} room file(s) failed to load and will not be touched: {:?}", failed_rooms.len(), failed_rooms)
        });
        let mut ed = Editor {
            ui: Ui::new(),
            room_id: env.ws.room_id.clone(),
            season: env.ws.season,
            active: LayerSel::Tile(level_format::TileLayer::Midground),
            layer_visible: [true; 5],
            layer_locked: [false; 5],
            show_grid: true,
            show_hazards: false,
            tool: Tool::Brush,
            prev_tool: None,
            paint_mode: PaintMode::Terrain,
            tile_rotation: 0,
            entity_rotation: 0,
            brush_size_idx: 0,
            tilesets,
            terrain_sel,
            tile_sheet: 0,
            tile_sel: Some((0, 0)),
            tile_sel_size: (1, 1),
            tile_sel_drag: None,
            entity_kind: EntityKind::Carrot,
            decoration_image: ops::decoration_images().first().map(|s| (*s).to_owned()).unwrap_or_default(),
            palette_search: String::new(),
            palette_scroll: 0.0,
            view_cx: 0.0,
            view_cy: 0.0,
            zoom: 24.0,
            cursor_cell: None,
            drag: Drag::None,
            last_stroke_cell: None,
            preview: None,
            selected: None,
            player_selected: false,
            test_spawn: None,
            both_seasons: false,
            multi: Vec::new(),
            tsel: None,
            clipboard: None,
            pasting: false,
            recent: Vec::new(),
            armed_link: None,
            hazards: None,
            cache: None,
            cache_dirty: true,
            history: History::default(),
            rec: None,
            dirty_rooms: BTreeSet::new(),
            level_dirty: false,
            overview_dirty: false,
            failed_rooms,
            version: 0,
            issues: Vec::new(),
            level_counts: (0, 0),
            pending_renames: Vec::new(),
            ov_open: false,
            ov: overview::OverviewState::default(),
            last_new_size: (64, 32),
            dialog: None,
            queue: Vec::new(),
            message: None,
            inspector_id_invalid: false,
            pending_goto: None,
            dialog_fresh: false,
        };
        if let Some(n) = note {
            ed.say(&n);
        }
        ed.enter(env);
        ed
    }

    pub fn enter(&mut self, env: &mut Env) {
        env.ws.reset_carrots();
        self.ui.blur();
        self.ui.close_popup();
        self.drag = Drag::None;
        self.rec = None;
        self.pasting = false;
        self.ov_open = false;
        self.season = env.ws.season;
        let room = if env.ws.level.rooms.contains_key(&env.ws.room_id) {
            Some(env.ws.room_id.clone())
        } else {
            env.ws.level.rooms.keys().next().cloned()
        };
        if let Some(room) = room {
            let same = room == self.room_id;
            self.room_id = room;
            if !same {
                self.selected = None;
            }
        }
        let (px, py) = env.ws.player_room_pos();
        if env.ws.room_id == self.room_id {
            self.center_on(px + 1.0, py + 1.0);
        } else {
            self.center_room(env);
        }
        self.invalidate();
        self.revalidate(env);
    }

    pub fn play(&mut self, env: &mut Env, from_cursor: bool) -> Outcome {
        self.finish_pending(env);
        self.ui.blur();
        let Some(room) = env.ws.level.rooms.get(&self.room_id) else {
            self.say("There is no room to play in");
            return Outcome::Stay;
        };
        let (rw, rh) = (room.width, room.height);
        env.ws.collected_carrots.clear();
        env.ws.following_carrots.clear();
        let same_room = env.ws.room_id == self.room_id;
        let test_spawn = self.test_spawn.clone().filter(|(room, ..)| *room == self.room_id && !from_cursor);
        env.ws.season = self.season;
        env.ws.assist = true;
        env.ws.assist_checkpoint = None;
        self.pasting = false;
        self.ov_open = false;
        if same_room && !from_cursor && test_spawn.is_none() {
            env.ws.reload_current_room();
        } else {
            let cursor_spot = self
                .cursor_cell
                .filter(|_| self.mouse_over_canvas())
                .map(|(x, y)| (x.clamp(0, (rw - 2).max(0)), y.clamp(0, (rh - 2).max(0))));
            let spot = test_spawn
                .map(|(_, x, y)| (x, y))
                .or(cursor_spot)
                .unwrap_or_else(|| ops::default_player_spot(room, self.season));
            let room_id = self.room_id.clone();
            if from_cursor && cursor_spot.is_some() {
                self.test_spawn = Some((room_id.clone(), spot.0, spot.1));
            }
            env.ws.enter_room(&room_id, spot.0 as f32, spot.1 as f32);
            env.ws.checkpoint =
                Checkpoint { room: room_id, x: spot.0 as f32, y: spot.1 as f32, season: self.season };
        }
        Outcome::Play
    }

    pub fn request_quit(&mut self) -> bool {
        if self.is_dirty() {
            self.open_dialog(Dialog::Unsaved { quit: true });
            false
        } else {
            true
        }
    }

    pub fn say(&mut self, s: &str) {
        self.message = Some((s.to_owned(), self.ui.inp.time));
    }

    pub fn is_dirty(&self) -> bool {
        !self.dirty_rooms.is_empty() || self.level_dirty || self.overview_dirty
    }

    pub fn mouse_over_canvas(&self) -> bool {
        ui::contains(layout::CANVAS, self.ui.inp.mouse)
    }

    pub fn open_dialog(&mut self, dialog: Dialog) {
        self.ui.inp.l_press = false;
        self.ui.blur();
        self.ui.close_popup();
        self.drag = Drag::None;
        self.dialog_fresh = true;
        self.dialog = Some(dialog);
    }

    pub fn begin_edit(&mut self, env: &mut Env, label: impl Into<String>) {
        self.finish_pending(env);
        self.rec = Some(EditRecorder::new(label));
    }

    pub fn touch(&mut self, env: &Env, id: &str) {
        if let Some(rec) = &mut self.rec {
            rec.touch(&env.ws.level, id);
        }
    }

    pub fn touch_meta(&mut self, env: &Env) {
        if let Some(rec) = &mut self.rec {
            rec.touch_meta(&env.ws.level);
        }
    }

    pub fn note_rename(&mut self, from: &str, to: &str) {
        if let Some(rec) = &mut self.rec {
            rec.rename(from, to);
        }
    }

    pub fn commit_edit(&mut self, env: &mut Env, full: bool) {
        if let Some(rec) = self.rec.take() {
            if let Some(edit) = rec.finish(&env.ws.level) {
                for c in &edit.changes {
                    self.dirty_rooms.insert(c.id.clone());
                }
                if let Some(m) = &edit.meta {
                    self.level_dirty |= m.level_changed();
                    self.overview_dirty |= m.overview_changed();
                }
                self.pending_renames.extend(edit.renames.iter().cloned());
                self.history.push(edit);
                self.version += 1;
                env.ws.render_dirty = true;
            }
        }
        if full {
            self.invalidate();
        }
        self.preview = None;
        self.revalidate(env);
    }

    pub fn finish_pending(&mut self, env: &mut Env) {
        if self.rec.is_some() {
            self.commit_edit(env, true);
        }
    }

    pub fn edit_room(&mut self, env: &mut Env, label: impl Into<String>, f: impl FnOnce(&mut level_format::Room)) {
        let id = self.room_id.clone();
        self.begin_edit(env, label);
        self.touch(env, &id);
        if let Some(r) = env.ws.level.rooms.get_mut(&id) {
            f(r);
        }
        self.commit_edit(env, true);
    }

    pub fn do_undo(&mut self, env: &mut Env) {
        self.finish_pending(env);
        if let Some(applied) = self.history.undo(&mut env.ws.level) {
            let label = applied.label.clone();
            self.after_history(env, applied);
            self.say(&format!("Undid: {label}"));
        }
    }

    pub fn do_redo(&mut self, env: &mut Env) {
        self.finish_pending(env);
        if let Some(applied) = self.history.redo(&mut env.ws.level) {
            let label = applied.label.clone();
            self.after_history(env, applied);
            self.say(&format!("Redid: {label}"));
        }
    }

    fn after_history(&mut self, env: &mut Env, applied: history::Applied) {
        for id in applied.ids {
            self.dirty_rooms.insert(id);
        }
        self.level_dirty |= applied.level_changed;
        self.overview_dirty |= applied.overview_changed;
        if applied.forward {
            self.pending_renames.extend(applied.renames);
        } else {
            for r in applied.renames.iter().rev() {
                if let Some(i) = self.pending_renames.iter().rposition(|p| p == r) {
                    self.pending_renames.remove(i);
                }
            }
        }
        self.pasting = false;
        self.multi.retain(|id| ops::find_entity_any(env.ws.level.rooms.get(&self.room_id), id));
        if let Some(t) = &self.tsel {
            let ok = env.ws.level.rooms.get(&t.room).is_some_and(|r| t.clamped(r.width, r.height).is_some());
            if !ok {
                self.tsel = None;
            }
        }
        if !env.ws.level.rooms.contains_key(&self.room_id) {
            if let Some(first) = env.ws.level.rooms.keys().next().cloned() {
                self.room_id = first;
            }
        }
        self.selected = self.selected.take().filter(|id| self.entity_exists(env, id));
        if self.multi.len() < 2 {
            self.multi.clear();
        }
        self.version += 1;
        env.ws.render_dirty = true;
        self.invalidate();
        self.revalidate(env);
    }

    fn entity_exists(&self, env: &Env, id: &str) -> bool {
        env.ws
            .level
            .rooms
            .get(&self.room_id)
            .is_some_and(|r| ops::find_entity(r, self.season, id).is_some())
    }

    pub fn invalidate(&mut self) {
        self.cache_dirty = true;
        self.preview = None;
    }

    pub fn revalidate(&mut self, env: &Env) {
        let (ws, id) = (&*env.ws, &self.room_id);
        self.issues = validate_room(&ws.level, id, &ws.tilesets, &ws.overrides);
        self.level_counts = count_issues(&validate_level(&ws.level, &ws.tilesets, &ws.overrides));
    }

    fn ensure_cache(&mut self, env: &Env) {
        self.ensure_overlay_caches(env);
        if !self.cache_dirty && self.cache.is_some() {
            return;
        }
        self.cache = env
            .ws
            .level
            .rooms
            .get(&self.room_id)
            .map(|room| RoomRenderCache::build(room, self.season, env.textures, &env.ws.overrides));
        self.cache_dirty = false;
    }

    fn ensure_overlay_caches(&mut self, env: &Env) {
        let Some(room) = env.ws.level.rooms.get(&self.room_id) else { return };
        let key = (self.version, self.season, self.room_id.clone());
        if self.show_hazards {
            let fresh = self.hazards.as_ref().is_some_and(|(v, s, r, _)| (*v, *s, r) == (key.0, key.1, &key.2));
            if !fresh {
                self.hazards = Some((key.0, key.1, key.2, tile_ops::hazard_cells(room, self.season, &env.ws.overrides)));
            }
        } else {
            self.hazards = None;
        }
    }

    pub fn goto_room(&mut self, env: &mut Env, id: &str, select: Option<&str>) {
        if !env.ws.level.rooms.contains_key(id) {
            self.say(&format!("Room \"{id}\" does not exist"));
            return;
        }
        self.finish_pending(env);
        self.room_id = id.to_owned();
        self.selected = select.map(str::to_owned);
        self.multi.clear();
        self.tsel = None;
        self.pasting = false;
        self.ov_open = false;
        self.drag = Drag::None;
        self.last_stroke_cell = None;
        self.invalidate();
        self.revalidate(env);
        if let (Some(sel), Some(room)) = (select, env.ws.level.rooms.get(id)) {
            if let Some(i) = ops::find_entity(room, self.season, sel) {
                let (x, y, w, h) = room.entities.get(self.season)[i].rect();
                self.center_on(x as f32 + w as f32 / 2.0, y as f32 + h as f32 / 2.0);
                return;
            }
        }
        self.center_room(env);
    }

    pub fn create_room_linked(
        &mut self,
        env: &mut Env,
        id: &str,
        w: i32,
        h: i32,
        link: Option<(String, String)>,
    ) -> Result<(), String> {
        self.room_id_available(env, id)?;
        ops::valid_size(w, h)?;
        let idc = id.to_owned();
        let season = self.season;
        let src = link.clone();
        self.begin_edit(env, format!("new room {id}"));
        self.touch(env, id);
        if let Some((room, _)) = &src {
            self.touch(env, room);
        }
        env.ws.level.rooms.insert(idc, level_format::Room::new(w, h));
        let mut suggestion = None;
        if let Some((room, exit)) = &src {
            let target = env.ws.level.rooms[id].clone();
            if let Some(r) = env.ws.level.rooms.get_mut(room) {
                if let Some(i) = ops::find_entity(r, season, exit) {
                    suggestion = room_ops::return_exit_suggestion(&r.clone(), &r.entities.get(season)[i].clone(), &target);
                }
                room_ops::link_exit(r, season, exit, id, "");
            }
        }
        self.commit_edit(env, true);
        self.last_new_size = (w, h);
        self.goto_room(env, id, None);
        if let Some((from_room, from_exit)) = link {
            self.arm_return_exit(from_room, from_exit, suggestion);
        }
        self.say(&format!("Created room {id}"));
        Ok(())
    }

    pub fn save(&mut self, env: &mut Env) -> bool {
        self.finish_pending(env);
        if !self.is_dirty() {
            self.say("Nothing to save");
            return true;
        }
        let dir = env.ws.level.dir.clone();
        for (from, to) in std::mem::take(&mut self.pending_renames) {
            if room_path(&dir, &from).exists() && !room_path(&dir, &to).exists() {
                if let Err(e) = rename_room_file(&dir, &from, &to) {
                    eprintln!("[editor] rename {from} -> {to}: {e}");
                }
            }
        }
        let ids: Vec<String> = self.dirty_rooms.iter().cloned().collect();
        let mut written = 0;
        for id in &ids {
            if self.failed_rooms.contains(id) {
                self.dirty_rooms.remove(id);
                continue;
            }
            if let Some(room) = env.ws.level.rooms.get_mut(id) {
                if let Err(e) = save_room(&dir, id, room) {
                    self.say(&format!("Save failed: {e}"));
                    eprintln!("[editor] save failed: {e}");
                    return false;
                }
                self.dirty_rooms.remove(id);
                written += 1;
            }
        }
        for id in &ids {
            if env.ws.level.rooms.contains_key(id) || self.failed_rooms.contains(id) {
                continue;
            }
            if room_path(&dir, id).exists() {
                if let Err(e) = delete_room_file(&dir, id) {
                    self.say(&format!("Save failed: {e}"));
                    eprintln!("[editor] save failed: {e}");
                    return false;
                }
                written += 1;
            }
            self.dirty_rooms.remove(id);
        }
        if self.level_dirty {
            if let Err(e) = save_level(&dir, &env.ws.level.level) {
                self.say(&format!("Save failed: {e}"));
                return false;
            }
            self.level_dirty = false;
        }
        if self.overview_dirty {
            if let Err(e) = save_overview(&dir, &env.ws.level.overview) {
                self.say(&format!("Save failed: {e}"));
                return false;
            }
            self.overview_dirty = false;
        }
        self.revalidate(env);
        let (e, w) = self.level_counts;
        self.say(&format!("Saved {written} room(s). Level: {e} error(s), {w} warning(s)"));
        true
    }

    pub fn action_enabled(&self, id: ActionId, env: &Env) -> bool {
        let tile_layer = self.active.tile().is_some();
        match id {
            ActionId::RotateTile => self.rotation_available(),
            ActionId::Undo => self.history.undo_label().is_some(),
            ActionId::Redo => self.history.redo_label().is_some(),
            ActionId::ToolEyedropper
            | ActionId::ToolErase
            | ActionId::ToolRect
            | ActionId::ToolFill
            | ActionId::PaintModeToggle
            | ActionId::BrushSmaller
            | ActionId::BrushBigger => tile_layer,
            ActionId::DeleteSelected => {
                (self.entity_mode() && (self.selected.is_some() || !self.multi.is_empty()))
                    || (tile_layer && self.tsel.is_some())
            }
            ActionId::Bake | ActionId::Unbake | ActionId::Copy | ActionId::Cut => tile_layer && self.tsel.is_some(),
            ActionId::Paste => tile_layer && self.clipboard.is_some(),
            ActionId::RenameRoom | ActionId::ResizeRoom | ActionId::DeleteRoom => env.ws.level.rooms.contains_key(&self.room_id),
            ActionId::CreateReturnExit => self.selected_exit_target_exists(env),
            _ => true,
        }
    }

    pub fn set_tool(&mut self, tool: Tool) {
        self.tool = tool;
        self.prev_tool = None;
        self.preview = None;
    }

    pub fn activate_layer(&mut self, i: usize) {
        let next = LayerSel::from_index(i);
        if next != self.active {
            self.tsel = None;
            self.multi.clear();
            self.selected = None;
            self.pasting = false;
        }
        self.active = next;
        self.preview = None;
        if self.is_decoration_layer() {
            self.entity_kind = EntityKind::Decoration;
        } else if self.entity_kind == EntityKind::Decoration {
            self.entity_kind = EntityKind::Carrot;
        }
        if self.entity_mode() && !matches!(self.tool, Tool::Select | Tool::Brush) {
            self.tool = Tool::Select;
        }
        if !self.entity_mode() {
            self.selected = None;
        }
    }

    pub fn run_action(&mut self, id: ActionId, env: &mut Env) -> Outcome {
        if !self.action_enabled(id, env) {
            return Outcome::Stay;
        }
        match id {
            ActionId::ToolSelect => self.set_tool(Tool::Select),
            ActionId::ToolBrush => self.set_tool(Tool::Brush),
            ActionId::ToolRect => self.set_tool(Tool::Rect),
            ActionId::ToolFill => self.set_tool(Tool::Fill),
            ActionId::ToolEyedropper => self.set_tool(Tool::Eyedropper),
            ActionId::ToolErase => self.set_tool(Tool::Erase),
            ActionId::PaintModeToggle => {
                self.paint_mode = match self.paint_mode {
                    PaintMode::Terrain => PaintMode::Tile,
                    PaintMode::Tile => PaintMode::Terrain,
                };
                self.preview = None;
            }
            ActionId::RotateTile => self.rotate_by(1),
            ActionId::BrushSmaller => self.brush_size_idx = self.brush_size_idx.saturating_sub(1),
            ActionId::BrushBigger => self.brush_size_idx = (self.brush_size_idx + 1).min(BRUSH_SIZES.len() - 1),
            ActionId::LayerActivate(i) => self.activate_layer(i as usize),
            ActionId::LayerToggleVisible(i) => {
                let i = i as usize;
                self.layer_visible[i] = !self.layer_visible[i];
            }
            ActionId::ToggleScope => self.toggle_scope(env, self.active),
            ActionId::SeasonToggle => self.set_season(env, self.season.other()),
            ActionId::ToggleGrid => self.show_grid = !self.show_grid,
            ActionId::ToggleHazards => self.show_hazards = !self.show_hazards,
            ActionId::FitRoom => {
                if self.ov_open {
                    self.ov_fit(env)
                } else {
                    self.fit_room(env)
                }
            }
            ActionId::GameScale => self.zoom = 24.0,
            ActionId::Overview => self.toggle_overview(env),
            ActionId::SelectAll => self.select_all(env),
            ActionId::Copy => self.copy_selection(env, false),
            ActionId::Cut => self.copy_selection(env, true),
            ActionId::Paste => self.start_paste(),
            ActionId::Bake => self.bake_selection(env, true),
            ActionId::Unbake => self.bake_selection(env, false),
            ActionId::Undo => self.do_undo(env),
            ActionId::Redo => self.do_redo(env),
            ActionId::DeleteSelected => self.delete_selected(env),
            ActionId::Cancel => {
                if self.ov_open {
                    self.ov_open = false;
                } else if self.pasting {
                    self.pasting = false;
                } else if matches!(self.drag, Drag::Place { .. }) {
                    self.drag = Drag::None;
                    self.rec = None;
                } else if !matches!(self.drag, Drag::None) {
                    self.drag = Drag::None;
                    self.commit_edit(env, true);
                } else if self.armed_link.is_some() {
                    self.armed_link = None;
                    self.say("Return exit cancelled");
                } else if self.tsel.is_some() {
                    self.tsel = None;
                } else {
                    self.selected = None;
                    self.multi.clear();
                }
            }
            ActionId::Save => {
                self.save(env);
            }
            ActionId::NewRoom => {
                let size = self.last_new_size;
                let link = self.selected_exit_link(env);
                self.open_dialog(Dialog::new_room_for(size, link));
            }
            ActionId::RoomPicker => self.open_dialog(Dialog::room_picker(env)),
            ActionId::Play => return self.play(env, false),
            ActionId::PlayFromCursor => return self.play(env, true),
            ActionId::Help => self.open_dialog(Dialog::Help),
            ActionId::RenameRoom => self.open_dialog(Dialog::rename(&self.room_id)),
            ActionId::ResizeRoom => {
                if let Some(r) = env.ws.level.rooms.get(&self.room_id) {
                    self.open_dialog(Dialog::resize(r.width, r.height));
                }
            }
            ActionId::DeleteRoom => self.open_dialog(Dialog::DeleteRoom),
            ActionId::CreateReturnExit => self.create_return_exit(env),
        }
        Outcome::Stay
    }

    pub fn set_season(&mut self, env: &Env, season: Season) {
        self.season = season;
        self.invalidate();
        if let Some(sel) = self.selected.clone() {
            if !self.entity_exists(env, &sel) {
                self.selected = None;
            }
        }
    }

    pub fn toggle_scope(&mut self, env: &mut Env, sel: LayerSel) {
        let Some(room) = env.ws.level.rooms.get(&self.room_id) else { return };
        if ops::layer_is_shared(room, sel) {
            self.edit_room(env, format!("{} per-season", sel.label()), |r| ops::convert_to_per_season(r, sel));
            self.say(&format!("{} is now per-season (copied to both)", sel.label()));
        } else {
            let loss = ops::convert_loss(room, sel);
            self.open_dialog(Dialog::Convert { sel, keep: self.season, loss });
        }
    }

    pub fn selected_exit_target_exists(&self, env: &Env) -> bool {
        let Some(room) = env.ws.level.rooms.get(&self.room_id) else { return false };
        let Some(id) = self.selected.as_deref() else { return false };
        ops::find_entity(room, self.season, id)
            .is_some_and(|i| matches!(&room.entities.get(self.season)[i], Entity::Exit { to_room, .. } if env.ws.level.rooms.contains_key(to_room)))
    }

    pub fn selected_exit_link(&self, env: &Env) -> Option<(String, String)> {
        let room = env.ws.level.rooms.get(&self.room_id)?;
        let i = ops::find_entity(room, self.season, self.selected.as_deref()?)?;
        room.entities.get(self.season)[i].is_exit().then(|| (self.room_id.clone(), room.entities.get(self.season)[i].id().to_owned()))
    }

    pub fn delete_selected(&mut self, env: &mut Env) {
        if !self.entity_mode() {
            self.clear_selection_tiles(env);
            return;
        }
        let ids = if self.multi.len() > 1 { std::mem::take(&mut self.multi) } else { self.selected.iter().cloned().collect() };
        if !ids.is_empty() {
            self.delete_entities(env, &ids);
            self.selected = None;
        }
    }

    pub fn frame(
        &mut self,
        rl: &mut RaylibHandle,
        thread: &RaylibThread,
        env: &mut Env,
    ) -> Outcome {
        self.ui.begin_frame(rl);
        self.ui.locked = self.dialog.is_some();
        let mut outcome = Outcome::Stay;
        if self.dialog.is_none() && !self.ui.text_focused() && !self.ui.popup_open() {
            for id in self.shortcuts_pressed() {
                if self.ov_open && !overview::allows(id) {
                    continue;
                }
                let o = self.run_action(id, env);
                if o != Outcome::Stay {
                    outcome = o;
                }
            }
        }
        if self.ov_open {
            self.overview_input(env);
        } else {
            self.canvas_input(env);
        }
        {
            let mut d = rl.begin_drawing(thread);
            let o = self.draw(&mut d, env);
            if o != Outcome::Stay {
                outcome = o;
            }
        }
        for id in std::mem::take(&mut self.queue) {
            let o = self.run_action(id, env);
            if o != Outcome::Stay {
                outcome = o;
            }
        }
        if let Some((room, exit)) = self.pending_goto.take() {
            self.goto_room(env, &room, exit.as_deref());
        }
        outcome
    }

    fn shortcuts_pressed(&self) -> Vec<ActionId> {
        let inp = &self.ui.inp;
        let mut out = Vec::new();
        for a in actions::ACTIONS {
            for s in a.keys {
                if inp.pressed(s.key) && inp.ctrl == s.ctrl && inp.shift == s.shift && inp.alt == s.alt {
                    out.push(a.id);
                }
            }
        }
        out.dedup();
        out
    }

    fn draw(&mut self, d: &mut RaylibDrawHandle, env: &mut Env) -> Outcome {
        d.clear_background(ui::PANEL_BG);
        self.ui.in_dialog = false;
        if self.ov_open {
            self.draw_overview(d, env);
        } else {
            self.ensure_cache(env);
            self.draw_canvas(d, env);
            self.draw_palette(d, env);
            self.draw_tool_strip(d, env);
            self.draw_layers(d, env);
            self.draw_inspector(d, env);
        }
        self.draw_top_bar(d, env);
        self.draw_status_bar(d, env);
        self.ui.end_frame(d);
        self.draw_dialog(d, env)
    }
}

fn count_issues(issues: &[Issue]) -> (usize, usize) {
    let e = issues.iter().filter(|i| i.severity == Severity::Error).count();
    (e, issues.len() - e)
}

fn failed_room_ids(env: &Env) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    if let Ok(rd) = std::fs::read_dir(env.ws.level.dir.join("rooms")) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "ron") {
                if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                    if !env.ws.level.rooms.contains_key(stem) {
                        out.insert(stem.to_owned());
                    }
                }
            }
        }
    }
    out
}
