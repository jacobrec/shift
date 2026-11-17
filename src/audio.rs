use rand::RngExt;
use raylib::prelude::*;

const JUMP_VOLUME: f32 = 0.5;
const HURT_VOLUME: f32 = 1.0;
const PICKUP_VOLUME: f32 = 1.0;
const STEP_VOLUME: f32 = 0.1;
const LAND_VOLUME: f32 = 1.0;

#[derive(Clone, Copy)]
pub enum Sfx {
    Jump,
    Hurt,
    Pickup,
    Step,
    Land,
}

pub struct SfxBank {
    jump: Sound<'static>,
    hurt: Sound<'static>,
    pickup: Sound<'static>,
    steps: Vec<Sound<'static>>,
    land: Sound<'static>,
}

impl SfxBank {
    pub fn load() -> Self {
        let audio: &'static RaylibAudio = Box::leak(Box::new(RaylibAudio::init_audio_device().expect("audio device")));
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
            jump: load("jump", JUMP_VOLUME),
            hurt: load("hurt", HURT_VOLUME),
            pickup: load("pickup", PICKUP_VOLUME),
            steps,
            land: load("landing", LAND_VOLUME),
        }
    }

    pub fn play(&self, sfx: Sfx) {
        match sfx {
            Sfx::Jump => self.jump.play(),
            Sfx::Hurt => self.hurt.play(),
            Sfx::Pickup => self.pickup.play(),
            Sfx::Land => self.land.play(),
            Sfx::Step => self.steps[rand::rng().random_range(0..self.steps.len())].play(),
        }
    }
}
