use crate::player::{Player, TileSpace};
use crate::effects::death_anim::render_frames;
use crate::effects::{Layer, View};
use crate::terrain::PIXELS_PER_TILE;
use crate::terrain::CLOUD_SPRITE_OFFSET_PX;
use level_format::CLOUD_TILES;
use crate::render::{RoomRenderCache, anim_frame, decoration_phase, draw_fill, draw_cloud_px, draw_chair_px, draw_bed_px, draw_tv_px, draw_bounceshroom_px, draw_hideshroom_px, draw_iceshroom_px, draw_backgrounds, draw_carrot_on_tile, draw_bowtie_px, draw_carrot_px, draw_lady_px, draw_picnic_basket_px, draw_double_jump_bowtie_px, draw_jumpshroom_px, draw_decoration_px, draw_hole_back_px, draw_hole_front_px, draw_layer, VisibleRect};
use crate::{pixels_per_world_unit, GameContext, ShaderLocs};
use level_format::{exit_edge, Edge, Entity, Room, Season, TileLayer, Trigger};
use raylib::prelude::*;
use screen_manager::{Screen, ScreenCommand};

const BUTTON_SIZE: Vector2 = Vector2::new(480.0, 72.0);
const SPEED_BUTTON_WIDTH: f32 = 76.0;
const BUTTON_GAP: f32 = 24.0;
const SPEED_GAP: f32 = 8.0;
const BUTTON_PATCH: i32 = 14;
const BUTTON_TEXT_SIZE: i32 = 36;
const SPEED_TEXT_SIZE: i32 = 28;
const BUTTON_TEXT_HOVER: Color = Color::new(33, 24, 27, 255);
const SPEED_ACTIVE: Color = Color::new(240, 181, 65, 255);
const VOLUME_ICON_SIZE: f32 = 48.0;
const VOLUME_ICON_GAP: f32 = 16.0;
const VOLUME_KNOB_RADIUS: f32 = 12.0;
const VOLUME_BAR_HEIGHT: f32 = 4.0;
const VOLUME_STEP: f32 = 0.1;
const VOLUME_BOTTOM_MARGIN: f32 = 40.0;
const CONTROLS_SIZE: Vector2 = Vector2::new(800.0, 640.0);
const CONTROLS_ROW_HEIGHT: f32 = 72.0;
const CONTROLS_ICON_SIZE: f32 = 64.0;
const LANTERN_GLOW: Color = Color::new(190, 240, 120, 90);
const LANTERN_GLOW_RADIUS: f32 = 4.0;
const TV_GLOW: Color = Color::new(255, 255, 255, 120);
const TV_GLOW_RADIUS: f32 = 6.0;

#[derive(Clone, Copy, PartialEq)]
enum PauseAction {
    Continue,
    Controls,
    Speed(u32),
    ClearCheckpoint,
    ReturnToBurrow,
    Quit,
}

impl PauseAction {
    fn label(self) -> String {
        match self {
            PauseAction::Continue => "Continue".into(),
            PauseAction::Controls => "Controls".into(),
            PauseAction::Speed(1) => "1x".into(),
            PauseAction::Speed(n) => format!("1/{n}x"),
            PauseAction::ClearCheckpoint => "Clear Checkpoint".into(),
            PauseAction::ReturnToBurrow => "Return to Burrow".into(),
            PauseAction::Quit => "Quit".into(),
        }
    }
}

fn pause_rows(ws: &crate::world::WorldState) -> Vec<Vec<PauseAction>> {
    let assist_rows = [[1, 2, 3, 4, 6, 8].into_iter().map(PauseAction::Speed).collect(), vec![PauseAction::ClearCheckpoint]];
    let in_burrow = ws.room_id == ws.level.level.start_room;
    [vec![PauseAction::Continue], vec![PauseAction::Controls]]
        .into_iter()
        .chain(ws.assist.then_some(assist_rows).into_iter().flatten())
        .chain((!in_burrow).then(|| vec![PauseAction::ReturnToBurrow]))
        .chain([vec![PauseAction::Quit]])
        .collect()
}

fn pause_buttons(rows: &[Vec<PauseAction>], sw: f32, sh: f32) -> Vec<Vec<Rectangle>> {
    let total = rows.len() as f32 * (BUTTON_SIZE.y + BUTTON_GAP) - BUTTON_GAP;
    let top = (sh - total) / 2.0 + 40.0;
    rows.iter()
        .enumerate()
        .map(|(r, row)| {
            let (w, gap) = if row.len() == 1 { (BUTTON_SIZE.x, 0.0) } else { (SPEED_BUTTON_WIDTH, SPEED_GAP) };
            let left = (sw - (row.len() as f32 * w + (row.len() - 1) as f32 * gap)) / 2.0;
            let y = top + r as f32 * (BUTTON_SIZE.y + BUTTON_GAP);
            (0..row.len()).map(|c| Rectangle::new(left + c as f32 * (w + gap), y, w, BUTTON_SIZE.y)).collect()
        })
        .collect()
}

struct VolumeSliderLayout {
    icon: Rectangle,
    track_x0: f32,
    track_x1: f32,
    center_y: f32,
    hit_rect: Rectangle,
}

fn volume_slider_layout(sw: f32, sh: f32) -> VolumeSliderLayout {
    let left = (sw - BUTTON_SIZE.x) / 2.0;
    let center_y = sh - VOLUME_BOTTOM_MARGIN - VOLUME_ICON_SIZE / 2.0;
    let icon = Rectangle::new(left, center_y - VOLUME_ICON_SIZE / 2.0, VOLUME_ICON_SIZE, VOLUME_ICON_SIZE);
    let track_x0 = left + VOLUME_ICON_SIZE + VOLUME_ICON_GAP + VOLUME_KNOB_RADIUS;
    let track_x1 = left + BUTTON_SIZE.x - VOLUME_KNOB_RADIUS;
    let hit_pad = 16.0;
    let hit_rect = Rectangle::new(
        track_x0 - VOLUME_KNOB_RADIUS,
        center_y - hit_pad,
        (track_x1 - track_x0) + VOLUME_KNOB_RADIUS * 2.0,
        hit_pad * 2.0,
    );
    VolumeSliderLayout { icon, track_x0, track_x1, center_y, hit_rect }
}

fn draw_volume_slider(d: &mut RaylibDrawHandle, textures: &crate::TextureManager, volume: f32, selected: bool, sw: f32, sh: f32) {
    let tint = if selected { SPEED_ACTIVE } else { Color::WHITE };
    let layout = volume_slider_layout(sw, sh);
    let icon = if volume > 0.0 { &textures.ui.musicOn } else { &textures.ui.musicOff };
    let src = Rectangle::new(0.0, 0.0, icon.width as f32, icon.height as f32);
    d.draw_texture_pro(icon, src, layout.icon, Vector2::zero(), 0.0, tint);

    let knob_x = layout.track_x0 + volume * (layout.track_x1 - layout.track_x0);
    d.draw_line_ex(
        Vector2::new(layout.track_x0, layout.center_y),
        Vector2::new(knob_x, layout.center_y),
        VOLUME_BAR_HEIGHT,
        tint,
    );
    d.draw_line_ex(
        Vector2::new(knob_x, layout.center_y),
        Vector2::new(layout.track_x1, layout.center_y),
        VOLUME_BAR_HEIGHT,
        Color::new(255, 255, 255, 100),
    );
    d.draw_circle_v(Vector2::new(knob_x, layout.center_y), VOLUME_KNOB_RADIUS, tint);
}

