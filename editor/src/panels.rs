use super::actions::{self, ActionId};
use super::layout::*;
use super::ops::{self, LayerSel};
use super::ui::{self, rect, text, AMBER, TEXT, TEXT_DIM, WINTER_BLUE};
use super::*;

fn panel(d: &mut RaylibDrawHandle, r: Rectangle) {
    d.draw_rectangle_rec(r, ui::PANEL_BG);
}

fn sep(d: &mut RaylibDrawHandle, x: f32) {
    d.draw_line(x as i32, 8, x as i32, 32, Color::new(170, 170, 170, 255));
}

impl Editor {
    pub(super) fn action_button(&mut self, d: &mut RaylibDrawHandle, env: &Env, r: Rectangle, id: ActionId, label: &str) {
        self.action_button_tip(d, env, r, id, label, &actions::tooltip(id));
    }

    fn action_button_tip(&mut self, d: &mut RaylibDrawHandle, env: &Env, r: Rectangle, id: ActionId, label: &str, tip: &str) {
        let enabled = self.action_enabled(id, env);
        if self.ui.button(d, r, &actions::icon_label(id, label), enabled) {
            self.queue.push(id);
        }
        self.ui.tip(r, tip);
    }

    pub(super) fn draw_top_bar(&mut self, d: &mut RaylibDrawHandle, env: &mut Env) {
        panel(d, TOP_BAR);
        d.draw_line(0, 39, 1600, 39, Color::new(150, 150, 150, 255));
        let (y, h) = (6.0, 28.0);
        let level_name = if env.ws.level.level.name.is_empty() { "(unnamed level)" } else { &env.ws.level.level.name };
        text(d, &ui::fit_text(level_name, 150.0), 10.0, 14.0, TEXT);
        sep(d, 168.0);

        let r = rect(176.0, y, 210.0, h);
        if self.ui.button(d, r, &ui::fit_text(&format!("Room: {}", self.room_id), 196.0), true) {
            self.queue.push(ActionId::RoomPicker);
        }
        self.ui.tip(r, &actions::tooltip(ActionId::RoomPicker));
        self.action_button(d, env, rect(392.0, y, 70.0, h), ActionId::NewRoom, "New");
        sep(d, 472.0);

        let seasons = [(rect(480.0, y, 70.0, h), "Summer"), (rect(550.0, y, 70.0, h), "Winter")];
        let summer = self.season == Season::Summer;
        if self.ui.choice(d, &seasons, !summer as usize, true).is_some() {
            self.queue.push(ActionId::SeasonToggle);
        }
        let (ur, col) = if summer { (seasons[0].0, AMBER) } else { (seasons[1].0, WINTER_BLUE) };
        d.draw_rectangle((ur.x + 2.0) as i32, (ur.y + ur.height - 5.0) as i32, (ur.width - 4.0) as i32, 3, col);
        for (r, _) in seasons {
            self.ui.tip(r, &actions::tooltip(ActionId::SeasonToggle));
        }
        sep(d, 630.0);

        let history_tip = |label: Option<&str>, verb: &str, keys: &str| match label {
            Some(l) => format!("{verb} {l} ({keys})"),
            None => format!("Nothing to {} ({keys})", verb.to_lowercase()),
        };
        let tip = history_tip(self.history.undo_label(), "Undo", "Ctrl+Z");
        self.action_button_tip(d, env, rect(638.0, y, 76.0, h), ActionId::Undo, "Undo", &tip);
        let tip = history_tip(self.history.redo_label(), "Redo", "Ctrl+Shift+Z");
        self.action_button_tip(d, env, rect(718.0, y, 76.0, h), ActionId::Redo, "Redo", &tip);
        sep(d, 802.0);

        self.action_button(d, env, rect(810.0, y, 96.0, h), ActionId::Save, if self.is_dirty() { "Save *" } else { "Save" });
        sep(d, 914.0);

        let (e, w) = count_issues(&self.issues);
        let cr = rect(922.0, y, 200.0, h);
        let (le, lw) = self.level_counts;
        d.draw_rectangle_rec(cr, ui::PANEL_BG);
        let counts = format!("E:{e} W:{w}  |  Level E:{le} W:{lw}");
        text(d, &counts, cr.x + (cr.width - ui::text_width(&counts, ui::FONT) as f32) / 2.0, cr.y + 8.0, TEXT);
        self.ui.tip(cr, &format!("This room: {e} error(s), {w} warning(s). Whole level: E:{le} W:{lw}"));
        if e > 0 || w > 0 {
            d.draw_rectangle(cr.x as i32, (cr.y + cr.height) as i32 - 3, cr.width as i32, 3, if e > 0 { ui::RED } else { AMBER });
        }

        self.action_button(d, env, rect(1296.0, y, 100.0, h), ActionId::Overview, "Overview");
        self.action_button_tip(d, env, rect(1410.0, y, 130.0, h), ActionId::Play, "Play (~)", "Play from here (~).  Shift+~ plays from the cursor.");
        let hr = rect(1552.0, y, 36.0, h);
        if self.ui.button(d, hr, "?", true) {
            self.queue.push(ActionId::Help);
        }
        self.ui.tip(hr, &actions::tooltip(ActionId::Help));
    }

