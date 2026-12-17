use crate::controller::Controller;
use crate::player::{spawn, Player, TileSpace};
use crate::render::RoomRenderCache;
use crate::terrain::{Surface, Terrain, PIXELS_PER_TILE};
use platformer::{Collision, Event, IRect, Input, Jump, Vec2, STEP};
use crate::{format_issue, load_tile_overrides, tileset_infos, TextureManager};
use level_format::{
    along_edge_len, arrival_rect, exit_edge, load_level, validate_level, Edge, Entity, LevelData,
    Overrides, Room, Season, TilesetInfo, Trigger,
};
use raylib::prelude::Vector2;
use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;

pub const DEFAULT_LEVEL_DIR: &str = "assets/levels/demo";

const FADE_OUT_TIME: f32 = 0.15;
const FADE_IN_TIME: f32 = 0.3;
const PAN_TIME: f32 = 0.6;
const DOOR_IN_TIME: f32 = 0.5;
const DOOR_OUT_TIME: f32 = 0.45;
const DOOR_HOP: f32 = 0.3;
const DOOR_CLEARANCE: f32 = 1.75;
const ARRIVE_WALK_DISTANCE: f32 = 1.5;
const ARRIVE_MAX_TIME: f32 = 0.5;
const MAX_FRAME_TIME: f32 = 0.25;
const LAND_SOUND_MIN_SPEED: f32 = 8.0;
const ARRIVE_RISE_SPEED: f32 = 88.0;
const DEATH_FLASH_TIME: f32 = 0.4;
const HINT_TIME: f32 = 6.0;
const HINT_FADE_TIME: f32 = 1.0;
const DEATH_TIME: f32 = 1.0;
const RESPAWN_TIME: f32 = 0.5;
const JUMPSHROOM_REGROW_TIME: f32 = 5.0;
const CARROT_FOLLOW_GAP: f32 = 1.3;
const CARROT_FOLLOW_RATE: f32 = 12.0;
const BOUNCE_SPEED: f32 = 240.0;
const BOUNCE_VERTICAL_SPEED: f32 = 336.0;
const BOUNCE_COOLDOWN: f32 = 0.15;
const BED_RESTITUTION: f32 = 0.65;
const BED_MIN_IMPACT: f32 = 80.0;
const BED_MAX_BOUNCE_SPEED: f32 = 130.0;
const BED_SLEEP_DELAY: f32 = 2.0;
const IDLE_SLEEP_DELAY: f32 = 60.0;
const WALL_BURST_PARTICLES: usize = 10;
const ICE_WALL_BURST_PARTICLES: usize = 4;
const WALL_BURST_SPREAD: f32 = 0.5;
const WALL_BURST_REACH: f32 = 1.5;
const WALL_BURST_LIFETIME: f32 = 0.3;
const BOUNCE_ANIM_TIME: f32 = 0.3;
const BOUNCE_FRAMES: usize = 4;
const HIDE_ANIM_TIME: f32 = 0.4;
const HIDE_TIME: f32 = 3.0;
const BOUNCE_PUFF_SCALE: f32 = 1.8;
const BOUNCE_PUFF_PARTICLES: usize = 40;
const BOUNCE_PUFF_DROP: f32 = 0.3;
const BOUNCE_PUFF_LIFETIME: f32 = 0.5;
const ROOM_BANNER_TIME: f32 = 2.5;
const ROOM_BANNER_FADE_IN: f32 = 0.2;
const ROOM_BANNER_FADE_OUT: f32 = 0.6;
const EDGE_EPS: f32 = 0.05;

#[derive(Debug, Clone)]
pub struct StartOptions {
    pub level_dir: PathBuf,
    pub room: Option<String>,
    pub season: Option<Season>,
    pub at: Option<(f32, f32)>,
    pub assist: bool,
    pub help: bool,
}

pub const USAGE: &str =
    "usage: [--level <dir>] [--room <id>] [--season summer|winter] [--at x,y] [--assist true|false] [--help]";

impl Default for StartOptions {
    fn default() -> Self {
        StartOptions {
            level_dir: PathBuf::from(DEFAULT_LEVEL_DIR),
            room: None,
            season: None,
            at: None,
            assist: false,
            help: false,
        }
    }
}

impl StartOptions {
    pub fn from_args(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut opts = StartOptions::default();
        let mut it = args.into_iter();
        while let Some(arg) = it.next() {
            let (flag, inline) = match arg.split_once('=') {
                Some((flag, v)) => (flag.to_owned(), Some(v.to_owned())),
                None => (arg, None),
            };
            let mut value = |name: &str| inline.clone().or_else(|| it.next()).ok_or_else(|| format!("{name} needs a value"));
            match flag.as_str() {
                "--level" => opts.level_dir = PathBuf::from(value("--level")?),
                "--room" => opts.room = Some(value("--room")?),
                "--season" => {
                    opts.season = Some(match value("--season")?.to_lowercase().as_str() {
                        "summer" => Season::Summer,
                        "winter" => Season::Winter,
                        other => return Err(format!("--season must be summer or winter, got \"{other}\"")),
                    })
                }
                "--at" => {
                    let v = value("--at")?;
                    let parsed = v.split_once(',').and_then(|(x, y)| {
                        Some((x.trim().parse::<f32>().ok()?, y.trim().parse::<f32>().ok()?))
                    });
                    opts.at = Some(parsed.ok_or_else(|| format!("--at expects x,y, got \"{v}\""))?);
                }
                "--assist" => {
                    opts.assist = value("--assist")?.parse().map_err(|_| "--assist must be true or false".to_owned())?
                }
                "--help" | "-h" => opts.help = true,
                other => return Err(format!("unknown argument \"{other}\"")),
            }
        }
        Ok(opts)
    }

    pub fn from_env() -> Result<Self, String> {
        Self::from_args(std::env::args().skip(1))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Checkpoint {
    pub room: String,
    pub x: f32,
    pub y: f32,
    pub season: Season,
}

#[derive(Debug, Clone)]
struct PendingArrival {
    room: String,
    x: f32,
    y: f32,
    check_x: f32,
    check_y: f32,
    arrive_edge: Option<Edge>,
    arrive_hole: Option<Vector2>,
    pan: Option<Vector2>,
}

#[derive(Debug, Clone, Copy)]
enum Life {
    Alive,
    Dying(f32),
    Respawning(f32),
}

#[derive(Debug, Clone)]
enum Transition {
    None,
    Leaving { t: f32, pending: PendingArrival, door: Option<Vector2> },
    Arriving { t: f32, edge: Option<Edge>, start: Vector2, door: Option<Vector2> },
}

#[derive(Clone, Copy, Debug)]
pub struct PlayerVisual {
    pub offset: Vector2,
    pub behind_terrain: bool,
}

impl Default for PlayerVisual {
    fn default() -> Self {
        PlayerVisual { offset: Vector2::zero(), behind_terrain: false }
    }
}

pub struct Pan<'a> {
    pub progress: f32,
    pub offset: Vector2,
    pub room: &'a Room,
    pub room_id: &'a str,
    pub player_end: Vector2,
}

impl Pan<'_> {
    pub fn eased(&self) -> f32 {
        self.progress * self.progress * (3.0 - 2.0 * self.progress)
    }
}