fn draw_patch(d: &mut RaylibDrawHandle, texture: &Texture2D, rect: Rectangle, tint: Color) {
    let patch = NPatchInfo {
        source: Rectangle::new(0.0, 0.0, texture.width as f32, texture.height as f32),
        left: BUTTON_PATCH,
        top: BUTTON_PATCH,
        right: BUTTON_PATCH,
        bottom: BUTTON_PATCH,
        layout: NPatchLayout::NPATCH_NINE_PATCH,
    };
    d.draw_texture_n_patch(texture, patch, rect, Vector2::zero(), 0.0, tint);
}

fn draw_controls(d: &mut RaylibDrawHandle, textures: &crate::TextureManager, sw: f32, sh: f32) {
    let hints = &textures.ui.input_hints;
    let rows = [
        ("Move", "A / D  or  Arrows", vec![&hints.switch_stick_l]),
        ("Jump", "Space  or  Z", vec![&hints.switch_buttons_down, &hints.switch_buttons_right]),
        ("Shift seasons", "Shift  or  X", vec![&hints.switch_button_l, &hints.switch_button_r]),
        ("Pause", "Esc", vec![]),
        ("Slow motion", "1-8  (assist)", vec![&hints.switch_dpad_horizontal]),
        ("Checkpoint", "C  (assist)", vec![&hints.switch_dpad_down]),
    ];
    let panel = draw_panel(d, textures, sw, sh, "Controls");
    for (i, (label, keys, icons)) in rows.iter().enumerate() {
        let y = panel.y + 110.0 + i as f32 * CONTROLS_ROW_HEIGHT;
        d.draw_text(label, panel.x as i32 + 40, y as i32 + 16, 32, SPEED_ACTIVE);
        d.draw_text(keys, panel.x as i32 + 280, y as i32 + 16, 32, Color::WHITE);
        for (j, icon) in icons.iter().enumerate() {
            let at = Rectangle::new(panel.x + panel.width - 40.0 - (icons.len() - j) as f32 * CONTROLS_ICON_SIZE, y, CONTROLS_ICON_SIZE, CONTROLS_ICON_SIZE);
            d.draw_texture_pro(icon, Rectangle::new(0.0, 0.0, icon.width as f32, icon.height as f32), at, Vector2::zero(), 0.0, Color::WHITE);
        }
    }
}

fn draw_intro(d: &mut RaylibDrawHandle, textures: &crate::TextureManager, text: &str, sw: f32, sh: f32) {
    const SIZE: i32 = 30;
    let panel = draw_panel(d, textures, sw, sh, "");
    let max_width = CONTROLS_SIZE.x as i32 - 80;
    let mut y = panel.y as i32 + 60;
    for paragraph in text.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let candidate = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
            if d.measure_text(&candidate, SIZE) > max_width {
                d.draw_text(&line, panel.x as i32 + 40, y, SIZE, Color::WHITE);
                y += SIZE + 8;
                line = word.to_owned();
            } else {
                line = candidate;
            }
        }
        d.draw_text(&line, panel.x as i32 + 40, y, SIZE, Color::WHITE);
        y += SIZE + 8;
    }
}

fn draw_stars(d: &mut RaylibDrawHandle, textures: &crate::TextureManager, count: usize, right: f32, y: f32, size: f32) {
    for i in 0..5 {
        let star = if i < count { &textures.ui.star_full } else { &textures.ui.star_empty };
        let at = Rectangle::new(right - (5 - i) as f32 * size, y, size, size);
        d.draw_texture_pro(star, Rectangle::new(0.0, 0.0, star.width as f32, star.height as f32), at, Vector2::zero(), 0.0, Color::WHITE);
    }
}

fn draw_finish(d: &mut RaylibDrawHandle, textures: &crate::TextureManager, ws: &crate::world::WorldState, sw: f32, sh: f32) {
    let ratings = ws.ratings();
    let panel = draw_panel(d, textures, sw, sh, "Run Complete");
    let (left, right) = (panel.x + 40.0, panel.x + panel.width - 40.0);
    let rows = [
        ("Deaths", ws.deaths.to_string(), ratings.deaths),
        ("Time", crate::finish::format_time(ws.play_time), ratings.time),
        ("Carrots", format!("{} / {}", ws.collected_carrots.len(), ws.total_carrots()), ratings.carrots),
    ];
    for (i, (label, value, stars)) in rows.iter().enumerate() {
        let y = panel.y + 100.0 + i as f32 * 56.0;
        d.draw_text(label, left as i32, y as i32 + 6, 32, SPEED_ACTIVE);
        d.draw_text(value, left as i32 + 200, y as i32 + 6, 32, Color::WHITE);
        draw_stars(d, textures, *stars, right, y, 44.0);
    }
    let y = panel.y + 290.0;
    d.draw_text("Overall", left as i32, y as i32 + 12, 40, SPEED_ACTIVE);
    draw_stars(d, textures, ratings.overall, right, y, 64.0);
    let stats = [
        ("Assist mode", if ws.assist_used { "Yes" } else { "No" }.to_owned()),
        ("Season changes", ws.season_changes.to_string()),
        ("Jumps", ws.jumps.to_string()),
    ];
    for (i, (label, value)) in stats.iter().enumerate() {
        let y = (panel.y + 380.0) as i32 + i as i32 * 36;
        d.draw_text(label, left as i32, y, 28, Color::WHITE);
        d.draw_text(value, right as i32 - d.measure_text(value, 28), y, 28, Color::WHITE);
    }
}

fn draw_panel(d: &mut RaylibDrawHandle, textures: &crate::TextureManager, sw: f32, sh: f32, title: &str) -> Rectangle {
    let panel = Rectangle::new((sw - CONTROLS_SIZE.x) / 2.0, (sh - CONTROLS_SIZE.y) / 2.0, CONTROLS_SIZE.x, CONTROLS_SIZE.y);
    d.draw_rectangle(0, 0, sw as i32, sh as i32, Color::new(0, 0, 0, 160));
    d.draw_rectangle_rec(panel, Color::new(24, 30, 44, 255));
    draw_patch(d, &textures.ui.button_border, panel, Color::WHITE);
    let centered = |d: &RaylibDrawHandle, text: &str, size: i32| panel.x as i32 + (panel.width as i32 - d.measure_text(text, size)) / 2;
    d.draw_text(title, centered(d, title, 44), panel.y as i32 + 28, 44, Color::WHITE);
    let prompt = "Press Jump to continue";
    d.draw_text(prompt, centered(d, prompt, 28), (panel.y + panel.height) as i32 - 56, 28, Color::new(255, 255, 255, 180));
    panel
}

