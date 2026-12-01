use super::layout::PALETTE;
use super::ops::{EntityKind, LayerSel};
use super::ui::{self, rect, text, TEXT, TEXT_DIM};
use super::*;
use game::render::{draw_lady_px, draw_picnic_basket_px, draw_bowtie_px, draw_double_jump_bowtie_px, draw_carrot_px, draw_jumpshroom_px, draw_hole_back_px, draw_hole_front_px, draw_resolved_px, resolve_cell, tile_season, ResolvedTile};
use level_format::{behavior_of, Behavior, Cell, TileGrid, TileLayer};

const SEARCH_ID: u32 = 1001;
const TILE_DROPDOWN_ID: u32 = 1002;
const ROW_H: f32 = 54.0;

pub(super) fn discover_tilesets(env: &Env) -> Vec<TilesetEntry> {
    let mut out = Vec::new();
    for sheet in AUTOTILE_SHEETS {
        let n = sheet.kind.grid_size();
        let (folder, name) = split_id(sheet.id);
        let mut grid = TileGrid::new(5, 5);
        for y in 1..=3 {
            for x in 1..=3 {
                grid.set(x, y, Some(Cell::Auto(sheet.id.to_owned())));
            }
        }
        let mut swatch = Vec::new();
        for y in (1..=3).rev() {
            for x in 1..=3 {
                let c = Cell::Auto(sheet.id.to_owned());
                swatch.push(resolve_cell(&grid, x, y, &c, level_format::Season::Summer, env.textures, &env.ws.overrides));
            }
        }
        out.push(TilesetEntry {
            id: sheet.id.to_owned(),
            name,
            folder,
            autotile_grid: Some(n),
            cols: n,
            rows: n,
            swatch,
        });
    }
    for id in SINGLE_TILES.iter().filter(|id| !id.starts_with(ops::DECORATION_PREFIX)) {
        let (folder, name) = split_id(id);
        let blank = TileGrid::new(1, 1);
        let c = Cell::Fixed((*id).to_owned(), 0, 0);
        let swatch = vec![resolve_cell(&blank, 0, 0, &c, level_format::Season::Summer, env.textures, &env.ws.overrides)];
        let (cols, rows) = game::SINGLE_TILE_CELLS.iter().find(|s| s.0 == *id).map_or((1, 1), |s| (s.1, s.2));
        out.push(TilesetEntry { id: (*id).to_owned(), name, folder, autotile_grid: None, cols, rows, swatch });
    }
    out.sort_by(|a, b| (&a.folder, &a.name).cmp(&(&b.folder, &b.name)));
    out
}

fn split_id(id: &str) -> (String, String) {
    match id.rsplit_once('/') {
        Some((f, n)) => (f.to_owned(), n.to_owned()),
        None => (String::new(), id.to_owned()),
    }
}

impl Editor {
    pub(super) fn draw_palette(&mut self, d: &mut RaylibDrawHandle, env: &mut Env) {
        d.draw_rectangle_rec(PALETTE, ui::PANEL_BG);
        d.draw_line(324, 40, 324, 876, Color::new(150, 150, 150, 255));
        let mode = match (self.active, self.paint_mode) {
            (LayerSel::Tile(TileLayer::Decoration), _) => "Decorations",
            (LayerSel::Entities, _) => "Entities",
            (_, PaintMode::Terrain) => "Terrain",
            (_, PaintMode::Tile) => "Tile",
        };
        text(d, &format!("PALETTE  ({mode})"), PALETTE.x + 8.0, PALETTE.y + 8.0, TEXT);
        match (self.active, self.paint_mode) {
            (LayerSel::Tile(TileLayer::Decoration), _) => {
                text(d, "Pick an image, then click in the room", PALETTE.x + 8.0, PALETTE.y + 32.0, TEXT_DIM);
                self.draw_decoration_images(d, env, PALETTE.x + 8.0);
            }
            (LayerSel::Entities, _) => self.draw_entity_palette(d, env),
            (_, PaintMode::Terrain) => self.draw_terrain_palette(d, env),
            (_, PaintMode::Tile) => self.draw_tile_palette(d, env),
        }
        if matches!(self.active, LayerSel::Tile(layer) if layer != TileLayer::Decoration) {
            let shared = env.ws.level.rooms.get(&self.room_id).is_none_or(|r| ops::layer_is_shared(r, self.active));
            let r = rect(PALETTE.x + 8.0, PALETTE.y + PALETTE.height - 44.0, 16.0, 16.0);
            if self.ui.check(d, r, "Place in both seasons", self.both_seasons || shared, !shared) {
                self.both_seasons = !self.both_seasons;
            }
            self.ui.tip(r, if shared { "This layer is shared: edits already affect both seasons" } else { "Brush, rectangle, fill, erase and stamps also apply to the other season" });
        }
    }