#[derive(Clone, Debug)]
pub struct FollowingCarrot {
    pub room: String,
    pub id: String,
    pub pos: Vector2,
}

pub struct WorldState {
    pub player: Player,
    pub terrain: Terrain,

    pub level: LevelData,
    pub overrides: Overrides,
    pub tilesets: Vec<TilesetInfo>,
    pub room_id: String,
    pub season: Season,
    pub checkpoint: Checkpoint,
    pub collected_carrots: BTreeSet<(String, String)>,
    tvs_on: BTreeSet<(String, String)>,
    pub deaths: u32,
    pub assist: bool,
    pub assist_used: bool,
    pub jumps: u32,
    pub season_changes: u32,
    pub speed: u32,
    pub assist_checkpoint: Option<Checkpoint>,
    pub play_time: f32,
    pub run_started: bool,
    pub has_bowtie: bool,
    pub has_double_jump: bool,
    jumpshroom_timers: std::collections::BTreeMap<(String, String), f32>,

    pub render_cache: Option<RoomRenderCache>,
    pub pan_cache: Option<RoomRenderCache>,
    pub render_dirty: bool,
    pub camera_snap: bool,
    pub room_banner: Option<(String, f32)>,
    hint: Option<(&'static str, f32)>,
    asleep: bool,
    pub ground_offsets: std::collections::BTreeMap<String, i32>,
    pub world_height: i32,
    pub following_carrots: Vec<FollowingCarrot>,
    pub effects: Vec<Box<dyn crate::effects::Effect>>,
    pub sfx: Vec<crate::audio::Sfx>,
    pub flocks: Vec<crate::effects::BirdFlock>,
    pub frog_groups: Vec<crate::effects::FrogGroup>,
    pub smokes: Vec<crate::effects::Smoke>,
    bounce_cooldown: f32,
    bounce_anim: Option<(String, f32)>,
    hideshroom_timers: std::collections::BTreeMap<(String, String), f32>,

    accumulator: f32,
    transition: Transition,
    flash: f32,
    life: Life,
    death_point: Vector2,
    warned: HashSet<String>,
}

fn frame_at(t: f32, total: f32) -> usize {
    let last = crate::effects::death_anim::FRAMES - 1;
    ((t / total * last as f32) as usize).min(last)
}

fn rects_overlap(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

fn overlap_len(a0: f32, a1: f32, b0: f32, b1: f32) -> f32 {
    a1.min(b1) - a0.max(b0)
}

fn hole_center(room_height: i32, exit: &Entity) -> Vector2 {
    let (x, y, w, h) = exit.rect();
    Vector2::new(
        x as f32 + w as f32 / 2.0,
        (room_height - y - h) as f32 + h as f32 / 2.0,
    )
}

impl WorldState {
    pub fn new(opts: &StartOptions) -> Result<Self, String> {
        let overrides = load_tile_overrides()?;
        let tilesets = tileset_infos();

        let loaded = load_level(&opts.level_dir);
        if !opts.level_dir.join("level.ron").exists() {
            return Err(format!("no level.ron in {}", opts.level_dir.display()));
        }
        for (path, err) in &loaded.errors {
            eprintln!("[load error] {}: {err}", path.display());
        }
        let data = loaded.data;
        for issue in validate_level(&data, &tilesets, &overrides) {
            eprintln!("{}", format_issue(&issue));
        }

        let season = opts.season.unwrap_or(data.level.start_season);
        let room_id = opts.room.clone().unwrap_or_else(|| data.level.start_room.clone());
        let Some(room) = data.rooms.get(&room_id) else {
            return Err(format!(
                "start room \"{room_id}\" does not exist in {} (rooms: {:?})",
                opts.level_dir.display(),
                data.rooms.keys().collect::<Vec<_>>()
            ));
        };
        let (x, y) = match opts.at {
            Some(p) => p,
            None => {
                let wanted = if opts.room.is_none() { Some(data.level.start_spawn.as_str()) } else { None };
                let spawn = [season, season.other()].iter().find_map(|s| {
                    room.entities.get(*s).iter().find_map(|e| match e {
                        Entity::Spawn { id, x, y } if wanted.is_none_or(|w| w == id) => {
                            Some((*x as f32, *y as f32))
                        }
                        _ => None,
                    })
                });
                let door = || {
                    let exit = room.entities.get(season).iter().find(|e| e.is_exit())?;
                    let (x, y, _, _) = arrival_rect(room.width, room.height, exit);
                    Some((x as f32, y as f32))
                };
                spawn.or_else(door).ok_or_else(|| {
                    format!(
                        "room \"{room_id}\" has no Spawn or Exit entity{}; pass --at x,y",
                        wanted.map(|w| format!(" named \"{w}\"")).unwrap_or_default()
                    )
                })?
            }
        };

        let room_start = data.level.start_room.clone();
        let mut world = WorldState {
            player: spawn(0.0, 0.0),
            terrain: Terrain::empty(0, 0),
            level: data,
            overrides,
            tilesets,
            room_id: room_id.clone(),
            season,
            checkpoint: Checkpoint { room: room_id.clone(), x, y, season },
            collected_carrots: BTreeSet::new(),
            tvs_on: BTreeSet::new(),
            deaths: 0,
            assist: opts.assist,
            assist_used: opts.assist,
            jumps: 0,
            season_changes: 0,
            speed: 1,
            assist_checkpoint: None,
            life: Life::Alive,
            death_point: Vector2::zero(),
            play_time: 0.0,
            run_started: false,
            has_bowtie: opts.room.as_ref().is_some_and(|r| *r != room_start),
            has_double_jump: false,
            jumpshroom_timers: std::collections::BTreeMap::new(),
            render_cache: None,
            pan_cache: None,
            render_dirty: true,
            camera_snap: true,
            room_banner: None,
            hint: None,
            asleep: false,
            ground_offsets: std::collections::BTreeMap::new(),
            world_height: 0,
            following_carrots: Vec::new(),
            effects: Vec::new(),
            sfx: Vec::new(),
            flocks: Vec::new(),
            frog_groups: Vec::new(),
            smokes: Vec::new(),
            bounce_cooldown: 0.0,
            bounce_anim: None,
            hideshroom_timers: std::collections::BTreeMap::new(),
            accumulator: 0.0,
            transition: Transition::None,
            flash: 0.0,
            warned: HashSet::new(),
        };
        world.enter_room(&room_id, x, y);
        world.show_room_banner();
        Ok(world)
    }

    pub fn room(&self) -> Option<&Room> {
        self.level.rooms.get(&self.room_id)
    }

    pub fn player_room_pos(&self) -> (f32, f32) {
        let h = self.room().map_or(self.terrain.height(), |r| r.height) as f32;
        let p = &self.player;
        (p.position().x, h - p.position().y - p.size().y)
    }

    pub fn room_ground_offset(&self) -> i32 {
        self.ground_offsets.get(&self.room_id).copied().unwrap_or(0)
    }

    pub fn chair_occupied(&self, e: &Entity) -> bool {
        let (Entity::Chair { x, y, .. }, Some(room)) = (e, self.room()) else { return false };
        let seat = crate::terrain::chair_platform(room.height, *x, *y);
        let body = self.player.rect();
        self.player.on_ground && seat.overlaps(body.shifted(1, 1)) && !seat.overlaps(body)
    }

    pub fn picnic_basket_frame(&self) -> usize {
        let (collected, total) = (self.collected_carrots.len(), self.total_carrots() as usize);
        match collected {
            0 => 0,
            c if c >= total => 6,
            c => 1 + c * 5 / total,
        }
    }

    pub fn touching_picnic_basket(&self) -> bool {
        let p = self.player.tile_rect();
        !self.in_transition()
            && self.entities().iter().any(|e| {
                let (x, y, w, h) = self.entity_game_rect(e);
                matches!(e, Entity::PicnicBasket { .. }) && rects_overlap(p, (x, y, w, h))
            })
    }

    pub fn watching_tv(&self) -> bool {
        let entities = self.entities();
        entities.iter().any(|e| matches!(e, Entity::Tv { id, .. } if self.tv_on(&self.room_id, id))) && entities.iter().any(|e| self.chair_occupied(e))
    }

    pub fn on_snow_without_bowtie(&self) -> bool {
        self.room_id == self.level.level.start_room
            && !self.has_bowtie
            && self.player.on_ground
            && self.terrain.soft_ground_under(self.player.rect())
    }

    pub fn on_bed(&self) -> bool {
        let Some(room) = self.room() else { return false };
        let body = self.player.rect();
        let below = body.shifted(1, 1);
        self.player.on_ground
            && self.entities().iter().any(|e| match e {
                Entity::Bed { x, y, .. } => {
                    let plat = crate::terrain::bed_platform(room.height, *x, *y);
                    plat.overlaps(below) && !plat.overlaps(body)
                }
                _ => false,
            })
    }

    pub fn player_sleeping(&self) -> bool {
        self.player.velocity == Vec2::ZERO
            && (self.player.idle_time >= IDLE_SLEEP_DELAY || self.on_bed() && (self.asleep || self.player.idle_time >= BED_SLEEP_DELAY))
    }

    pub fn tv_on(&self, room: &str, id: &str) -> bool {
        self.tvs_on.contains(&(room.to_owned(), id.to_owned()))
    }

    pub fn tv_prompt(&self) -> Option<(&str, bool)> {
        if self.in_transition() {
            return None;
        }
        let p = self.player.tile_rect();
        self.entities().iter().find_map(|e| match e {
            Entity::Tv { id, .. } => {
                let (x, y, w, h) = self.entity_game_rect(e);
                rects_overlap(p, (x - 1.0, y - 1.0, w + 2.0, h + 2.0)).then(|| (id.as_str(), self.tv_on(&self.room_id, id)))
            }
            _ => None,
        })
    }

    pub fn fridge_prompt(&self) -> Option<bool> {
        if self.in_transition() {
            return None;
        }
        let p = self.player.tile_rect();
        let near = self.entities().iter().any(|e| {
            let fridge = matches!(e, Entity::Decoration { image, .. } if image.ends_with("/fridge"));
            let (x, y, w, h) = self.entity_game_rect(e);
            fridge && rects_overlap(p, (x - 1.0, y - 1.0, w + 2.0, h + 2.0))
        });
        near.then_some(self.assist)
    }

    fn toggle_assist(&mut self) {
        self.assist = !self.assist;
        self.assist_used |= self.assist;
        self.speed = 1;
        self.assist_checkpoint = None;
        self.sfx.push(crate::audio::Sfx::Pickup);
    }

    fn place_assist_checkpoint(&mut self) {
        let (x, y) = self.player_room_pos();
        self.assist_checkpoint = Some(Checkpoint { room: self.room_id.clone(), x, y, season: self.season });
        self.sfx.push(crate::audio::Sfx::Pickup);
    }

    pub fn entities(&self) -> &[Entity] {
        self.room().map_or(&[], |r| r.entities.get(self.season).as_slice())
    }

    pub fn sprinklesed(&self, room: &str, id: &str) -> bool {
        self.collected_carrots.contains(&(room.to_owned(), id.to_owned()))
    }

    pub fn jumpshroom_taken(&self, room: &str, id: &str) -> bool {
        self.jumpshroom_timers.contains_key(&(room.to_owned(), id.to_owned()))
    }

    pub fn total_carrots(&self) -> u32 {
        let carrots = self.level.rooms.iter().flat_map(|(room, r)| {
            Season::ALL.into_iter().flat_map(move |s| {
                r.entities.get(s).iter().filter_map(move |e| match e {
                    Entity::Carrot { id, .. } => Some((room, id)),
                    _ => None,
                })
            })
        });
        carrots.collect::<BTreeSet<_>>().len() as u32
    }

    pub fn run_record(&self) -> crate::finish::RunRecord {
        crate::finish::RunRecord {
            date: chrono::Utc::now(),
            deaths: self.deaths,
            seconds: self.play_time,
            carrots: self.collected_carrots.len() as u32,
            total_carrots: self.total_carrots(),
            assist_used: self.assist_used,
            season_changes: self.season_changes,
            jumps: self.jumps,
            ratings: self.ratings(),
        }
    }

    pub fn ratings(&self) -> crate::finish::Ratings {
        crate::finish::rate(self.deaths, self.play_time, self.collected_carrots.len() as u32, self.total_carrots())
    }

    pub fn carrot_taken(&self, room: &str, id: &str) -> bool {
        self.sprinklesed(room, id) || self.following_carrots.iter().any(|c| c.room == room && c.id == id)
    }

    pub fn spawn_effect(&mut self, effect: impl crate::effects::Effect + 'static) {
        self.effects.push(Box::new(effect));
    }

    pub fn reset_carrots(&mut self) {
        self.collected_carrots.clear();
        self.following_carrots.clear();
    }

    pub fn alpha(&self) -> f32 {
        self.accumulator / STEP
    }

    fn update_following_carrots(&mut self, dt: f32) {
        if self.following_carrots.is_empty() {
            return;
        }
        let p = &self.player;
        if p.on_ground && self.terrain.firm(p.rect().shifted(1, 1)) {
            let collected: Vec<FollowingCarrot> = self.following_carrots.drain(..).collect();
            self.sfx.push(crate::audio::Sfx::Pickup);
            for c in collected {
                self.spawn_effect(crate::effects::Sprinkles::new(c.pos, &crate::effects::CARROT_PALETTE));
                self.collected_carrots.insert((c.room, c.id));
            }
            return;
        }
        let mut leader = self.player.center();
        for c in &mut self.following_carrots {
            let delta = leader - c.pos;
            let dist = delta.length();
            if dist > CARROT_FOLLOW_GAP {
                c.pos += delta.normalized() * (dist - CARROT_FOLLOW_GAP) * (CARROT_FOLLOW_RATE * dt).min(1.0);
            }
            leader = c.pos;
        }
    }

    fn show_hint(&mut self, text: &'static str) {
        self.hint = Some((text, HINT_TIME));
        self.sfx.push(crate::audio::Sfx::Pickup);
    }

    pub fn hint(&self) -> Option<(&str, f32)> {
        self.hint.map(|(text, left)| (text, (left / HINT_FADE_TIME).min(1.0)))
    }

    fn show_room_banner(&mut self) {
        let name = self.room().map(|r| r.name.trim().to_owned()).filter(|n| !n.is_empty());
        self.room_banner = name.map(|n| (n, ROOM_BANNER_TIME));
    }

    pub fn room_banner(&self) -> Option<(&str, f32)> {
        let (name, left) = self.room_banner.as_ref()?;
        let elapsed = ROOM_BANNER_TIME - left;
        let alpha = (elapsed / ROOM_BANNER_FADE_IN).min(1.0) * (left / ROOM_BANNER_FADE_OUT).min(1.0);
        Some((name.as_str(), alpha.clamp(0.0, 1.0)))
    }

    pub fn fade_alpha(&self) -> f32 {
        match &self.transition {
            Transition::None => 0.0,
            Transition::Leaving { pending, .. } if pending.pan.is_some() => 0.0,
            Transition::Leaving { door: Some(_), .. } => 0.0,
            Transition::Leaving { t, .. } => (t / FADE_OUT_TIME).clamp(0.0, 1.0),
            Transition::Arriving { edge: Some(_), .. } => 0.0,
            Transition::Arriving { door: Some(_), .. } => 0.0,
            Transition::Arriving { t, .. } => (1.0 - t / FADE_IN_TIME).clamp(0.0, 1.0),
        }
    }

    pub fn death_flash(&self) -> f32 {
        (self.flash / DEATH_FLASH_TIME).clamp(0.0, 1.0)
    }

    pub fn in_transition(&self) -> bool {
        !matches!(self.transition, Transition::None)
    }

    pub fn player_visual(&self) -> PlayerVisual {
        let center = self.player.center();
        let hole_visual = |hole: Vector2, progress: f32, entering: bool| {
            let x = hole.x - center.x;
            let depth = (hole.y - center.y) + DOOR_CLEARANCE;
            let (eased, hop) = if entering {
                let eased = progress * progress * (3.0 - 2.0 * progress);
                (eased, (progress * std::f32::consts::PI).sin() * DOOR_HOP * (1.0 - progress))
            } else {
                let eased = 1.0 - (1.0 - progress).powi(3);
                (eased, (progress * std::f32::consts::PI).sin() * DOOR_HOP * progress)
            };
            let t = if entering { eased } else { 1.0 - eased };
            PlayerVisual {
                offset: Vector2::new(x * t, depth * t - hop),
                behind_terrain: true,
            }
        };
        match &self.transition {
            Transition::Leaving { t, door: Some(hole), .. } => {
                hole_visual(*hole, (t / DOOR_IN_TIME).clamp(0.0, 1.0), true)
            }
            Transition::Arriving { t, door: Some(hole), .. } => {
                hole_visual(*hole, (t / DOOR_OUT_TIME).clamp(0.0, 1.0), false)
            }
            _ => PlayerVisual::default(),
        }
    }

    pub fn reload_current_room(&mut self) {
        let old = std::mem::replace(&mut self.terrain, Terrain::empty(0, 0));
        self.rebuild_terrain();
        self.terrain.keep_clouds_of(old);
        self.render_dirty = true;
        if self.player_overlaps_solid() {
            self.die(self.player.center());
        }
    }

    pub fn enter_room(&mut self, id: &str, x: f32, y: f32) -> bool {
        let Some(room) = self.level.rooms.get(id) else { return false };
        let h = room.height as f32;
        let changed = self.room_id != id;
        self.room_id = id.to_owned();
        self.transition = Transition::None;
        self.effects.clear();
        self.hideshroom_timers.clear();
        self.rebuild_terrain();
        self.render_dirty = true;
        self.camera_snap = true;
        self.player = spawn(x, h - y - 2.0);
        self.asleep = id == self.level.level.start_room;
        let center = self.player.center();
        for c in &mut self.following_carrots {
            c.pos = center;
        }
        if changed {
            self.show_room_banner();
        }
        true
    }

    pub fn set_season(&mut self, season: Season) {
        if self.season != season {
            self.season = season;
            self.season_changes += 1;
            let flocks = std::mem::take(&mut self.flocks);
            let frog_groups = std::mem::take(&mut self.frog_groups);
            self.reload_current_room();
            self.flocks = flocks;
            self.frog_groups = frog_groups;
            self.sfx.push(crate::audio::Sfx::Season);
        }
    }

    pub fn shift_season(&mut self) {
        self.set_season(self.season.other());
    }

    pub fn pan(&self) -> Option<Pan<'_>> {
        let Transition::Leaving { t, pending, .. } = &self.transition else { return None };
        let offset = pending.pan?;
        let room = self.level.rooms.get(&pending.room)?;
        let end = Vector2::new(pending.x, room.height as f32 - pending.y - 2.0) + offset;
        Some(Pan { progress: (t / PAN_TIME).clamp(0.0, 1.0), offset, room, room_id: &pending.room, player_end: end })
    }

    pub fn ensure_render_cache(&mut self, textures: &TextureManager) {
        if self.pan_cache.is_none() {
            if let Some(Pan { room, .. }) = self.pan() {
                self.pan_cache = Some(RoomRenderCache::build(room, self.season, textures, &self.overrides));
            }
        }
        if !self.render_dirty && self.render_cache.is_some() {
            return;
        }
        self.render_cache = self
            .level
            .rooms
            .get(&self.room_id)
            .map(|room| RoomRenderCache::build(room, self.season, textures, &self.overrides));
        self.render_dirty = false;
    }

    fn rebuild_terrain(&mut self) {
        self.ground_offsets = level_format::ground_offsets(&self.level.rooms);
        self.world_height = self.level.rooms.iter().map(|(id, r)| self.ground_offsets.get(id).copied().unwrap_or(0) + r.height).max().unwrap_or(0);
        self.terrain = match self.level.rooms.get(&self.room_id) {
            Some(room) => Terrain::from_room(room, self.season, &self.overrides),
            None => Terrain::empty(0, 0),
        };
        self.flocks = match self.level.rooms.get(&self.room_id) {
            Some(room) => room
                .entities
                .get(self.season)
                .iter()
                .filter_map(|e| match e {
                    Entity::Birds { x, y, .. } => Some(crate::effects::BirdFlock::new(
                        Vector2::new(*x as f32 + 0.5, (room.height - y) as f32),
                        &self.terrain,
                    )),
                    _ => None,
                })
                .collect(),
            None => Vec::new(),
        };
        self.smokes = match self.level.rooms.get(&self.room_id) {
            Some(room) => room
                .entities
                .get(self.season)
                .iter()
                .filter_map(|e| match e {
                    Entity::Smoke { x, y, .. } => Some(crate::effects::Smoke::new(Vector2::new(*x as f32 + 0.5, (room.height - y) as f32 - 0.5))),
                    _ => None,
                })
                .collect(),
            None => Vec::new(),
        };
        self.frog_groups = match self.level.rooms.get(&self.room_id) {
            Some(room) => room
                .entities
                .get(self.season)
                .iter()
                .filter_map(|e| match e {
                    Entity::Frogs { x, y, .. } => Some(crate::effects::FrogGroup::new(
                        Vector2::new(*x as f32 + 0.5, (room.height - y) as f32),
                        &self.terrain,
                    )),
                    _ => None,
                })
                .collect(),
            None => Vec::new(),
        };
    }

    fn player_overlaps_solid(&self) -> bool {
        self.terrain.blocked(self.player.rect())
    }

    fn spike_contact(&self) -> Option<Vector2> {
        let rect = self.player.rect();
        let hurt = IRect::new(rect.pos[0] + 2, rect.pos[1] + 2, rect.size[0] - 4, rect.size[1] - 8);
        hurt.tiles(PIXELS_PER_TILE).find(|&(x, y)| self.terrain.spike_at(x, y)).map(|(x, y)| Vector2::new(x as f32 + 0.5, y as f32 + 0.5))
    }

    fn entity_game_rect(&self, e: &Entity) -> (f32, f32, f32, f32) {
        let (x, y, w, h) = e.rect();
        let rh = self.room().map_or(0, |r| r.height);
        (x as f32, (rh - y - h) as f32, w as f32, h as f32)
    }

    pub fn return_to_start(&mut self) {
        let level = &self.level.level;
        let (room, season, spawn) = (level.start_room.clone(), level.start_season, level.start_spawn.clone());
        let at = self.level.rooms.get(&room).and_then(|r| {
            r.entities.get(season).iter().find_map(|e| match e {
                Entity::Spawn { id, x, y } if *id == spawn => Some((*x as f32, *y as f32)),
                _ => None,
            })
        });
        let Some((x, y)) = at else { return };
        self.checkpoint = Checkpoint { room, x, y, season };
        self.assist_checkpoint = None;
        self.following_carrots.clear();
        self.collected_carrots.clear();
        self.deaths = 0;
        self.jumps = 0;
        self.season_changes = 0;
        self.assist_used = self.assist;
        self.play_time = 0.0;
        self.run_started = false;
        self.has_bowtie = false;
        self.has_double_jump = false;
        self.hint = None;
        self.respawn();
    }

    pub fn death_marker(&self) -> Option<Vector2> {
        self.death_frame().map(|_| self.death_point)
    }

    pub fn death_frame(&self) -> Option<usize> {
        let Life::Dying(t) = self.life else { return None };
        Some(frame_at(t, DEATH_TIME))
    }

    pub fn respawn_frame(&self) -> Option<usize> {
        let Life::Respawning(t) = self.life else { return None };
        Some(crate::effects::death_anim::FRAMES - 1 - frame_at(t, RESPAWN_TIME))
    }

    pub fn die(&mut self, point: Vector2) {
        if !matches!(self.life, Life::Alive) {
            return;
        }
        self.deaths += 1;
        self.sfx.push(crate::audio::Sfx::Hurt);
        self.following_carrots.clear();
        self.life = Life::Dying(0.0);
        self.death_point = point;
        self.flash = DEATH_FLASH_TIME;
    }

    fn respawn(&mut self) {
        self.life = Life::Respawning(0.0);
        let mut cp = self.assist_checkpoint.clone().unwrap_or_else(|| self.checkpoint.clone());
        if !self.level.rooms.contains_key(&cp.room) {
            let start = self.level.level.start_room.clone();
            let room = if self.level.rooms.contains_key(&start) {
                start
            } else if let Some(first) = self.level.rooms.keys().next() {
                first.clone()
            } else {
                return;
            };
            let spawn = self.level.rooms[&room].entities.get(cp.season).iter().find_map(|e| match e {
                Entity::Spawn { x, y, .. } => Some((*x as f32, *y as f32)),
                _ => None,
            });
            let (x, y) = spawn.unwrap_or((1.0, 1.0));
            cp = Checkpoint { room, x, y, season: cp.season };
            self.checkpoint = cp.clone();
        }
        self.season = cp.season;
        self.enter_room(&cp.room, cp.x, cp.y);
    }

    fn set_checkpoint(&mut self, x: f32, y: f32) {
        self.checkpoint = Checkpoint { room: self.room_id.clone(), x, y, season: self.season };
    }

    pub fn update(&mut self, dt: f32, controller: &mut Controller) {
        let step = std::mem::take(&mut controller.speed_step);
        if let Some(speed) = controller.speed_key.take().filter(|_| self.assist) {
            self.speed = speed;
        }
        if self.assist {
            self.speed = (self.speed as i32 + step).clamp(1, 8) as u32;
        }
        self.accumulator = (self.accumulator + dt / self.speed as f32).min(MAX_FRAME_TIME);
        while self.accumulator >= STEP {
            self.step(controller);
            controller.end_step();
            self.accumulator -= STEP;
        }
    }

    fn step(&mut self, controller: &Controller) {
        let dt = STEP;
        self.run_started |= self.room_id != self.level.level.start_room;
        self.jumpshroom_timers.retain(|_, t| {
            *t -= dt;
            *t > 0.0
        });
        self.hideshroom_timers.retain(|_, t| {
            *t += dt;
            *t < 2.0 * HIDE_ANIM_TIME + HIDE_TIME
        });
        self.flash = (self.flash - dt).max(0.0);
        self.bounce_cooldown = (self.bounce_cooldown - dt).max(0.0);
        for effect in &mut self.effects {
            effect.update(dt);
        }
        self.effects.retain(|e| !e.finished());
        let player_center = self.player.center();
        for flock in &mut self.flocks {
            flock.update(dt, player_center, &self.terrain);
        }
        self.flocks.retain(|f| !f.gone());
        for group in &mut self.frog_groups {
            group.update(dt, player_center, &self.terrain);
        }
        self.frog_groups.retain(|g| !g.gone());
        for smoke in &mut self.smokes {
            smoke.update(dt);
        }
        if let Some((_, t)) = &mut self.bounce_anim {
            *t += dt;
            if *t >= BOUNCE_ANIM_TIME {
                self.bounce_anim = None;
            }
        }
        if let Some((_, t)) = &mut self.hint {
            *t -= dt;
        }
        if self.hint.is_some_and(|(_, t)| t <= 0.0) {
            self.hint = None;
        }
        if let Some((_, t)) = &mut self.room_banner {
            *t -= dt;
            if *t <= 0.0 {
                self.room_banner = None;
            }
        }

        let respawn_sound_offset = 0.5;
        match &mut self.life {
            Life::Alive => {}
            Life::Dying(t) => {
                let prev = *t;
                *t += dt;
                if prev < respawn_sound_offset && *t >= respawn_sound_offset {
                    self.sfx.push(crate::audio::Sfx::Respawn);
                }
                if *t >= DEATH_TIME {
                    self.respawn();
                }
                return;
            }
            Life::Respawning(t) => {
                *t += dt;
                if *t >= RESPAWN_TIME {
                    self.life = Life::Alive;
                }
                return;
            }
        }

        if let Transition::Leaving { t, pending, door } = &mut self.transition {
            *t += dt;
            let duration = if pending.pan.is_some() {
                PAN_TIME
            } else if door.is_some() {
                DOOR_IN_TIME
            } else {
                FADE_OUT_TIME
            };
            if *t >= duration {
                self.finish_leaving();
            }
            return;
        }
        if let Transition::Arriving { t, door: Some(_), .. } = &mut self.transition {
            *t += dt;
            if *t >= DOOR_OUT_TIME {
                self.transition = Transition::None;
            }
            return;
        }
        let arriving = matches!(self.transition, Transition::Arriving { .. });

        if controller.shift_pressed && !arriving && self.has_bowtie {
            self.shift_season();
        }

        let standing = self.player.on_ground && self.player.velocity == Vec2::ZERO && self.terrain.firm(self.player.rect().shifted(1, 1));
        if controller.checkpoint_pressed && self.assist && !self.in_transition() && standing {
            self.place_assist_checkpoint();
        }

        if self.terrain.step_clouds(&mut self.player) {
            self.die(self.player.center());
            return;
        }

        let tv = if controller.jump_pressed { self.tv_prompt().map(|(id, on)| (id.to_owned(), on)) } else { None };
        if let Some((id, on)) = &tv {
            let key = (self.room_id.clone(), id.clone());
            if *on {
                self.tvs_on.remove(&key);
            } else {
                self.tvs_on.insert(key);
            }
        }
        let fridge = controller.jump_pressed && self.fridge_prompt().is_some();
        if fridge {
            self.toggle_assist();
        }
        let mut input = controller.input();
        input.jump_pressed &= tv.is_none() && !fridge;
        if let Transition::Arriving { edge, .. } = &self.transition {
            let move_x = match edge {
                Some(Edge::Left) => 1,
                Some(Edge::Right) => -1,
                _ => 0,
            };
            input = Input { move_x, ..Input::default() };
        }
        self.asleep &= input.move_x == 0 && !input.jump_pressed;
        self.player.max_air_jumps = if self.has_double_jump { crate::player::MAX_AIR_JUMPS } else { 0 };
        let pre_v = self.player.velocity;
        for event in self.player.update(&self.terrain, input) {
            self.on_player_event(event);
        }

        if let Transition::Arriving { t, edge, start, .. } = &mut self.transition {
            *t += dt;
            let moved = (self.player.position() - *start).length();
            let done = match edge {
                Some(Edge::Left | Edge::Right) => moved >= ARRIVE_WALK_DISTANCE || *t >= ARRIVE_MAX_TIME,
                Some(Edge::Top | Edge::Bottom) => *t >= FADE_IN_TIME + 0.05,
                None => *t >= FADE_IN_TIME,
            };
            if done {
                self.transition = Transition::None;
            }
        }

        if let Some(point) = self.spike_contact() {
            self.die(point);
            return;
        }

        self.touch_entities();
        self.update_following_carrots(dt);

        if !self.in_transition() {
            self.check_exits(controller, pre_v);
        }

        if !self.in_transition() {
            let rh = self.room().map_or(self.terrain.height(), |r| r.height) as f32;
            if self.player.position().y > rh {
                self.die(self.player.center());
            }
        }
    }

    fn on_player_event(&mut self, event: Event<Surface>) {
        match event {
            Event::Jumped { kind, surface } => {
                self.jumps += 1;
                self.sfx.push(crate::audio::Sfx::Jump);
                match kind {
                    Jump::Wall { side } => self.spawn_wall_burst(side, surface == Some(Surface::Ice)),
                    Jump::Air => self.spawn_air_puff(),
                    _ => {}
                }
            }
            Event::Landed { speed, .. } => {
                if speed > LAND_SOUND_MIN_SPEED {
                    self.sfx.push(crate::audio::Sfx::Land);
                }
                if self.player.on_ground && speed >= BED_MIN_IMPACT && self.on_bed() {
                    self.player.velocity.y = -(speed * BED_RESTITUTION).min(BED_MAX_BOUNCE_SPEED);
                    self.player.on_ground = false;
                }
            }
            Event::Stepped { .. } => self.sfx.push(crate::audio::Sfx::Step),
            _ => {}
        }
    }

    fn spawn_air_puff(&mut self) {
        let p = &self.player;
        let feet = p.center() + Vector2::new(0.0, p.size().y / 2.0);
        let color = match self.season {
            Season::Summer => raylib::prelude::Color::new(235, 225, 200, 230),
            Season::Winter => raylib::prelude::Color::new(238, 244, 252, 230),
        };
        self.spawn_effect(crate::effects::DustPuff::new(feet, color, 1.0, crate::effects::dust_puff::LIFETIME, crate::effects::dust_puff::PARTICLES));
    }

    fn touch_entities(&mut self) {
        let pr = self.player.tile_rect();
        let room = self.room_id.clone();
        let mut picked = Vec::new();
        let mut got_bowtie = false;
        let mut got_double_jump = false;
        let mut shrooms = Vec::new();
        for e in self.entities() {
            let r = self.entity_game_rect(e);
            if !rects_overlap(pr, r) {
                continue;
            }
            match e {
                Entity::Carrot { id, .. } if !self.carrot_taken(&room, id) => {
                    let center = Vector2::new(r.0 + r.2 / 2.0, r.1 + r.3 / 2.0);
                    picked.push(FollowingCarrot { room: room.clone(), id: id.clone(), pos: center });
                }
                Entity::Bowtie { .. } if !self.has_bowtie => got_bowtie = true,
                Entity::DoubleJumpBowtie { .. } if !self.has_double_jump => got_double_jump = true,
                Entity::Jumpshroom { id, .. } if !self.jumpshroom_taken(&self.room_id, id) => {
                    shrooms.push((room.clone(), id.clone()));
                }
                _ => {}
            }
        }
        if !shrooms.is_empty() {
            self.player.air_jumps = self.player.max_air_jumps;
            self.sfx.push(crate::audio::Sfx::Pickup);
            self.jumpshroom_timers.extend(shrooms.into_iter().map(|k| (k, JUMPSHROOM_REGROW_TIME)));
        }
        if got_bowtie {
            self.has_bowtie = true;
            self.show_hint("Press Shift to change season");
        }
        if got_double_jump {
            self.has_double_jump = true;
            self.show_hint("Press Space in the air to double jump");
        }
        self.following_carrots.extend(picked);
        self.touch_bounceshrooms(pr);
    }

    pub fn bounceshroom_frame(&self, id: &str) -> usize {
        match &self.bounce_anim {
            Some((anim_id, t)) if anim_id == id => ((t / BOUNCE_ANIM_TIME * BOUNCE_FRAMES as f32) as usize).min(BOUNCE_FRAMES - 1),
            _ => 0,
        }
    }

    fn hideshroom_key(&self, id: &str) -> (String, String) {
        (self.room_id.clone(), id.to_owned())
    }

    pub fn hideshroom_progress(&self, id: &str) -> f32 {
        let Some(t) = self.hideshroom_timers.get(&self.hideshroom_key(id)) else { return 0.0 };
        let fold = if *t < HIDE_ANIM_TIME + HIDE_TIME { *t } else { 2.0 * HIDE_ANIM_TIME + HIDE_TIME - t };
        (fold / HIDE_ANIM_TIME).min(1.0)
    }

    fn spawn_wall_burst(&mut self, side: i32, slippery: bool) {
        let Some(room) = self.room() else { return };
        let (p, size) = (self.player.position(), self.player.size());
        let grid = room.layer(level_format::TileLayer::Midground).get(self.season);
        let edge = (p.x + if side > 0 { size.x } else { 0.0 }).floor() as i32;
        let rows = p.y.floor() as i32..=(p.y + size.y).floor() as i32;
        let wall_at = |column: i32| -> Vec<_> {
            rows.clone().filter_map(|row| Some((row, grid.get(column, room.height - 1 - row)?.tileset()))).collect()
        };
        let Some((column, touching)) = (0..=3).map(|k| edge + side * k).map(|c| (c, wall_at(c))).find(|(_, t)| !t.is_empty()) else { return };
        let (first, tileset) = touching[0];
        let last = touching[touching.len() - 1].0;
        let top = (first as f32).max(p.y);
        let bottom = ((last + 1) as f32).min(p.y + size.y);
        let contact = Vector2::new(if side > 0 { column } else { column + 1 } as f32, (top + bottom) / 2.0);
        let color = crate::render::tileset_color(tileset, self.season);
        let count = if slippery { ICE_WALL_BURST_PARTICLES } else { WALL_BURST_PARTICLES };
        self.spawn_effect(crate::effects::DirectionalBurst::new(contact, Vector2::new(-side as f32, 0.0), color, count, WALL_BURST_SPREAD, WALL_BURST_REACH, WALL_BURST_LIFETIME));
    }

    fn touch_bounceshrooms(&mut self, pr: (f32, f32, f32, f32)) {
        if self.bounce_cooldown > 0.0 {
            return;
        }
        let hit = self.entities().iter().find_map(|e| {
            let (id, x, y, rotation) = match e {
                Entity::Bounceshroom { id, x, y, rotation } if self.season != Season::Winter => (id, x, y, rotation),
                Entity::Hideshroom { id, x, y, rotation } if !self.hideshroom_timers.contains_key(&self.hideshroom_key(id)) => (id, x, y, rotation),
                _ => return None,
            };
            let r = crate::terrain::shroom_rect(*x, *y, *rotation, self.room()?.height, crate::terrain::BOUNCE_TOP_GAP);
            rects_overlap(pr, r).then(|| (id.clone(), Vector2::new(r.0 + r.2 / 2.0, r.1 + r.3 / 2.0), matches!(e, Entity::Hideshroom { .. })))
        });
        let Some((id, center, hides)) = hit else { return };
        let player_center = Vector2::new(pr.0 + pr.2 / 2.0, pr.1 + pr.3 / 2.0);
        let away = player_center - center;
        let dir = if away.length() > 0.001 { away.normalized() } else { Vector2::new(0.0, -1.0) };
        self.player.launch(Vec2::new(dir.x * BOUNCE_SPEED, dir.y * BOUNCE_VERTICAL_SPEED));
        self.bounce_cooldown = BOUNCE_COOLDOWN;
        self.sfx.push(crate::audio::Sfx::Jump);
        if hides {
            self.hideshroom_timers.insert(self.hideshroom_key(&id), 0.0);
        } else {
            self.bounce_anim = Some((id, 0.0));
        }
        self.spawn_effect(crate::effects::DustPuff::new(center + Vector2::new(0.0, BOUNCE_PUFF_DROP), raylib::prelude::Color::new(170, 165, 110, 230), BOUNCE_PUFF_SCALE, BOUNCE_PUFF_LIFETIME, BOUNCE_PUFF_PARTICLES));
    }

    fn warn_once(&mut self, key: String, msg: String) {
        if self.warned.insert(key) {
            eprintln!("[exit] {msg}");
        }
    }

    fn check_exits(&mut self, controller: &Controller, pre_v: Vec2) {
        let Some(room) = self.room() else { return };
        let (rw, rh) = (room.width, room.height);
        let p = &self.player;
        let pr = p.tile_rect();
        let (px, py, pw, ph) = pr;
        let vel = |v: f32, pre: f32| if v != 0.0 { v } else { pre };
        let (vx, vy) = (vel(p.velocity.x, pre_v.x), vel(p.velocity.y, pre_v.y));
        let (ix, iy) = (controller.input_dir.x, controller.input_dir.y);

        let mut hit: Option<Entity> = None;
        for e in self.entities() {
            let Entity::Exit { trigger, x, y, w, h, .. } = e else { continue };
            let fired = match trigger {
                Trigger::Door => controller.down_pressed && rects_overlap(pr, self.entity_game_rect(e)),
                Trigger::Edge => {
                    let Some(edge) = exit_edge(rw, rh, e) else { continue };
                    let (gy0, gy1) = ((rh - y - h) as f32, (rh - y) as f32);
                    let (zx0, zx1) = (*x as f32, (x + w) as f32);
                    match edge {
                        Edge::Left => {
                            px <= EDGE_EPS && overlap_len(py, py + ph, gy0, gy1) > 0.1 && (ix < 0.0 || vx < 0.0)
                        }
                        Edge::Right => {
                            px + pw >= rw as f32 - EDGE_EPS
                                && overlap_len(py, py + ph, gy0, gy1) > 0.1
                                && (ix > 0.0 || vx > 0.0)
                        }
                        Edge::Top => {
                            py <= EDGE_EPS && overlap_len(px, px + pw, zx0, zx1) > 0.1 && (iy < 0.0 || vy < 0.0)
                        }
                        Edge::Bottom => {
                            py + ph >= rh as f32 - EDGE_EPS
                                && overlap_len(px, px + pw, zx0, zx1) > 0.1
                                && (iy > 0.0 || vy > 0.0)
                        }
                    }
                }
            };
            if fired {
                hit = Some(e.clone());
                break;
            }
        }
        if let Some(exit) = hit {
            self.begin_exit(&exit);
        }
    }

    fn begin_exit(&mut self, exit: &Entity) {
        let Entity::Exit { id, trigger, to_room, to_exit, .. } = exit else { return };
        let key = format!("{}/{}", self.room_id, id);
        let Some(target_room) = self.level.rooms.get(to_room) else {
            self.warn_once(key, format!("{}: exit \"{id}\" targets missing room \"{to_room}\"", self.room_id));
            return;
        };
        let target = target_room
            .entities
            .get(self.season)
            .iter()
            .find(|e| e.is_exit() && e.id() == to_exit);
        let Some(target) = target else {
            self.warn_once(
                key,
                format!("{}: exit \"{id}\" targets missing exit \"{to_room}/{to_exit}\" (this season)", self.room_id),
            );
            return;
        };

        let (tw, th) = (target_room.width, target_room.height);
        let (ax, ay, _, _) = arrival_rect(tw, th, target);
        let target_trigger = match target {
            Entity::Exit { trigger, .. } => *trigger,
            _ => Trigger::Door,
        };
        let door_in = if *trigger == Trigger::Door {
            self.room().map(|room| hole_center(room.height, exit))
        } else {
            None
        };
        let mut pending = PendingArrival {
            room: to_room.clone(),
            x: ax as f32,
            y: ay as f32,
            check_x: ax as f32,
            check_y: ay as f32,
            arrive_edge: None,
            arrive_hole: (target_trigger == Trigger::Door).then(|| hole_center(th, target)),
            pan: None,
        };

        if *trigger == Trigger::Edge && target_trigger == Trigger::Edge {
            if let (Some(src_edge), Some(dst_edge)) = (
                self.room().and_then(|r| exit_edge(r.width, r.height, exit)),
                exit_edge(tw, th, target),
            ) {
                let (sx, sy) = exit.pos();
                let (bx, by) = self.player_room_pos();
                let offset = match src_edge {
                    Edge::Left | Edge::Right => by - sy as f32,
                    Edge::Top | Edge::Bottom => bx - sx as f32,
                };
                let max_off = (along_edge_len(dst_edge, target) - 2).max(0) as f32;
                let along = offset.clamp(0.0, max_off);
                let (tx, ty) = target.pos();
                let (start_x, start_y) = match dst_edge {
                    Edge::Left => (0.0, ty as f32 + along),
                    Edge::Right => ((tw - 2) as f32, ty as f32 + along),
                    Edge::Bottom => (tx as f32 + along, 0.0),
                    Edge::Top => (tx as f32 + along, (th - 2) as f32),
                };
                pending.x = start_x;
                pending.y = start_y;
                let (cx, cy) = match dst_edge {
                    Edge::Left => (ax as f32, start_y),
                    Edge::Right => (ax as f32, start_y),
                    Edge::Bottom | Edge::Top => (start_x, ay as f32),
                };
                pending.check_x = cx;
                pending.check_y = cy;
                pending.arrive_edge = Some(dst_edge);
                if let Some(room) = self.room() {
                    let (rw, rh) = (room.width, room.height);
                    let (sx, sy) = exit.pos();
                    let shift_y = (rh - (sy - ty) - th) as f32;
                    let shift_x = (sx - tx) as f32;
                    pending.pan = Some(match src_edge {
                        Edge::Left => Vector2::new(-(tw as f32), shift_y),
                        Edge::Right => Vector2::new(rw as f32, shift_y),
                        Edge::Top => Vector2::new(shift_x, -(th as f32)),
                        Edge::Bottom => Vector2::new(shift_x, rh as f32),
                    });
                }
            }
        }

        self.pan_cache = None;
        self.transition = Transition::Leaving { t: 0.0, pending, door: door_in };
    }

    fn finish_leaving(&mut self) {
        let Transition::Leaving { pending, .. } = std::mem::replace(&mut self.transition, Transition::None)
        else {
            return;
        };
        if !self.enter_room(&pending.room, pending.x, pending.y) {
            return;
        }
        if let Some(cache) = self.pan_cache.take() {
            self.render_cache = Some(cache);
            self.render_dirty = false;
        }
        self.assist_checkpoint = None;
        self.set_checkpoint(pending.check_x, pending.check_y);
        let start = self.player.position();
        if pending.arrive_edge == Some(Edge::Bottom) {
            self.player.velocity.y = -ARRIVE_RISE_SPEED;
        }
        self.transition = Transition::Arriving { t: 0.0, edge: pending.arrive_edge, start, door: pending.arrive_hole };
    }
}
