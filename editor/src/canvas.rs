use super::layout::CANVAS;
use super::ops::{self, EntityKind, LayerSel};
use super::ui::{self, contains, rect, text, AMBER, WINTER_BLUE};
use super::*;
use game::pixels_per_world_unit;
use super::tile_ops::{self, TileBox};
use game::render::{draw_lady_px, draw_picnic_basket_px, draw_bowtie_px, draw_double_jump_bowtie_px, draw_carrot_on_tile, draw_jumpshroom_px, draw_checkpoint_px, draw_hole_back_px, draw_hole_front_px, draw_layer, draw_resolved_px, resolve_cell, VisibleRect};
use level_format::{arrival_rect, direction_vector, BED_TILES, CHAIR_TILES, CLOUD_TILES, TV_TILES, Cell, Entity, Room, TileLayer, Trigger};

pub const ZOOMS: [f32; 6] = [8.0, 16.0, 24.0, 32.0, 48.0, 64.0];

const CYAN: Color = Color::new(0, 200, 220, 255);
const ORANGE: Color = Color::new(255, 140, 0, 255);

fn fade(c: Color, a: u8) -> Color {
    Color::new(c.r, c.g, c.b, (c.a as u32 * a as u32 / 255) as u8)
}

impl Editor {

    fn origin(&self) -> (f32, f32) {
        (CANVAS.x + CANVAS.width / 2.0, CANVAS.y + CANVAS.height / 2.0)
    }

    pub fn to_screen(&self, rx: f32, ry: f32) -> (f32, f32) {
        let (ox, oy) = self.origin();
        (ox + (rx - self.view_cx) * self.zoom, oy - (ry - self.view_cy) * self.zoom)
    }

    pub fn to_room(&self, sx: f32, sy: f32) -> (f32, f32) {
        let (ox, oy) = self.origin();
        (self.view_cx + (sx - ox) / self.zoom, self.view_cy - (sy - oy) / self.zoom)
    }

    pub fn cell_at(&self, p: Vector2) -> (i32, i32) {
        let (rx, ry) = self.to_room(p.x, p.y);
        (rx.floor() as i32, ry.floor() as i32)
    }

    pub fn rect_f(&self, x: f32, y: f32, w: f32, h: f32) -> Rectangle {
        let (sx, sy) = self.to_screen(x, y + h);
        rect(sx, sy, w * self.zoom, h * self.zoom)
    }

    pub fn cell_rect(&self, x: i32, y: i32, w: i32, h: i32) -> Rectangle {
        self.rect_f(x as f32, y as f32, w as f32, h as f32)
    }

    pub fn center_on(&mut self, rx: f32, ry: f32) {
        self.view_cx = rx;
        self.view_cy = ry;
    }

    pub fn center_room(&mut self, env: &Env) {
        if let Some(r) = env.ws.level.rooms.get(&self.room_id) {
            self.center_on(r.width as f32 / 2.0, r.height as f32 / 2.0);
        }
    }

    pub fn fit_room(&mut self, env: &Env) {
        if let Some(r) = env.ws.level.rooms.get(&self.room_id) {
            let zx = (CANVAS.width - 48.0) / r.width.max(1) as f32;
            let zy = (CANVAS.height - 48.0) / r.height.max(1) as f32;
            self.zoom = zx.min(zy).clamp(2.0, 64.0);
            self.center_on(r.width as f32 / 2.0, r.height as f32 / 2.0);
        }
    }

    pub(super) fn zoom_step(&mut self, up: bool, around: Vector2) {
        let (rx, ry) = self.to_room(around.x, around.y);
        let next = if up {
            ZOOMS.iter().copied().find(|z| *z > self.zoom + 0.01).unwrap_or(64.0)
        } else {
            ZOOMS.iter().rev().copied().find(|z| *z < self.zoom - 0.01).unwrap_or(8.0)
        };
        self.zoom = next;
        let (ox, oy) = self.origin();
        self.view_cx = rx - (around.x - ox) / next;
        self.view_cy = ry + (around.y - oy) / next;
    }

    pub fn brush_size(&self) -> i32 {
        super::BRUSH_SIZES[self.brush_size_idx]
    }