    fn draw_terrain_palette(&mut self, d: &mut RaylibDrawHandle, env: &mut Env) {
        let x = PALETTE.x + 8.0;
        let search_r = rect(x, PALETTE.y + 28.0, 264.0, 24.0);
        let value = self.palette_search.clone();
        match self.ui.text_field(d, SEARCH_ID, search_r, &value, false, true) {
            ui::TextEvent::Changed(s) | ui::TextEvent::Committed(s) => self.palette_search = s,
            ui::TextEvent::Cancelled => self.palette_search.clear(),
            ui::TextEvent::None => {}
        }
        if self.palette_search.is_empty() && self.ui.focus != Some(SEARCH_ID) {
            text(d, "search...", x + 5.0, search_r.y + 7.0, Color::new(160, 160, 160, 255));
        }
        let needle = self.palette_search.to_lowercase();
        let list: Vec<usize> = (0..self.tilesets.len())
            .filter(|&i| {
                let t = &self.tilesets[i];
                needle.is_empty() || t.id.to_lowercase().contains(&needle)
            })
            .collect();
        let list_r = rect(PALETTE.x, PALETTE.y + 60.0, PALETTE.width, PALETTE.height - 60.0 - 50.0);
        let mut rows: Vec<Row> = Vec::new();
        let mut last_folder: Option<&str> = None;
        for &i in &list {
            let f = self.tilesets[i].folder.as_str();
            if last_folder != Some(f) {
                rows.push(Row::Folder(f.to_owned()));
                last_folder = Some(f);
            }
            rows.push(Row::Sheet(i));
        }
        let total_h: f32 = rows.iter().map(Row::height).sum();
        let max_scroll = (total_h - list_r.height).max(0.0);
        if self.ui.hover(list_r) && self.ui.inp.wheel != 0.0 {
            self.palette_scroll = (self.palette_scroll - self.ui.inp.wheel * 40.0).clamp(0.0, max_scroll);
        }
        self.palette_scroll = self.palette_scroll.clamp(0.0, max_scroll);
        let midground = self.active == LayerSel::Tile(TileLayer::Midground);
        ui::clip(list_r);
        let mut y = list_r.y - self.palette_scroll;
        for row in &rows {
            match row {
                Row::Folder(f) => {
                    text(d, if f.is_empty() { "(root)" } else { f }, x, y + 4.0, TEXT_DIM);
                }
                Row::Sheet(i) => {
                    let rr = rect(PALETTE.x + 4.0, y, PALETTE.width - 8.0, ROW_H - 2.0);
                    let t = &self.tilesets[*i];
                    let selected = self.terrain_sel.as_deref() == Some(t.id.as_str());
                    let hover = self.ui.hover(rr) && ui::contains(list_r, self.ui.inp.mouse);
                    row_highlight(d, rr, selected, hover);
                    let single = t.swatch.len() == 1;
                    for (k, tile) in t.swatch.iter().enumerate() {
                        let (cx, cy) = ((k % 3) as f32, (k / 3) as f32);
                        if let Some(tile) = tile {
                            let tile = ResolvedTile { season: self.season, ..*tile };
                            if single {
                                draw_resolved_px(d, env.textures, &tile, rr.x + 4.0, rr.y + 3.0, 48.0, Color::WHITE);
                            } else {
                                draw_resolved_px(d, env.textures, &tile, rr.x + 4.0 + cx * 16.0, rr.y + 3.0 + cy * 16.0, 16.0, Color::WHITE);
                            }
                        }
                    }
                    d.draw_rectangle_lines(rr.x as i32 + 4, rr.y as i32 + 3, 48, 48, Color::new(110, 110, 110, 255));
                    text(d, &ui::fit_text(&t.name, 150.0), rr.x + 62.0, rr.y + 8.0, TEXT);
                    let kind = t.kind_tag();
                    let kw = ui::text_width(kind, ui::FONT) as f32 + 8.0;
                    d.draw_rectangle((rr.x + 62.0) as i32, (rr.y + 28.0) as i32, kw as i32, 16, Color::new(205, 205, 212, 255));
                    text(d, kind, rr.x + 66.0, rr.y + 30.0, TEXT);
                    let (bname, bcol) = match behavior_of(&env.ws.overrides, &t.id) {
                        Behavior::Solid => ("Solid", Color::new(60, 60, 60, 255)),
                        Behavior::Spike => ("Spike", Color::new(190, 40, 40, 255)),
                        Behavior::Platform => ("One-way", Color::new(60, 110, 190, 255)),
                        Behavior::None => ("--", Color::new(60, 60, 60, 255)),
                    };
                    let bcol = if midground { bcol } else { Color::new(165, 165, 165, 255) };
                    let br = rect(rr.x + rr.width - 56.0, rr.y + 28.0, 52.0, 16.0);
                    text(d, bname, br.x + 4.0, br.y + 2.0, bcol);
                    self.ui.tip(br, if midground { "Behavior on the midground layer (tiles.ron)" } else { "Art only on this layer" });
                    if hover && self.ui.inp.l_press {
                        self.terrain_sel = Some(t.id.clone());
                        self.paint_mode = PaintMode::Terrain;
                    }
                }
            }
            y += row.height();
        }
        ui::unclip();
        text(d, "New sheets appear after a rebuild", x, PALETTE.y + PALETTE.height - 18.0, TEXT_DIM);
    }