fn draw_pause_menu(d: &mut RaylibDrawHandle, textures: &crate::TextureManager, ws: &crate::world::WorldState, sw: f32, sh: f32, selected: (usize, usize), volume: f32) {
    d.draw_rectangle(0, 0, sw as i32, sh as i32, Color::new(0, 0, 0, 160));
    draw_hud(d, textures, ws, sw as i32);
    let rows = pause_rows(ws);
    for (r, (row, rects)) in rows.iter().zip(pause_buttons(&rows, sw, sh)).enumerate() {
        for (c, (action, rect)) in row.iter().zip(rects).enumerate() {
            let hovered = (r, c) == selected;
            let active = *action == PauseAction::Speed(ws.speed);
            let tint = if active { SPEED_ACTIVE } else { Color::WHITE };
            let texture = if hovered { &textures.ui.button_filled } else { &textures.ui.button_border };
            draw_patch(d, texture, rect, tint);
            let (label, size) = (action.label(), if row.len() > 1 { SPEED_TEXT_SIZE } else { BUTTON_TEXT_SIZE });
            let x = rect.x as i32 + (rect.width as i32 - d.measure_text(&label, size)) / 2;
            let y = rect.y as i32 + (rect.height as i32 - size) / 2;
            d.draw_text(&label, x, y, size, if hovered { BUTTON_TEXT_HOVER } else { tint });
        }
    }
    draw_volume_slider(d, textures, volume, selected.0 == rows.len(), sw, sh);
}

const DEFAULT_SPRITE_PALLETTE: &[f32; 4] = &[172.0 / 255.0, 50.0 / 255.0, 50.0 / 255.0, 1.0];
const COLOR_PALETTES: &[[f32; 4]] = &[
    [99.0 / 255.0, 155.0 / 255.0, 1.0, 1.0],
    [55.0 / 255.0, 148.0 / 255.0, 110.0 / 255.0, 1.0],
    [172.0 / 255.0, 50.0 / 255.0, 50.0 / 255.0, 1.0],
    [118.0 / 255.0, 66.0 / 255.0, 138.0 / 255.0, 1.0],
];

fn smooth_axis(
    current: f32,
    velocity: &mut f32,
    target: f32,
    omega: f32,
    dt: f32,
    exp: f32,
    max_speed: f32,
) -> f32 {
    let change = current - target;

    let temp = (*velocity + omega * change) * dt;
    *velocity = (*velocity - omega * temp) * exp;

    if velocity.abs() > max_speed {
        *velocity = velocity.signum() * max_speed;
    }

    target + (change + temp) * exp
}

fn smooth_camera_to_target(
    camera: &mut Camera2D,
    camera_velocity: &mut Vector2,
    target_x: f32,
    target_y: f32,
    dt: f32,
    smooth_time: f32,
) {
    let max_speed = 10000.0;
    let omega = 2.0 / smooth_time;
    let x = omega * dt;
    let exp = 1.0 / (1.0 + x + 0.48 * x * x + 0.235 * x * x * x);

    camera.target.x = smooth_axis(
        camera.target.x,
        &mut camera_velocity.x,
        target_x,
        omega,
        dt,
        exp,
        max_speed,
    );
    camera.target.y = smooth_axis(
        camera.target.y,
        &mut camera_velocity.y,
        target_y,
        omega,
        dt,
        exp,
        max_speed,
    );
}

use std::hash::{DefaultHasher, Hash, Hasher};

fn player_sprite<'a>(player: &Player, textures: &'a crate::TextureManager, sleeping: bool, season: Season) -> &'a Texture2D {
    macro_rules! animate {
        ($frames:expr, $frame_length:expr) => {
            &$frames[(player.time / $frame_length) as usize % $frames.len()]
        };
    }

    const WALK_FRAME_LENGTH: f32 = 0.05;
    const FALLING_FRAME_LENGTH: f32 = 0.15;
    const JUMPING_FRAME_LENGTH: f32 = 0.1;
    const JUMPING_LOOP_START: usize = 2;
    const SLIDING_FRAME_LENGTH: f32 = 0.2;
    const IDLE_FRAME_LENGTH: f32 = 0.25;
    const SLEEP_FRAME_LENGTH: f32 = 0.5;
    const IDLE_ACTION_FRAME_LENGTH: f32 = 0.1;
    const IDLE_ACTION_DELAY: f32 = 10.0;

    fn intro_loop_frame(frames: usize, loop_start: usize, time: f32, frame_length: f32) -> usize {
        let i = (time / frame_length) as usize;
        if i < loop_start || frames <= loop_start {
            i.min(frames - 1)
        } else {
            loop_start + (i - loop_start) % (frames - loop_start)
        }
    }

    let pt = match season {
        Season::Summer => &textures.player.bunny.summer,
        Season::Winter => &textures.player.bunny.winter,
    };
    if player.is_sliding {
        animate!(pt.sliding, SLIDING_FRAME_LENGTH)
    } else if player.on_ground {
        if player.is_walking() {
            animate!(pt.walk, WALK_FRAME_LENGTH)
        } else if sleeping {
            animate!(pt.sleep, SLEEP_FRAME_LENGTH)
        } else {
            let actions = [&pt.scratch, &pt.scratch, &pt.nibble];
            let longest = actions.iter().map(|frames| frames.len()).max().unwrap_or(0);
            let period = IDLE_ACTION_DELAY + longest as f32 * IDLE_ACTION_FRAME_LENGTH;
            let cycle = (player.idle_time / period) as u32;
            let idle_began = ((player.time - player.idle_time) * 10.0).round() as i64;
            let mut hasher = DefaultHasher::new();
            (idle_began, cycle).hash(&mut hasher);
            let frames = actions[hasher.finish() as usize % actions.len()];
            let t = player.idle_time % period - IDLE_ACTION_DELAY;
            if t >= 0.0 && t < frames.len() as f32 * IDLE_ACTION_FRAME_LENGTH {
                &frames[(t / IDLE_ACTION_FRAME_LENGTH) as usize]
            } else {
                animate!(pt.idle, IDLE_FRAME_LENGTH)
            }
        }
    } else {
        if player.velocity.y > 0.0 {
            animate!(pt.falling, FALLING_FRAME_LENGTH)
        } else {
            let i = intro_loop_frame(pt.jumping.len(), JUMPING_LOOP_START, player.air_time(), JUMPING_FRAME_LENGTH);
            &pt.jumping[i]
        }
    }
}

fn render_player(
    d: &mut RaylibDrawHandle,
    player: &Player,
    position: Vector2,
    textures: &crate::TextureManager,
    shader: &mut Shader,
    shader_locs: &ShaderLocs,
    death_frame: Option<&Texture2D>,
    sleeping: bool,
    season: Season,
    debug_render: bool,
) {
    let rotation = 0.0;

    let pt = match season {
        Season::Summer => &textures.player.bunny.summer,
        Season::Winter => &textures.player.bunny.winter,
    };
    let texture = death_frame.unwrap_or_else(|| player_sprite(player, textures, sleeping, season));
    let rw = 4.0;
    let rh = 4.0;
    let fudge_x = 0.0;
    let fudge_y = 0.0;
    let scale = texture.width as f32 / pt.idle[0].width as f32;
    let grow = (scale - 1.0) * rw / 2.0;
    let fudge_x_off = 2.0 + 0.125 * player.facing_dir as f32 - player.size().x / 2.0 + grow;
    let fudge_y_off = 1.0 + grow;
    let tw = rw * scale * pixels_per_world_unit() * (1.0 + fudge_x);
    let th = rh * scale * pixels_per_world_unit() * (1.0 + fudge_y);

    let palette = &COLOR_PALETTES[player.air_jumps as usize];

    unsafe {
        raylib::ffi::SetShaderValue(
            shader.as_ref().clone(),
            shader_locs.original_0,
            DEFAULT_SPRITE_PALLETTE.as_ptr() as *const std::ffi::c_void,
            raylib::ffi::ShaderUniformDataType::SHADER_UNIFORM_VEC4 as i32,
        );
        raylib::ffi::SetShaderValue(
            shader.as_ref().clone(),
            shader_locs.replace_0,
            palette.as_ptr() as *const std::ffi::c_void,
            raylib::ffi::ShaderUniformDataType::SHADER_UNIFORM_VEC4 as i32,
        );
    }

    {
        let mut d_shader = d.begin_shader_mode(shader);

        d_shader.draw_texture_pro(
            texture,
            Rectangle::new(
                0.0,
                0.0,
                if player.facing_dir < 0 {
                    -1 * texture.width
                } else {
                    texture.width
                } as f32,
                texture.height as f32,
            ),
            Rectangle::new(
                position.x * pixels_per_world_unit() - pixels_per_world_unit() * fudge_x_off
                    + tw / 2.0,
                position.y * pixels_per_world_unit() - pixels_per_world_unit() * fudge_y_off
                    + th / 2.0,
                tw,
                th,
            ),
            Vector2::new(tw / 2.0, th / 2.0),
            rotation,
            Color::WHITE,
        );
    }

    if debug_render {
        d.draw_rectangle_lines(
            (position.x * pixels_per_world_unit()) as i32,
            (position.y * pixels_per_world_unit()) as i32,
            (player.size().x * pixels_per_world_unit()) as i32,
            (player.size().y * pixels_per_world_unit()) as i32,
            Color::RED,
        );
    }
}

