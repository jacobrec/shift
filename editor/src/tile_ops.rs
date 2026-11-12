use super::ops::{self, LayerSel};
use super::*;
use game::render::{resolve_cell, SheetRef};
use level_format::{behavior_of, Behavior, Cell, Overrides, Room, TileGrid, TileLayer};
use std::collections::VecDeque;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileBox {
    pub room: String,
    pub layer: TileLayer,
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl TileBox {
    pub fn new(room: &str, layer: TileLayer, a: (i32, i32), b: (i32, i32)) -> Self {
        TileBox {
            room: room.to_owned(),
            layer,
            x0: a.0.min(b.0),
            y0: a.1.min(b.1),
            x1: a.0.max(b.0),
            y1: a.1.max(b.1),
        }
    }
    pub fn width(&self) -> i32 {
        self.x1 - self.x0 + 1
    }
    pub fn height(&self) -> i32 {
        self.y1 - self.y0 + 1
    }
    pub fn clamped(&self, w: i32, h: i32) -> Option<TileBox> {
        let b = TileBox {
            room: self.room.clone(),
            layer: self.layer,
            x0: self.x0.max(0),
            y0: self.y0.max(0),
            x1: self.x1.min(w - 1),
            y1: self.y1.min(h - 1),
        };
        (b.x0 <= b.x1 && b.y0 <= b.y1).then_some(b)
    }
    pub fn cells(&self) -> Vec<(i32, i32)> {
        rect_cells(self.x0, self.y0, self.x1, self.y1)
    }
}

pub fn rect_cells(x0: i32, y0: i32, x1: i32, y1: i32) -> Vec<(i32, i32)> {
    let (lx, hx, ly, hy) = (x0.min(x1), x0.max(x1), y0.min(y1), y0.max(y1));
    let mut v = Vec::with_capacity(((hx - lx + 1) * (hy - ly + 1)) as usize);
    for y in ly..=hy {
        for x in lx..=hx {
            v.push((x, y));
        }
    }
    v
}

pub fn flood_region(grid: &TileGrid, x: i32, y: i32) -> Vec<(i32, i32)> {
    if !grid.in_bounds(x, y) {
        return Vec::new();
    }
    let target = grid.get(x, y).cloned();
    let mut seen = vec![false; (grid.width * grid.height) as usize];
    let idx = |x: i32, y: i32| (y * grid.width + x) as usize;
    let mut out = Vec::new();
    let mut q = VecDeque::new();
    seen[idx(x, y)] = true;
    q.push_back((x, y));
    while let Some((cx, cy)) = q.pop_front() {
        out.push((cx, cy));
        for (nx, ny) in [(cx + 1, cy), (cx - 1, cy), (cx, cy + 1), (cx, cy - 1)] {
            if grid.in_bounds(nx, ny) && !seen[idx(nx, ny)] && grid.get(nx, ny).cloned() == target {
                seen[idx(nx, ny)] = true;
                q.push_back((nx, ny));
            }
        }
    }
    out
}

pub fn bake(
    grid: &mut TileGrid,
    b: &TileBox,
    resolve: impl Fn(&TileGrid, i32, i32, &Cell) -> Option<(i32, i32)>,
) -> usize {
    let mut changes = Vec::new();
    for (x, y) in b.cells() {
        if let Some(c @ Cell::Auto(id)) = grid.get(x, y) {
            if let Some((col, row)) = resolve(grid, x, y, c) {
                changes.push((x, y, Cell::Fixed(id.clone(), col, row)));
            }
        }
    }
    let n = changes.len();
    for (x, y, c) in changes {
        grid.set(x, y, Some(c));
    }
    n
}

pub fn unbake(grid: &mut TileGrid, b: &TileBox, is_autotile: impl Fn(&str) -> bool) -> usize {
    let mut n = 0;
    for (x, y) in b.cells() {
        if let Some(Cell::Fixed(id, _, _)) = grid.get(x, y) {
            if is_autotile(id) {
                let id = id.clone();
                grid.set(x, y, Some(Cell::Auto(id)));
                n += 1;
            }
        }
    }
    n
}

pub fn count_cells(grid: &TileGrid, b: &TileBox) -> (usize, usize) {
    let (mut a, mut f) = (0, 0);
    for (x, y) in b.cells() {
        match grid.get(x, y) {
            Some(Cell::Auto(_)) => a += 1,
            Some(Cell::Fixed(..) | Cell::Rotated(..)) => f += 1,
            None => {}
        }
    }
    (a, f)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub w: i32,
    pub h: i32,
    pub cells: Vec<Option<Cell>>,
}

impl Clip {
    pub fn rotated(&self, quarter_turns: u8) -> Clip {
        let mut clip = self.clone();
        for _ in 0..quarter_turns % 4 {
            let (w, h) = (clip.w, clip.h);
            let mut cells = vec![None; clip.cells.len()];
            for y in 0..h {
                for x in 0..w {
                    let cell = clip.cells[(y * w + x) as usize].clone().map(|c| match c.fixed_pos() {
                        Some((col, row)) => Cell::fixed(c.tileset().to_owned(), col, row, c.rotation() + 1),
                        None => c,
                    });
                    cells[((w - 1 - x) * h + y) as usize] = cell;
                }
            }
            clip = Clip { w: h, h: w, cells };
        }
        clip
    }

    pub fn get(&self, x: i32, y: i32) -> Option<&Cell> {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return None;
        }
        self.cells[(y * self.w + x) as usize].as_ref()
    }
    pub fn to_grid(&self) -> TileGrid {
        let mut g = TileGrid::new(self.w, self.h);
        g.cells = self.cells.clone();
        g
    }
}

