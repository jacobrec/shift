use crate::player::Player;
use crate::effects::death_anim::render_frames;
use crate::effects::{Layer, View};
use crate::physics::PIXELS_PER_TILE;
use crate::terrain::CLOUD_SPRITE_OFFSET_PX;
use level_format::CLOUD_TILES;
use crate::render::{RoomRenderCache, draw_fill, draw_cloud_px, draw_chair_px, draw_tv_px, draw_bounceshroom_px, draw_hideshroom_px, draw_iceshroom_px, draw_backgrounds, draw_carrot_on_tile, draw_bowtie_px, draw_jumpshroom_px, BACKGROUND_PARALLAX, draw_decoration_px, draw_door_px, draw_layer, VisibleRect};
use crate::{pixels_per_world_unit, GameContext, ShaderLocs};
use level_format::{exit_edge, Edge, Entity, Room, Season, TileLayer, Trigger};
use raylib::prelude::*;
use screen_manager::{Screen, ScreenCommand};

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

fn player_sprite<'a>(player: &Player, textures: &'a crate::TextureManager) -> &'a Texture2D {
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
    const SCRATCH_FRAME_LENGTH: f32 = 0.1;
    const SCRATCH_DELAY: f32 = 10.0;

    fn intro_loop_frame(frames: usize, loop_start: usize, time: f32, frame_length: f32) -> usize {
        let i = (time / frame_length) as usize;
        if i < loop_start || frames <= loop_start {
            i.min(frames - 1)
        } else {
            loop_start + (i - loop_start) % (frames - loop_start)
        }
    }

    let pt = &textures.player.bunny;
    if player.is_sliding {
        animate!(pt.sliding, SLIDING_FRAME_LENGTH)
    } else if player.on_ground {
        if player.is_walking() {
            animate!(pt.walk, WALK_FRAME_LENGTH)
        } else {
            let scratch_len = pt.scratch.len() as f32 * SCRATCH_FRAME_LENGTH;
            let scratch_t = player.idle_time % (SCRATCH_DELAY + scratch_len) - SCRATCH_DELAY;
            if scratch_t >= 0.0 {
                &pt.scratch[((scratch_t / SCRATCH_FRAME_LENGTH) as usize).min(pt.scratch.len() - 1)]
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
    debug_render: bool,
) {
    let rotation = 0.0;

    let pt = &textures.player.bunny;
    let texture = death_frame.unwrap_or_else(|| player_sprite(player, textures));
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
    let position = ws.player.render_position(ws.alpha());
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
            Entity::Tv { id, .. } => draw_tv_px(d, &ctx.textures, ws.tv_on(view.id, id), px, py, pw, ph, 255),
            Entity::Bowtie { .. } if !ws.has_bowtie => draw_bowtie_px(d, &ctx.textures, px, py, pw, 255),
            Entity::Exit { trigger: Trigger::Door, .. } => {
                draw_door_px(d, &ctx.textures, px, py, pw, ph, 255);
            }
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

fn draw_clouds(d: &mut impl RaylibDraw, ctx: &GameContext) {
    let per_px = pixels_per_world_unit() / PIXELS_PER_TILE as f32;
    let (ox, oy) = CLOUD_SPRITE_OFFSET_PX;
    let (w, h) = (CLOUD_TILES.0 as f32 * pixels_per_world_unit(), CLOUD_TILES.1 as f32 * pixels_per_world_unit());
    for solid in ctx.world_state.terrain.solids.iter().filter(|s| s.one_way) {
        let [x, y] = solid.body.rect.pos;
        draw_cloud_px(d, &ctx.textures, (x - ox) as f32 * per_px, (y - oy) as f32 * per_px, w, h, 255);
    }
}

fn draw_decorations(d: &mut impl RaylibDraw, ctx: &GameContext, view: &RoomView) {
    let ws = &ctx.world_state;
    let room = view.room;
    let ppw = pixels_per_world_unit();
    for e in room.entities.get(ws.season) {
        let Entity::Decoration { image, x, y, w, h, .. } = e else { continue };
        let (px, py) = (*x as f32 * ppw, (room.height - y - h) as f32 * ppw);
        draw_decoration_px(d, &ctx.textures, image, ws.season, px, py, *w as f32 * ppw, *h as f32 * ppw, 255);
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

impl Screen for GameScreen {
    type Context = GameContext;

    fn update(&mut self, dt: f32, ctx: &mut Self::Context) -> ScreenCommand<Self::Context> {
        self.camera.offset = Vector2::new(self.screen_width / 2.0, self.screen_height / 2.0);

        if ctx.updating {
            ctx.world_state.update(dt, &mut ctx.controller);
        }
        ctx.world_state.ensure_render_cache(&ctx.textures);
        ctx.world_state.sfx.drain(..).for_each(|s| ctx.sfx.play(s));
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
            let momentum = player.velocity * Vector2::new(player.facing_dir as f32, 1.0) * PIXELS_PER_TILE as f32;
            *ctx.death_frames.borrow_mut() = render_frames(rl, thread, player_sprite(player, &ctx.textures), momentum);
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
        let center_of = |v: &RoomView| v.origin + Vector2::new(v.room.width as f32, v.room.height as f32) * ppw / 2.0;
        let room_center = match (views.first(), views.get(1), &pan) {
            (Some(a), Some(b), Some(p)) => center_of(a) + (center_of(b) - center_of(a)) * p.eased(),
            (Some(a), ..) => center_of(a),
            _ => Vector2::zero(),
        };
        let from_center = self.camera.target - room_center;
        let room_h_px = ws.room().map_or(0.0, |r| r.height as f32 * ppw);
        let height_above_ground = (ws.room_ground_offset() as f32 * ppw + room_h_px) - self.camera.target.y;
        let rise = height_above_ground - self.camera.offset.y / self.camera.zoom;
        let max_rise = ws.world_height as f32 * ppw - sh / self.camera.zoom;
        let climb = if max_rise > 0.0 { (rise / max_rise).clamp(0.0, 1.0) } else { 0.0 };
        draw_backgrounds(
            &mut d,
            &ctx.textures,
            sw,
            sh,
            from_center.x,
            climb,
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
                let parallax_shift = (self.camera.target - center_of(v)) * (1.0 - BACKGROUND_PARALLAX);
                let parallax_shift = Vector2::new((parallax_shift.x * self.camera.zoom).round(), (parallax_shift.y * self.camera.zoom).round()) / self.camera.zoom;
                in_room(&mut d2, &self.camera, sw, sh, v.origin + parallax_shift, |d2, visible| {
                    let mut d_bg = d2.begin_shader_mode(&mut bg_shader);
                    draw_layer(&mut d_bg, cache, &ctx.textures, TileLayer::Background, visible, Color::WHITE);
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
            for v in &views {
                in_room(&mut d2, &self.camera, sw, sh, v.origin, |d2, visible| {
                    draw_entities(d2, ctx, v, false);
                    if v.current {
                        draw_clouds(d2, ctx);
                    }
                    let Some(cache) = v.cache else { return };
                    draw_layer(d2, cache, &ctx.textures, TileLayer::Midground, visible, Color::WHITE);
                    draw_layer(d2, cache, &ctx.textures, TileLayer::Decoration, visible, Color::WHITE);
                    draw_decorations(d2, ctx, v);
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
            let player_at = ws.player.render_position(ws.alpha());
            let player_at = match &pan {
                Some(p) => player_at + (p.player_end - player_at) * p.eased(),
                None => player_at,
            };
            render_player(
                &mut d2,
                &ws.player,
                player_at,
                &ctx.textures,
                &mut shader,
                &ctx.render_state.shader_locs,
                ws.death_frame().map(|i| &death_frames[i]).or_else(|| ws.respawn_frame().map(|i| &ctx.respawn_frames[i])),
                ctx.debug_enabled,
            );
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

        if ws.run_started {
            draw_hud(&mut d, &ctx.textures, ws, sw as i32);
        }

        if let Some((_, on)) = ws.tv_prompt() {
            let prompt = if on { "Press Space to turn off the TV" } else { "Press Space to turn on the TV" };
            let x = (sw as i32 - d.measure_text(prompt, 32)) / 2;
            let y = sh as i32 - 80;
            d.draw_text(prompt, x + 2, y + 2, 32, Color::new(0, 0, 0, 120));
            d.draw_text(prompt, x, y, 32, Color::WHITE);
        }

        if let Some(on) = ws.fridge_prompt() {
            let prompt = if on { "Press Space to disable assist mode" } else { "Press Space to enable assist mode" };
            let x = (sw as i32 - d.measure_text(prompt, 32)) / 2;
            let y = sh as i32 - 80;
            d.draw_text(prompt, x + 2, y + 2, 32, Color::new(0, 0, 0, 120));
            d.draw_text(prompt, x, y, 32, Color::WHITE);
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

        let fade = ws.fade_alpha();
        if fade > 0.0 {
            d.draw_rectangle(0, 0, sw as i32, sh as i32, Color::new(0, 0, 0, (fade * 255.0) as u8));
        }
        let flash = ws.death_flash();
        if flash > 0.0 {
            d.draw_rectangle(0, 0, sw as i32, sh as i32, Color::new(200, 30, 30, (flash * 200.0) as u8));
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