    fn draw_tile_palette(&mut self, d: &mut RaylibDrawHandle, env: &mut Env) {
        let x = PALETTE.x + 8.0;
        let items: Vec<String> = self
            .tilesets
            .iter()
            .map(|t| format!("{}  ({})", t.id, t.kind_tag()))
            .collect();
        let dr = rect(x, PALETTE.y + 28.0, 264.0, 24.0);
        if let Some(i) = self.ui.dropdown(d, TILE_DROPDOWN_ID, dr, &items, Some(self.tile_sheet), "(no tilesets)", !items.is_empty()) {
            self.tile_sheet = i;
            self.tile_sel = Some((0, 0));
            self.tile_sel_size = (1, 1);
        }
        let Some(t) = self.tilesets.get(self.tile_sheet) else { return };
        let (cols, rows) = (t.cols, t.rows);
        let scale = if t.autotile_grid.is_some() { 24.0 } else { 64.0 };
        let sheet_r = rect(x, PALETTE.y + 64.0, cols as f32 * scale, rows as f32 * scale);
        let tex = match t.autotile_grid {
            Some(_) => env.textures.autotile_in(&t.id, tile_season(self.season)).map(|a| a.texture()),
            None => env.textures.single_tile_in(&t.id, tile_season(self.season)),
        };
        d.draw_rectangle_rec(sheet_r, Color::new(60, 60, 66, 255));
        if let Some(tex) = tex {
            d.draw_texture_pro(
                tex,
                Rectangle::new(0.0, 0.0, tex.width as f32, tex.height as f32),
                sheet_r,
                Vector2::zero(),
                0.0,
                Color::WHITE,
            );
        }
        if t.autotile_grid.is_some() {
            let gc = Color::new(255, 255, 255, 40);
            for c in 0..=cols {
                let gx = (sheet_r.x + c as f32 * scale) as i32;
                d.draw_line(gx, sheet_r.y as i32, gx, (sheet_r.y + sheet_r.height) as i32, gc);
            }
            for r in 0..=rows {
                let gy = (sheet_r.y + r as f32 * scale) as i32;
                d.draw_line(sheet_r.x as i32, gy, (sheet_r.x + sheet_r.width) as i32, gy, gc);
            }
        }
        let mut hovered = None;
        let mut picked = None;
        if self.ui.hover(sheet_r) {
            let m = self.ui.inp.mouse;
            let c = ((m.x - sheet_r.x) / scale) as i32;
            let r = ((m.y - sheet_r.y) / scale) as i32;
            if c >= 0 && r >= 0 && c < cols && r < rows {
                hovered = Some((c, r));
                let hr = rect(sheet_r.x + c as f32 * scale, sheet_r.y + r as f32 * scale, scale, scale);
                d.draw_rectangle_rec(hr, Color::new(255, 255, 255, 60));
                d.draw_rectangle_lines_ex(hr, 1.0, Color::WHITE);
                if self.ui.inp.l_press {
                    self.tile_sel = Some((c, r));
                    self.tile_sel_size = (1, 1);
                    self.tile_sel_drag = Some((c, r));
                    self.paint_mode = PaintMode::Tile;
                    picked = Some((c, r));
                }
            }
        }
        if let Some((ac, ar)) = self.tile_sel_drag {
            if self.ui.inp.l_down {
                let m = self.ui.inp.mouse;
                let c = (((m.x - sheet_r.x) / scale).floor() as i32).clamp(0, cols - 1);
                let r = (((m.y - sheet_r.y) / scale).floor() as i32).clamp(0, rows - 1);
                self.tile_sel = Some((ac.min(c), ar.min(r)));
                self.tile_sel_size = ((ac - c).abs() + 1, (ar - r).abs() + 1);
            } else {
                self.tile_sel_drag = None;
            }
        }
        let tid = t.id.clone();
        let tname = t.name.clone();
        if let Some((c, r)) = self.tile_sel {
            let (sw, sh) = self.tile_sel_size;
            let sr = rect(sheet_r.x + c as f32 * scale, sheet_r.y + r as f32 * scale, scale * sw as f32, scale * sh as f32);
            d.draw_rectangle_lines_ex(sr, 2.0, Color::YELLOW);
            d.draw_rectangle_lines_ex(rect(sr.x - 1.0, sr.y - 1.0, sr.width + 2.0, sr.height + 2.0), 1.0, Color::BLACK);
        }
        let ly = sheet_r.y + sheet_r.height + 10.0;
        let hover_txt = hovered.map_or("Hover: -".to_owned(), |(c, r)| format!("Hover: ({c}, {r})"));
        text(d, &hover_txt, x, ly, TEXT);
        let sel_txt = match self.tile_sel {
            Some((c, r)) if self.tile_sel_size != (1, 1) => {
                format!("Selected: {tname} ({c}, {r}) {}x{}", self.tile_sel_size.0, self.tile_sel_size.1)
            }
            Some((c, r)) => format!("Selected: {tname} ({c}, {r})"),
            None => "Selected: -".to_owned(),
        };
        text(d, &ui::fit_text(&sel_txt, 264.0), x, ly + 18.0, TEXT);
        if let Some((c, r)) = picked {
            self.note_recent(&tid, c, r);
        }
        self.draw_recent_strip(d, env, x, ly + 44.0);
    }