    pub(super) fn draw_tool_strip(&mut self, d: &mut RaylibDrawHandle, env: &mut Env) {
        panel(d, TOOL_STRIP);
        d.draw_line(44, 40, 44, 876, Color::new(150, 150, 150, 255));
        let tile_layer = self.active.tile().is_some();
        let modes = [(rect(4.0, 48.0, 36.0, 24.0), "Ter"), (rect(4.0, 74.0, 36.0, 24.0), "Til")];
        if self.ui.choice(d, &modes, (self.paint_mode == PaintMode::Tile) as usize, tile_layer).is_some() {
            self.queue.push(ActionId::PaintModeToggle);
        }
        let tip = if tile_layer { "Terrain / Tile mode (T)" } else { "Paint mode: not available on the entity layer" };
        for (r, _) in modes {
            self.ui.tip(r, tip);
        }
        d.draw_line(6, 106, 38, 106, Color::new(170, 170, 170, 255));

        let slots: &[(ActionId, &str, Tool)] = &[
            (ActionId::ToolSelect, "Sel", Tool::Select),
            (ActionId::ToolBrush, if tile_layer { "Brs" } else { "Plc" }, Tool::Brush),
            (ActionId::ToolRect, "Rct", Tool::Rect),
            (ActionId::ToolFill, "Fil", Tool::Fill),
            (ActionId::ToolEyedropper, "Eye", Tool::Eyedropper),
            (ActionId::ToolErase, "Ers", Tool::Erase),
        ];
        let mut y = 114.0;
        for (id, label, tool) in slots {
            let enabled = self.action_enabled(*id, env);
            let r = rect(4.0, y, 36.0, 32.0);
            if !tile_layer && !enabled {
                continue;
            }
            let on = self.tool == *tool;
            if self.ui.toggle(d, r, label, on, enabled) {
                self.queue.push(*id);
            }
            let tip = if *id == ActionId::ToolBrush && !tile_layer { "Place entity (B)".to_owned() } else { actions::tooltip(*id) };
            self.ui.tip(r, &tip);
            y += 36.0;
        }
        d.draw_line(6, (y + 4.0) as i32, 38, (y + 4.0) as i32, Color::new(170, 170, 170, 255));
        y += 12.0;
        if tile_layer {
            text(d, &format!("sz {}", self.brush_size()), 9.0, y, TEXT);
            let (mr, pr) = (rect(4.0, y + 16.0, 17.0, 22.0), rect(23.0, y + 16.0, 17.0, 22.0));
            self.action_button(d, env, mr, ActionId::BrushSmaller, "-");
            self.action_button(d, env, pr, ActionId::BrushBigger, "+");
        }
    }