pub fn copy(grid: &TileGrid, b: &TileBox) -> Clip {
    let mut cells = Vec::with_capacity((b.width() * b.height()) as usize);
    for (x, y) in b.cells() {
        cells.push(grid.get(x, y).cloned());
    }
    Clip { w: b.width(), h: b.height(), cells }
}

pub fn paste(grid: &mut TileGrid, clip: &Clip, ox: i32, oy: i32) -> Option<(i32, i32, i32, i32)> {
    let mut bounds: Option<(i32, i32, i32, i32)> = None;
    for cy in 0..clip.h {
        for cx in 0..clip.w {
            let Some(cell) = clip.get(cx, cy) else { continue };
            let (x, y) = (ox + cx, oy + cy);
            if !grid.in_bounds(x, y) || grid.get(x, y) == Some(cell) {
                continue;
            }
            grid.set(x, y, Some(cell.clone()));
            bounds = Some(match bounds {
                None => (x, y, x, y),
                Some((a, b, c, d)) => (a.min(x), b.min(y), c.max(x), d.max(y)),
            });
        }
    }
    bounds
}

pub fn is_solid(room: &Room, season: Season, overrides: &Overrides, x: i32, y: i32) -> bool {
    if x < 0 || y < 0 || x >= room.width || y >= room.height {
        return true;
    }
    match room.layer(TileLayer::Midground).get(season).get(x, y) {
        Some(c) => behavior_of(overrides, c.tileset()) == Behavior::Solid,
        None => false,
    }
}

pub fn hazard_cells(room: &Room, season: Season, overrides: &Overrides) -> Vec<(i32, i32)> {
    if room.layer(TileLayer::Midground).is_shared() {
        return Vec::new();
    }
    let other = season.other();
    let mut out = Vec::new();
    for y in 0..room.height {
        for x in 0..room.width {
            if !is_solid(room, season, overrides, x, y) && is_solid(room, other, overrides, x, y) {
                out.push((x, y));
            }
        }
    }
    out
}

impl Editor {
    pub fn tile_selection(&self, env: &Env) -> Option<TileBox> {
        let t = self.tsel.as_ref()?;
        if t.room != self.room_id || self.active != LayerSel::Tile(t.layer) {
            return None;
        }
        let room = env.ws.level.rooms.get(&t.room)?;
        t.clamped(room.width, room.height)
    }

    pub fn select_all(&mut self, env: &mut Env) {
        let Some(room) = env.ws.level.rooms.get(&self.room_id) else { return };
        match self.active {
            LayerSel::Tile(layer) => {
                self.tsel = Some(TileBox::new(&self.room_id, layer, (0, 0), (room.width - 1, room.height - 1)));
                self.say(&format!("Selected all of {} ({} x {})", self.active.label(), room.width, room.height));
            }
            LayerSel::Entities => {
                let ids: Vec<String> = room.entities.get(self.season).iter().map(|e| e.id().to_owned()).collect();
                match ids.len() {
                    0 => self.say("No entities to select"),
                    1 => {
                        self.selected = ids.into_iter().next();
                        self.multi.clear();
                    }
                    n => {
                        self.selected = None;
                        self.multi = ids;
                        self.say(&format!("{n} entities selected"));
                    }
                }
            }
        }
    }

