use crate::{pixels_per_world_unit, Neighbors, TextureManager, AUTOTILE_SHEETS, SINGLE_TILES, SINGLE_TILE_CELLS};
use level_format::{behavior_of, Behavior, Cell, Overrides, Room, Season, TileGrid, TileLayer};
use raylib::prelude::*;
use texture_helpers::{TileSeason, TILE_SIZE};

pub fn tile_season(season: Season) -> TileSeason {
    match season {
        Season::Summer => TileSeason::Summer,
        Season::Winter => TileSeason::Winter,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SheetRef {
    Autotile(usize),
    Single(usize),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedTile {
    pub sheet: SheetRef,
    pub src: Rectangle,
    pub season: Season,
    pub rotation: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VisibleRect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl VisibleRect {
    pub fn from_camera(camera: &Camera2D, screen_w: f32, screen_h: f32) -> Self {
        let ppw = pixels_per_world_unit();
        let left = camera.target.x - camera.offset.x / camera.zoom;
        let top = camera.target.y - camera.offset.y / camera.zoom;
        VisibleRect {
            x0: (left / ppw).floor() as i32 - 1,
            y0: (top / ppw).floor() as i32 - 1,
            x1: ((left + screen_w / camera.zoom) / ppw).ceil() as i32 + 1,
            y1: ((top + screen_h / camera.zoom) / ppw).ceil() as i32 + 1,
        }
    }
}

pub struct RoomRenderCache {
    width: i32,
    height: i32,
    season: Season,
    layers: [Vec<Option<ResolvedTile>>; 4],
}

impl RoomRenderCache {
    pub fn build(
        room: &Room,
        season: Season,
        textures: &TextureManager,
        overrides: &Overrides,
    ) -> Self {
        let n = (room.width.max(0) * room.height.max(0)) as usize;
        let mut cache = RoomRenderCache {
            width: room.width,
            height: room.height,
            season,
            layers: [vec![None; n], vec![None; n], vec![None; n], vec![None; n]],
        };
        for layer in TileLayer::ALL {
            cache.rebuild_cells(
                room,
                season,
                textures,
                overrides,
                layer,
                0,
                0,
                room.width - 1,
                room.height - 1,
            );
        }
        cache
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    pub fn get(&self, layer: TileLayer, x: i32, y: i32) -> Option<&ResolvedTile> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        self.layers[layer.index()][(y * self.width + x) as usize].as_ref()
    }

    pub fn season(&self) -> Season {
        self.season
    }

    #[allow(clippy::too_many_arguments)]
    pub fn rebuild_cells(
        &mut self,
        room: &Room,
        season: Season,
        textures: &TextureManager,
        overrides: &Overrides,
        layer: TileLayer,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
    ) {
        if room.width != self.width || room.height != self.height || season != self.season {
            *self = RoomRenderCache::build(room, season, textures, overrides);
            return;
        }
        let grid = room.layer(layer).get(season);
        let (lo_x, hi_x) = (x0.min(x1), x0.max(x1));
        let (lo_y, hi_y) = (y0.min(y1), y0.max(y1));
        let (x0, x1) = ((lo_x - 1).max(0), (hi_x + 1).min(room.width - 1));
        let (y0, y1) = ((lo_y - 1).max(0), (hi_y + 1).min(room.height - 1));
        for y in y0..=y1 {
            for x in x0..=x1 {
                let resolved = grid
                    .get(x, y)
                    .and_then(|cell| resolve_cell(grid, x, y, cell, season, textures, overrides));
                self.layers[layer.index()][(y * self.width + x) as usize] = resolved;
            }
        }
    }
}

fn sheet_rect(col: i32, row: i32) -> Rectangle {
    Rectangle::new(
        (col * TILE_SIZE) as f32,
        (row * TILE_SIZE) as f32,
        TILE_SIZE as f32,
        TILE_SIZE as f32,
    )
}

fn connects(grid: &TileGrid, overrides: &Overrides, own_id: &str, own: Behavior, x: i32, y: i32) -> bool {
    if !grid.in_bounds(x, y) {
        return true;
    }
    let Some(cell) = grid.get(x, y) else { return false };
    let other = behavior_of(overrides, cell.tileset());
    match own {
        Behavior::Solid => other == Behavior::Solid,
        Behavior::Spike => other == Behavior::Spike || other == Behavior::Solid,
        Behavior::None | Behavior::Platform => cell.tileset() == own_id,
    }
}

pub const TILE_FRAME_TIME: f32 = 0.1;

pub fn anim_frame() -> usize {
    let t = unsafe { raylib::ffi::GetTime() } as f32;
    (t / TILE_FRAME_TIME) as usize
}

pub fn resolve_cell(
    grid: &TileGrid,
    x: i32,
    y: i32,
    cell: &Cell,
    season: Season,
    textures: &TextureManager,
    overrides: &Overrides,
) -> Option<ResolvedTile> {
    let id = cell.tileset();
    if let Some(i) = SINGLE_TILES.iter().position(|s| *s == id) {
        let (col, row) = cell.fixed_pos().unwrap_or((0, 0));
        let (cols, rows) = SINGLE_TILE_CELLS.iter().find(|s| s.0 == id).map_or((1, 1), |s| (s.1, s.2));
        if col < 0 || row < 0 || col >= cols || row >= rows {
            return None;
        }
        return Some(ResolvedTile { sheet: SheetRef::Single(i), src: sheet_rect(col, row), season, rotation: cell.rotation() });
    }
    let i = AUTOTILE_SHEETS.iter().position(|s| s.id == id)?;
    let src = match cell {
        Cell::Fixed(_, col, row) | Cell::Rotated(_, col, row, _) => {
            let n = AUTOTILE_SHEETS[i].kind.grid_size();
            if *col < 0 || *row < 0 || *col >= n || *row >= n {
                return None;
            }
            sheet_rect(*col, *row)
        }
        Cell::Auto(_) => {
            let sheet = textures.autotile_in(id, tile_season(season))?;
            let own = behavior_of(overrides, id);
            let c = |dx: i32, dy: i32| connects(grid, overrides, id, own, x + dx, y + dy);
            let neighbors = Neighbors {
                up: c(0, 1),
                up_right: c(1, 1),
                right: c(1, 0),
                down_right: c(1, -1),
                down: c(0, -1),
                down_left: c(-1, -1),
                left: c(-1, 0),
                up_left: c(-1, 1),
            };
            sheet.get_tile_rect(x, y, &neighbors)
        }
    };
    Some(ResolvedTile { sheet: SheetRef::Autotile(i), src, season, rotation: cell.rotation() })
}

fn tile_texture<'a>(textures: &'a TextureManager, tile: &ResolvedTile) -> Option<&'a Texture2D> {
    let season = tile_season(tile.season);
    match tile.sheet {
        SheetRef::Autotile(i) => textures.autotile_frame_in(AUTOTILE_SHEETS[i].id, season, anim_frame()).map(|a| a.texture()),
        SheetRef::Single(i) => textures.single_tile_frame_in(SINGLE_TILES[i], season, anim_frame()),
    }
}

pub fn draw_resolved(
    d: &mut impl RaylibDraw,
    textures: &TextureManager,
    tile: &ResolvedTile,
    wx: f32,
    wy: f32,
    tint: Color,
) {
    let texture = tile_texture(textures, tile);
    if let Some(texture) = texture {
        draw_tile_texture(d, texture, tile.src, wx, wy, tile.rotation, tint);
    }
}

pub fn tileset_color(id: &str, season: Season) -> Color {
    match (id, season) {
        ("tiles/grass", Season::Summer) => Color::new(99, 171, 63, 255),
        ("tiles/grass", Season::Winter) => Color::new(245, 255, 232, 255),
        ("tiles/dirt", _) => Color::new(125, 56, 51, 255),
        ("tiles/ice", _) => Color::new(146, 232, 192, 255),
        ("tiles/leaf", _) => Color::new(59, 125, 79, 255),
        ("tiles/snow", _) => Color::new(223, 224, 232, 255),
        ("tiles/stone", _) => Color::new(59, 32, 39, 255),
        ("tiles/omnispikes", Season::Summer) => Color::new(47, 87, 83, 255),
        ("tiles/tree", _) => Color::new(171, 81, 48, 255),
        _ => Color::new(150, 140, 130, 255),
    }
}

const FILL_TILESET: &str = "tiles/grass";

pub fn draw_fill(d: &mut impl RaylibDraw, textures: &TextureManager, season: Season, visible: VisibleRect, keep_clear: &[(i32, i32, i32, i32)]) {
    let Some(i) = AUTOTILE_SHEETS.iter().position(|s| s.id == FILL_TILESET) else { return };
    let Some(sheet) = textures.autotile_in(FILL_TILESET, tile_season(season)) else { return };
    let enclosed = Neighbors { up: true, up_right: true, right: true, down_right: true, down: true, down_left: true, left: true, up_left: true };
    let probe = ResolvedTile { sheet: SheetRef::Autotile(i), src: sheet.get_tile_rect(0, 0, &enclosed), season, rotation: 0 };
    let Some(texture) = tile_texture(textures, &probe) else { return };
    for y in visible.y0..visible.y1 {
        for x in visible.x0..visible.x1 {
            if keep_clear.iter().any(|&(x0, y0, x1, y1)| x >= x0 && x < x1 && y >= y0 && y < y1) {
                continue;
            }
            draw_tile_texture(d, texture, sheet.get_tile_rect(x, y, &enclosed), x as f32, y as f32, 0, Color::WHITE);
        }
    }
}

fn draw_rotated(d: &mut impl RaylibDraw, texture: &Texture2D, src: Rectangle, dest: Rectangle, rotation: u8, tint: Color) {
    if rotation % 4 == 0 {
        d.draw_texture_pro(texture, src, dest, Vector2::zero(), 0.0, tint);
    } else {
        let centered = Rectangle::new(dest.x + dest.width / 2.0, dest.y + dest.height / 2.0, dest.width, dest.height);
        let origin = Vector2::new(dest.width / 2.0, dest.height / 2.0);
        d.draw_texture_pro(texture, src, centered, origin, (rotation % 4) as f32 * 90.0, tint);
    }
}

const TEXEL_INSET: f32 = 0.05;

fn draw_tile_texture(
    d: &mut impl RaylibDraw,
    texture: &Texture2D,
    src: Rectangle,
    wx: f32,
    wy: f32,
    rotation: u8,
    tint: Color,
) {
    let ppw = pixels_per_world_unit();
    let inset = Rectangle::new(src.x + TEXEL_INSET, src.y + TEXEL_INSET, src.width - 2.0 * TEXEL_INSET, src.height - 2.0 * TEXEL_INSET);
    draw_rotated(d, texture, inset, Rectangle::new(wx * ppw, wy * ppw, ppw, ppw), rotation, tint);
}

pub fn draw_layer(
    d: &mut impl RaylibDraw,
    cache: &RoomRenderCache,
    textures: &TextureManager,
    layer: TileLayer,
    visible: VisibleRect,
    tint: Color,
) {
    let season = tile_season(cache.season);
    let frame = anim_frame();
    let sheets = textures.autotile_sheets_frame_in(season, frame);
    let singles = textures.single_tiles_frame_in(season, frame);
    let cells = &cache.layers[layer.index()];
    let (w, h) = (cache.width, cache.height);
    let wx0 = visible.x0.max(0);
    let wx1 = visible.x1.min(w);
    let wy0 = visible.y0.max(0);
    let wy1 = visible.y1.min(h);
    for wy in wy0..wy1 {
        let ry = h - 1 - wy;
        for wx in wx0..wx1 {
            let Some(tile) = &cells[(ry * w + wx) as usize] else { continue };
            let texture = match tile.sheet {
                SheetRef::Autotile(i) => sheets[i].1.texture(),
                SheetRef::Single(i) => singles[i].1,
            };
            draw_tile_texture(d, texture, tile.src, wx as f32, wy as f32, tile.rotation, tint);
        }
    }
}

pub fn draw_resolved_px(
    d: &mut impl RaylibDraw,
    textures: &TextureManager,
    tile: &ResolvedTile,
    x: f32,
    y: f32,
    size: f32,
    tint: Color,
) {
    let texture = tile_texture(textures, tile);
    if let Some(texture) = texture {
        draw_rotated(d, texture, tile.src, Rectangle::new(x, y, size, size), tile.rotation, tint);
    }
}

fn with_alpha(c: Color, alpha: u8) -> Color {
    Color::new(c.r, c.g, c.b, (c.a as u32 * alpha as u32 / 255) as u8)
}

pub fn draw_carrot_on_tile(d: &mut impl RaylibDraw, textures: &TextureManager, x: f32, y: f32, tile: f32, alpha: u8) {
    let carrot = &textures.entities.carrot;
    let scale = tile / TILE_SIZE as f32;
    let (w, h) = (carrot.width as f32 * scale, carrot.height as f32 * scale);
    draw_carrot_px(d, textures, x + (tile - w) / 2.0, y + (tile - h) / 2.0, w, h, alpha);
}

pub fn draw_carrot_px(d: &mut impl RaylibDraw, textures: &TextureManager, x: f32, y: f32, w: f32, h: f32, alpha: u8) {
    let carrot = &textures.entities.carrot;
    d.draw_texture_pro(
        carrot,
        Rectangle::new(0.0, 0.0, carrot.width as f32, carrot.height as f32),
        Rectangle::new(x, y, w, h),
        Vector2::zero(),
        0.0,
        with_alpha(Color::WHITE, alpha),
    );
}

fn draw_sprite_px(d: &mut impl RaylibDraw, tex: &Texture2D, x: f32, y: f32, w: f32, tiles: f32, alpha: u8) {
    let scale = w / tiles / TILE_SIZE as f32;
    let (sw, sh) = (tex.width as f32 * scale, tex.height as f32 * scale);
    d.draw_texture_pro(
        tex,
        Rectangle::new(0.0, 0.0, tex.width as f32, tex.height as f32),
        Rectangle::new(x + (w - sw) / 2.0, y + (w - sh) / 2.0, sw, sh),
        Vector2::zero(),
        0.0,
        with_alpha(Color::WHITE, alpha),
    );
}

pub fn draw_double_jump_bowtie_px(d: &mut impl RaylibDraw, textures: &TextureManager, x: f32, y: f32, w: f32, alpha: u8) {
    draw_sprite_px(d, &textures.entities.dandelion, x, y, w, 2.0, alpha);
}

pub fn draw_bowtie_px(d: &mut impl RaylibDraw, textures: &TextureManager, x: f32, y: f32, w: f32, alpha: u8) {
    draw_sprite_px(d, &textures.entities.pocket_watch, x, y, w, 2.0, alpha);
}

pub fn draw_lady_px(d: &mut impl RaylibDraw, textures: &TextureManager, season: Season, frame: usize, x: f32, y: f32, w: f32, h: f32, alpha: u8) {
    let bunny = &textures.player.bunny;
    let frames = match season {
        Season::Summer => &bunny.summer.lady_bunny,
        Season::Winter => &bunny.winter.lady_bunny,
    };
    let tex = &frames[frame % frames.len()];
    d.draw_texture_pro(
        tex,
        Rectangle::new(0.0, 0.0, tex.width as f32, tex.height as f32),
        Rectangle::new(x, y, w, h),
        Vector2::zero(),
        0.0,
        with_alpha(Color::WHITE, alpha),
    );
}

pub fn draw_picnic_basket_px(d: &mut impl RaylibDraw, textures: &TextureManager, season: Season, frame: usize, x: f32, y: f32, w: f32, alpha: u8) {
    draw_decoration_px(d, textures, "tiles/decorations/picnic_basket", season, frame, x, y, w, w, alpha);
}

pub fn draw_jumpshroom_px(d: &mut impl RaylibDraw, textures: &TextureManager, x: f32, y: f32, w: f32, alpha: u8) {
    draw_sprite_px(d, &textures.entities.jumpshroom, x, y, w, 1.0, alpha);
}

pub const SKY_PARALLAX: f32 = 0.3;
pub const BACKGROUND_PARALLAX: f32 = 0.95;

pub fn background_parallax(index: usize, count: usize) -> f32 {
    if count < 2 {
        return SKY_PARALLAX;
    }
    SKY_PARALLAX + (BACKGROUND_PARALLAX - SKY_PARALLAX) * index as f32 / (count - 1) as f32
}

pub fn draw_backgrounds(
    d: &mut impl RaylibDraw,
    textures: &TextureManager,
    backdrop: &str,
    screen_w: f32,
    screen_h: f32,
    from_center_x: f32,
    rise: f32,
    season: Season,
    pixel_scale: f32,
) {
    let layers = textures.backdrop_layers(backdrop, tile_season(season));
    for (i, tex) in layers.iter().enumerate() {
        let f = background_parallax(i, layers.len());
        let fx = if i == 0 { 0.0 } else { f };
        draw_background_layer(d, tex, screen_w, screen_h, from_center_x * fx, rise * f, pixel_scale);
    }
}

fn draw_background_layer(d: &mut impl RaylibDraw, tex: &Texture2D, screen_w: f32, screen_h: f32, pan_x: f32, pan_y: f32, pixel_scale: f32) {
    let (tw, th) = (tex.width as f32, tex.height as f32);
    let scale = pixel_scale.max(screen_w / tw).max(screen_h / th);
    let (iw, ih) = (tw * scale, th * scale);
    let y = screen_h - ih + pan_y.clamp(0.0, ih - screen_h);
    let mut x = ((screen_w - iw) / 2.0 - pan_x).rem_euclid(iw) - iw;
    let src = Rectangle::new(0.0, 0.0, tw, th);
    while x < screen_w {
        d.draw_texture_pro(tex, src, Rectangle::new(x.floor(), y.floor(), iw.ceil() + 1.0, ih.ceil()), Vector2::zero(), 0.0, Color::GRAY);
        x += iw;
    }
}

pub fn decoration_phase(x: i32, y: i32) -> i32 {
    x * 7 + y * 13
}

pub fn draw_decoration_px(
    d: &mut impl RaylibDraw,
    textures: &TextureManager,
    image: &str,
    season: Season,
    frame: usize,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    alpha: u8,
) {
    let Some(tex) = textures.single_tile_frame_in(image, tile_season(season), frame) else { return };
    d.draw_texture_pro(
        tex,
        Rectangle::new(0.0, 0.0, tex.width as f32, tex.height as f32),
        Rectangle::new(x, y, w, h),
        Vector2::zero(),
        0.0,
        with_alpha(Color::WHITE, alpha),
    );
}

pub fn draw_iceshroom_px(d: &mut impl RaylibDraw, textures: &TextureManager, rotation: u8, x: f32, y: f32, w: f32, h: f32, alpha: u8) {
    let e = &textures.entities;
    let i = rotation as usize % 4;
    let tex = [&e.iceshroom_floor, &e.iceshroom_wall_left, &e.iceshroom_ceiling, &e.iceshroom_wall_right][i];
    let dh = tex.height as f32 * w / tex.width as f32;
    let dy = [h - dh, (h - dh) / 2.0, 0.0, (h - dh) / 2.0][i];
    d.draw_texture_pro(
        tex,
        Rectangle::new(0.0, 0.0, tex.width as f32, tex.height as f32),
        Rectangle::new(x, y + dy, w, dh),
        Vector2::zero(),
        0.0,
        with_alpha(Color::WHITE, alpha),
    );
}

pub fn draw_cloud_px(d: &mut impl RaylibDraw, textures: &TextureManager, x: f32, y: f32, w: f32, h: f32, alpha: u8) {
    let tex = &textures.entities.cloud;
    d.draw_texture_pro(
        tex,
        Rectangle::new(0.0, 0.0, tex.width as f32, tex.height as f32),
        Rectangle::new(x, y, w, h),
        Vector2::zero(),
        0.0,
        with_alpha(Color::WHITE, alpha),
    );
}

pub fn draw_chair_px(d: &mut impl RaylibDraw, textures: &TextureManager, x: f32, y: f32, w: f32, h: f32, alpha: u8) {
    let tex = &textures.entities.armchair;
    d.draw_texture_pro(
        tex,
        Rectangle::new(0.0, 0.0, tex.width as f32, tex.height as f32),
        Rectangle::new(x, y, w, h),
        Vector2::zero(),
        0.0,
        with_alpha(Color::WHITE, alpha),
    );
}

pub fn draw_bed_px(d: &mut impl RaylibDraw, textures: &TextureManager, x: f32, y: f32, w: f32, h: f32, alpha: u8) {
    let tex = &textures.entities.bed;
    d.draw_texture_pro(
        tex,
        Rectangle::new(0.0, 0.0, tex.width as f32, tex.height as f32),
        Rectangle::new(x, y, w, h),
        Vector2::zero(),
        0.0,
        with_alpha(Color::WHITE, alpha),
    );
}

pub fn draw_tv_px(d: &mut impl RaylibDraw, textures: &TextureManager, on: bool, x: f32, y: f32, w: f32, h: f32, alpha: u8) {
    let tex = if on { &textures.entities.tv_on[anim_frame() % textures.entities.tv_on.len()] } else { &textures.entities.tv_off };
    d.draw_texture_pro(
        tex,
        Rectangle::new(0.0, 0.0, tex.width as f32, tex.height as f32),
        Rectangle::new(x, y, w, h),
        Vector2::zero(),
        0.0,
        with_alpha(Color::WHITE, alpha),
    );
}

pub fn draw_bounceshroom_px(
    d: &mut impl RaylibDraw,
    textures: &TextureManager,
    frame: usize,
    rotation: u8,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    alpha: u8,
) {
    draw_shroom_frame_px(d, &textures.entities.bounceshroom, frame, rotation, x, y, w, h, alpha);
}

pub fn draw_hideshroom_px(
    d: &mut impl RaylibDraw,
    textures: &TextureManager,
    progress: f32,
    rotation: u8,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    alpha: u8,
) {
    let frames = &textures.entities.hideshroom;
    let frame = (progress * (frames.len() - 1) as f32).round() as usize;
    draw_shroom_frame_px(d, frames, frame, rotation, x, y, w, h, alpha);
}

fn draw_shroom_frame_px(d: &mut impl RaylibDraw, frames: &[Texture2D], frame: usize, rotation: u8, x: f32, y: f32, w: f32, h: f32, alpha: u8) {
    let Some(tex) = frames.get(frame).or_else(|| frames.first()) else { return };
    draw_shroom_px(d, tex, rotation, x, y, w, h, alpha);
}

fn draw_shroom_px(d: &mut impl RaylibDraw, tex: &Texture2D, rotation: u8, x: f32, y: f32, w: f32, h: f32, alpha: u8) {
    let scale = w / tex.width as f32;
    let (dw, dh) = (w, tex.height as f32 * scale);
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let (mut ox, mut oy) = (0.0, (y + h - dh / 2.0) - cy);
    for _ in 0..rotation % 4 {
        (ox, oy) = (-oy, ox);
    }
    d.draw_texture_pro(
        tex,
        Rectangle::new(0.0, 0.0, tex.width as f32, tex.height as f32),
        Rectangle::new(cx + ox, cy + oy, dw, dh),
        Vector2::new(dw / 2.0, dh / 2.0),
        (rotation % 4) as f32 * 90.0,
        with_alpha(Color::WHITE, alpha),
    );
}

pub fn draw_checkpoint_px(d: &mut impl RaylibDraw, x: f32, y: f32, w: f32, h: f32, alpha: u8) {
    let flag = Color::new(200, 200, 200, 255);
    d.draw_rectangle(
        (x + w * 0.45) as i32,
        (y + h * 0.1) as i32,
        (w * 0.08).max(2.0) as i32,
        (h * 0.9) as i32,
        with_alpha(Color::new(90, 60, 40, 255), alpha),
    );
    d.draw_triangle(
        Vector2::new(x + w * 0.53, y + h * 0.1),
        Vector2::new(x + w * 0.53, y + h * 0.5),
        Vector2::new(x + w * 0.95, y + h * 0.3),
        with_alpha(flag, alpha),
    );
}

fn draw_hole_px(d: &mut impl RaylibDraw, texture: &Texture2D, x: f32, y: f32, w: f32, h: f32, alpha: u8) {
    d.draw_texture_pro(
        texture,
        Rectangle::new(0.0, 0.0, texture.width as f32, texture.height as f32),
        Rectangle::new(x, y, w, h),
        Vector2::zero(),
        0.0,
        with_alpha(Color::WHITE, alpha),
    );
}

pub fn draw_hole_back_px(d: &mut impl RaylibDraw, textures: &TextureManager, x: f32, y: f32, w: f32, h: f32, alpha: u8) {
    draw_hole_px(d, &textures.entities.hole, x, y, w, h, alpha);
}

pub fn draw_hole_front_px(d: &mut impl RaylibDraw, textures: &TextureManager, x: f32, y: f32, w: f32, h: f32, alpha: u8) {
    draw_hole_px(d, &textures.entities.hole_front, x, y, w, h, alpha);
}