    pub(super) fn paint_blocker(&self) -> Option<&'static str> {
        let i = self.active.index();
        if self.layer_locked[i] {
            Some("Layer is locked")
        } else if !self.layer_visible[i] {
            Some("Layer is hidden")
        } else {
            None
        }
    }

    pub fn tile_stamp(&self) -> Option<super::tile_ops::Clip> {
        if self.paint_mode != PaintMode::Tile || self.tile_sel_size == (1, 1) {
            return None;
        }
        let (c0, r0) = self.tile_sel?;
        let t = self.tilesets.get(self.tile_sheet)?;
        let (w, h) = self.tile_sel_size;
        let mut cells = vec![None; (w * h) as usize];
        for dr in 0..h {
            for dc in 0..w {
                let (c, r) = (c0 + dc, r0 + dr);
                if c < t.cols && r < t.rows {
                    cells[((h - 1 - dr) * w + dc) as usize] = Some(Cell::Fixed(t.id.clone(), c, r));
                }
            }
        }
        Some(super::tile_ops::Clip { w, h, cells }.rotated(self.tile_rotation))
    }

    fn place_stamp(&mut self, env: &mut Env, clip: super::tile_ops::Clip, cell: (i32, i32)) {
        let LayerSel::Tile(layer) = self.active else { return };
        let (ox, oy) = (cell.0 - clip.w / 2, cell.1 - clip.h / 2);
        let seasons = self.paint_seasons();
        self.edit_room(env, format!("place tiles ({})", self.active.label()), |room| {
            for season in seasons {
                super::tile_ops::paste(room.layer_mut(layer).get_mut(season), &clip, ox, oy);
            }
        });
    }

    pub fn terrain_is_single(&self) -> bool {
        self.terrain_sel
            .as_deref()
            .and_then(|id| self.tilesets.iter().find(|t| t.id == id))
            .is_some_and(|t| t.autotile_grid.is_none())
    }

    fn placing_rotatable_entity(&self) -> bool {
        self.active == LayerSel::Entities && self.tool == Tool::Brush && self.entity_kind.rotates()
    }

    pub fn rotation_available(&self) -> bool {
        self.placing_rotatable_entity()
            || (self.active.tile().is_some() && (self.paint_mode == PaintMode::Tile || self.terrain_is_single()))
    }

    pub fn rotate_by(&mut self, quarter_turns: u8) {
        if self.placing_rotatable_entity() {
            self.entity_rotation = (self.entity_rotation + quarter_turns) % 4;
            self.say(&format!("Rotation: {} degrees", self.entity_rotation as i32 * 90));
            return;
        }
        self.tile_rotation = (self.tile_rotation + quarter_turns) % 4;
        self.preview = None;
        self.say(&format!("Tile rotation: {} degrees", self.tile_rotation as i32 * 90));
    }

    pub fn paint_cell(&self) -> Result<Cell, &'static str> {
        match self.paint_mode {
            PaintMode::Terrain => {
                let id = self.terrain_sel.clone().ok_or("Pick a tileset in the palette first")?;
                if self.terrain_is_single() {
                    Ok(Cell::fixed(id, 0, 0, self.tile_rotation))
                } else {
                    Ok(Cell::Auto(id))
                }
            }
            PaintMode::Tile => {
                let (col, row) = self.tile_sel.ok_or("Pick a tile in the palette first")?;
                let t = self.tilesets.get(self.tile_sheet).ok_or("No tilesets found")?;
                Ok(Cell::fixed(t.id.clone(), col, row, self.tile_rotation))
            }
        }
    }

    fn apply_path(&mut self, env: &mut Env, path: &[(i32, i32)], erase: bool) {
        let paint = if erase { None } else { self.paint_cell().ok() };
        let size = self.brush_size();
        let mut cells: Vec<(i32, i32)> = Vec::new();
        for &(x, y) in path {
            cells.extend(ops::brush_cells(x, y, size));
        }
        self.apply_paint(env, &cells, paint.as_ref());
    }

    fn paint_seasons(&self) -> Vec<Season> {
        if self.both_seasons {
            vec![self.season, self.season.other()]
        } else {
            vec![self.season]
        }
    }

    pub(super) fn apply_paint(&mut self, env: &mut Env, cells: &[(i32, i32)], paint: Option<&Cell>) {
        let LayerSel::Tile(layer) = self.active else { return };
        let ws = &mut *env.ws;
        let Some(room) = ws.level.rooms.get_mut(&self.room_id) else { return };
        let other = self.both_seasons.then(|| self.season.other());
        if let Some(other) = other {
            ops::paint(room, layer, other, cells, paint);
        }
        if let Some((x0, y0, x1, y1)) = ops::paint(room, layer, self.season, cells, paint) {
            self.version += 1;
            ws.render_dirty = true;
            if let Some(cache) = &mut self.cache {
                cache.rebuild_cells(room, self.season, env.textures, &ws.overrides, layer, x0, y0, x1, y1);
            }
        }
    }

    fn paint_for(&mut self, erase: bool) -> Option<Option<Cell>> {
        if erase {
            return Some(None);
        }
        match self.paint_cell() {
            Ok(c) => Some(Some(c)),
            Err(msg) => {
                self.say(msg);
                None
            }
        }
    }

    fn paint_edit(&mut self, env: &mut Env, verb: &str, cells: &[(i32, i32)], paint: Option<&Cell>) {
        self.begin_edit(env, format!("{verb} ({})", self.active.label()));
        let room_id = self.room_id.clone();
        self.touch(env, &room_id);
        self.apply_paint(env, cells, paint);
        self.commit_edit(env, false);
    }

    fn do_fill(&mut self, env: &mut Env, cell: (i32, i32), erase: bool) {
        let LayerSel::Tile(layer) = self.active else { return };
        let Some(paint) = self.paint_for(erase) else { return };
        let Some(room) = env.ws.level.rooms.get(&self.room_id) else { return };
        let region = tile_ops::flood_region(room.layer(layer).get(self.season), cell.0, cell.1);
        if !region.is_empty() {
            self.paint_edit(env, if erase { "flood clear" } else { "fill" }, &region, paint.as_ref());
        }
    }

    fn do_rect(&mut self, env: &mut Env, anchor: (i32, i32), cell: (i32, i32), erase: bool) {
        let Some(paint) = self.paint_for(erase) else { return };
        let cells = tile_ops::rect_cells(anchor.0, anchor.1, cell.0, cell.1);
        self.paint_edit(env, if erase { "clear rectangle" } else { "rectangle" }, &cells, paint.as_ref());
    }

    fn finish_box(&mut self, env: &mut Env, anchor: (i32, i32), cell: (i32, i32), entities: bool, moved: bool) {
        let Some(room) = env.ws.level.rooms.get(&self.room_id) else { return };
        if !moved {
            self.tsel = None;
            self.selected = None;
            self.multi.clear();
            return;
        }
        if entities {
            let (x0, y0, w, h) = span(anchor, cell);
            let ids: Vec<String> = room
                .entities
                .get(self.season)
                .iter()
                .filter(|e| {
                    if matches!(e, Entity::Decoration { .. }) != self.is_decoration_layer() {
                        return false;
                    }
                    let (ex, ey, ew, eh) = e.rect();
                    ex < x0 + w && ex + ew > x0 && ey < y0 + h && ey + eh > y0
                })
                .map(|e| e.id().to_owned())
                .collect();
            self.multi.clear();
            self.selected = None;
            match ids.len() {
                0 => {}
                1 => self.selected = ids.into_iter().next(),
                n => {
                    self.multi = ids;
                    self.say(&format!("{n} entities selected"));
                }
            }
        } else if let LayerSel::Tile(layer) = self.active {
            self.tsel = TileBox::new(&self.room_id, layer, anchor, cell).clamped(room.width, room.height);
        }
    }

    fn start_stroke(&mut self, env: &mut Env, right: bool, erase: bool, cell: (i32, i32)) {
        if !matches!(self.active, LayerSel::Tile(_)) || self.paint_for(erase).is_none() {
            return;
        }
        let verb = if erase { "erase" } else { "paint" };
        self.begin_edit(env, format!("{verb} ({})", self.active.label()));
        let room = self.room_id.clone();
        self.touch(env, &room);
        let path = match (self.ui.inp.shift, self.last_stroke_cell) {
            (true, Some(last)) => ops::line_cells(last.0, last.1, cell.0, cell.1),
            _ => vec![cell],
        };
        self.apply_path(env, &path, erase);
        self.drag = Drag::Stroke { right, erase, last: cell };
        self.last_stroke_cell = Some(cell);
    }

    fn pick_cell(&mut self, env: &Env, cell: (i32, i32)) {
        let LayerSel::Tile(layer) = self.active else { return };
        let Some(room) = env.ws.level.rooms.get(&self.room_id) else { return };
        match ops::cell_at(room, layer, self.season, cell.0, cell.1).cloned() {
            Some(Cell::Auto(id)) => {
                self.paint_mode = PaintMode::Terrain;
                self.say(&format!("Picked {id} (terrain)"));
                self.terrain_sel = Some(id);
            }
            Some(cell @ (Cell::Fixed(..) | Cell::Rotated(..))) => {
                let (id, (col, row)) = (cell.tileset().to_owned(), cell.fixed_pos().unwrap_or((0, 0)));
                self.tile_rotation = cell.rotation();
                self.paint_mode = PaintMode::Tile;
                if let Some(i) = self.tilesets.iter().position(|t| t.id == id) {
                    self.tile_sheet = i;
                }
                self.tile_sel = Some((col, row));
                self.tile_sel_size = (1, 1);
                self.note_recent(&id, col, row);
                self.say(&format!("Picked {id} ({col}, {row})"));
            }
            None => self.say("Nothing to pick here"),
        }
        if let Some(prev) = self.prev_tool.take() {
            self.tool = prev;
        }
    }

    fn exit_handle_at(&self, r: Rectangle, p: Vector2) -> Option<(i32, i32)> {
        let xs = [(r.x, -1), (r.x + r.width / 2.0, 0), (r.x + r.width, 1)];
        let ys = [(r.y + r.height, -1), (r.y + r.height / 2.0, 0), (r.y, 1)];
        for (sy, ty) in ys {
            for (sx, tx) in xs {
                let (hx, hy) = (tx, -ty);
                if (hx, hy) == (0, 0) {
                    continue;
                }
                if (p.x - sx).abs() <= 6.0 && (p.y - sy).abs() <= 6.0 {
                    return Some((hx, hy));
                }
            }
        }
        None
    }

    fn selected_index(&self, env: &Env) -> Option<usize> {
        let id = self.selected.as_deref()?;
        let room = env.ws.level.rooms.get(&self.room_id)?;
        ops::find_entity(room, self.season, id)
    }

    pub(super) fn canvas_input(&mut self, env: &mut Env) {
        let inp = self.ui.inp.clone();
        let over = self.ui.active() && contains(CANVAS, inp.mouse) ;
        let dragging = !matches!(self.drag, Drag::None);
        self.cursor_cell = (over || dragging).then(|| self.cell_at(inp.mouse));

        if self.ui.active() && !self.ui.text_focused() && !inp.ctrl && (inp.arrows.x != 0.0 || inp.arrows.y != 0.0) {
            let speed = if inp.shift { 1500.0 } else { 500.0 } * inp.dt / self.zoom;
            self.view_cx += inp.arrows.x * speed;
            self.view_cy -= inp.arrows.y * speed;
        }

        match self.drag.clone() {
            Drag::None => {}
            Drag::Pan { middle } => {
                if (middle && inp.m_down) || (!middle && inp.l_down) {
                    self.view_cx -= inp.delta.x / self.zoom;
                    self.view_cy += inp.delta.y / self.zoom;
                } else {
                    self.drag = Drag::None;
                }
                return;
            }
            Drag::Stroke { right, erase, last } => {
                let held = if right { inp.r_down } else { inp.l_down };
                let cell = self.cell_at(inp.mouse);
                if held {
                    if cell != last {
                        let path = ops::line_cells(last.0, last.1, cell.0, cell.1);
                        self.apply_path(env, &path, erase);
                        self.drag = Drag::Stroke { right, erase, last: cell };
                        self.last_stroke_cell = Some(cell);
                    }
                } else {
                    self.drag = Drag::None;
                    self.commit_edit(env, false);
                }
                return;
            }
            Drag::Place { kind, anchor } => {
                if !inp.l_down {
                    let cell = self.cell_at(inp.mouse);
                    self.drag = Drag::None;
                    let suggested = self.armed_link.as_ref().and_then(|a| a.suggestion).filter(|s| {
                        cell == anchor && (s.trigger == Trigger::Door) == (kind == EntityKind::DoorExit)
                    });
                    match suggested {
                        Some(s) => self.finish_place(env, kind, s.x, s.y, s.w, s.h),
                        None => {
                            let (x, y, w, h) = span(anchor, cell);
                            self.finish_place(env, kind, x, y, w, h)
                        }
                    }
                }
                return;
            }
            Drag::MovePlayer { grab } => {
                if inp.l_down {
                    let (mx, my) = self.to_room(inp.mouse.x, inp.mouse.y);
                    if let Some(room) = env.ws.level.rooms.get(&self.room_id) {
                        let (rw, rh) = (room.width, room.height);
                        let x = ((mx - grab.0).round() as i32).clamp(0, (rw - 2).max(0));
                        let y = ((my - grab.1).round() as i32).clamp(0, (rh - 2).max(0));
                        let p = &mut env.ws.player;
                        *p = game::player::spawn(x as f32, rh as f32 - y as f32 - game::player::TileSpace::size(p).y);
                    }
                } else {
                    self.drag = Drag::None;
                }
                return;
            }
            Drag::Move { id, grab } => {
                let cell = self.cell_at(inp.mouse);
                if inp.l_down {
                    let season = self.season;
                    if let Some(room) = env.ws.level.rooms.get_mut(&self.room_id) {
                        if let Some(i) = ops::find_entity(room, season, &id) {
                            let (ex, ey) = room.entities.get(season)[i].pos();
                            let (nx, ny) = (cell.0 - grab.0, cell.1 - grab.1);
                            let (cx, cy) = {
                                let (w, h) = room.entities.get(season)[i].size();
                                ops::clamp_pos(room, nx, ny, w, h)
                            };
                            if (cx, cy) != (ex, ey) {
                                ops::move_entity(room, season, i, nx, ny);
                                self.version += 1;
                            }
                        }
                    }
                } else {
                    self.drag = Drag::None;
                    self.commit_edit(env, true);
                }
                return;
            }
            Drag::Box { anchor, entities, press } => {
                let cell = self.cell_at(inp.mouse);
                if !inp.l_down {
                    self.drag = Drag::None;
                    let moved = (inp.mouse.x - press.0).abs() > 4.0 || (inp.mouse.y - press.1).abs() > 4.0;
                    self.finish_box(env, anchor, cell, entities, moved);
                }
                return;
            }
            Drag::Rect { anchor, erase } => {
                let held = if erase { inp.r_down } else { inp.l_down };
                if !held {
                    let cell = self.cell_at(inp.mouse);
                    self.drag = Drag::None;
                    self.do_rect(env, anchor, cell, erase);
                }
                return;
            }
            Drag::Resize { id, hx, hy } => {
                let cell = self.cell_at(inp.mouse);
                if inp.l_down {
                    let season = self.season;
                    if let Some(room) = env.ws.level.rooms.get_mut(&self.room_id) {
                        if let Some(i) = ops::find_entity(room, season, &id) {
                            let (x, y, w, h) = room.entities.get(season)[i].rect();
                            let (mut l, mut r, mut b, mut t) = (x, x + w, y, y + h);
                            if hx < 0 {
                                l = cell.0.min(r - 1).max(0);
                            } else if hx > 0 {
                                r = (cell.0 + 1).max(l + 1).min(room.width);
                            }
                            if hy < 0 {
                                b = cell.1.min(t - 1).max(0);
                            } else if hy > 0 {
                                t = (cell.1 + 1).max(b + 1).min(room.height);
                            }
                            ops::set_exit_rect(room, season, i, l, b, r - l, t - b);
                            self.version += 1;
                        }
                    }
                } else {
                    self.drag = Drag::None;
                    self.commit_edit(env, true);
                }
                return;
            }
        }

        if !over {
            return;
        }
        if inp.wheel != 0.0 && self.rotation_available() {
            self.rotate_by(if inp.wheel > 0.0 { 1 } else { 3 });
        }
        if inp.m_press || (inp.space_down && inp.l_press) {
            self.drag = Drag::Pan { middle: inp.m_press };
            return;
        }
        if !(inp.l_press || inp.r_press) {
            return;
        }
        let cell = self.cell_at(inp.mouse);
        if self.pasting {
            if inp.l_press {
                self.drop_paste(env, cell);
            } else if inp.r_press {
                self.pasting = false;
            }
            return;
        }
        match self.edit_target() {
            LayerSel::Tile(_) => self.tile_press(env, cell, inp.l_press, inp.r_press, inp.alt),
            LayerSel::Entities => self.entity_press(env, cell, inp.l_press, inp.r_press),
        }
    }

    pub fn is_decoration_layer(&self) -> bool {
        self.active == LayerSel::Tile(TileLayer::Decoration)
    }

    pub fn entity_mode(&self) -> bool {
        self.active == LayerSel::Entities || self.is_decoration_layer()
    }

    fn edit_target(&self) -> LayerSel {
        if self.entity_mode() {
            LayerSel::Entities
        } else {
            self.active
        }
    }

    fn tile_press(&mut self, env: &mut Env, cell: (i32, i32), left: bool, right: bool, alt: bool) {
        if left && alt {
            self.pick_cell(env, cell);
            return;
        }
        if let Some(why) = self.paint_blocker() {
            if matches!(self.tool, Tool::Brush | Tool::Erase | Tool::Rect | Tool::Fill) {
                self.say(why);
            }
            return;
        }
        match (self.tool, left, right) {
            (Tool::Select, true, _) => {
                let m = self.ui.inp.mouse;
                self.drag = Drag::Box { anchor: cell, entities: false, press: (m.x, m.y) };
            }
            (Tool::Rect, true, _) => {
                if let Err(msg) = self.paint_cell() {
                    self.say(msg);
                } else {
                    self.drag = Drag::Rect { anchor: cell, erase: false };
                }
            }
            (Tool::Rect, _, true) => self.drag = Drag::Rect { anchor: cell, erase: true },
            (Tool::Fill, true, _) => self.do_fill(env, cell, false),
            (Tool::Fill, _, true) => self.do_fill(env, cell, true),
            (Tool::Brush, true, _) => match self.tile_stamp() {
                Some(clip) => self.place_stamp(env, clip, cell),
                None => self.start_stroke(env, false, false, cell),
            },
            (Tool::Brush, _, true) => self.start_stroke(env, true, true, cell),
            (Tool::Erase, true, _) => self.start_stroke(env, false, true, cell),
            (Tool::Eyedropper, true, _) => self.pick_cell(env, cell),
            _ => {}
        }
    }

    fn entity_press(&mut self, env: &mut Env, cell: (i32, i32), left: bool, right: bool) {
        let i = self.active.index();
        if self.layer_locked[i] || !self.layer_visible[i] {
            let why = self.paint_blocker().unwrap_or("Layer is locked");
            self.say(why);
            return;
        }
        let season = self.season;
        let Some(room) = env.ws.level.rooms.get(&self.room_id) else { return };
        let hit = ops::entity_at(room, season, cell.0, cell.1, self.is_decoration_layer());
        match (self.tool, left, right) {
            (Tool::Select, true, _) if env.ws.room_id == self.room_id && {
                let (px, py) = env.ws.player_room_pos();
                let (mx, my) = self.to_room(self.ui.inp.mouse.x, self.ui.inp.mouse.y);
                mx >= px && mx < px + 2.0 && my >= py && my < py + 2.0
            } =>
            {
                let (px, py) = env.ws.player_room_pos();
                let (mx, my) = self.to_room(self.ui.inp.mouse.x, self.ui.inp.mouse.y);
                self.selected = None;
                self.multi.clear();
                self.player_selected = true;
                self.drag = Drag::MovePlayer { grab: (mx - px, my - py) };
            }
            (Tool::Select, true, _) => {
                self.player_selected = false;
                if let Some(idx) = self.selected_index(env) {
                    let e = &room.entities.get(season)[idx];
                    if e.is_exit() {
                        let (x, y, w, h) = e.rect();
                        let sr = self.cell_rect(x, y, w, h);
                        if let Some((hx, hy)) = self.exit_handle_at(sr, self.ui.inp.mouse) {
                            let id = e.id().to_owned();
                            self.begin_edit(env, format!("resize {id}"));
                            let rid = self.room_id.clone();
                            self.touch(env, &rid);
                            self.drag = Drag::Resize { id, hx, hy };
                            return;
                        }
                    }
                }
                match hit {
                    Some(idx) => {
                        let e = &room.entities.get(season)[idx];
                        let id = e.id().to_owned();
                        let (ex, ey) = e.pos();
                        self.selected = Some(id.clone());
                        self.multi.clear();
                        self.begin_edit(env, format!("move {id}"));
                        let rid = self.room_id.clone();
                        self.touch(env, &rid);
                        self.drag = Drag::Move { id, grab: (cell.0 - ex, cell.1 - ey) };
                    }
                    None => {
                        let m = self.ui.inp.mouse;
                        self.selected = None;
                        self.multi.clear();
                        self.drag = Drag::Box { anchor: cell, entities: true, press: (m.x, m.y) };
                    }
                }
            }
            (Tool::Brush, true, _) => {
                let kind = self.entity_kind;
                if kind.is_exit() {
                    self.drag = Drag::Place { kind, anchor: cell };
                } else {
                    self.finish_place(env, kind, cell.0, cell.1, 1, 1);
                }
            }
            (Tool::Brush, _, true) | (Tool::Erase, true, _) => {
                if hit.is_none() && self.test_spawn_at(cell) {
                    self.test_spawn = None;
                    self.say("Test spawn removed");
                }
                if let Some(idx) = hit {
                    let id = room.entities.get(season)[idx].id().to_owned();
                    self.delete_entities(env, std::slice::from_ref(&id));
                    if self.selected.as_deref() == Some(id.as_str()) {
                        self.selected = None;
                    }
                }
            }
            _ => {}
        }
    }

    pub(super) fn delete_entities(&mut self, env: &mut Env, ids: &[String]) {
        let season = self.season;
        let label = if ids.len() > 1 { format!("delete {} entities", ids.len()) } else { format!("delete {}", ids[0]) };
        self.edit_room(env, label, |r| {
            for id in ids {
                if let Some(i) = ops::find_entity(r, season, id) {
                    ops::delete_entity(r, season, i);
                }
            }
        });
    }

    fn decoration_cells(&self, env: &Env) -> (i32, i32) {
        let tile = texture_helpers::TILE_SIZE;
        env.textures
            .single_tile_in(&self.decoration_image, game::render::tile_season(self.season))
            .map_or((1, 1), |t| ((t.width + tile - 1) / tile, (t.height + tile - 1) / tile))
    }

    fn place_test_spawn(&mut self, env: &Env, x: i32, y: i32) {
        let Some(room) = env.ws.level.rooms.get(&self.room_id) else { return };
        let (x, y) = ops::clamp_pos(room, x, y, 2, 2);
        self.test_spawn = Some((self.room_id.clone(), x, y));
        self.say("Test spawn placed (session only, never saved)");
    }

    fn test_spawn_at(&self, (cx, cy): (i32, i32)) -> bool {
        self.test_spawn.as_ref().is_some_and(|(room, x, y)| *room == self.room_id && (*x..*x + 2).contains(&cx) && (*y..*y + 2).contains(&cy))
    }

    fn finish_place(&mut self, env: &mut Env, kind: EntityKind, x: i32, y: i32, w: i32, h: i32) {
        if kind == EntityKind::Spawn {
            self.place_test_spawn(env, x, y);
            return;
        }
        let season = self.season;
        let armed = if kind.is_exit() { self.armed_link.take() } else { None };
        let room_id = self.room_id.clone();
        self.begin_edit(env, format!("place {}", kind.label().to_lowercase()));
        self.touch(env, &room_id);
        if let Some(a) = &armed {
            self.touch(env, &a.from_room);
        }
        let (w, h) = match kind {
            EntityKind::Decoration => self.decoration_cells(env),
            EntityKind::Bounceshroom | EntityKind::Hideshroom => (2, 2),
            EntityKind::Cloud => CLOUD_TILES,
            EntityKind::Chair => CHAIR_TILES,
            EntityKind::Bed => BED_TILES,
            EntityKind::Tv => TV_TILES,
            _ => (w, h),
        };
        let image = self.decoration_image.clone();
        let mut new_id = String::new();
        if let Some(room) = env.ws.level.rooms.get_mut(&room_id) {
            let sized = kind.is_exit() || kind == EntityKind::Decoration || kind.is_shroom() || kind == EntityKind::Cloud || kind == EntityKind::Chair || kind == EntityKind::Bed || kind == EntityKind::Tv;
            let (cx, cy) = ops::clamp_pos(room, x, y, if sized { w } else { 1 }, if sized { h } else { 1 });
            let e = ops::new_entity(room, kind, &image, self.entity_rotation, cx, cy, w, h);
            new_id = e.id().to_owned();
            ops::place_entity(room, season, e);
            if let Some(a) = &armed {
                room_ops::link_exit(room, season, &new_id, &a.from_room, &a.from_exit);
            }
        }
        if let Some(a) = &armed {
            let exits_here = ops::exit_ids(&env.ws.level, &room_id, season);
            if let Some(src) = env.ws.level.rooms.get_mut(&a.from_room) {
                if let Some(i) = ops::find_entity(src, season, &a.from_exit) {
                    if let Entity::Exit { to_room, to_exit, .. } = &mut src.entities.get_mut(season)[i] {
                        if *to_room == room_id && (to_exit.is_empty() || !exits_here.contains(to_exit)) {
                            *to_exit = new_id.clone();
                        }
                    }
                }
            }
        }
        self.commit_edit(env, true);
        self.selected = Some(new_id);
        self.multi.clear();
    }

    fn update_preview(&mut self, env: &mut Env) {
        let LayerSel::Tile(layer) = self.active else {
            self.preview = None;
            return;
        };
        let over = self.ui.active() && contains(CANVAS, self.ui.inp.mouse);
        let erase_now = self.tool == Tool::Erase || (self.tool == Tool::Brush && self.ui.inp.r_down);
        let show = over
            && matches!(self.tool, Tool::Brush | Tool::Erase)
            && self.paint_blocker().is_none()
            && !matches!(self.drag, Drag::Pan { .. });
        let (Some(cell), true) = (self.cursor_cell, show) else {
            self.preview = None;
            return;
        };
        let paint = if erase_now { None } else { self.paint_cell().ok() };
        if !erase_now && paint.is_none() {
            self.preview = None;
            return;
        }
        let key = PreviewKey {
            cell,
            size: self.brush_size(),
            erase: erase_now,
            version: self.version,
            paint: paint.clone(),
            layer: self.active,
            season: self.season,
            room: self.room_id.clone(),
        };
        if self.preview.as_ref().is_some_and(|p| p.key == key) {
            return;
        }
        let ws = &mut *env.ws;
        let Some(room) = ws.level.rooms.get_mut(&self.room_id) else { return };
        let footprint = ops::brush_cells(cell.0, cell.1, key.size);
        let (w, h) = (room.width, room.height);
        let grid = room.layer_mut(layer).get_mut(self.season);
        let saved: Vec<((i32, i32), Option<Cell>)> =
            footprint.iter().filter(|&&(x, y)| grid.in_bounds(x, y)).map(|&(x, y)| ((x, y), grid.get(x, y).cloned())).collect();
        for &((x, y), _) in &saved {
            grid.set(x, y, paint.clone());
        }
        let mut tiles = Vec::new();
        let (x0, x1) = (footprint.iter().map(|c| c.0).min().unwrap_or(0) - 1, footprint.iter().map(|c| c.0).max().unwrap_or(0) + 1);
        let (y0, y1) = (footprint.iter().map(|c| c.1).min().unwrap_or(0) - 1, footprint.iter().map(|c| c.1).max().unwrap_or(0) + 1);
        for y in y0.max(0)..=y1.min(h - 1) {
            for x in x0.max(0)..=x1.min(w - 1) {
                let resolved = grid.get(x, y).and_then(|c| resolve_cell(grid, x, y, c, self.season, env.textures, &ws.overrides));
                let current = self.cache.as_ref().and_then(|c| c.get(layer, x, y)).copied();
                if resolved != current {
                    tiles.push((x, y, resolved));
                }
            }
        }
        for ((x, y), old) in saved {
            grid.set(x, y, old);
        }
        self.preview = Some(Preview { key, tiles });
    }

    pub(super) fn draw_canvas(&mut self, d: &mut RaylibDrawHandle, env: &mut Env) {
        self.update_preview(env);
        let season_color = match self.season {
            Season::Summer => AMBER,
            Season::Winter => WINTER_BLUE,
        };
        ui::clip(CANVAS);
        d.draw_rectangle_rec(CANVAS, Color::new(48, 48, 54, 255));
        let step = 14.0;
        let mut k = -CANVAS.height;
        while k < CANVAS.width {
            d.draw_line(
                (CANVAS.x + k) as i32,
                (CANVAS.y + CANVAS.height) as i32,
                (CANVAS.x + k + CANVAS.height) as i32,
                CANVAS.y as i32,
                Color::new(70, 70, 78, 255),
            );
            k += step;
        }

        let Some(room) = env.ws.level.rooms.get(&self.room_id) else {
            text(d, "No room selected. Press Ctrl+N to create one.", CANVAS.x + 20.0, CANVAS.y + 20.0, Color::WHITE);
            ui::unclip();
            d.draw_rectangle_lines_ex(CANVAS, 3.0, season_color);
            return;
        };
        let (rw, rh) = (room.width, room.height);
        let room_r = self.cell_rect(0, 0, rw, rh);
        d.draw_rectangle_rec(room_r, ui::sky(self.season));

        if let Some(cache) = &self.cache {
            let ppw = pixels_per_world_unit();
            let (left, top) = self.to_room(CANVAS.x, CANVAS.y);
            let (right, bottom) = self.to_room(CANVAS.x + CANVAS.width, CANVAS.y + CANVAS.height);
            let vis = VisibleRect {
                x0: left.floor() as i32 - 1,
                x1: right.ceil() as i32 + 1,
                y0: (rh as f32 - top).floor() as i32 - 1,
                y1: (rh as f32 - bottom).ceil() as i32 + 1,
            };
            let (ox, oy) = self.origin();
            let camera = Camera2D {
                offset: Vector2::new(ox, oy),
                target: Vector2::new(self.view_cx * ppw, (rh as f32 - self.view_cy) * ppw),
                rotation: 0.0,
                zoom: self.zoom / ppw,
            };
            let mut d2 = d.begin_mode2D(camera);
            for layer in TileLayer::ALL {
                let sel = LayerSel::Tile(layer);
                if !self.layer_visible[sel.index()] {
                    continue;
                }
                draw_layer(&mut d2, cache, env.textures, layer, vis, Color::WHITE);
            }
        }
        if self.show_hazards {
            self.draw_hazards(d);
        }

        if self.show_grid && self.zoom >= 16.0 {
            let gc = Color::new(0, 0, 0, 38);
            for x in 0..=rw {
                let (sx, _) = self.to_screen(x as f32, 0.0);
                if sx >= CANVAS.x && sx <= CANVAS.x + CANVAS.width {
                    d.draw_line(sx as i32, room_r.y as i32, sx as i32, (room_r.y + room_r.height) as i32, gc);
                }
            }
            for y in 0..=rh {
                let (_, sy) = self.to_screen(0.0, y as f32);
                if sy >= CANVAS.y && sy <= CANVAS.y + CANVAS.height {
                    d.draw_line(room_r.x as i32, sy as i32, (room_r.x + room_r.width) as i32, sy as i32, gc);
                }
            }
        }
        d.draw_rectangle_lines_ex(room_r, 2.0, Color::new(20, 20, 28, 255));
        text(
            d,
            &format!("{}  {}x{}", self.room_id, rw, rh),
            room_r.x + 2.0,
            room_r.y - 15.0,
            Color::new(225, 225, 225, 255),
        );

        self.draw_entities(d, env, room);
        self.draw_tile_selection(d);
        self.draw_armed_suggestion(d);
        self.draw_badges(d);
        self.draw_player_marker(d, env);
        self.draw_cursor(d, env);
        ui::unclip();
        d.draw_rectangle_lines_ex(CANVAS, 3.0, season_color);
    }

    fn entity_alpha(&self) -> u8 {
        if self.entity_mode() {
            255
        } else {
            140
        }
    }

    fn draw_test_spawn(&self, d: &mut RaylibDrawHandle, env: &Env, a: u8) {
        let Some((room, x, y)) = &self.test_spawn else { return };
        if *room != self.room_id {
            return;
        }
        let r = self.cell_rect(*x, *y, 2, 2);
        let tex = &env.textures.player.bunny.winter.idle[0];
        d.draw_texture_pro(tex, Rectangle::new(0.0, 0.0, tex.width as f32, tex.height as f32), r, Vector2::zero(), 0.0, Color::new(255, 255, 255, a));
        d.draw_rectangle_lines_ex(r, 2.0, fade(ORANGE, a));
        text(d, "Test spawn", r.x, r.y - 14.0, fade(ORANGE, a));
    }

    fn draw_entities(&self, d: &mut RaylibDrawHandle, env: &Env, room: &Room) {
        if !self.layer_visible[LayerSel::Entities.index()] {
            return;
        }
        let a = self.entity_alpha();
        self.draw_test_spawn(d, env, a);
        let z = self.zoom;
        for e in room.entities.get(self.season) {
            if e.is_exit() {
                let (ax, ay, aw, ah) = arrival_rect(room.width, room.height, e);
                let r = self.cell_rect(ax, ay, aw, ah);
                draw_checkpoint_px(d, r.x, r.y, r.width, r.height, a / 3);
            }
        }
        for e in room.entities.get(self.season) {
            let (x, y, w, h) = e.rect();
            let r = self.cell_rect(x, y, w, h);
            match e {
                Entity::Carrot { .. } => draw_carrot_on_tile(d, env.textures, r.x, r.y, r.width, a),
                Entity::Bowtie { .. } => draw_bowtie_px(d, env.textures, r.x, r.y, r.width, a),
                Entity::Lady { .. } => draw_lady_px(d, env.textures, self.season, 0, r.x, r.y, r.width, r.height, a),
                Entity::PicnicBasket { .. } => draw_picnic_basket_px(d, env.textures, self.season, 0, r.x, r.y, r.width, a),
                Entity::DoubleJumpBowtie { .. } => draw_double_jump_bowtie_px(d, env.textures, r.x, r.y, r.width, a),
                Entity::Jumpshroom { .. } => draw_jumpshroom_px(d, env.textures, r.x, r.y, r.width, a),
                Entity::Birds { .. } => {
                    let tex = &env.textures.entities.bird_idle;
                    let src = Rectangle::new(0.0, 0.0, tex.width as f32, tex.height as f32);
                    for k in 0..3 {
                        let bird = rect(r.x + r.width * (k as f32 * 0.3 - 0.2), r.y, r.width, r.height);
                        d.draw_texture_pro(tex, src, bird, Vector2::zero(), 0.0, Color::new(255, 255, 255, a));
                    }
                    d.draw_rectangle_lines_ex(r, 1.0, fade(Color::new(80, 140, 220, 255), a));
                }
                Entity::Frogs { .. } => {
                    let tex = &env.textures.entities.frog[0];
                    let src = Rectangle::new(0.0, 0.0, tex.width as f32, tex.height as f32);
                    let size = r.width * 2.0;
                    for k in 0..2 {
                        let frog = rect(r.x + r.width * (k as f32 * 0.6 - 0.8), r.y + r.height - size, size, size);
                        d.draw_texture_pro(tex, src, frog, Vector2::zero(), 0.0, Color::new(255, 255, 255, a));
                    }
                    d.draw_rectangle_lines_ex(r, 1.0, fade(Color::new(80, 190, 110, 255), a));
                }
                Entity::Bounceshroom { rotation, .. } => {
                    game::render::draw_bounceshroom_px(d, env.textures, 0, *rotation, r.x, r.y, r.width, r.height, a);
                    d.draw_rectangle_lines_ex(r, 1.0, fade(Color::new(220, 60, 90, 255), a));
                }
                Entity::Smoke { .. } => {
                    crate::palette::draw_smoke_marker(d, r, a);
                    d.draw_rectangle_lines_ex(r, 1.0, fade(Color::new(170, 170, 180, 255), a));
                }
                Entity::Cloud { direction, .. } => draw_cloud_marker(d, env.textures, r, *direction, a),
                Entity::Chair { .. } => {
                    game::render::draw_chair_px(d, env.textures, r.x, r.y, r.width, r.height, a);
                    d.draw_rectangle_lines_ex(r, 1.0, fade(Color::new(60, 110, 190, 255), a));
                }
                Entity::Bed { .. } => {
                    game::render::draw_bed_px(d, env.textures, r.x, r.y, r.width, r.height, a);
                    d.draw_rectangle_lines_ex(r, 1.0, fade(Color::new(60, 110, 190, 255), a));
                }
                Entity::Tv { .. } => {
                    game::render::draw_tv_px(d, env.textures, false, r.x, r.y, r.width, r.height, a);
                    d.draw_rectangle_lines_ex(r, 1.0, fade(Color::new(60, 110, 190, 255), a));
                }
                Entity::Hideshroom { rotation, .. } => {
                    game::render::draw_hideshroom_px(d, env.textures, 0.0, *rotation, r.x, r.y, r.width, r.height, a);
                    d.draw_rectangle_lines_ex(r, 1.0, fade(Color::new(220, 60, 90, 255), a));
                }
                Entity::Decoration { image, .. } => {
                    let phase = game::render::decoration_phase(x, y).unsigned_abs() as usize;
                    game::render::draw_decoration_px(
                        d,
                        env.textures,
                        image,
                        self.season,
                        game::render::anim_frame().wrapping_add(phase),
                        r.x,
                        r.y,
                        r.width,
                        r.height,
                        a,
                    );
                    d.draw_rectangle_lines_ex(r, 1.0, fade(Color::WHITE, a / 3));
                }
                Entity::Spawn { .. } => {
                    let tex = &env.textures.player.bunny.winter.idle[0];
                    d.draw_texture_pro(
                        tex,
                        Rectangle::new(0.0, 0.0, tex.width as f32, tex.height as f32),
                        r,
                        Vector2::zero(),
                        0.0,
                        Color::new(255, 255, 255, a),
                    );
                    d.draw_rectangle_lines_ex(r, 1.0, fade(Color::BLUE, a));
                }
                Entity::Exit { trigger, to_room, to_exit, .. } => {
                    let base = if *trigger == Trigger::Edge { CYAN } else { ORANGE };
                    if *trigger == Trigger::Door {
                        draw_hole_back_px(d, env.textures, r.x, r.y, r.width, r.height, a);
                        draw_hole_front_px(d, env.textures, r.x, r.y, r.width, r.height, a);
                    }
                    d.draw_rectangle_rec(r, fade(base, (a as u32 * 80 / 255) as u8));
                    let link = ops::link_status(&env.ws.level, &self.room_id, e, self.season);
                    let broken = matches!(link, ops::LinkStatus::Unset | ops::LinkStatus::TargetMissing);
                    if broken {
                        dashed_rect(d, r, fade(RED_LINE, a));
                    } else {
                        d.draw_rectangle_lines_ex(r, 2.0, fade(base, a));
                    }
                    if z >= 12.0 {
                        let label = if broken { "-> ? (missing)".to_owned() } else { format!("-> {to_room} / {to_exit}") };
                        tag(d, &ui::fit_text(&label, (r.width - 4.0).max(40.0)), r.x + 1.0, r.y + 1.0);
                    }
                }
            }
            if z >= 24.0 {
                tag(d, e.id(), r.x, if e.is_exit() { r.y + r.height } else { r.y - 14.0 });
            }
            if self.selected.as_deref() == Some(e.id()) || self.multi.iter().any(|m| m == e.id()) {
                d.draw_rectangle_lines_ex(
                    rect(r.x - 2.0, r.y - 2.0, r.width + 4.0, r.height + 4.0),
                    2.0,
                    Color::WHITE,
                );
                d.draw_rectangle_lines_ex(rect(r.x - 3.0, r.y - 3.0, r.width + 6.0, r.height + 6.0), 1.0, Color::BLACK);
                if e.is_exit() {
                    let xs = [r.x, r.x + r.width / 2.0, r.x + r.width];
                    let ys = [r.y, r.y + r.height / 2.0, r.y + r.height];
                    for (iy, sy) in ys.iter().enumerate() {
                        for (ix, sx) in xs.iter().enumerate() {
                            if ix == 1 && iy == 1 {
                                continue;
                            }
                            d.draw_rectangle((sx - 4.0) as i32, (sy - 4.0) as i32, 8, 8, Color::WHITE);
                            d.draw_rectangle_lines((sx - 4.0) as i32, (sy - 4.0) as i32, 8, 8, Color::BLACK);
                        }
                    }
                }
            }
        }
    }

    fn draw_hazards(&self, d: &mut RaylibDrawHandle) {
        let Some((_, _, _, cells)) = &self.hazards else { return };
        let red = Color::new(225, 30, 30, 255);
        for &(x, y) in cells {
            let r = self.cell_rect(x, y, 1, 1);
            if r.x > CANVAS.x + CANVAS.width || r.y > CANVAS.y + CANVAS.height || r.x + r.width < CANVAS.x || r.y + r.height < CANVAS.y {
                continue;
            }
            d.draw_rectangle_rec(r, fade(red, 70));
            let (w, h) = (r.width, r.height);
            let mut k = 0.0;
            while k <= w + h {
                let (x0, y0) = if k <= h { (r.x, r.y + h - k) } else { (r.x + (k - h), r.y) };
                let (x1, y1) = if k <= w { (r.x + k, r.y + h) } else { (r.x + w, r.y + h - (k - w)) };
                d.draw_line(x0 as i32, y0 as i32, x1 as i32, y1 as i32, fade(red, 200));
                k += 6.0;
            }
        }
    }

    fn draw_tile_selection(&self, d: &mut RaylibDrawHandle) {
        let Some(t) = &self.tsel else { return };
        if t.room != self.room_id || self.active != LayerSel::Tile(t.layer) {
            return;
        }
        let r = self.cell_rect(t.x0, t.y0, t.width(), t.height());
        d.draw_rectangle_rec(r, Color::new(255, 255, 255, 45));
        d.draw_rectangle_lines_ex(r, 3.0, Color::BLACK);
        d.draw_rectangle_lines_ex(rect(r.x + 1.0, r.y + 1.0, r.width - 2.0, r.height - 2.0), 1.0, Color::new(255, 230, 80, 255));
    }

    fn draw_armed_suggestion(&self, d: &mut RaylibDrawHandle) {
        let (Some(a), Tool::Brush, LayerSel::Entities) = (&self.armed_link, self.tool, self.active) else { return };
        let Some(s) = a.suggestion else { return };
        let r = self.cell_rect(s.x, s.y, s.w, s.h);
        let col = if s.trigger == Trigger::Door { ORANGE } else { CYAN };
        d.draw_rectangle_rec(r, fade(col, 50));
        dashed_rect(d, r, col);
        let label = format!("click: return exit to {} / {}", a.from_room, a.from_exit);
        let tw = ui::text_width(&label, ui::FONT) as f32;
        d.draw_rectangle(r.x as i32, (r.y - 16.0) as i32, tw as i32 + 8, 15, Color::new(0, 0, 0, 170));
        text(d, &label, r.x + 4.0, r.y - 14.0, Color::WHITE);
    }

    fn draw_badges(&self, d: &mut RaylibDrawHandle) {
        for issue in &self.issues {
            let Some((x, y)) = issue.pos else { continue };
            let r = self.cell_rect(x, y, 1, 1);
            let col = if issue.severity == level_format::Severity::Error { Color::new(220, 40, 40, 255) } else { Color::new(240, 190, 20, 255) };
            let rad = (self.zoom * 0.28).clamp(3.0, 7.0);
            let (cx, cy) = (r.x + r.width - rad, r.y + rad);
            d.draw_circle(cx as i32, cy as i32, rad, col);
            d.draw_circle_lines(cx as i32, cy as i32, rad, Color::BLACK);
            if self.zoom >= 16.0 {
                text(d, "!", cx - 2.0, cy - 5.0, Color::BLACK);
            }
        }
    }

    fn draw_player_marker(&self, d: &mut RaylibDrawHandle, env: &Env) {
        if env.ws.room_id != self.room_id {
            return;
        }
        let (px, py) = env.ws.player_room_pos();
        let r = self.rect_f(px, py, 2.0, 2.0);
        let tex = &env.textures.player.bunny.winter.idle[0];
        d.draw_texture_pro(
            tex,
            Rectangle::new(0.0, 0.0, tex.width as f32, tex.height as f32),
            r,
            Vector2::zero(),
            0.0,
            Color::new(255, 255, 255, 150),
        );
        d.draw_rectangle_lines_ex(r, 2.0, Color::new(255, 255, 255, 230));
        if self.player_selected {
            d.draw_rectangle_lines_ex(r, 3.0, Color::YELLOW);
        }
        let (cx, cy) = (r.x + r.width / 2.0, r.y + r.height / 2.0);
        d.draw_line_ex(Vector2::new(cx - 7.0, cy), Vector2::new(cx + 7.0, cy), 3.0, Color::BLACK);
        d.draw_line_ex(Vector2::new(cx, cy - 7.0), Vector2::new(cx, cy + 7.0), 3.0, Color::BLACK);
        d.draw_line_ex(Vector2::new(cx - 6.0, cy), Vector2::new(cx + 6.0, cy), 1.5, Color::WHITE);
        d.draw_line_ex(Vector2::new(cx, cy - 6.0), Vector2::new(cx, cy + 6.0), 1.5, Color::WHITE);
    }

    fn draw_cursor(&self, d: &mut RaylibDrawHandle, env: &Env) {
        let inp = &self.ui.inp;
        let over = self.ui.active() && contains(CANVAS, inp.mouse);
        let Some((cx, cy)) = self.cursor_cell else { return };
        if !over && matches!(self.drag, Drag::None) {
            return;
        }
        match &self.drag {
            Drag::Box { anchor, .. } => {
                let (x, y, w, h) = span(*anchor, (cx, cy));
                let r = self.cell_rect(x, y, w, h);
                d.draw_rectangle_rec(r, Color::new(255, 255, 255, 40));
                dashed_rect(d, r, Color::WHITE);
                return;
            }
            Drag::Rect { anchor, erase } => {
                let (x, y, w, h) = span(*anchor, (cx, cy));
                let r = self.cell_rect(x, y, w, h);
                let col = if *erase { Color::new(255, 60, 60, 255) } else { Color::WHITE };
                d.draw_rectangle_rec(r, fade(col, 50));
                d.draw_rectangle_lines_ex(r, 2.0, Color::BLACK);
                d.draw_rectangle_lines_ex(rect(r.x + 1.0, r.y + 1.0, r.width - 2.0, r.height - 2.0), 1.0, col);
                text(d, &format!("{w} x {h}"), r.x + 3.0, r.y - 14.0, Color::WHITE);
                return;
            }
            _ => {}
        }
        if self.pasting {
            if let Some(cb) = &self.clipboard {
                let (ox, oy) = (cx - cb.clip.w / 2, cy - cb.clip.h / 2);
                for (i, t) in cb.preview.iter().enumerate() {
                    if let Some(t) = t {
                        let (px, py) = (ox + i as i32 % cb.clip.w, oy + i as i32 / cb.clip.w);
                        let r = self.cell_rect(px, py, 1, 1);
                        let t = game::render::ResolvedTile { season: self.season, ..*t };
                        draw_resolved_px(d, env.textures, &t, r.x, r.y, r.width, Color::new(255, 255, 255, 170));
                    }
                }
                let r = self.cell_rect(ox, oy, cb.clip.w, cb.clip.h);
                dashed_rect(d, r, Color::new(255, 230, 80, 255));
                return;
            }
        }
        match self.edit_target() {
            LayerSel::Tile(_) => {
                if let Some(why) = self.paint_blocker() {
                    if matches!(self.tool, Tool::Brush | Tool::Erase | Tool::Rect | Tool::Fill) {
                        let r = self.cell_rect(cx, cy, 1, 1);
                        d.draw_rectangle_lines_ex(r, 2.0, Color::RED);
                        d.gui_label(rect(r.x + 2.0, r.y - 20.0, 120.0, 18.0), &format!("#137#{why}"));
                        return;
                    }
                }
                if self.tool == Tool::Brush {
                    if let Some(clip) = self.tile_stamp() {
                        let (ox, oy) = (cx - clip.w / 2, cy - clip.h / 2);
                        let blank = level_format::TileGrid::new(1, 1);
                        for y in 0..clip.h {
                            for x in 0..clip.w {
                                let Some(cell) = clip.get(x, y) else { continue };
                                let Some(t) = game::render::resolve_cell(&blank, 0, 0, cell, self.season, env.textures, &env.ws.overrides) else { continue };
                                let r = self.cell_rect(ox + x, oy + y, 1, 1);
                                draw_resolved_px(d, env.textures, &t, r.x, r.y, r.width, Color::new(255, 255, 255, 170));
                            }
                        }
                        let r = self.cell_rect(ox, oy, clip.w, clip.h);
                        d.draw_rectangle_lines_ex(r, 2.0, Color::WHITE);
                        return;
                    }
                }
                let size = self.brush_size();
                let (fx0, fy0) = (cx - (size - 1) / 2, cy - (size - 1) / 2);
                match self.tool {
                    Tool::Brush | Tool::Erase => {
                        if let Some(p) = &self.preview {
                            for (x, y, t) in &p.tiles {
                                if let Some(t) = t {
                                    let r = self.cell_rect(*x, *y, 1, 1);
                                    draw_resolved_px(d, env.textures, t, r.x, r.y, r.width, Color::new(255, 255, 255, 153));
                                }
                            }
                        }
                        let erasing = self.tool == Tool::Erase || inp.r_down;
                        let col = if erasing { Color::new(255, 60, 60, 255) } else { Color::WHITE };
                        let r = self.cell_rect(fx0, fy0, size, size);
                        d.draw_rectangle_lines_ex(r, 2.0, Color::BLACK);
                        d.draw_rectangle_lines_ex(rect(r.x + 1.0, r.y + 1.0, r.width - 2.0, r.height - 2.0), 1.0, col);
                    }
                    _ => {
                        let r = self.cell_rect(cx, cy, 1, 1);
                        d.draw_rectangle_lines_ex(r, 2.0, Color::WHITE);
                    }
                }
            }
            LayerSel::Entities => {
                if self.tool == Tool::Brush {
                    let kind = self.entity_kind;
                    let (w, h) = match kind {
                        EntityKind::Spawn | EntityKind::Bounceshroom | EntityKind::Hideshroom => (2, 2),
                        EntityKind::Cloud => CLOUD_TILES,
                        EntityKind::Chair => CHAIR_TILES,
                        EntityKind::Bed => BED_TILES,
                        EntityKind::Tv => TV_TILES,
                        EntityKind::Decoration => self.decoration_cells(env),
                        _ => (1, 1),
                    };
                    let r = match &self.drag {
                        Drag::Place { anchor, .. } => {
                            let (x, y, w, h) = span(*anchor, (cx, cy));
                            self.cell_rect(x, y, w, h)
                        }
                        _ => self.cell_rect(cx, cy, w, h),
                    };
                    let col = if kind == EntityKind::DoorExit { ORANGE } else if kind.is_exit() { CYAN } else { Color::WHITE };
                    d.draw_rectangle_rec(r, fade(col, 60));
                    d.draw_rectangle_lines_ex(r, 2.0, col);
                    match kind {
                        EntityKind::Bounceshroom => game::render::draw_bounceshroom_px(d, env.textures, 0, self.entity_rotation, r.x, r.y, r.width, r.height, 170),
                        EntityKind::Hideshroom => game::render::draw_hideshroom_px(d, env.textures, 0.0, self.entity_rotation, r.x, r.y, r.width, r.height, 170),
                        EntityKind::Cloud => draw_cloud_marker(d, env.textures, r, self.entity_rotation, 170),
                        EntityKind::Chair => game::render::draw_chair_px(d, env.textures, r.x, r.y, r.width, r.height, 170),
                        EntityKind::Bed => game::render::draw_bed_px(d, env.textures, r.x, r.y, r.width, r.height, 170),
                        EntityKind::Tv => game::render::draw_tv_px(d, env.textures, false, r.x, r.y, r.width, r.height, 170),
                        _ => {}
                    }
                } else {
                    let r = self.cell_rect(cx, cy, 1, 1);
                    d.draw_rectangle_lines_ex(r, 1.0, Color::new(255, 255, 255, 180));
                }
            }
        }
    }
}