    pub(super) fn draw_layers(&mut self, d: &mut RaylibDrawHandle, env: &mut Env) {
        panel(d, LAYERS);
        d.draw_rectangle_lines_ex(LAYERS, 1.0, Color::new(150, 150, 150, 255));
        text(d, "LAYERS", LAYERS.x + 8.0, LAYERS.y + 8.0, TEXT);
        let room = env.ws.level.rooms.get(&self.room_id);
        for (row, idx) in (0..5usize).rev().enumerate() {
            let sel = LayerSel::from_index(idx);
            let y = LAYERS.y + 28.0 + row as f32 * 30.0;
            let rowr = rect(LAYERS.x + 4.0, y, LAYERS.width - 8.0, 28.0);
            let active = self.active == sel;
            if active {
                d.draw_rectangle_rec(rowr, Color::new(190, 215, 250, 255));
                d.draw_rectangle_lines_ex(rowr, 1.0, Color::new(60, 110, 200, 255));
            }
            let name_r = rect(LAYERS.x + 76.0, y, 130.0, 28.0);
            if self.ui.hover(name_r) && self.ui.inp.l_press {
                self.queue.push(ActionId::LayerActivate(idx as u8));
            }
            text(d, &format!("{}", idx + 1), LAYERS.x + 10.0, y + 8.0, if active { TEXT } else { TEXT_DIM });
            if active {
                text(d, ">", LAYERS.x + 2.0, y + 8.0, TEXT);
            }
            let eye = rect(LAYERS.x + 24.0, y + 2.0, 24.0, 24.0);
            let vis = self.layer_visible[idx];
            let eye_label = if vis { "#44#" } else { "#45#" };
            if self.ui.button(d, eye, eye_label, true) {
                self.queue.push(ActionId::LayerToggleVisible(idx as u8));
            }
            self.ui.tip(eye, &actions::tooltip(ActionId::LayerToggleVisible(idx as u8)));
            let lock = rect(LAYERS.x + 50.0, y + 2.0, 24.0, 24.0);
            let locked = self.layer_locked[idx];
            if self.ui.button(d, lock, if locked { "#137#" } else { "#138#" }, true) {
                self.layer_locked[idx] = !locked;
                self.say(&format!("{} {}", sel.label(), if locked { "unlocked" } else { "locked" }));
            }
            self.ui.tip(lock, if locked { "Locked: click to unlock" } else { "Click to lock this layer" });
            text(d, sel.label(), LAYERS.x + 80.0, y + 8.0, if vis { TEXT } else { TEXT_DIM });
            if sel == LayerSel::Tile(level_format::TileLayer::Midground) {
                let tw = ui::text_width(sel.label(), ui::FONT) as f32;
                d.draw_poly(Vector2::new(LAYERS.x + 80.0 + tw + 10.0, y + 14.0), 4, 5.0, 0.0, Color::new(60, 60, 60, 255));
            }
            let shared = room.is_none_or(|r| ops::layer_is_shared(r, sel));
            let br = rect(LAYERS.x + LAYERS.width - 74.0, y + 2.0, 66.0, 24.0);
            if self.ui.button(d, br, if shared { "Shared" } else { "Season" }, room.is_some()) {
                self.toggle_scope(env, sel);
                return;
            }
            self.ui.tip(
                br,
                if shared { "Shared: both seasons use the same data. Click to make per-season" } else { "Per-season: click to make shared (opens a dialog)" },
            );
        }
        let y = LAYERS.y + 28.0 + 5.0 * 30.0 + 8.0;
        let (c1, c2) = (LAYERS.x + 10.0, LAYERS.x + 160.0);
        let checks: [(f32, f32, &str, bool, ActionId); 2] = [
            (c1, y, "Hazards (H)", self.show_hazards, ActionId::ToggleHazards),
            (c2, y, "Grid (G)", self.show_grid, ActionId::ToggleGrid),
        ];
        for (x, y, label, on, id) in checks {
            let r = rect(x, y, 16.0, 16.0);
            if self.ui.check(d, r, label, on, true) {
                self.queue.push(id);
            }
            self.ui.tip(r, &actions::tooltip(id));
        }
    }

