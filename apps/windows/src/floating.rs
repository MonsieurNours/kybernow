//! « Bouton flottant » (docs/link-ui.md, « Bouton flottant ») : réglage
//! « Menu de session » de l'ordinateur sur « Bouton flottant ». Une pastille
//! ronde de 36 points sur l'image de la session (écran principal), le symbole
//! de KyberNow Link sur le fond sombre de la barre, à 60 % au repos et pleine
//! au survol ; tant que la barre qu'elle a ouverte est là, elle s'inverse
//! (fond clair, symbole sombre) au lieu de disparaître. Un clic ouvre la
//! barre de session en colonne à côté d'elle ; un appui suivi d'un
//! déplacement de plus de 4 points la glisse, sans rien envoyer à
//! l'ordinateur ; sa place est gardée pour l'ordinateur sur ce PC, en
//! fractions de l'image (`Computer::button_at`). Le bord haut n'ouvre plus
//! la barre (`window.rs`, `App::edge_ready`).
//!
//! Les règles (place, glisser, place de la barre, dessin) sans rien de
//! Windows, testées sur le Mac ; la fenêtre de Windows dans [`win`].

use crate::glyph;

/// Diamètre de la pastille, en points.
pub const SIZE_POINTS: f32 = 36.0;
/// Sa place au départ : en haut à gauche, à 16 points des bords.
pub const MARGIN_POINTS: f32 = 16.0;
/// Un appui suivi d'un déplacement de plus de 4 points est un glisser.
pub const DRAG_POINTS: f32 = 4.0;
/// Opacité au repos (60 %) et au survol (pleine).
pub const IDLE_ALPHA: u8 = 153;
pub const HOVER_ALPHA: u8 = 255;
/// Le symbole, centré dans la pastille, en points.
const SYMBOL_POINTS: f32 = 18.0;
/// Le fond de la barre de session (`Bar.svelte`, `.bar` : rgb(9 13 18 / 0.9))
/// et son liseré (rgb(43 55 66 / 0.9)).
const BACKGROUND: [u8; 3] = [9, 13, 18];
const BORDER: [u8; 3] = [43, 55, 66];
const BACKGROUND_ALPHA: f64 = 0.9;
/// Inversée tant que la barre est ouverte : fond clair, symbole du fond de la barre.
const ACTIVE_BACKGROUND: [u8; 3] = [245, 247, 250];
const ACTIVE_MARK: [u8; 3] = [9, 13, 18];
/// La fenêtre de la barre de session : sa marge au-dessus de la capsule
/// (`Bar.svelte`, `#app` : 6 px) et la hauteur de la capsule (52 px), en points.
pub const BAR_PAD_POINTS: f64 = 6.0;
pub const BAR_CAPSULE_POINTS: f64 = 52.0;
/// Écart entre le bouton et la capsule de la barre, en points.
const BAR_GAP_POINTS: f64 = 8.0;
/// Points par axe et par pixel pour l'anticrénelage du disque.
const SAMPLES: u32 = 8;

/// Un rectangle en pixels (de l'écran, ou de la zone cliente).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn width(&self) -> i32 {
        (self.right - self.left).max(0)
    }

    pub fn height(&self) -> i32 {
        (self.bottom - self.top).max(0)
    }

    fn center(&self) -> (i32, i32) {
        ((self.left + self.right) / 2, (self.top + self.bottom) / 2)
    }
}

/// Diamètre de la pastille en pixels, à cette échelle d'écran (1,5 : 150 %).
pub fn size_px(scale: f32) -> i32 {
    (SIZE_POINTS * scale).round().max(1.0) as i32
}

/// Le coin haut gauche ramené dans l'image : la pastille entière y tient
/// (collée au coin haut gauche si l'image est plus petite qu'elle).
pub fn clamp(image: Rect, size: i32, (x, y): (i32, i32)) -> (i32, i32) {
    (x.clamp(image.left, (image.right - size).max(image.left)), y.clamp(image.top, (image.bottom - size).max(image.top)))
}

/// Le coin haut gauche de la pastille (mêmes pixels que `image`) : à sa place
/// gardée (`at`, fractions de la place libre de l'image, voir [`fraction`]),
/// sinon en haut à gauche à 16 points des bords ; toujours dans l'image (une
/// fenêtre qui rétrécit la ramène).
pub fn position(image: Rect, size: i32, scale: f32, at: Option<[f32; 2]>) -> (i32, i32) {
    match at.filter(|[x, y]| x.is_finite() && y.is_finite()) {
        Some([fx, fy]) => {
            let free = ((image.width() - size).max(0) as f32, (image.height() - size).max(0) as f32);
            (image.left + (fx.clamp(0.0, 1.0) * free.0).round() as i32, image.top + (fy.clamp(0.0, 1.0) * free.1).round() as i32)
        }
        None => {
            let margin = (MARGIN_POINTS * scale).round() as i32;
            clamp(image, size, (image.left + margin, image.top + margin))
        }
    }
}