    pub fn copy_selection(&mut self, env: &mut Env, cut: bool) {
        let Some(b) = self.tile_selection(env) else { return };
        let Some(room) = env.ws.level.rooms.get(&self.room_id) else { return };
        let clip = copy(room.layer(b.layer).get(self.season), &b);
        let g = clip.to_grid();
        let mut preview = Vec::with_capacity(clip.cells.len());
        for y in 0..clip.h {
            for x in 0..clip.w {
                preview.push(clip.get(x, y).and_then(|c| resolve_cell(&g, x, y, c, self.season, env.textures, &env.ws.overrides)));
            }
        }
        let n = clip.cells.iter().flatten().count();
        self.clipboard = Some(Clipboard { clip, preview });
        if cut {
            self.clear_selection_tiles(env);
            self.say(&format!("Cut {n} tile(s)"));
        } else {
            self.say(&format!("Copied {n} tile(s). Ctrl+V to paste"));
        }
    }

    pub fn start_paste(&mut self) {
        if self.clipboard.is_some() {
            self.pasting = true;
            self.say("Click to drop the copy, Esc to cancel");
        }
    }

    pub fn drop_paste(&mut self, env: &mut Env, cell: (i32, i32)) {
        let LayerSel::Tile(layer) = self.active else { return };
        let Some(cb) = &self.clipboard else { return };
        if let Some(why) = self.paint_blocker() {
            self.say(why);
            return;
        }
        let clip: Clip = cb.clip.clone();
        let (ox, oy) = (cell.0 - clip.w / 2, cell.1 - clip.h / 2);
        let season = self.season;
        self.edit_room(env, format!("paste ({})", self.active.label()), |room| {
            paste(room.layer_mut(layer).get_mut(season), &clip, ox, oy);
        });
        self.tsel = Some(TileBox::new(&self.room_id, layer, (ox, oy), (ox + clip.w - 1, oy + clip.h - 1)));
        self.pasting = false;
    }

    pub fn clear_selection_tiles(&mut self, env: &mut Env) {
        let Some(b) = self.tile_selection(env) else { return };
        let season = self.season;
        self.edit_room(env, format!("clear ({})", b.layer.name()), |room| {
            ops::paint(room, b.layer, season, &b.cells(), None);
        });
    }

    pub fn bake_selection(&mut self, env: &mut Env, on: bool) {
        let Some(b) = self.tile_selection(env) else { return };
        let (season, room_id) = (self.season, self.room_id.clone());
        self.begin_edit(env, if on { "bake tiles" } else { "unbake tiles" });
        self.touch(env, &room_id);
        let mut n = 0;
        if let Some(room) = env.ws.level.rooms.get_mut(&room_id) {
            let grid = room.layer_mut(b.layer).get_mut(season);
            let (textures, overrides) = (env.textures, &env.ws.overrides);
            n = if on {
                bake(grid, &b, |g, x, y, cell| {
                    let t = resolve_cell(g, x, y, cell, season, textures, overrides)?;
                    match t.sheet {
                        SheetRef::Autotile(_) => Some(((t.src.x / 8.0) as i32, (t.src.y / 8.0) as i32)),
                        SheetRef::Single(_) => None,
                    }
                })
            } else {
                unbake(grid, &b, |id| game::AUTOTILE_SHEETS.iter().any(|s| s.id == id))
            };
        }
        self.commit_edit(env, true);
        let what = if on { "Baked" } else { "Unbaked" };
        self.say(&format!("{what} {n} tile(s)"));
    }

    pub fn selection_counts(&self, env: &Env) -> Option<(TileBox, usize, usize)> {
        let b = self.tile_selection(env)?;
        let room = env.ws.level.rooms.get(&self.room_id)?;
        let (a, f) = count_cells(room.layer(b.layer).get(self.season), &b);
        Some((b, a, f))
    }
}