    pub(super) fn draw_status_bar(&mut self, d: &mut RaylibDrawHandle, env: &mut Env) {
        panel(d, STATUS_BAR);
        d.draw_line(0, 876, 1600, 876, Color::new(150, 150, 150, 255));
        let y = STATUS_BAR.y + 6.0;
        let mut x = 8.0;
        let seg = |d: &mut RaylibDrawHandle, x: &mut f32, s: &str, col: Color, w: f32| {
            text(d, s, *x, y, col);
            *x += w;
            d.draw_line((*x - 8.0) as i32, 880, (*x - 8.0) as i32, 896, Color::new(170, 170, 170, 255));
        };
        let cur = self.cursor_cell;
        let cs = cur.map_or("(-, -)".to_owned(), |(x, y)| format!("({x}, {y})"));
        seg(d, &mut x, &cs, TEXT, 90.0);
        let cell = match (cur, self.active.tile(), env.ws.level.rooms.get(&self.room_id)) {
            (Some((cx, cy)), Some(layer), Some(room)) => match ops::cell_at(room, layer, self.season, cx, cy) {
                Some(level_format::Cell::Auto(id)) => format!("{} - Auto", id.rsplit('/').next().unwrap_or(id)),
                Some(level_format::Cell::Fixed(id, c, r)) => {
                    format!("{} - Fixed ({c}, {r})", id.rsplit('/').next().unwrap_or(id))
                }
                Some(level_format::Cell::Rotated(id, c, r, q)) => {
                    format!("{} - Fixed ({c}, {r}) rotated {}", id.rsplit('/').next().unwrap_or(id), *q as i32 * 90)
                }
                None => "empty".to_owned(),
            },
            (Some((cx, cy)), None, Some(room)) => ops::entity_at(room, self.season, cx, cy, self.is_decoration_layer())
                .map(|i| room.entities.get(self.season)[i].id().to_owned())
                .unwrap_or_else(|| "no entity".to_owned()),
            _ => "-".to_owned(),
        };
        seg(d, &mut x, &ui::fit_text(&cell, 200.0), TEXT, 220.0);
        let shared = env.ws.level.rooms.get(&self.room_id).is_none_or(|r| ops::layer_is_shared(r, self.active));
        if shared {
            seg(d, &mut x, "Shared: edits affect both seasons", Color::new(190, 120, 0, 255), 250.0);
        } else {
            let s = format!("{} - Per-season - {}", self.active.label(), ui::season_label(self.season));
            seg(d, &mut x, &s, TEXT, 250.0);
        }
        let tool = match (self.tool, self.active) {
            (Tool::Select, _) => "Select".to_owned(),
            (Tool::Brush, _) if self.entity_mode() => format!("Place {}", self.entity_kind.label()),
            (Tool::Brush, _) => format!("Brush {0}x{0}", self.brush_size()),
            (Tool::Rect, _) => "Rectangle".to_owned(),
            (Tool::Fill, _) => "Fill".to_owned(),
            (Tool::Eyedropper, _) => "Eyedropper".to_owned(),
            (Tool::Erase, _) => format!("Erase {0}x{0}", self.brush_size()),
        };
        let mode = if self.active.tile().is_some() {
            match self.paint_mode {
                PaintMode::Terrain => " - Terrain",
                PaintMode::Tile if self.tile_rotation != 0 => " - Tile (rotated)",
                PaintMode::Tile => " - Tile",
            }
        } else {
            ""
        };
        seg(d, &mut x, &format!("{tool}{mode}"), TEXT, 190.0);
        let (zout, zin) = (rect(x, y - 3.0, 22.0, 18.0), rect(x + 92.0, y - 3.0, 22.0, 18.0));
        let center = Vector2::new(CANVAS.x + CANVAS.width / 2.0, CANVAS.y + CANVAS.height / 2.0);
        if self.ui.button(d, zout, "-", true) {
            self.zoom_step(false, center);
        }
        self.ui.tip(zout, "Zoom out");
        text(d, &format!("{} px", self.zoom.round() as i32), x + 28.0, y, TEXT);
        if self.ui.button(d, zin, "+", true) {
            self.zoom_step(true, center);
        }
        self.ui.tip(zin, "Zoom in");
        x += 126.0;
        d.draw_line((x - 8.0) as i32, 880, (x - 8.0) as i32, 896, Color::new(170, 170, 170, 255));
        let double_jump = rect(1300.0, y - 1.0, 16.0, 16.0);
        if self.ui.check(d, double_jump, "Has double jump", env.ws.has_double_jump, true) {
            env.ws.has_double_jump = !env.ws.has_double_jump;
        }
        self.ui.tip(double_jump, "Play with the air jump unlocked");
        let bowtie = rect(1470.0, y - 1.0, 16.0, 16.0);
        if self.ui.check(d, bowtie, "Has bowtie", env.ws.has_bowtie, true) {
            env.ws.has_bowtie = !env.ws.has_bowtie;
        }
        self.ui.tip(bowtie, "Play with the bowtie already collected (Shift switches season)");
        if let Some((msg, t0)) = &self.message {
            let age = self.ui.inp.time - t0;
            if age < 3.0 {
                let a = if age > 2.4 { ((3.0 - age) / 0.6 * 255.0) as u8 } else { 255 };
                text(d, &ui::fit_text(msg, 1280.0 - x), x, y, Color::new(20, 20, 20, a));
            } else {
                self.message = None;
            }
        }
    }
}