/// La place à garder pour ce coin haut gauche : sa part de la place libre de
/// l'image (0 à gauche ou en haut, 1 contre le bord droit ou bas), qui ne
/// dépend ni de la définition ni de l'échelle de l'écran.
pub fn fraction(image: Rect, size: i32, (x, y): (i32, i32)) -> [f32; 2] {
    let part = |v: i32, start: i32, free: i32| if free <= 0 { 0.0 } else { ((v - start) as f32 / free as f32).clamp(0.0, 1.0) };
    [part(x, image.left, image.width() - size), part(y, image.top, image.height() - size)]
}

/// Un appui suivi de ce déplacement (pixels) est un glisser : plus de 4 points.
pub fn is_drag(dx: i32, dy: i32, scale: f32) -> bool {
    let limit = DRAG_POINTS * scale;
    ((dx * dx + dy * dy) as f32) > limit * limit
}

/// Où se pose la fenêtre de la barre de session ouverte par le bouton (mêmes
/// pixels que `button` et `image`) : son milieu (celui du bouton, ramené dans
/// l'image) et son haut, pour que la capsule soit juste sous le bouton, ou
/// juste au-dessus quand le bouton est dans la moitié basse de l'image, sans
/// sortir de l'image.
pub fn bar_spot(button: Rect, image: Rect, scale: f64) -> (i32, i32) {
    let px = |points: f64| (points * scale).round() as i32;
    let (cx, cy) = button.center();
    let center = cx.clamp(image.left, image.right.max(image.left));
    let lower = cy > image.center().1;
    let top = if lower {
        // La capsule finit juste au-dessus du bouton.
        button.top - px(BAR_GAP_POINTS) - px(BAR_PAD_POINTS + BAR_CAPSULE_POINTS)
    } else {
        // La capsule commence juste sous le bouton.
        button.bottom + px(BAR_GAP_POINTS) - px(BAR_PAD_POINTS)
    };
    // La capsule entière dans l'image.
    let highest = image.top;
    let lowest = (image.bottom - px(BAR_PAD_POINTS + BAR_CAPSULE_POINTS)).max(highest);
    (center, top.clamp(highest, lowest))
}

/// La colonne ouverte par le bouton (docs/link-ui.md, « Bouton flottant »,
/// « Clic » ; retour du 03/12/2026 : une barre en ligne loin du bord haut
/// gênait) : à 8 points du bouton, de son côté.
pub const COLUMN_GAP_POINTS: f64 = 8.0;
/// Sa largeur : celle de sa plus longue ligne, de 220 à 320 points.
pub const COLUMN_MIN_POINTS: f64 = 220.0;
pub const COLUMN_MAX_POINTS: f64 = 320.0;
/// La marge de la fenêtre de la barre autour de la colonne (son ombre), en points.
pub const COLUMN_PAD_POINTS: f64 = 6.0;

/// Où se pose la colonne (mêmes pixels que `button` et `image`) pour une
/// colonne de `width` × `height` points, et de quel côté du bouton : à
/// droite quand il est dans la moitié gauche de l'image, à gauche sinon ; en
/// haut alignée sur le haut du bouton, remontée autant qu'il faut pour rester
/// dans l'image ; plus haute que l'image, elle en prend la hauteur (elle
/// défile). Jamais hors de l'image.
pub fn column_rect(button: Rect, image: Rect, scale: f64, width: f64, height: f64) -> (Rect, bool) {
    let px = |points: f64| (points * scale).round() as i32;
    let right = button.center().0 < image.center().0;
    let w = px(width.clamp(COLUMN_MIN_POINTS, COLUMN_MAX_POINTS)).min(image.width()).max(1);
    let h = px(height.max(1.0)).min(image.height()).max(1);
    let gap = px(COLUMN_GAP_POINTS);
    let left = if right { button.right + gap } else { button.left - gap - w };
    let left = left.clamp(image.left, (image.right - w).max(image.left));
    let top = button.top.min(image.bottom - h).max(image.top);
    (Rect { left, top, right: left + w, bottom: top + h }, right)
}

