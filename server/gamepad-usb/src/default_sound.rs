//! Windows prend toute carte son qui arrive comme sortie (et micro) par défaut :
//! le son de l'ordinateur partirait dans la manette. Le temps que la nôtre
//! arrive, ce qui était choisi est remis.
//!
//! Une vraie DualSense, ou la nôtre choisie ensuite à la main, n'est pas
//! concernée : seule compte une carte de notre contrôleur, à son arrivée.
//!
//! `IPolicyConfig` n'est pas documentée ; c'est elle qu'utilisent le panneau
//! Son de Windows et la Station (`server/admin/src/audio/endpoint.rs`).

// Les noms d'`IPolicyConfig`.
#![allow(non_snake_case)]

use std::ffi::c_void;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::core::{GUID, HRESULT, HSTRING, IUnknown, IUnknown_Vtbl, Interface, PCWSTR, Result, interface};

const POLICY: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    // Sans usage ici : seule leur place compte.
    fn GetMixFormat(&self) -> HRESULT;
    fn GetDeviceFormat(&self) -> HRESULT;
    fn ResetDeviceFormat(&self) -> HRESULT;
    fn SetDeviceFormat(&self) -> HRESULT;
    fn GetProcessingPeriod(&self) -> HRESULT;
    fn SetProcessingPeriod(&self) -> HRESULT;
    fn GetShareMode(&self) -> HRESULT;
    fn SetShareMode(&self) -> HRESULT;
    fn GetPropertyValue(&self) -> HRESULT;
    fn SetPropertyValue(&self) -> HRESULT;
    fn SetDefaultEndpoint(&self, device: PCWSTR, role: ERole) -> HRESULT;
}

/// La carte n'arrive plus après ce délai.
const ARRIVAL: Duration = Duration::from_secs(60);
/// Windows la choisit dans les secondes qui suivent ; ensuite, un choix est
/// celui de l'utilisateur.
const SETTLED: Duration = Duration::from_secs(10);
const CHOICES: [(EDataFlow, ERole); 6] = [
    (eRender, eConsole),
    (eRender, eMultimedia),
    (eRender, eCommunications),
    (eCapture, eConsole),
    (eCapture, eMultimedia),
    (eCapture, eCommunications),
];

/// Le périphérique derrière une sortie ou un micro, par exemple
/// `USB\VID_054C&PID_0CE6&MI_00\…`.
fn behind(device: &IMMDevice) -> Result<String> {
    // SAFETY: appels COM, réponses libérées par leurs types ou par `text`.
    unsafe {
        let topology: IDeviceTopology = device.Activate(CLSCTX_ALL, None)?;
        let part: IPart = topology.GetConnector(0)?.GetConnectedTo()?.cast()?;
        Ok(instance_of(&text(part.GetTopologyObject()?.GetDeviceId()?)))
    }
}

/// `{2}.\\?\usb#vid_054c&pid_0ce6&mi_00#3&1#{…}\wave` : `usb\vid_054c&pid_0ce6&mi_00\3&1`.
fn instance_of(path: &str) -> String {
    let path = path.split_once(r"\\?\").map_or(path, |p| p.1);
    path.split("#{").next().unwrap_or_default().replace('#', r"\")
}

fn text(raw: windows::core::PWSTR) -> String {
    // SAFETY: chaîne rendue par COM, à libérer par `CoTaskMemFree`.
    unsafe {
        let s = raw.to_string().unwrap_or_default();
        CoTaskMemFree(Some(raw.0 as *const c_void));
        s
    }
}

/// À qui est la carte choisie.
enum Whose {
    Ours,
    Another,
    /// Windows ne le dit pas : elle vient d'arriver, ou c'est une carte d'un
    /// programme.
    Unknown,
}

fn watch(ready: mpsc::Sender<()>) -> Result<()> {
    // SAFETY: appels COM de ce fil, objets tenus par leurs types.
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let list: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let policy: IPolicyConfig = CoCreateInstance(&POLICY, None, CLSCTX_ALL)?;
        let chosen = |(flow, role)| {
            let device = list.GetDefaultAudioEndpoint(flow, role).ok()?;
            let whose = match behind(&device) {
                Ok(i) if crate::windows::on_our_controller(&i) => Whose::Ours,
                Ok(_) => Whose::Another,
                Err(_) => Whose::Unknown,
            };
            Some((text(device.GetId().ok()?), whose))
        };
        // Avant le branchement : rien de ce qui est choisi n'est à nous.
        let mut before = CHOICES.map(|c| chosen(c).map(|(id, _)| id));
        let _ = ready.send(());
        let (begin, mut seen) = (Instant::now(), None::<Instant>);
        while seen.map_or(begin.elapsed() < ARRIVAL, |at| at.elapsed() < SETTLED) {
            for (choice, before) in CHOICES.into_iter().zip(&mut before) {
                match chosen(choice) {
                    Some((id, Whose::Another)) => *before = Some(id),
                    Some((_, Whose::Ours)) => {
                        seen.get_or_insert_with(Instant::now);
                        if let Some(id) = before {
                            let _ = policy.SetDefaultEndpoint(PCWSTR(HSTRING::from(&*id).as_ptr()), choice.1);
                        }
                    }
                    Some((_, Whose::Unknown)) | None => {}
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    Ok(())
}

/// À appeler avant le branchement : note d'abord ce qui est choisi.
pub fn keep() {
    let (ready, noted) = mpsc::channel();
    std::thread::spawn(|| {
        if let Err(e) = watch(ready) {
            eprintln!("sortie du son : {e}");
        }
    });
    // Le service du son peut être arrêté : la manette se branche quand même.
    let _ = noted.recv_timeout(Duration::from_secs(2));
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_device_behind_a_sound_card() {
        assert_eq!(
            super::instance_of(r"{2}.\\?\usb#vid_054c&pid_0ce6&mi_00#3&1522a775&0&0000#{6994ad04-93ef-11d0-a3cc-00a0c9223196}\wave"),
            r"usb\vid_054c&pid_0ce6&mi_00\3&1522a775&0&0000"
        );
    }
}
