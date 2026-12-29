//! Les notifications de Windows. Un programme qui n'est pas du Store doit dire
//! son nom et son icône dans le registre du compte ; ses boutons reviennent au
//! programme en marche.

use std::collections::HashMap;
use std::path::PathBuf;

use serde_json::Value;
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::{NotificationSetting, ToastActivatedEventArgs, ToastNotification, ToastNotificationManager, ToastNotifier};
use windows::core::{HSTRING, IInspectable, Interface};
use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW};
use windows_sys::Win32::UI::Shell::{QUERY_USER_NOTIFICATION_STATE, QUNS_ACCEPTS_NOTIFICATIONS, SHQueryUserNotificationState, SetCurrentProcessExplicitAppUserModelID};

use crate::{TITLE, wide};

const APP: &str = "LesLignesClaires.KyberNow.Station";
const ICON: &[u8] = include_bytes!("../../../../brand/v3/produits/icones-app/png/station-256.png");

/// « Toc toc » (docs/sons.md), en mémoire. Muet si Windows dit de ne pas
/// déranger (présentation, plein écran, première heure) ou sans sortie son.
pub fn knock() {
    static KNOCK: &[u8] = include_bytes!("../../../../brand/v3/produits/sons/knock.wav");
    let mut state: QUERY_USER_NOTIFICATION_STATE = 0;
    if unsafe { SHQueryUserNotificationState(&mut state) } == 0 && state != QUNS_ACCEPTS_NOTIFICATIONS {
        return;
    }
    unsafe { PlaySoundW(KNOCK.as_ptr().cast(), std::ptr::null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
}

/// Avant toute fenêtre : le nom sous lequel Windows range les notifications.
pub fn prepare() {
    let id = wide(APP);
    unsafe { SetCurrentProcessExplicitAppUserModelID(id.as_ptr()) };
    let icon: PathBuf = super::profile().join("station.png");
    if std::fs::metadata(&icon).map_or(0, |m| m.len()) != ICON.len() as u64 {
        let _ = std::fs::create_dir_all(super::profile());
        let _ = std::fs::write(&icon, ICON);
    }
    let key = wide(&format!(r"Software\Classes\AppUserModelId\{APP}"));
    for (name, value) in [("DisplayName", TITLE.to_owned()), ("IconUri", icon.display().to_string())] {
        let (name, data) = (wide(name), wide(&value));
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, data.as_ptr().cast(), (data.len() * 2) as u32) };
    }
}

pub struct Toasts {
    notifier: Option<ToastNotifier>,
    shown: HashMap<String, ToastNotification>,
    act: std::sync::Arc<dyn Fn(Value) + Send + Sync>,
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

impl Toasts {
    /// `act` reçoit la demande du bouton touché, ou celle d'un clic sur la notification.
    pub fn new(act: impl Fn(Value) + Send + Sync + 'static) -> Self {
        let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP)).ok();
        Toasts { notifier, shown: HashMap::new(), act: std::sync::Arc::new(act) }
    }

    /// Montre l'avis ; faux si les notifications de KyberNow Station sont coupées.
    pub fn show(&mut self, notice: &Value) -> bool {
        self.try_show(notice).unwrap_or(false)
    }

    fn try_show(&mut self, notice: &Value) -> windows::core::Result<bool> {
        let Some(notifier) = &self.notifier else { return Ok(false) };
        // Juste après l'inscription, Windows ne sait pas encore répondre : on essaie.
        if notifier.Setting().is_ok_and(|s| s != NotificationSetting::Enabled) {
            return Ok(false);
        }
        let buttons = notice["buttons"].as_array().cloned().unwrap_or_default();
        let actions: String = buttons.iter().enumerate().map(|(i, b)| format!(r#"<action content="{}" arguments="{i}"/>"#, escape(b["text"].as_str().unwrap_or_default()))).collect();
        let text = |k: &str| escape(notice[k].as_str().unwrap_or_default());
        let xml = XmlDocument::new()?;
        xml.LoadXml(&HSTRING::from(format!(
            r#"<toast launch="open"><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual><actions>{actions}</actions><audio silent="true"/></toast>"#,
            text("title"),
            text("text")
        )))?;
        let toast = ToastNotification::CreateToastNotification(&xml)?;
        let (act, open) = (self.act.clone(), notice["open"].clone());
        toast.Activated(&TypedEventHandler::new(move |_, args: windows::core::Ref<IInspectable>| {
            let index = args.as_ref().and_then(|a| a.cast::<ToastActivatedEventArgs>().ok()).and_then(|a| a.Arguments().ok()).and_then(|a| a.to_string().parse::<usize>().ok());
            act(index.and_then(|i| buttons.get(i)).map_or_else(|| open.clone(), |b| b["cmd"].clone()));
            Ok(())
        }))?;
        notifier.Show(&toast)?;
        if let Some(id) = notice["id"].as_str() {
            self.shown.insert(id.to_owned(), toast);
        }
        Ok(true)
    }

    /// L'avis n'a plus lieu d'être.
    pub fn hide(&mut self, id: &str) {
        if let (Some(toast), Some(notifier)) = (self.shown.remove(id), &self.notifier) {
            let _ = notifier.Hide(&toast);
        }
    }
}
