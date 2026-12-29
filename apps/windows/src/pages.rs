//! La page de l'accueil dort quand sa fenêtre est cachée.
//!
//! WebView2 ne le devine pas : dans une fenêtre cachée, la page se croit visible, ses animations tournent et ses
//! textures restent en mémoire. L'app le lui dit à chaque `WM_SHOWWINDOW`, d'où qu'il vienne (icône, session qui
//! commence ou finit) : cachée, plus rien ne se dessine et le navigateur rend ce qu'il peut de mémoire.

use tauri::WebviewWindow;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL, ICoreWebView2_19, ICoreWebView2Controller,
};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{IsWindowVisible, WM_SHOWWINDOW};
use windows_core_webview::Interface;

/// Suit la fenêtre jusqu'à la fin de l'app (elle ne se ferme jamais, elle se cache).
pub fn follow(window: &WebviewWindow) {
    let Ok(hwnd) = window.hwnd() else { return };
    let hwnd = hwnd.0 as isize;
    let _ = window.with_webview(move |view| {
        let hwnd = HWND(hwnd as *mut _);
        let controller = Box::new(view.controller());
        unsafe {
            tell(&controller, IsWindowVisible(hwnd).as_bool());
            // Gardé pour toute la vie de l'app ; lu seulement par le fil de cette fenêtre.
            let kept = Box::into_raw(controller) as usize;
            if !SetWindowSubclass(hwnd, Some(shown_or_hidden), 1, kept).as_bool() {
                drop(Box::from_raw(kept as *mut ICoreWebView2Controller));
                log::warn!("accueil : sa page restera éveillée une fois cachée");
            }
        }
    });
}

unsafe extern "system" fn shown_or_hidden(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, controller: usize) -> LRESULT {
    unsafe {
        if msg == WM_SHOWWINDOW {
            tell(&*(controller as *const ICoreWebView2Controller), wparam.0 != 0);
        }
        DefSubclassProc(hwnd, msg, wparam, lparam)
    }
}

fn tell(controller: &ICoreWebView2Controller, shown: bool) {
    unsafe {
        let _ = controller.SetIsVisible(shown);
        // Windows 10 avec un WebView2 ancien : pas de réglage de mémoire, le reste suffit.
        if let Ok(view) = controller.CoreWebView2().and_then(|v| v.cast::<ICoreWebView2_19>()) {
            let _ = view.SetMemoryUsageTargetLevel(if shown { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW });
        }
    }
}