pub struct GameScreen {
    camera: Camera2D,
    camera_velocity: Vector2,
    screen_width: f32,
    screen_height: f32,
    controls_open: bool,
    intro: Option<String>,
    finish_open: bool,
    seasons_help_shown: bool,
    at_basket: bool,
    ending: bool,
    leaderboard: Option<Vec<crate::finish::RunRecord>>,
    pause: Option<(usize, usize)>,
    pause_mouse: Vector2,
    volume_dragging: bool,
    saved_volume: (f32, f32),
    ambient: crate::effects::Ambient,
    pan_from: Option<Vector2>,
    pan_offset: Vector2,
    origin: Vector2,
    room_id: String,
}

struct RoomView<'a> {
    id: &'a str,
    room: &'a Room,
    cache: Option<&'a RoomRenderCache>,
    origin: Vector2,
    current: bool,
}

fn player_center_px(ctx: &GameContext) -> (f32, f32) {
    let ws = &ctx.world_state;
    let position = ws.player.position_at(ws.alpha());
    (position.x * pixels_per_world_unit(), position.y * pixels_per_world_unit())
}

fn clamp_to_room(camera: &Camera2D, room: Option<&Room>, target: Vector2) -> Vector2 {
    let Some(room) = room else { return target };
    let ppw = pixels_per_world_unit();
    let clamp_axis = |v: f32, room_px: f32, half_view: f32| {
        if room_px <= half_view * 2.0 {
            room_px / 2.0
        } else {
            v.clamp(half_view, room_px - half_view)
        }
    };
    Vector2::new(
        clamp_axis(target.x, room.width as f32 * ppw, camera.offset.x / camera.zoom),
        clamp_axis(target.y, room.height as f32 * ppw, camera.offset.y / camera.zoom),
    )
}

impl GameScreen {
    pub fn with_intro(self, intro: String, show_controls: bool) -> Self {
        GameScreen { controls_open: show_controls, intro: Some(intro), ..self }
    }

    pub fn new(ctx: &GameContext) -> Self {
        let (x, y) = player_center_px(ctx);
        GameScreen {
            camera: Camera2D {
                target: Vector2::new(x, y),
                offset: Vector2::new(800.0, 450.0),
                rotation: 0.0,
                zoom: 2.0,
            },
            camera_velocity: Vector2::zero(),
            ambient: crate::effects::Ambient::new(),
            pan_from: None,
            pan_offset: Vector2::zero(),
            origin: Vector2::zero(),
            room_id: ctx.world_state.room_id.clone(),
            controls_open: false,
            intro: None,
            finish_open: false,
            seasons_help_shown: false,
            at_basket: false,
            ending: false,
            leaderboard: None,
            pause: None,
            pause_mouse: Vector2::zero(),
            volume_dragging: false,
            saved_volume: ctx.sfx.levels(),
            screen_width: 1600.0,
            screen_height: 900.0,
        }
    }
}

fn in_room<F: FnOnce(&mut RaylibMode2D<RaylibDrawHandle>, VisibleRect)>(
    d: &mut RaylibMode2D<RaylibDrawHandle>,
    camera: &Camera2D,
    sw: f32,
    sh: f32,
    origin: Vector2,
    draw: F,
) {
    let mut shifted = *camera;
    shifted.target -= origin;
    let visible = VisibleRect::from_camera(&shifted, sw, sh);
    unsafe { raylib::ffi::rlPushMatrix() };
    unsafe { raylib::ffi::rlTranslatef(origin.x, origin.y, 0.0) };
    draw(d, visible);
    unsafe { raylib::ffi::rlPopMatrix() };
}

fn draw_entities(d: &mut impl RaylibDraw, ctx: &GameContext, view: &RoomView, front: bool) {
    let ppw = pixels_per_world_unit();
    let ws = &ctx.world_state;
    let room = view.room;
    if let Some(cp) = ws.assist_checkpoint.as_ref().filter(|cp| view.current && !front && cp.room == view.id) {
        let flag = &ctx.textures.entities.checkpoint;
        let unit = ppw / PIXELS_PER_TILE as f32;
        let (w, h) = (flag.width as f32 * unit, flag.height as f32 * unit);
        let at = Vector2::new((cp.x + 0.875) * ppw - w / 2.0, (room.height as f32 - cp.y) * ppw - h);
        d.draw_texture_ex(flag, at, 0.0, unit, Color::WHITE);
    }
    for e in room.entities.get(ws.season) {
        if matches!(e, Entity::Exit { trigger: Trigger::Door, .. }) {
            continue;
        }
        if (view.current && ws.chair_occupied(e)) != front {
            continue;
        }
        let (x, y, w, h) = e.rect();
        let (px, py) = (x as f32 * ppw, (room.height - y - h) as f32 * ppw);
        let (pw, ph) = (w as f32 * ppw, h as f32 * ppw);
        match e {
            Entity::Carrot { id, .. } => {
                if !ws.carrot_taken(view.id, id) {
                    draw_carrot_on_tile(d, &ctx.textures, px, py, pw, 255);
                }
            }
            Entity::Jumpshroom { id, .. } if !ws.jumpshroom_taken(view.id, id) => draw_jumpshroom_px(d, &ctx.textures, px, py, pw, 255),
            Entity::Chair { .. } => draw_chair_px(d, &ctx.textures, px, py, pw, ph, 255),
            Entity::Bed { .. } => draw_bed_px(d, &ctx.textures, px, py, pw, ph, 255),
            Entity::Tv { id, .. } => draw_tv_px(d, &ctx.textures, ws.tv_on(view.id, id), px, py, pw, ph, 255),
            Entity::Lady { .. } => draw_lady_px(d, &ctx.textures, ws.season, anim_frame() / 2, px, py, pw, ph, 255),
            Entity::PicnicBasket { .. } => draw_picnic_basket_px(d, &ctx.textures, ws.season, ws.picnic_basket_frame(), px, py, pw, 255),
            Entity::Bowtie { .. } if !ws.has_bowtie => draw_bowtie_px(d, &ctx.textures, px, py, pw, 255),
            Entity::DoubleJumpBowtie { .. } if !ws.has_double_jump => draw_double_jump_bowtie_px(d, &ctx.textures, px, py, pw, 255),
            Entity::Bounceshroom { rotation, .. } if ws.season == Season::Winter => {
                draw_iceshroom_px(d, &ctx.textures, *rotation, px, py, pw, ph, 255);
            }
            Entity::Bounceshroom { id, rotation, .. } => {
                draw_bounceshroom_px(d, &ctx.textures, if view.current { ws.bounceshroom_frame(id) } else { 0 }, *rotation, px, py, pw, ph, 255);
            }
            Entity::Hideshroom { id, rotation, .. } => {
                draw_hideshroom_px(d, &ctx.textures, if view.current { ws.hideshroom_progress(id) } else { 0.0 }, *rotation, px, py, pw, ph, 255);
            }
            _ => {}
        }
        if ctx.debug_enabled {
            let c = match e {
                Entity::Exit { .. } => Color::new(255, 0, 255, 255),
                Entity::Spawn { .. } => Color::BLUE,
                _ => Color::new(0, 0, 0, 0),
            };
            if c.a > 0 {
                d.draw_rectangle_lines(px as i32, py as i32, pw as i32, ph as i32, c);
            }
        }
    }
}

