use std::sync::OnceLock;
use texture_manager_macro::generate_texture_manager;

generate_texture_manager!("assets/gfx");

static PIXELS_PER_WORLD_UNIT: OnceLock<f32> = OnceLock::new();

pub fn pixels_per_world_unit() -> f32 {
    *PIXELS_PER_WORLD_UNIT.get_or_init(|| {
        std::env::var("PPW")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(24.0)
    })
}

pub mod audio;
pub mod controller;
pub mod effects;
pub mod finish;
pub mod game_screen;
pub mod player;
pub mod render;
pub mod storage;
pub mod terrain;
pub mod world;

pub use controller::Controller;
pub use game_screen::GameScreen;
pub use world::{StartOptions, WorldState};

pub fn tileset_infos() -> Vec<level_format::TilesetInfo> {
    let mut v: Vec<level_format::TilesetInfo> = AUTOTILE_SHEETS
        .iter()
        .map(|s| {
            let n = s.kind.grid_size();
            level_format::TilesetInfo { id: s.id.to_owned(), cols: n, rows: n }
        })
        .collect();
    v.extend(
        SINGLE_TILE_CELLS
            .iter()
            .map(|(id, cols, rows)| level_format::TilesetInfo { id: (*id).to_owned(), cols: *cols, rows: *rows }),
    );
    v
}

pub const TILES_RON_PATH: &str = "assets/tiles.ron";

pub fn load_tile_overrides() -> Result<level_format::Overrides, String> {
    let path = std::path::Path::new(TILES_RON_PATH);
    if !path.exists() {
        return Ok(Default::default());
    }
    level_format::load_overrides(path)
}

pub fn format_issue(issue: &level_format::Issue) -> String {
    let sev = match issue.severity {
        level_format::Severity::Error => "error",
        level_format::Severity::Warning => "warning",
    };
    let mut s = format!("[{sev}]");
    if let Some(room) = &issue.room {
        s += &format!(" {room}");
    }
    if let Some((x, y)) = issue.pos {
        s += &format!(" ({x}, {y})");
    }
    format!("{s}: {}", issue.message)
}

use raylib::prelude::*;
use std::cell::RefCell;

pub struct GameContext {
    pub textures: TextureManager,
    pub respawn_frames: [Vec<Texture2D>; 2],
    pub death_frames: RefCell<Vec<Texture2D>>,
    pub sfx: audio::SfxBank,
    pub music: audio::MusicPlayer,
    pub render_state: GameRenderState,
    pub controller: Controller,
    pub world_state: WorldState,
    pub debug_enabled: bool,
    pub storage: Box<dyn storage::Storage>,
    pub updating: bool,
}

pub struct GameRenderState {
    pub player_shader: RefCell<Shader>,
    pub background_shader: RefCell<Shader>,
    pub shader_locs: ShaderLocs,
}

pub struct ShaderLocs {
    pub original_0: i32,
    pub replace_0: i32,
}

impl GameContext {
    pub fn new(rl: &mut RaylibHandle, thread: &RaylibThread) -> Self {
        let opts = StartOptions::from_env().unwrap_or_else(|e| {
            panic!("{e}\nusage: --level <dir> --room <id> --season <summer|winter> --at x,y")
        });
        Self::with_options(rl, thread, &opts)
    }

    pub fn with_options(rl: &mut RaylibHandle, thread: &RaylibThread, opts: &StartOptions) -> Self {
        let textures = TextureManager::load(rl, thread);
        let bunny = &textures.player.bunny;
        let respawn_frames = [&bunny.summer, &bunny.winter]
            .map(|pt| effects::death_anim::render_frames(rl, thread, &pt.idle[0], Vector2::zero()));

        let player_shader = rl.load_shader(
            thread,
            Some("shaders/playerShader.vert"),
            Some("shaders/playerShader.frag"),
        );

        let background_shader = rl.load_shader(
            thread,
            Some("shaders/playerShader.vert"),
            Some("shaders/backgroundShader.frag"),
        );

        let shader_locs = ShaderLocs {
            original_0: player_shader.get_shader_location("original_0"),
            replace_0: player_shader.get_shader_location("replace_0"),
        };

        let mut world_state = WorldState::new(opts)
            .unwrap_or_else(|e| panic!("Cannot start level {}: {e}", opts.level_dir.display()));
        world_state.ensure_render_cache(&textures);

        let audio: &'static RaylibAudio = Box::leak(Box::new(RaylibAudio::init_audio_device().expect("audio device")));
        let mut music = audio::MusicPlayer::load(audio);
        music.begin();
        let storage = storage::FileStorage::new();
        use storage::Storage;
        let mut sfx = audio::SfxBank::load(audio);
        if let Some(levels) = storage.read("volume").and_then(|v| serde_json::from_str(&v).ok()) {
            sfx.restore(levels);
        }
        GameContext {
            textures,
            respawn_frames,
            death_frames: RefCell::new(Vec::new()),
            sfx,
            music: music,
            render_state: GameRenderState {
                player_shader: RefCell::new(player_shader),
                background_shader: RefCell::new(background_shader),
                shader_locs,
            },
            controller: Controller::new(),
            world_state,
            debug_enabled: false,
            storage: Box::new(storage),
            updating: true,
        }
    }

    pub fn handle_debug_input(&mut self, rl: &RaylibHandle) {
        #[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
        {
            if rl.is_key_pressed(KeyboardKey::KEY_SLASH) {
                self.debug_enabled = !self.debug_enabled;
            }
        }
    }
}

pub fn run() {
    use screen_manager::ScreenManager;

    let opts = StartOptions::from_env().unwrap_or_else(|e| {
        eprintln!("error: {e}\n{}", world::USAGE);
        std::process::exit(2);
    });
    if opts.help {
        println!("{}", world::USAGE);
        return;
    }

    let (mut rl, thread) = raylib::init().size(1600, 900).title("Shift").build();
    unsafe {
        raylib::ffi::SetTraceLogLevel(raylib::ffi::TraceLogLevel::LOG_WARNING as i32);
    }
    rl.set_target_fps(60);
    rl.set_exit_key(None);

    let mut ctx = GameContext::with_options(&mut rl, &thread, &opts);
    let first_launch = ctx.storage.read("controls_seen").is_none();
    if first_launch {
        let _ = ctx.storage.write("controls_seen", "1");
    }
    let intro = std::fs::read_to_string("assets/dialogs/intro.txt").unwrap_or_default();
    let initial_screen: Box<dyn screen_manager::Screen<Context = GameContext>> = Box::new(GameScreen::new(&ctx).with_intro(intro, first_launch));
    let mut manager = ScreenManager::new(initial_screen, &mut ctx);

    while !rl.window_should_close() && !manager.is_empty() {
        let dt = rl.get_frame_time();
        ctx.handle_debug_input(&rl);
        ctx.controller.update(&rl);
        manager.update(dt, &mut ctx);
        manager.render(&mut rl, &thread, &ctx);
    }
}