    fn draw_recent_strip(&mut self, d: &mut RaylibDrawHandle, env: &Env, x: f32, y: f32) {
        text(d, "Recent", x, y, TEXT);
        if self.recent.is_empty() {
            text(d, "Tiles you pick show up here", x + 52.0, y, TEXT_DIM);
            return;
        }
        let blank = TileGrid::new(1, 1);
        let mut click = None;
        for (i, (id, c, r)) in self.recent.iter().enumerate() {
            let br = rect(x + i as f32 * 26.0, y + 18.0, 24.0, 24.0);
            d.draw_rectangle_rec(br, Color::new(60, 60, 66, 255));
            if let Some(t) = resolve_cell(&blank, 0, 0, &Cell::Fixed(id.clone(), *c, *r), self.season, env.textures, &env.ws.overrides) {
                draw_resolved_px(d, env.textures, &t, br.x, br.y, 24.0, Color::WHITE);
            }
            let selected = self.paint_mode == PaintMode::Tile
                && self.tilesets.get(self.tile_sheet).is_some_and(|t| t.id == *id)
                && self.tile_sel == Some((*c, *r));
            d.draw_rectangle_lines_ex(br, if selected { 2.0 } else { 1.0 }, if selected { Color::YELLOW } else { Color::new(110, 110, 110, 255) });
            let name = id.rsplit('/').next().unwrap_or(id);
            self.ui.tip(br, &format!("{name} ({c}, {r})"));
            if self.ui.hover(br) && self.ui.inp.l_press {
                click = Some((id.clone(), *c, *r));
            }
        }
        if let Some((id, c, r)) = click {
            if let Some(i) = self.tilesets.iter().position(|t| t.id == id) {
                self.tile_sheet = i;
            }
            self.tile_sel = Some((c, r));
            self.tile_sel_size = (1, 1);
            self.paint_mode = PaintMode::Tile;
            self.note_recent(&id, c, r);
        }
    }

    pub fn note_recent(&mut self, id: &str, col: i32, row: i32) {
        let entry = (id.to_owned(), col, row);
        self.recent.retain(|r| *r != entry);
        self.recent.insert(0, entry);
        self.recent.truncate(10);
    }