fn draw_holes(d: &mut impl RaylibDraw, ctx: &GameContext, view: &RoomView, front: bool) {
    let ws = &ctx.world_state;
    let ppw = pixels_per_world_unit();
    for e in view.room.entities.get(ws.season) {
        let Entity::Exit { trigger: Trigger::Door, .. } = e else { continue };
        let (x, y, w, h) = e.rect();
        let (px, py) = (x as f32 * ppw, (view.room.height - y - h) as f32 * ppw);
        let (pw, ph) = (w as f32 * ppw, h as f32 * ppw);
        if front {
            draw_hole_front_px(d, &ctx.textures, px, py, pw, ph, 255);
        } else {
            draw_hole_back_px(d, &ctx.textures, px, py, pw, ph, 255);
        }
        if ctx.debug_enabled && !front {
            d.draw_rectangle_lines(px as i32, py as i32, pw as i32, ph as i32, Color::new(255, 0, 255, 255));
        }
    }
}

fn draw_clouds(d: &mut impl RaylibDraw, ctx: &GameContext) {    let per_px = pixels_per_world_unit() / PIXELS_PER_TILE as f32;
    let (ox, oy) = CLOUD_SPRITE_OFFSET_PX;
    let (w, h) = (CLOUD_TILES.0 as f32 * pixels_per_world_unit(), CLOUD_TILES.1 as f32 * pixels_per_world_unit());
    for solid in ctx.world_state.terrain.solids.iter().filter(|s| s.one_way) {
        let [x, y] = solid.body.rect.pos;
        draw_cloud_px(d, &ctx.textures, (x - ox) as f32 * per_px, (y - oy) as f32 * per_px, w, h, 255);
    }
}

fn draw_lantern_glow(d: &mut impl RaylibDraw, ctx: &GameContext, view: &RoomView) {
    let ppw = pixels_per_world_unit();
    let t = unsafe { raylib::ffi::GetTime() } as f32;
    for e in view.room.entities.get(ctx.world_state.season) {
        let Entity::Decoration { image, x, y, w, h, .. } = e else { continue };
        if !image.ends_with("/firefly_jar") {
            continue;
        }
        let phase = decoration_phase(*x, *y) as f32;
        let flicker = 0.9 + 0.05 * (t * 11.0 + phase).sin() + 0.05 * (t * 27.3 + phase * 1.7).sin();
        let (cx, cy) = ((*x as f32 + *w as f32 / 2.0) * ppw, (view.room.height as f32 - *y as f32 - (*h as f32 - 1.0) / 2.0) * ppw);
        let glow = Color::new(LANTERN_GLOW.r, LANTERN_GLOW.g, LANTERN_GLOW.b, (LANTERN_GLOW.a as f32 * flicker) as u8);
        d.draw_circle_gradient(cx as i32, cy as i32, LANTERN_GLOW_RADIUS * ppw * flicker, glow, Color::BLANK);
    }
}

fn draw_tv_glow(d: &mut impl RaylibDraw, ctx: &GameContext, view: &RoomView) {
    let ppw = pixels_per_world_unit();
    let ws = &ctx.world_state;
    let t = unsafe { raylib::ffi::GetTime() } as f32;
    for e in view.room.entities.get(ctx.world_state.season) {
        let Entity::Tv { id, x, y } = e else { continue };
        let is_on = ws.tv_on(view.id, id);
        if is_on {
            let phase = decoration_phase(*x, *y) as f32;
            let flicker = 0.9 + 0.07 * (t * 21.0 + phase).sin() + 0.05 * (t * 34.2 + phase * 2.2).sin();
            let (cx, cy) = ((*x as f32 + 1.0) * ppw, (view.room.height as f32 - *y as f32 - 1.0) * ppw);
            let glow = Color::new(TV_GLOW.r, TV_GLOW.g, TV_GLOW.b, (TV_GLOW.a as f32 * flicker) as u8);
            d.draw_circle_gradient(cx as i32, cy as i32, TV_GLOW_RADIUS * ppw * flicker, glow, Color::BLANK);
        }   
    }
}

fn draw_decorations(d: &mut impl RaylibDraw, ctx: &GameContext, view: &RoomView) {
    let ws = &ctx.world_state;
    let room = view.room;
    let ppw = pixels_per_world_unit();
    let frame = anim_frame();
    for e in room.entities.get(ws.season) {
        let Entity::Decoration { image, x, y, w, h, .. } = e else { continue };
        let (px, py) = (*x as f32 * ppw, (room.height - y - h) as f32 * ppw);
        let phase = decoration_phase(*x, *y).unsigned_abs() as usize;
        draw_decoration_px(d, &ctx.textures, image, ws.season, frame.wrapping_add(phase), px, py, *w as f32 * ppw, *h as f32 * ppw, 255);
    }
}

fn draw_shadowed(d: &mut RaylibDrawHandle, text: &str, x: i32, y: i32, alpha: f32) {
    d.draw_text(text, x + 2, y + 2, 32, Color::new(0, 0, 0, (alpha * 120.0) as u8));
    d.draw_text(text, x, y, 32, Color::new(255, 255, 255, (alpha * 255.0) as u8));
}

fn draw_prompt(d: &mut RaylibDrawHandle, text: &str, sw: f32, sh: f32, from_bottom: i32, alpha: f32) {
    draw_shadowed(d, text, (sw as i32 - d.measure_text(text, 32)) / 2, sh as i32 - from_bottom, alpha);
}