/// La pastille à cette échelle : son diamètre en pixels et ses pixels en
/// BGRA prémultiplié, de haut en bas (pour `UpdateLayeredWindow`). Un disque
/// du fond de la barre, son liseré d'un pixel, le symbole de KyberNow Link
/// en blanc au milieu ; rien hors du disque (le clic y traverse). `active` :
/// la barre est ouverte, la pastille s'inverse (fond clair, symbole sombre).
pub fn pixels(scale: f32, active: bool) -> (i32, Vec<u8>) {
    let size = size_px(scale) as u32;
    let symbol = ((SYMBOL_POINTS * scale).round() as u32).clamp(1, size);
    let (bg, mark_rgb) = if active { (ACTIVE_BACKGROUND, ACTIVE_MARK) } else { (BACKGROUND, [255, 255, 255]) };
    let mark = glyph::rgba(symbol, glyph::Look::Lit, mark_rgb);
    let offset = (size - symbol) / 2;
    let r = f64::from(size) / 2.0;
    let ring = r - scale.max(1.0) as f64;
    let n = SAMPLES;
    let mut out = vec![0u8; (size * size * 4) as usize];
    for py in 0..size {
        for px in 0..size {
            // Part du pixel dans le disque, et dans son liseré.
            let (mut disc, mut edge) = (0u32, 0u32);
            for sy in 0..n {
                for sx in 0..n {
                    let x = f64::from(px) + (f64::from(sx) + 0.5) / f64::from(n) - r;
                    let y = f64::from(py) + (f64::from(sy) + 0.5) / f64::from(n) - r;
                    let d = x * x + y * y;
                    if d <= r * r {
                        disc += 1;
                        edge += u32::from(d > ring * ring);
                    }
                }
            }
            let total = f64::from(n * n);
            let a = f64::from(disc) / total * BACKGROUND_ALPHA;
            let border = if disc == 0 { 0.0 } else { f64::from(edge) / f64::from(disc) };
            // Fond et liseré, prémultipliés.
            let mut c = [0f64; 3];
            for (i, v) in c.iter_mut().enumerate() {
                *v = (f64::from(bg[i]) * (1.0 - border) + f64::from(BORDER[i]) * border) / 255.0 * a;
            }
            let mut alpha = a;
            // Le symbole par-dessus, de sa couleur.
            if (offset..offset + symbol).contains(&px) && (offset..offset + symbol).contains(&py) {
                let o = (((py - offset) * symbol + (px - offset)) * 4 + 3) as usize;
                let s = f64::from(mark[o]) / 255.0;
                for (i, v) in c.iter_mut().enumerate() {
                    *v = s * f64::from(mark_rgb[i]) / 255.0 + *v * (1.0 - s);
                }
                alpha = s + alpha * (1.0 - s);
            }
            let o = ((py * size + px) * 4) as usize;
            // BGRA.
            out[o] = (c[2] * 255.0).round() as u8;
            out[o + 1] = (c[1] * 255.0).round() as u8;
            out[o + 2] = (c[0] * 255.0).round() as u8;
            out[o + 3] = (alpha * 255.0).round() as u8;
        }
    }
    (size as i32, out)
}

/// La fenêtre de la pastille, sur le fil de la fenêtre de session qui la
/// porte (elle en reçoit les messages) : une fenêtre à couches sans
/// activation, posée au-dessus de l'image. Le clic et le glisser restent à
/// elle (rien ne part à l'ordinateur) ; elle les dit à la fenêtre qui la
/// porte par [`win::WM_APP_FLOATING`].
#[cfg(windows)]
pub mod win {
    use super::{HOVER_ALPHA, IDLE_ALPHA, Rect, clamp, fraction, is_drag, pixels, position, size_px};
    use std::cell::RefCell;
    use std::sync::OnceLock;

    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Controls::WM_MOUSELEAVE;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::w;

    use crate::hint::{Hint, Look, Place};

    /// Posté à la fenêtre qui porte la pastille : `wParam` = [`CLICKED`] ou [`MOVED`].
    pub const WM_APP_FLOATING: u32 = WM_APP + 20;
    /// Appui et relâchement sans déplacement : la barre s'ouvre.
    pub const CLICKED: usize = 0;
    /// Glissée puis relâchée : sa place est à garder ([`FloatingButton::fraction`]).
    pub const MOVED: usize = 1;
    /// L'infobulle vient après ce temps de survol.
    const TIMER_TIP: usize = 1;
    const TIP_DELAY_MS: u32 = 600;

    /// Ce que la pastille sait d'elle (lu par ses messages).
    struct State {
        hwnd: isize,
        owner: isize,
        /// L'image de la session, en pixels de l'écran (le glisser y reste).
        image: Rect,
        /// L'échelle de son dessin en place.
        scale: f32,
        size: i32,
        alpha: u8,
        /// La barre est ouverte : la pastille est inversée (et pleine).
        active: bool,
        /// Appui en cours : le pointeur (écran) et le coin de la pastille à cet instant.
        press: Option<(POINT, (i32, i32))>,
        dragging: bool,
        hover: bool,
        tip_text: String,
        tip: Option<Hint>,
    }

