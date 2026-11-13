use raylib::prelude::*;

const JUMP_VOLUME: f32 = 0.4;
const HURT_VOLUME: f32 = 1.0;
const PICKUP_VOLUME: f32 = 0.9;

#[derive(Clone, Copy)]
pub enum Sfx {
    Jump,
    Hurt,
    Pickup,
}

pub struct SfxBank {
    jump: Sound<'static>,
    hurt: Sound<'static>,
    pickup: Sound<'static>,
}

impl SfxBank {
    pub fn load() -> Self {
        let audio: &'static RaylibAudio = Box::leak(Box::new(RaylibAudio::init_audio_device().expect("audio device")));
        let load = |name: &str, volume: f32| {
            let sound = audio.new_sound(&format!("assets/sfx/{name}.wav")).expect("sound");
            sound.set_volume(volume);
            sound
        };
        SfxBank {
            jump: load("jump", JUMP_VOLUME),
            hurt: load("hurt", HURT_VOLUME),
            pickup: load("pickup", PICKUP_VOLUME),
        }
    }

    pub fn play(&self, sfx: Sfx) {
        match sfx {
            Sfx::Jump => self.jump.play(),
            Sfx::Hurt => self.hurt.play(),
            Sfx::Pickup => self.pickup.play(),
        }
    }
}