fn draw_leaderboard(d: &mut RaylibDrawHandle, textures: &crate::TextureManager, runs: &[crate::finish::RunRecord], sw: f32, sh: f32) {
    const STAR_SIZE: f32 = 28.0;
    const COLUMNS: [i32; 6] = [0, 70, 250, 410, 680, 840];
    const WIDTH: i32 = 1180;
    d.draw_rectangle(0, 0, sw as i32, sh as i32, Color::new(0, 0, 0, 64));
    let title = if runs.is_empty() { "No runs yet" } else { "Best Runs" };
    draw_prompt(d, title, sw, sh, sh as i32 - 160, 1.0);
    let left = (sw as i32 - WIDTH) / 2;
    for (i, run) in runs.iter().enumerate() {
        let y = 210 + i as i32 * 40;
        let cells = [
            format!("{}.", i + 1),
            String::new(),
            crate::finish::format_time(run.seconds),
            format!("{} deaths", run.deaths),
            format!("{}/{}", run.carrots, run.total_carrots),
            if run.assist_used { "Assist" } else { "" }.to_owned(),
        ];
        for (x, cell) in COLUMNS.iter().zip(&cells) {
            draw_shadowed(d, cell, left + x, y, 1.0);
        }
        draw_carrot_px(d, textures, (left + COLUMNS[4] - 40) as f32, y as f32, 32.0, 32.0, 255);
        draw_stars(d, textures, run.ratings.overall, (left + COLUMNS[1]) as f32 + 5.0 * STAR_SIZE, y as f32 + 2.0, STAR_SIZE);
        let date = run.date.format("%Y-%m-%d").to_string();
        draw_shadowed(d, &date, left + WIDTH - d.measure_text(&date, 32), y, 1.0);
    }
}

fn draw_hud(d: &mut RaylibDrawHandle, textures: &crate::TextureManager, ws: &crate::world::WorldState, sw: i32) {
    const SIZE: i32 = 40;
    const MARGIN: i32 = 20;
    const GAP: i32 = 10;
    let text = |d: &mut RaylibDrawHandle, s: &str, x: i32| {
        d.draw_text(s, x + 2, MARGIN + 2, SIZE, Color::new(0, 0, 0, 120));
        d.draw_text(s, x, MARGIN, SIZE, Color::WHITE);
    };
    let icon = |d: &mut RaylibDrawHandle, tex: &Texture2D, x: i32| {
        let src = Rectangle::new(0.0, 0.0, tex.width as f32, tex.height as f32);
        let dest = Rectangle::new(x as f32, MARGIN as f32, SIZE as f32, SIZE as f32);
        d.draw_texture_pro(tex, src, dest, Vector2::zero(), 0.0, Color::WHITE);
    };

    icon(d, &textures.entities.skull, MARGIN);
    text(d, &ws.deaths.to_string(), MARGIN + SIZE + GAP);

    let carrots = ws.collected_carrots.len().to_string();
    let x = sw - MARGIN - d.measure_text(&carrots, SIZE);
    text(d, &carrots, x);
    icon(d, &textures.entities.carrot, x - GAP - SIZE);

    let (minutes, seconds) = ((ws.play_time / 60.0) as u32, ws.play_time % 60.0);
    let clock = format!("{minutes}:{seconds:04.1}");
    text(d, &clock, (sw - d.measure_text(&clock, SIZE)) / 2);
}

impl GameScreen {
    fn update_pause(&mut self, (row, col): (usize, usize), ctx: &mut GameContext) -> ScreenCommand<GameContext> {
        let c = &ctx.controller;
        let slider = volume_slider_layout(self.screen_width, self.screen_height);
        if !c.mouse_down {
            self.volume_dragging = false;
        }
        if c.click && slider.icon.check_collision_point_rec(c.mouse) {
            ctx.sfx.toggle_mute();
            return ScreenCommand::None;
        }
        if c.click && slider.hit_rect.check_collision_point_rec(c.mouse) {
            self.volume_dragging = true;
        }
        if self.volume_dragging {
            let t = (c.mouse.x - slider.track_x0) / (slider.track_x1 - slider.track_x0);
            ctx.sfx.set_volume(t);
            return ScreenCommand::None;
        }

        let ws = &mut ctx.world_state;
        let rows = pause_rows(ws);
        let buttons = pause_buttons(&rows, self.screen_width, self.screen_height);
        let width = |r: usize| rows.get(r).map_or(1, Vec::len);
        let last = rows.len() - 1;
        let new_row = match c.menu_step {
            1 if row > last => 0,
            1 => row + 1,
            -1 if row == 0 => last,
            -1 => (row - 1).min(last),
            _ => row.min(rows.len()),
        };
        let mut col = if new_row == row { col.min(width(row) - 1) } else { rows.get(new_row).and_then(|r| r.iter().position(|a| *a == PauseAction::Speed(ws.speed))).unwrap_or(0) };
        if new_row == rows.len() {
            ctx.sfx.set_volume(ctx.sfx.volume() + c.menu_side as f32 * VOLUME_STEP);
        } else {
            col = (col as i32 + c.menu_side).rem_euclid(width(new_row) as i32) as usize;
        }
        let mut selected = (new_row, col);
        if c.mouse != self.pause_mouse {
            self.pause_mouse = c.mouse;
            let hit = |r: usize, rects: &Vec<Rectangle>| rects.iter().position(|b| b.check_collision_point_rec(c.mouse)).map(|c| (r, c));
            selected = buttons.iter().enumerate().find_map(|(r, rects)| hit(r, rects)).unwrap_or(selected);
        }
        self.pause = Some(selected);
        let clicked = c.click && buttons.get(selected.0).is_some_and(|r| r[selected.1].check_collision_point_rec(c.mouse));
        if !(c.confirm_pressed || clicked) {
            return ScreenCommand::None;
        }
        if selected.0 == rows.len() {
            ctx.sfx.toggle_mute();
            return ScreenCommand::None;
        }
        match rows[selected.0][selected.1] {
            PauseAction::Controls => {
                self.controls_open = true;
                ctx.controller.end_step();
            }
            PauseAction::Speed(n) => ws.speed = n,
            PauseAction::ClearCheckpoint => ws.assist_checkpoint = None,
            PauseAction::Quit => return ScreenCommand::Pop,
            action => {
                if action == PauseAction::ReturnToBurrow {
                    ws.return_to_start();
                }
                self.pause = None;
                ctx.controller.end_step();
            }
        }
        ScreenCommand::None
    }
}

impl Screen for GameScreen {
    type Context = GameContext;