    thread_local! {
        static STATES: RefCell<Vec<State>> = const { RefCell::new(Vec::new()) };
    }

    fn with_state<T>(hwnd: HWND, f: impl FnOnce(&mut State) -> T) -> Option<T> {
        STATES.with(|all| all.borrow_mut().iter_mut().find(|s| s.hwnd == hwnd.0 as isize).map(f))
    }

    fn register() -> bool {
        static DONE: OnceLock<bool> = OnceLock::new();
        *DONE.get_or_init(|| unsafe {
            let Ok(instance) = GetModuleHandleW(None) else { return false };
            let class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(button_proc),
                hInstance: instance.into(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: w!("KyberNowFloatingButton"),
                ..Default::default()
            };
            RegisterClassExW(&class) != 0
        })
    }

    /// Le dessin de la pastille à sa place `(x, y)` (pixels de l'écran), à
    /// cette échelle et cette opacité ; `active` : inversée (barre ouverte).
    fn paint(hwnd: HWND, (x, y): (i32, i32), scale: f32, alpha: u8, active: bool) {
        let (size, px) = pixels(scale, active);
        unsafe {
            let screen = GetDC(None);
            let mem = CreateCompatibleDC(Some(screen));
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: size,
                    // De haut en bas.
                    biHeight: -size,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            if let Ok(bmp) = CreateDIBSection(Some(mem), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
                if !bits.is_null() {
                    std::ptr::copy_nonoverlapping(px.as_ptr(), bits as *mut u8, px.len());
                }
                let old = SelectObject(mem, bmp.into());
                // AC_SRC_OVER, pixels à alpha prémultiplié (AC_SRC_ALPHA).
                let blend = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: 1 };
                let dst = POINT { x, y };
                let sz = SIZE { cx: size, cy: size };
                let src = POINT { x: 0, y: 0 };
                let _ = UpdateLayeredWindow(hwnd, Some(screen), Some(&dst), Some(&sz), Some(mem), Some(&src), COLORREF(0), Some(&blend), ULW_ALPHA);
                SelectObject(mem, old);
                let _ = DeleteObject(bmp.into());
            }
            let _ = DeleteDC(mem);
            ReleaseDC(None, screen);
        }
    }

    /// Seulement l'opacité (survol), le dessin et la place gardés.
    fn set_alpha(hwnd: HWND, alpha: u8) {
        let blend = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: 1 };
        unsafe {
            let _ = UpdateLayeredWindow(hwnd, None, None, None, None, None, COLORREF(0), Some(&blend), ULW_ALPHA);
        }
    }

    pub struct FloatingButton {
        hwnd: isize,
        owner: isize,
    }

    impl FloatingButton {
        /// Une pastille portée par `owner` (cachée tant que rien ne la montre) ;
        /// `tip` : son infobulle.
        pub fn new(owner: HWND, tip: &str) -> FloatingButton {
            let hwnd = if register() {
                unsafe {
                    let instance = GetModuleHandleW(None).ok();
                    CreateWindowExW(
                        WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                        w!("KyberNowFloatingButton"),
                        w!(""),
                        WS_POPUP,
                        0,
                        0,
                        10,
                        10,
                        Some(owner),
                        None,
                        instance.map(Into::into),
                        None,
                    )
                    .unwrap_or_default()
                }
            } else {
                HWND::default()
            };
            if !hwnd.0.is_null() {
                STATES.with(|all| {
                    all.borrow_mut().push(State {
                        hwnd: hwnd.0 as isize,
                        owner: owner.0 as isize,
                        image: Rect::default(),
                        scale: 0.0,
                        size: 0,
                        alpha: IDLE_ALPHA,
                        active: false,
                        press: None,
                        dragging: false,
                        hover: false,
                        tip_text: tip.to_string(),
                        tip: None,
                    })
                });
            }
            FloatingButton { hwnd: hwnd.0 as isize, owner: owner.0 as isize }
        }

        /// La fenêtre qui la porte.
        pub fn owner(&self) -> HWND {
            HWND(self.owner as *mut _)
        }

        fn hwnd(&self) -> HWND {
            HWND(self.hwnd as *mut _)
        }

        /// Encore là (Windows la détruit avec la fenêtre qui la porte).
        pub fn alive(&self) -> bool {
            self.hwnd != 0 && unsafe { IsWindow(Some(self.hwnd())).as_bool() }
        }

        /// Montrée sur l'image `image` (pixels de l'écran) à sa place gardée
        /// `at` (sinon en haut à gauche), à l'échelle `scale` de son écran ;
        /// `None` : cachée. `active` : la barre est ouverte, la pastille
        /// s'inverse (fond clair, symbole sombre) et reste pleine. Rappelée
        /// quand la fenêtre qui la porte bouge ou change de taille : la
        /// pastille reste dans l'image. Pendant un glisser, seule l'image
        /// change (le glisser décide de la place).
        pub fn show(&mut self, image: Option<Rect>, at: Option<[f32; 2]>, scale: f32, active: bool) {
            if !self.alive() {
                return;
            }
            let hwnd = self.hwnd();
            let Some(image) = image else {
                unsafe {
                    if GetCapture() == hwnd {
                        let _ = ReleaseCapture();
                    }
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
                with_state(hwnd, |s| {
                    s.press = None;
                    s.dragging = false;
                    s.active = false;
                    leave(s);
                });
                return;
            };
            let Some((dragging, rendered, alpha, was_active)) = with_state(hwnd, |s| {
                s.image = image;
                (s.dragging, s.scale, s.alpha, s.active)
            }) else {
                return;
            };
            if dragging {
                return;
            }
            let size = size_px(scale);
            let at = position(image, size, scale, at);
            let visible = unsafe { IsWindowVisible(hwnd).as_bool() };
            // Barre ouverte : pleine, même sans survol.
            let alpha = if active { HOVER_ALPHA } else { alpha };
            if rendered != scale || was_active != active || !visible {
                paint(hwnd, at, scale, alpha, active);
                with_state(hwnd, |s| {
                    s.scale = scale;
                    s.size = size;
                    s.active = active;
                });
            } else {
                unsafe {
                    let _ = SetWindowPos(hwnd, None, at.0, at.1, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                }
            }
            if !visible {
                unsafe {
                    let _ = ShowWindow(hwnd, SW_SHOWNA);
                }
            }
            self.keep_above_owner();
        }

        /// Toujours juste au-dessus de la fenêtre qui la porte, à chaque
        /// placement (plein écran, fenêtre, taille, écran) : une fenêtre
        /// possédée l'est d'ordinaire, mais une fenêtre portée devant sans
        /// emmener les siennes (`SWP_NOOWNERZORDER`) la recouvrait, et la
        /// pastille restait cachée derrière l'image (retour du 03/12/2026, après
        /// plein écran, fenêtre, puis plein écran). Rien si elle y est déjà.
        fn keep_above_owner(&self) {
            let (hwnd, owner) = (self.hwnd(), self.owner());
            unsafe {
                // De la fenêtre qui la porte vers le haut : la pastille y est-elle ?
                let mut above = GetWindow(owner, GW_HWNDPREV).ok().filter(|w| !w.0.is_null());
                let first = above;
                for _ in 0..256 {
                    match above {
                        Some(w) if w == hwnd => return,
                        Some(w) => above = GetWindow(w, GW_HWNDPREV).ok().filter(|w| !w.0.is_null()),
                        None => break,
                    }
                }
                // Juste au-dessus d'elle : sous la fenêtre qui la précède, sauf si
                // celle-ci est toujours au premier plan (la barre, une autre app) :
                // alors en tête des fenêtres ordinaires, où est la fenêtre qui la porte.
                let topmost = |w: HWND| (GetWindowLongW(w, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0) != 0;
                let after = match first {
                    Some(w) if !topmost(w) => w,
                    _ => HWND_TOP,
                };
                let _ = SetWindowPos(hwnd, Some(after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }

        /// Sa place sur l'écran (pixels), si elle est montrée.
        pub fn rect(&self) -> Option<Rect> {
            if !self.alive() || !unsafe { IsWindowVisible(self.hwnd()).as_bool() } {
                return None;
            }
            let mut r = RECT::default();
            unsafe { GetWindowRect(self.hwnd(), &mut r) }.ok()?;
            Some(Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom })
        }

        /// Sa place à garder ([`fraction`] de l'image où elle est).
        pub fn fraction(&self) -> Option<[f32; 2]> {
            let r = self.rect()?;
            with_state(self.hwnd(), |s| fraction(s.image, r.width(), (r.left, r.top)))
        }

        pub fn destroy(&self) {
            if self.alive() {
                unsafe {
                    let _ = DestroyWindow(self.hwnd());
                }
            }
            forget(self.hwnd);
        }
    }

    /// Plus de survol : opacité du repos (pleine si la barre est ouverte), infobulle partie.
    fn leave(s: &mut State) {
        s.hover = false;
        let hwnd = HWND(s.hwnd as *mut _);
        unsafe {
            let _ = KillTimer(Some(hwnd), TIMER_TIP);
        }
        let alpha = if s.active { HOVER_ALPHA } else { IDLE_ALPHA };
        if s.alpha != alpha {
            s.alpha = alpha;
            set_alpha(hwnd, alpha);
        }
        hide_tip(s);
    }

    fn hide_tip(s: &mut State) {
        if let Some(t) = s.tip.as_mut() {
            t.show(None);
        }
    }

    /// L'infobulle, sous la pastille (au-dessus dans la moitié basse de l'image).
    fn show_tip(s: &mut State) {
        let hwnd = HWND(s.hwnd as *mut _);
        let owner = HWND(s.owner as *mut _);
        let mut r = RECT::default();
        if unsafe { GetWindowRect(hwnd, &mut r) }.is_err() {
            return;
        }
        let gap = (6.0 * crate::hint::scale_of(owner)).round() as i32;
        let above = (r.top + r.bottom) / 2 > (s.image.top + s.image.bottom) / 2;
        let place = Place::At { x: (r.left + r.right) / 2, y: if above { r.top - gap } else { r.bottom + gap }, above };
        let tip = s.tip.get_or_insert_with(|| Hint::new(owner, place, Look::Text));
        tip.set_place(place);
        let text = s.tip_text.clone();
        tip.show(Some(&text));
    }

    fn forget(hwnd: isize) {
        STATES.with(|all| {
            let mut all = all.borrow_mut();
            for s in all.iter().filter(|s| s.hwnd == hwnd) {
                if let Some(t) = &s.tip {
                    t.destroy();
                }
            }
            all.retain(|s| s.hwnd != hwnd);
        });
    }

    fn post_owner(s: &State, what: usize) {
        unsafe {
            let _ = PostMessageW(Some(HWND(s.owner as *mut _)), WM_APP_FLOATING, WPARAM(what), LPARAM(0));
        }
    }

    /// Rappel de Windows : une panique ne le traverse pas (rattrapée et notée
    /// au journal, `ffi_guard!` du cœur), le corps est `button_proc_body`.
    unsafe extern "system" fn button_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        kybernow_core::ffi_guard!({ unsafe { button_proc_body(hwnd, msg, wparam, lparam) } })
    }

    unsafe fn button_proc_body(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        unsafe {
            match msg {
                WM_LBUTTONDOWN => {
                    let mut p = POINT::default();
                    let mut r = RECT::default();
                    if GetCursorPos(&mut p).is_ok() && GetWindowRect(hwnd, &mut r).is_ok() {
                        with_state(hwnd, |s| {
                            s.press = Some((p, (r.left, r.top)));
                            s.dragging = false;
                            let _ = KillTimer(Some(hwnd), TIMER_TIP);
                            hide_tip(s);
                        });
                        SetCapture(hwnd);
                    }
                    LRESULT(0)
                }
                WM_MOUSEMOVE => {
                    let mut p = POINT::default();
                    let _ = GetCursorPos(&mut p);
                    with_state(hwnd, |s| {
                        if let Some((start, (x0, y0))) = s.press {
                            let (dx, dy) = (p.x - start.x, p.y - start.y);
                            if !s.dragging && is_drag(dx, dy, s.scale.max(1.0)) {
                                s.dragging = true;
                            }
                            if s.dragging {
                                let (x, y) = clamp(s.image, s.size, (x0 + dx, y0 + dy));
                                let _ = SetWindowPos(hwnd, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                            }
                            return;
                        }
                        if !s.hover {
                            s.hover = true;
                            let mut track = TRACKMOUSEEVENT {
                                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                                dwFlags: TME_LEAVE,
                                hwndTrack: hwnd,
                                dwHoverTime: 0,
                            };
                            let _ = TrackMouseEvent(&mut track);
                            s.alpha = HOVER_ALPHA;
                            set_alpha(hwnd, HOVER_ALPHA);
                            SetTimer(Some(hwnd), TIMER_TIP, TIP_DELAY_MS, None);
                        }
                    });
                    LRESULT(0)
                }
                WM_LBUTTONUP => {
                    let ended = with_state(hwnd, |s| {
                        let what = s.press.take().map(|_| if s.dragging { MOVED } else { CLICKED });
                        s.dragging = false;
                        what.map(|w| (w, s.owner))
                    })
                    .flatten();
                    if GetCapture() == hwnd {
                        let _ = ReleaseCapture();
                    }
                    if let Some((what, owner)) = ended {
                        let _ = PostMessageW(Some(HWND(owner as *mut _)), WM_APP_FLOATING, WPARAM(what), LPARAM(0));
                    }
                    LRESULT(0)
                }
                // La souris prise ailleurs pendant un appui (Alt+Tab…) : le
                // glisser s'arrête là où il est, et sa place est gardée.
                WM_CAPTURECHANGED => {
                    with_state(hwnd, |s| {
                        if s.press.take().is_some() && s.dragging {
                            post_owner(s, MOVED);
                        }
                        s.dragging = false;
                    });
                    LRESULT(0)
                }
                WM_MOUSELEAVE => {
                    with_state(hwnd, leave);
                    LRESULT(0)
                }
                WM_TIMER if wparam.0 == TIMER_TIP => {
                    let _ = KillTimer(Some(hwnd), TIMER_TIP);
                    with_state(hwnd, |s| {
                        if s.hover && s.press.is_none() {
                            show_tip(s);
                        }
                    });
                    LRESULT(0)
                }
                // Les autres boutons ne vont pas à l'ordinateur non plus.
                WM_RBUTTONDOWN | WM_RBUTTONUP | WM_MBUTTONDOWN | WM_MBUTTONUP | WM_XBUTTONDOWN | WM_XBUTTONUP | WM_LBUTTONDBLCLK
                | WM_MOUSEWHEEL | WM_MOUSEHWHEEL => LRESULT(0),
                WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
                WM_DESTROY => {
                    forget(hwnd.0 as isize);
                    LRESULT(0)
                }
                _ => DefWindowProcW(hwnd, msg, wparam, lparam),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image() -> Rect {
        Rect { left: 100, top: 50, right: 2020, bottom: 1130 }
    }

    #[test]
    fn place_au_depart() {
        // En haut à gauche, à 16 points des bords (150 % : 24 pixels).
        assert_eq!(position(image(), size_px(1.0), 1.0, None), (116, 66));
        assert_eq!(size_px(1.5), 54);
        assert_eq!(position(image(), size_px(1.5), 1.5, None), (124, 74));
        // Une image plus petite que la pastille : collée au coin.
        let tiny = Rect { left: 0, top: 0, right: 20, bottom: 20 };
        assert_eq!(position(tiny, 36, 1.0, None), (0, 0));
    }

    #[test]
    fn place_gardee() {
        let size = size_px(1.0);
        // Contre le bord bas droit.
        let corner = (image().right - size, image().bottom - size);
        assert_eq!(fraction(image(), size, corner), [1.0, 1.0]);
        assert_eq!(position(image(), size, 1.0, Some([1.0, 1.0])), corner);
        // Aller-retour au milieu.
        let mid = (1000, 500);
        let f = fraction(image(), size, mid);
        assert_eq!(position(image(), size, 1.0, Some(f)), mid);
        // La fenêtre rétrécit : la pastille reste dans l'image, à la même part.
        let small = Rect { left: 0, top: 0, right: 800, bottom: 450 };
        let (x, y) = position(small, size, 1.0, Some([1.0, 1.0]));
        assert_eq!((x + size, y + size), (800, 450));
        // Hors bornes ou illisible : ramenée dans l'image, ou à sa place de départ.
        assert_eq!(position(image(), size, 1.0, Some([-3.0, 7.0])), (image().left, image().bottom - size));
        assert_eq!(position(image(), size, 1.0, Some([f32::NAN, 0.5])), position(image(), size, 1.0, None));
    }

    #[test]
    fn ramenee_dans_l_image() {
        let size = 36;
        assert_eq!(clamp(image(), size, (0, 0)), (100, 50));
        assert_eq!(clamp(image(), size, (5000, 5000)), (2020 - 36, 1130 - 36));
        assert_eq!(clamp(image(), size, (500, 600)), (500, 600));
    }

    #[test]
    fn glisser() {
        // Plus de 4 points : un glisser ; 4 ou moins : un clic.
        assert!(!is_drag(4, 0, 1.0));
        assert!(!is_drag(3, 2, 1.0));
        assert!(is_drag(5, 0, 1.0));
        assert!(is_drag(0, -5, 1.0));
        // À 200 %, 4 points font 8 pixels.
        assert!(!is_drag(8, 0, 2.0));
        assert!(is_drag(9, 0, 2.0));
    }

    #[test]
    fn barre_sous_le_bouton() {
        let b = Rect { left: 116, top: 66, right: 152, bottom: 102 };
        let (center, top) = bar_spot(b, image(), 1.0);
        assert_eq!(center, 134);
        // Capsule 8 points sous le bouton, la fenêtre a 6 points de marge.
        assert_eq!(top, 102 + 8 - 6);
    }

    #[test]
    fn barre_au_dessus_dans_la_moitie_basse() {
        let b = Rect { left: 1000, top: 1000, right: 1036, bottom: 1036 };
        let (center, top) = bar_spot(b, image(), 1.0);
        assert_eq!(center, 1018);
        // La capsule (52 points sous 6 de marge) finit 8 points au-dessus du bouton.
        assert_eq!(top + 6 + 52, 1000 - 8);
    }

    #[test]
    fn barre_dans_l_image() {
        // Bouton tout en bas d'une image basse : la capsule ne dépasse pas en haut.
        let low = Rect { left: 0, top: 0, right: 600, bottom: 70 };
        let b = Rect { left: 0, top: 40, right: 36, bottom: 70 };
        assert_eq!(bar_spot(b, low, 1.0).1, 0);
        // Bouton en haut d'une image juste assez haute : pas plus bas que l'image.
        let short = Rect { left: 0, top: 0, right: 600, bottom: 100 };
        let b = Rect { left: 0, top: 0, right: 36, bottom: 36 };
        let (_, top) = bar_spot(b, short, 1.0);
        assert!(top + 6 + 52 <= 100);
        // Le milieu reste dans l'image.
        let b = Rect { left: -50, top: 0, right: -14, bottom: 36 };
        assert_eq!(bar_spot(b, image(), 1.0).0, image().left);
    }

    #[test]
    fn colonne_a_droite_dans_la_moitie_gauche() {
        let b = Rect { left: 116, top: 66, right: 152, bottom: 102 };
        let (c, right) = column_rect(b, image(), 1.0, 260.0, 400.0);
        assert!(right);
        // 8 points à droite du bouton, alignée sur son haut.
        assert_eq!((c.left, c.top, c.width(), c.height()), (152 + 8, 66, 260, 400));
        // À 150 % : tout en pixels.
        let (c, _) = column_rect(b, image(), 1.5, 260.0, 400.0);
        assert_eq!((c.left, c.width(), c.height()), (152 + 12, 390, 600));
    }

    #[test]
    fn colonne_a_gauche_dans_la_moitie_droite() {
        let b = Rect { left: 1900, top: 200, right: 1936, bottom: 236 };
        let (c, right) = column_rect(b, image(), 1.0, 300.0, 500.0);
        assert!(!right);
        assert_eq!((c.right, c.top), (1900 - 8, 200));
    }

    #[test]
    fn colonne_bornee_et_dans_l_image() {
        let b = Rect { left: 116, top: 66, right: 152, bottom: 102 };
        // Largeur de 220 à 320 points.
        assert_eq!(column_rect(b, image(), 1.0, 120.0, 300.0).0.width(), 220);
        assert_eq!(column_rect(b, image(), 1.0, 900.0, 300.0).0.width(), 320);
        // Bouton en bas : remontée pour tenir dans l'image.
        let low = Rect { left: 116, top: 1080, right: 152, bottom: 1116 };
        let (c, _) = column_rect(low, image(), 1.0, 260.0, 600.0);
        assert_eq!(c.bottom, image().bottom);
        assert_eq!(c.top, image().bottom - 600);
        // Plus haute que l'image : elle en prend la hauteur (elle défile).
        let short = Rect { left: 0, top: 0, right: 1280, bottom: 300 };
        let b = Rect { left: 16, top: 100, right: 52, bottom: 136 };
        let (c, _) = column_rect(b, short, 1.0, 260.0, 700.0);
        assert_eq!((c.top, c.height()), (0, 300));
        // Image étroite : la colonne n'en sort pas à droite.
        let narrow = Rect { left: 0, top: 0, right: 300, bottom: 800 };
        let b = Rect { left: 16, top: 16, right: 52, bottom: 52 };
        let (c, _) = column_rect(b, narrow, 1.0, 260.0, 400.0);
        assert_eq!(c.right, 300);
    }

    #[test]
    fn dessin() {
        for scale in [1.0f32, 1.25, 1.5, 2.0] {
            for active in [false, true] {
                let (size, px) = pixels(scale, active);
                assert_eq!(size, size_px(scale));
                assert_eq!(px.len(), (size * size * 4) as usize);
                let at = |x: i32, y: i32| &px[((y * size + x) * 4) as usize..((y * size + x) * 4 + 4) as usize];
                // Rien aux coins (hors du disque : le clic y traverse).
                for (x, y) in [(0, 0), (size - 1, 0), (0, size - 1), (size - 1, size - 1)] {
                    assert_eq!(at(x, y), [0, 0, 0, 0], "{scale} active={active}");
                }
                // Le fond près du bord, à 90 % : celui de la barre, ou clair inversé.
                let bg = at(size / 2, (3.0 * scale) as i32 + 1);
                assert_eq!(bg[3], (0.9f64 * 255.0).round() as u8, "{scale} active={active}");
                if active {
                    assert!(bg[0] > 200 && bg[1] > 200 && bg[2] > 200, "{scale}");
                } else {
                    assert!(bg[0] < 30 && bg[1] < 30 && bg[2] < 30, "{scale}");
                }
                // Le symbole, plein, dans la moitié basse droite (vous) : BGRA.
                let s = at(size / 2 + size / 8, size / 2 + size / 8);
                let want = if active { [18, 13, 9, 255] } else { [255, 255, 255, 255] };
                assert_eq!(s, want, "{scale} active={active}");
                // Prémultiplié : aucune couleur au-dessus de son alpha.
                assert!(px.chunks(4).all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]));
            }
        }
    }
}