const RED_LINE: Color = Color::new(235, 40, 40, 255);

fn tag(d: &mut RaylibDrawHandle, s: &str, x: f32, y: f32) {
    d.draw_rectangle(x as i32, y as i32, ui::text_width(s, ui::FONT) + 6, 14, Color::new(0, 0, 0, 150));
    text(d, s, x + 3.0, y + 1.0, Color::WHITE);
}

fn span(a: (i32, i32), b: (i32, i32)) -> (i32, i32, i32, i32) {
    (a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs() + 1, (a.1 - b.1).abs() + 1)
}

fn dashed_rect(d: &mut RaylibDrawHandle, r: Rectangle, c: Color) {
    let dash = 6.0;
    let mut dashed = |x0: f32, y0: f32, x1: f32, y1: f32| {
        let len = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();
        let n = (len / dash).ceil() as i32;
        for i in (0..n).step_by(2) {
            let (a, b) = (i as f32 * dash / len, ((i + 1) as f32 * dash / len).min(1.0));
            d.draw_line_ex(
                Vector2::new(x0 + (x1 - x0) * a, y0 + (y1 - y0) * a),
                Vector2::new(x0 + (x1 - x0) * b, y0 + (y1 - y0) * b),
                2.0,
                c,
            );
        }
    };
    dashed(r.x, r.y, r.x + r.width, r.y);
    dashed(r.x + r.width, r.y, r.x + r.width, r.y + r.height);
    dashed(r.x + r.width, r.y + r.height, r.x, r.y + r.height);
    dashed(r.x, r.y + r.height, r.x, r.y);
}

fn draw_cloud_marker(d: &mut RaylibDrawHandle, textures: &game::TextureManager, r: Rectangle, direction: u8, alpha: u8) {
    game::render::draw_cloud_px(d, textures, r.x, r.y, r.width, r.height, alpha);
    let (dx, dy) = direction_vector(direction);
    let dir = Vector2::new(dx as f32, dy as f32);
    let side = Vector2::new(-dir.y, dir.x);
    let center = Vector2::new(r.x + r.width / 2.0, r.y + r.height / 2.0);
    let (tail, tip) = (center - dir * r.height * 0.4, center + dir * r.height * 0.4);
    let color = fade(Color::new(40, 120, 220, 255), alpha);
    d.draw_line_ex(tail, tip, 2.0, color);
    for wing in [side, -side] {
        d.draw_line_ex(tip, tip - dir * 6.0 + wing * 5.0, 2.0, color);
    }
}