    fn update(&mut self, dt: f32, ctx: &mut Self::Context) -> ScreenCommand<Self::Context> {
        ctx.music.update();
        self.camera.offset = Vector2::new(self.screen_width / 2.0, self.screen_height / 2.0);
        if ctx.updating && ctx.world_state.run_started && !self.ending && !self.finish_open {
            ctx.world_state.play_time += dt;
        }

        if !ctx.world_state.watching_tv() {
            self.leaderboard = None;
        } else if self.leaderboard.is_none() {
            self.leaderboard = Some(crate::storage::best_runs(ctx.storage.as_ref(), 10));
        }

        if self.finish_open {
            if ctx.controller.jump_pressed {
                self.finish_open = false;
                ctx.world_state.return_to_start();
            }
            ctx.controller.end_step();
            return ScreenCommand::None;
        }

        if !self.seasons_help_shown && !self.controls_open && self.intro.is_none() && ctx.world_state.on_snow_without_bowtie() {
            self.seasons_help_shown = true;
            self.intro = std::fs::read_to_string("assets/dialogs/help_seasons.txt").ok();
        }

        let touching_basket = ctx.world_state.touching_picnic_basket();
        if touching_basket && !self.at_basket && !self.controls_open && self.intro.is_none() {
            self.intro = Some(std::fs::read_to_string("assets/dialogs/end_text.txt").unwrap_or_default());
            self.ending = true;
        }
        self.at_basket = touching_basket;

        if self.controls_open || self.intro.is_some() {
            let (px, py) = player_center_px(ctx);
            self.camera.target = clamp_to_room(&self.camera, ctx.world_state.room(), Vector2::new(px, py));
            self.camera_velocity = Vector2::zero();
            if ctx.controller.jump_pressed {
                if self.controls_open {
                    self.controls_open = false;
                } else {
                    self.intro = None;
                    ctx.music.begin(ctx.world_state.season);
                    if std::mem::take(&mut self.ending) {
                        self.finish_open = true;
                        crate::storage::save_run(ctx.storage.as_ref(), ctx.world_state.run_record());
                    }
                }
            }
            ctx.controller.end_step();
            return ScreenCommand::None;
        }

        if ctx.controller.pause_pressed {
            self.pause = if self.pause.is_some() { None } else { Some((0, 0)) };
            self.pause_mouse = ctx.controller.mouse;
            self.volume_dragging = false;
            ctx.controller.end_step();
        }
        if let Some(selected) = self.pause {
            let command = self.update_pause(selected, ctx);
            let levels = ctx.sfx.levels();
            if !self.volume_dragging && levels != self.saved_volume {
                self.saved_volume = levels;
                let _ = ctx.storage.write("volume", &serde_json::to_string(&levels).unwrap_or_default());
            }
            return command;
        }

        if ctx.updating {
            ctx.world_state.update(dt, &mut ctx.controller);
        }
        ctx.world_state.ensure_render_cache(&ctx.textures);
        ctx.world_state.sfx.drain(..).for_each(|s| {
            match s {
                crate::audio::Sfx::Season => {
                    ctx.sfx.play(s);
                    ctx.music.set_season(ctx.world_state.season)
                },
                _ => ctx.sfx.play(s)
            }
        });
        self.ambient.update(dt, ctx.world_state.season);

        let ppw = pixels_per_world_unit();
        if let Some(pan) = ctx.world_state.pan() {
            let from = *self.pan_from.get_or_insert(self.camera.target);
            let end = clamp_to_room(&self.camera, Some(pan.room), (pan.player_end - pan.offset) * ppw) + pan.offset * ppw;
            self.pan_offset = pan.offset * ppw;
            self.camera.target = from + (end - from) * pan.eased();
            return ScreenCommand::None;
        }
        if self.pan_from.take().is_some() {
            self.origin += self.pan_offset;
        } else if self.room_id != ctx.world_state.room_id {
            self.origin = Vector2::zero();
        }
        if self.room_id != ctx.world_state.room_id {
            self.room_id.clone_from(&ctx.world_state.room_id);
        }

        let (px, py) = player_center_px(ctx);
        let wanted = clamp_to_room(&self.camera, ctx.world_state.room(), Vector2::new(px, py));
        let (tx, ty) = (wanted.x, wanted.y);
        if ctx.world_state.camera_snap {
            ctx.world_state.camera_snap = false;
            self.camera.target = Vector2::new(tx, ty);
            self.camera_velocity = Vector2::zero();
        }
        smooth_camera_to_target(&mut self.camera, &mut self.camera_velocity, tx, ty, dt, 0.12);
        self.camera.target = clamp_to_room(&self.camera, ctx.world_state.room(), self.camera.target);

        ScreenCommand::None
    }