    fn draw_decoration_images(&mut self, d: &mut RaylibDrawHandle, env: &mut Env, x: f32) {
        let images = ops::decoration_images();
        let list_r = rect(PALETTE.x, PALETTE.y + 52.0, PALETTE.width, PALETTE.height - 52.0);
        let max_scroll = (images.len() as f32 * 44.0 - list_r.height).max(0.0);
        if self.ui.hover(list_r) && self.ui.inp.wheel != 0.0 {
            self.palette_scroll -= self.ui.inp.wheel * 40.0;
        }
        self.palette_scroll = self.palette_scroll.clamp(0.0, max_scroll);
        let mut y = list_r.y + 4.0 - self.palette_scroll;
        if images.is_empty() {
            text(d, "No images in gfx/tiles/decorations", x, y, TEXT_DIM);
        }
        ui::clip(list_r);
        for id in images {
            let rr = rect(PALETTE.x + 4.0, y, PALETTE.width - 8.0, 40.0);
            let hover = self.ui.hover(rr) && ui::contains(list_r, self.ui.inp.mouse);
            row_highlight(d, rr, self.decoration_image == id, hover);
            let ir = rect(x + 4.0, y + 4.0, 32.0, 32.0);
            if let Some(tex) = env.textures.single_tile_in(id, tile_season(self.season)) {
                let s = (ir.width / tex.width as f32).min(ir.height / tex.height as f32);
                let r = rect(ir.x, ir.y, tex.width as f32 * s, tex.height as f32 * s);
                d.draw_texture_pro(tex, Rectangle::new(0.0, 0.0, tex.width as f32, tex.height as f32), r, Vector2::zero(), 0.0, Color::WHITE);
                text(d, &format!("{}x{}", tex.width, tex.height), x + 46.0, y + 24.0, TEXT_DIM);
            }
            text(d, split_id(id).1.as_str(), x + 46.0, y + 6.0, TEXT);
            if hover && self.ui.inp.l_press {
                self.decoration_image = id.to_owned();
                self.set_tool(Tool::Brush);
            }
            y += 44.0;
        }
        ui::unclip();
    }

