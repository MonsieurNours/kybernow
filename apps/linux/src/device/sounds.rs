//! La sortie des sons de l'interface (`kybernow_ui::sons`, docs/sons.md) : à part de celle de la session, ouverte au premier
//! son et refermée après cinq secondes de silence.

use std::ffi::c_void;
use std::os::raw::c_int;
use std::sync::{Arc, Mutex};

use kybernow_ui::sons::{Around, FRAMES, Mixer, Output, RATE, Sounds};

use super::sdl;
use crate::app::{App, Phase};

struct Out {
    device: u32,
    /// Ce que la sortie appelle : libéré après elle.
    mixer: *mut Mutex<Mixer>,
}
impl Drop for Out {
    fn drop(&mut self) {
        // La fermeture attend la fin du rappel en cours : personne ne lit plus le mélange ensuite.
        unsafe {
            if self.device != 0 { sdl::SDL_CloseAudioDevice(self.device) }
            drop(Arc::from_raw(self.mixer as *const Mutex<Mixer>));
        }
    }
}

extern "C" fn fill(user: *mut c_void, stream: *mut u8, len: c_int) {
    let out = unsafe { std::slice::from_raw_parts_mut(stream as *mut f32, len.max(0) as usize / 4) };
    out.fill(0.0);
    if let Ok(mut m) = unsafe { &*(user as *const Mutex<Mixer>) }.lock() { m.fill(out) }
}

fn open(mixer: Arc<Mutex<Mixer>>) -> Option<Output> {
    let mut out = Out { device: 0, mixer: Arc::into_raw(mixer) as *mut _ };
    let want = sdl::SDL_AudioSpec { freq: RATE, format: sdl::AUDIO_F32SYS, channels: 2, silence: 0, samples: FRAMES, padding: 0, size: 0, callback: Some(fill), userdata: out.mixer as *mut c_void };
    let mut have = sdl::SDL_AudioSpec { freq: 0, format: 0, channels: 0, silence: 0, samples: 0, padding: 0, size: 0, callback: None, userdata: std::ptr::null_mut() };
    {
        // Pas pendant l'ouverture d'un micro : son rôle « communication » ne doit pas passer à la sortie.
        let _guard = super::mic::OPEN.lock().unwrap();
        out.device = unsafe { sdl::SDL_OpenAudioDevice(std::ptr::null(), 0, &want, &mut have, 0) };
    }
    if out.device == 0 {
        log::info!("sons de l'interface : pas de sortie ({})", sdl::error());
        return None;
    }
    unsafe { sdl::SDL_PauseAudioDevice(out.device, 0) };
    Some(Box::new(out))
}

pub fn start() -> Sounds {
    Sounds::new(open)
}

/// Un tour de la boucle : où en est l'app, puis ce qu'il y a à jouer. `chime` : l'allumage de KyberNow Link OS sonne encore ;
/// `sounding` : une session a encore la sortie.
pub fn turn(sounds: &mut Sounds, app: &App, chime: bool, sounding: bool, said: Vec<&'static str>) {
    let image = app.sessions.iter().any(|s| matches!(s.phase, Phase::Streaming | Phase::Reconnecting { .. }));
    let microphone = app.sessions.iter().any(|s| s.mic.as_ref().is_some_and(|m| m.on));
    // Sans serveur de son (ALSA seul), une sortie ne se partage pas : elle est à la session, ou à l'allumage.
    let opening = app.sessions.iter().any(|s| !matches!(s.phase, Phase::Ending | Phase::Ended { .. }));
    let taken = (chime || opening || sounding) && !shared();
    sounds.around(Around { on: app.store.app.sounds, session: image, microphone, taken });
    if !chime { said.into_iter().for_each(|s| sounds.say(s)) }
}

/// Le bureau mélange les programmes ; relu une fois, SDL ne change pas de pilote en route.
fn shared() -> bool {
    static S: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *S.get_or_init(|| matches!(&*sdl::audio_driver(), "pipewire" | "pulseaudio" | "pulse" | "jack"))
}