    fn render(&mut self, rl: &mut RaylibHandle, thread: &RaylibThread, ctx: &Self::Context) {
        let sw = rl.get_screen_width() as f32;
        let sh = rl.get_screen_height() as f32;
        let ws = &ctx.world_state;
        if ws.death_frame().is_none() {
            ctx.death_frames.borrow_mut().clear();
        } else if ctx.death_frames.borrow().is_empty() {
            let player = &ws.player;
            let momentum = Vector2::new(player.velocity.x * player.facing_dir as f32, player.velocity.y);
            *ctx.death_frames.borrow_mut() = render_frames(rl, thread, player_sprite(player, &ctx.textures, ws.player_sleeping(), ws.season), momentum);
        }
        let death_frames = ctx.death_frames.borrow();
        let mut d = rl.begin_drawing(thread);
        d.clear_background(Color::new(12, 12, 18, 255));

        let ppw = pixels_per_world_unit();
        let pan = ws.pan();
        let mut views = Vec::new();
        if let Some(room) = ws.room() {
            views.push(RoomView { id: &ws.room_id, room, cache: ws.render_cache.as_ref(), origin: Vector2::zero(), current: true });
        }
        if let Some(p) = &pan {
            views.push(RoomView { id: p.room_id, room: p.room, cache: ws.pan_cache.as_ref(), origin: p.offset * ppw, current: false });
        }
        let backdrop = ws.room().map_or("", |r| &r.backdrop);
        let new_backdrop = pan.as_ref().filter(|p| p.room.backdrop != backdrop);
        let backdrop_fade = new_backdrop.map_or(0.0, |p| 1.0 - (2.0 * p.progress - 1.0).abs());
        let room_h_px = ws.room().map_or(0.0, |r| r.height as f32 * ppw);
        let rise = (ws.room_ground_offset() as f32 * ppw + room_h_px) - self.camera.target.y - self.camera.offset.y / self.camera.zoom;
        draw_backgrounds(
            &mut d,
            &ctx.textures,
            new_backdrop.filter(|p| p.progress > 0.5).map_or(backdrop, |p| &p.room.backdrop),
            sw,
            sh,
            self.camera.target.x + self.origin.x,
            rise,
            ws.season,
            ppw / texture_helpers::TILE_SIZE as f32 * self.camera.zoom,
        );
        let view = View {
            screen: Vector2::new(sw, sh),
            camera_target: self.camera.target + self.origin,
            zoom: self.camera.zoom,
            pixel_scale: ppw / texture_helpers::TILE_SIZE as f32 * self.camera.zoom,
        };

        {
            let mut d2 = d.begin_mode2D(self.camera);
            let mut bg_shader = ctx.render_state.background_shader.borrow_mut();
            for v in &views {
                let Some(cache) = v.cache else { continue };
                in_room(&mut d2, &self.camera, sw, sh, v.origin, |d2, visible| {
                    draw_layer(&mut d2.begin_shader_mode(&mut bg_shader), cache, &ctx.textures, TileLayer::Background, visible, Color::GRAY);
                    draw_lantern_glow(&mut d2.begin_blend_mode(BlendMode::BLEND_ADDITIVE), ctx, v);
                    draw_tv_glow(&mut d2.begin_blend_mode(BlendMode::BLEND_ADDITIVE), ctx, v);
                });
            }
        }

        let ambient = ws.room().is_none_or(|r| r.ambient);
        if ambient {
            self.ambient.draw(&mut d, &ctx.textures, &view, Layer::Behind, ws.season);
        }

        {
            let mut d2 = d.begin_mode2D(self.camera);
            let mut shader = ctx.render_state.player_shader.borrow_mut();
            let mut keep_clear = Vec::new();
            for v in &views {
                let (ox, oy) = ((v.origin.x / ppw).round() as i32, (v.origin.y / ppw).round() as i32);
                let (w, h) = (v.room.width, v.room.height);
                keep_clear.push((ox, oy, ox + w, oy + h));
                for e in v.room.entities.get(ws.season) {
                    let (Entity::Exit { trigger: Trigger::Edge, .. }, Some(edge)) = (e, exit_edge(w, h, e)) else { continue };
                    let (x, y, ew, eh) = e.rect();
                    let (rows, cols) = ((oy + h - y - eh, oy + h - y), (ox + x, ox + x + ew));
                    keep_clear.push(match edge {
                        Edge::Left => (ox - 1, rows.0, ox, rows.1),
                        Edge::Right => (ox + w, rows.0, ox + w + 1, rows.1),
                        Edge::Top => (cols.0, oy - 1, cols.1, oy),
                        Edge::Bottom => (cols.0, oy + h, cols.1, oy + h + 1),
                    });
                }
            }
            draw_fill(&mut d2, &ctx.textures, ws.season, VisibleRect::from_camera(&self.camera, sw, sh), &keep_clear);
            for effect in &ws.effects {
                effect.draw(&mut d2, ppw);
            }
            let visual = ws.player_visual();
            let player_at = ws.player.position_at(ws.alpha());
            let player_at = match &pan {
                Some(p) => player_at + (p.player_end - player_at) * p.eased(),
                None => player_at,
            } + visual.offset;
            let death_frame = ws
                .death_frame()
                .map(|i| &death_frames[i])
                .or_else(|| ws.respawn_frame().map(|i| &ctx.respawn_frames[ws.season as usize][i]));
            let draw_player = |d2: &mut RaylibMode2D<RaylibDrawHandle>, shader: &mut Shader| {
                render_player(
                    d2,
                    &ws.player,
                    player_at,
                    &ctx.textures,
                    shader,
                    &ctx.render_state.shader_locs,
                    death_frame,
                    ws.player_sleeping(),
                    ws.season,
                    ctx.debug_enabled,
                );
            };
            for v in &views {
                in_room(&mut d2, &self.camera, sw, sh, v.origin, |d2, _| draw_holes(d2, ctx, v, false));
            }
            if visual.behind_terrain {
                draw_player(&mut d2, &mut shader);
            }
            for v in &views {
                in_room(&mut d2, &self.camera, sw, sh, v.origin, |d2, visible| {
                    draw_entities(d2, ctx, v, false);
                    if v.current {
                        draw_clouds(d2, ctx);
                    }
                    let Some(cache) = v.cache else { return };
                    draw_layer(d2, cache, &ctx.textures, TileLayer::Decoration, visible, Color::WHITE);
                    draw_decorations(d2, ctx, v);
                    draw_layer(d2, cache, &ctx.textures, TileLayer::Midground, visible, Color::WHITE);
                });
            }
            for (i, c) in ws.following_carrots.iter().enumerate() {
                let bob = (ctx.world_state.player.time * 6.0 + i as f32 * 1.7).sin() * 0.12;
                let (px, py) = ((c.pos.x - 0.5) * ppw, (c.pos.y - 0.5 + bob) * ppw);
                draw_carrot_on_tile(&mut d2, &ctx.textures, px, py, ppw, 255);
            }
            for flock in &ws.flocks {
                flock.draw(&mut d2, &ctx.textures, ppw);
            }
            for smoke in &ws.smokes {
                smoke.draw(&mut d2, ppw);
            }
            for group in &ws.frog_groups {
                group.draw(&mut d2, &ctx.textures, ppw);
            }
            if visual.behind_terrain {
                for v in &views {
                    in_room(&mut d2, &self.camera, sw, sh, v.origin, |d2, _| draw_holes(d2, ctx, v, true));
                }
            }
            if !visual.behind_terrain {
                draw_player(&mut d2, &mut shader);
            }
            for v in &views {
                in_room(&mut d2, &self.camera, sw, sh, v.origin, |d2, _| draw_entities(d2, ctx, v, true));
            }
            for v in &views {
                let Some(cache) = v.cache else { continue };
                in_room(&mut d2, &self.camera, sw, sh, v.origin, |d2, visible| {
                    draw_layer(d2, cache, &ctx.textures, TileLayer::Foreground, visible, Color::WHITE);
                });
            }
        }

        if ambient {
            self.ambient.draw(&mut d, &ctx.textures, &view, Layer::Front, ws.season);
        }

        if let Some(point) = ws.death_marker() {
            let mut d2 = d.begin_mode2D(self.camera);
            let mark = &ctx.textures.effects.death_x;
            let px = ppw / PIXELS_PER_TILE as f32;
            let size = Vector2::new(mark.width as f32, mark.height as f32) * px;
            let at = (point * ppw - size / 2.0) / px;
            let at = Vector2::new(at.x.round(), at.y.round()) * px;
            d2.draw_texture_ex(mark, at, 0.0, px, Color::WHITE);
        }

        if let Some((_, on)) = ws.tv_prompt() {
            draw_prompt(&mut d, if on { "Press Space to turn off the TV" } else { "Press Space to turn on the TV" }, sw, sh, 80, 1.0);
        }

        if let Some(on) = ws.fridge_prompt() {
            draw_prompt(&mut d, if on { "Press Space to disable assist mode" } else { "Press Space to enable assist mode" }, sw, sh, 80, 1.0);
        }

        if let Some(runs) = &self.leaderboard {
            draw_leaderboard(&mut d, &ctx.textures, runs, sw, sh);
        }

        if let Some((hint, alpha)) = ws.hint() {
            draw_prompt(&mut d, hint, sw, sh, 140, alpha);
        }

        if ws.speed > 1 {
            let speed = format!("1/{}x", ws.speed);
            d.draw_text(&speed, 22, sh as i32 - 58, 32, Color::new(0, 0, 0, 120));
            d.draw_text(&speed, 20, sh as i32 - 60, 32, Color::WHITE);
        }

        if let Some((name, alpha)) = ws.room_banner() {
            let size = 40;
            let w = d.measure_text(name, size);
            let (x, y) = (sw as i32 / 2 - w / 2, 80);
            let a = (alpha * 255.0) as u8;
            d.draw_text(name, x + 3, y + 3, size, Color::new(0, 0, 0, a / 2));
            d.draw_text(name, x, y, size, Color::new(255, 255, 255, a));
        }

        let fade = ws.fade_alpha().max(backdrop_fade);
        if fade > 0.0 {
            d.draw_rectangle(0, 0, sw as i32, sh as i32, Color::new(0, 0, 0, (fade * 255.0) as u8));
        }
        let flash = ws.death_flash();
        if flash > 0.0 {
            d.draw_rectangle(0, 0, sw as i32, sh as i32, Color::new(200, 30, 30, (flash * 200.0) as u8));
        }

        if self.finish_open {
            draw_finish(&mut d, &ctx.textures, ws, sw, sh);
        } else if self.controls_open {
            draw_controls(&mut d, &ctx.textures, sw, sh);
        } else if let Some(intro) = &self.intro {
            draw_intro(&mut d, &ctx.textures, intro, sw, sh);
        }

        if let Some(selected) = self.pause.filter(|_| !self.controls_open) {
            draw_pause_menu(&mut d, &ctx.textures, ws, sw, sh, selected, ctx.sfx.volume());
        }

        if ctx.debug_enabled {
            let p = &ws.player;
            let (rx, ry) = ws.player_room_pos();
            d.draw_fps(10, 10);
            d.draw_text(
                &format!("Pos: ({:.2}, {:.2})   Vel: ({:.2}, {:.2})", p.position().x, p.position().y, p.velocity.x, p.velocity.y),
                10,
                35,
                20,
                Color::DARKGRAY,
            );
            d.draw_text(
                &format!(
                    "On Ground: {}   Sliding: {}   Room: {} ({:.1}, {:.1})",
                    p.on_ground, p.is_sliding, ws.room_id, rx, ry
                ),
                10,
                60,
                20,
                Color::DARKGRAY,
            );
        }
    }
}
