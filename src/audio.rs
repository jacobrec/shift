use rand::RngExt;
use raylib::prelude::*;

const JUMP_VOLUME: f32 = 1.0;
const HURT_VOLUME: f32 = 1.0;
const PICKUP_VOLUME: f32 = 1.0;
const STEP_VOLUME: f32 = 0.5;
const LAND_VOLUME: f32 = 1.0;
const RESPAWN_VOLUME: f32 = 1.0;
const SEASON_VOLUME: f32 = 1.0;

#[derive(Clone, Copy)]
pub enum Sfx {
    Jump,
    Hurt,
    Pickup,
    Step,
    Land,
    Respawn,
    Season,
}

pub struct SfxBank {
    audio: &'static RaylibAudio,
    volume: f32,
    unmuted_volume: f32,
    season: Sound<'static>,
    jump: Sound<'static>,
    hurt: Sound<'static>,
    pickup: Sound<'static>,
    steps: Vec<Sound<'static>>,
    land: Sound<'static>,
    respawn: Sound<'static>,
}

pub struct MusicPlayer {
    volume: f32,
    unmuted_volume: f32,
    in_summer: bool,
    summer: Music<'static>,
    winter: Music<'static>,
}

impl MusicPlayer {
    pub fn load(audio: &'static RaylibAudio) -> Self {
        let summer = audio.new_music("assets/sfx/summer.mp3").expect("Summer song");
        let winter = audio.new_music("assets/sfx/winter.mp3").expect("winter song");
        Self {
            volume: 1.0,
            unmuted_volume: 1.0,
            in_summer: false,
            summer,
            winter,
        }
    }

    pub fn begin(&mut self) {
        self.summer.looping = true;
        self.winter.looping = true;
        self.in_summer = false;
        self.summer.set_volume(0.0);
        self.winter.set_volume(self.volume);
        self.summer.play_stream();
        self.winter.play_stream();
    }

    pub fn update(&self) {
        self.winter.update_stream();
        self.summer.update_stream();
    }

    pub fn season(&mut self) {
        self.in_summer = !self.in_summer;
        if self.in_summer {
            self.summer.set_volume(0.0);
            self.winter.set_volume(self.volume);
        } else {
            self.summer.set_volume(self.volume);
            self.winter.set_volume(0.0);
        }
    }
}

impl SfxBank {
    pub fn load(audio: &'static RaylibAudio) -> Self {
        let load = |name: &str, volume: f32| {
            let sound = audio.new_sound(&format!("assets/sfx/{name}.wav")).expect("sound");
            sound.set_volume(volume);
            sound
        };
        let mut step_files: Vec<_> = std::fs::read_dir("assets/sfx/steps")
            .expect("steps dir")
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .filter(|name| name.starts_with("step"))
            .collect();
        step_files.sort();
        let steps = step_files.iter().map(|name| load(&format!("steps/{}", name.trim_end_matches(".wav")), STEP_VOLUME)).collect();
        SfxBank {
            audio,
            volume: 1.0,
            unmuted_volume: 1.0,
            jump: load("jump", JUMP_VOLUME),
            hurt: load("hurt", HURT_VOLUME),
            pickup: load("pickup", PICKUP_VOLUME),
            season: load("seasonshift", SEASON_VOLUME),
            steps,
            land: load("landing", LAND_VOLUME),
            respawn: load("respawn", RESPAWN_VOLUME),
        }
    }

    pub fn volume(&self) -> f32 {
        self.volume
    }

    pub fn levels(&self) -> (f32, f32) {
        (self.volume, self.unmuted_volume)
    }

    pub fn restore(&mut self, (volume, unmuted): (f32, f32)) {
        self.set_volume(unmuted);
        self.set_volume(volume);
    }

    pub fn set_volume(&mut self, volume: f32) {
        let volume = volume.clamp(0.0, 1.0);
        self.volume = volume;
        if volume > 0.0 {
            self.unmuted_volume = volume;
        }
        self.audio.set_master_volume(volume);
    }

    pub fn toggle_mute(&mut self) {
        if self.volume > 0.0 {
            self.set_volume(0.0);
        } else {
            self.set_volume(self.unmuted_volume);
        }
    }

    pub fn play(&self, sfx: Sfx) {
        match sfx {
            Sfx::Jump => self.jump.play(),
            Sfx::Hurt => self.hurt.play(),
            Sfx::Pickup => self.pickup.play(),
            Sfx::Land => self.land.play(),
            Sfx::Respawn => self.respawn.play(),
            Sfx::Season => self.season.play(),
            Sfx::Step => self.steps[rand::rng().random_range(0..self.steps.len())].play(),
        }
    }
}