    fn draw_entity_palette(&mut self, d: &mut RaylibDrawHandle, env: &mut Env) {
        let x = PALETTE.x + 8.0;
        let mut y = PALETTE.y + 32.0;
        for kind in EntityKind::ALL {
            let rr = rect(PALETTE.x + 4.0, y, PALETTE.width - 8.0, 40.0);
            let selected = self.entity_kind == kind;
            let hover = self.ui.hover(rr);
            row_highlight(d, rr, selected, hover);
            let ir = rect(x + 4.0, y + 4.0, 32.0, 32.0);
            match kind {
                EntityKind::Spawn => {
                    let tex = &env.textures.player.bunny.winter.idle[0];
                    d.draw_texture_pro(tex, Rectangle::new(0.0, 0.0, tex.width as f32, tex.height as f32), ir, Vector2::zero(), 0.0, Color::WHITE);
                }
                EntityKind::Carrot => draw_carrot_px(d, env.textures, ir.x + 4.0, ir.y + 4.0, 24.0, 24.0, 255),
                EntityKind::Bowtie => draw_bowtie_px(d, env.textures, ir.x, ir.y, ir.width, 255),
                EntityKind::Lady => draw_lady_px(d, env.textures, level_format::Season::Summer, 0, ir.x, ir.y, ir.width, ir.height, 255),
                EntityKind::PicnicBasket => draw_picnic_basket_px(d, env.textures, level_format::Season::Summer, 0, ir.x, ir.y, ir.width, 255),
                EntityKind::DoubleJumpBowtie => draw_double_jump_bowtie_px(d, env.textures, ir.x, ir.y, ir.width, 255),
                EntityKind::Jumpshroom => draw_jumpshroom_px(d, env.textures, ir.x, ir.y, ir.width, 255),
                EntityKind::EdgeExit => {
                    d.draw_rectangle_rec(ir, Color::new(0, 200, 220, 90));
                    d.draw_rectangle_lines_ex(ir, 2.0, Color::new(0, 200, 220, 255));
                }
                EntityKind::DoorExit => {
                    draw_hole_back_px(d, env.textures, ir.x, ir.y, ir.width, ir.height, 255);
                    draw_hole_front_px(d, env.textures, ir.x, ir.y, ir.width, ir.height, 255);
                    d.draw_rectangle_lines_ex(ir, 2.0, Color::new(255, 140, 0, 255));
                }
                EntityKind::Birds => {
                    let tex = &env.textures.entities.bird_idle;
                    d.draw_texture_pro(tex, Rectangle::new(0.0, 0.0, tex.width as f32, tex.height as f32), ir, Vector2::zero(), 0.0, Color::WHITE);
                }
                EntityKind::Frogs => {
                    let tex = &env.textures.entities.frog[0];
                    d.draw_texture_pro(tex, Rectangle::new(4.0, 8.0, 8.0, 8.0), ir, Vector2::zero(), 0.0, Color::WHITE);
                }
                EntityKind::Smoke => draw_smoke_marker(d, ir, 255),
                EntityKind::Cloud => game::render::draw_cloud_px(d, env.textures, ir.x, ir.y + ir.height / 4.0, ir.width, ir.height / 2.0, 255),
                EntityKind::Chair => game::render::draw_chair_px(d, env.textures, ir.x, ir.y, ir.width, ir.height, 255),
                EntityKind::Bed => game::render::draw_bed_px(d, env.textures, ir.x, ir.y + ir.height * 0.3, ir.width, ir.height * 0.4, 255),
                EntityKind::Tv => game::render::draw_tv_px(d, env.textures, false, ir.x, ir.y, ir.width, ir.height, 255),
                EntityKind::Bounceshroom => game::render::draw_bounceshroom_px(d, env.textures, 0, 0, ir.x, ir.y, ir.width, ir.height, 255),
                EntityKind::Hideshroom => game::render::draw_hideshroom_px(d, env.textures, 0.0, 0, ir.x, ir.y, ir.width, ir.height, 255),
                EntityKind::Decoration => {
                    if let Some(tex) = env.textures.single_tile_in(&self.decoration_image, tile_season(self.season)) {
                        let s = (ir.width / tex.width as f32).min(ir.height / tex.height as f32);
                        let r = rect(ir.x, ir.y, tex.width as f32 * s, tex.height as f32 * s);
                        d.draw_texture_pro(tex, Rectangle::new(0.0, 0.0, tex.width as f32, tex.height as f32), r, Vector2::zero(), 0.0, Color::WHITE);
                    }
                    d.draw_rectangle_lines_ex(ir, 1.0, Color::new(120, 120, 120, 255));
                }
            }
            text(d, kind.label(), x + 46.0, y + 14.0, TEXT);
            if hover && self.ui.inp.l_press {
                self.entity_kind = kind;
                self.set_tool(Tool::Brush);
            }
            y += 44.0;
        }
        text(d, "Click a type, then click in the room", x, y + 8.0, TEXT_DIM);
        text(d, "to place it. Drag to size an exit.", x, y + 24.0, TEXT_DIM);
        if self.entity_kind == EntityKind::Spawn {
            text(d, "Session only: never saved. Play starts here.", x, y + 40.0, TEXT_DIM);
        }
        if self.entity_kind.rotates() {
            text(d, &format!("Wheel / Q: rotate ({} deg)", self.entity_rotation as i32 * 90), x, y + 40.0, TEXT_DIM);
        }
    }
}

fn row_highlight(d: &mut RaylibDrawHandle, rr: Rectangle, selected: bool, hover: bool) {
    if selected {
        d.draw_rectangle_rec(rr, Color::new(190, 215, 250, 255));
        d.draw_rectangle_lines_ex(rr, 2.0, Color::new(60, 110, 200, 255));
    } else if hover {
        d.draw_rectangle_rec(rr, Color::new(222, 226, 232, 255));
    }
}

enum Row {
    Folder(String),
    Sheet(usize),
}

impl Row {
    fn height(&self) -> f32 {
        match self {
            Row::Folder(_) => 20.0,
            Row::Sheet(_) => ROW_H,
        }
    }
}

pub fn draw_smoke_marker(d: &mut impl RaylibDraw, r: Rectangle, alpha: u8) {
    let a = alpha as f32 / 255.0;
    for (i, (dx, size)) in [(0.0, 0.3), (0.12, 0.4), (-0.1, 0.5)].into_iter().enumerate() {
        let s = r.width * size;
        let cx = r.x + r.width * (0.5 + dx);
        let cy = r.y + r.height * (0.75 - i as f32 * 0.28);
        let shade = (230 - i * 30) as u8;
        d.draw_rectangle((cx - s / 2.0) as i32, (cy - s / 2.0) as i32, s as i32, s as i32, Color::new(shade, shade, shade, ((200 - i * 40) as f32 * a) as u8));
    }
}
