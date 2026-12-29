//! « Bouton flottant » (docs/link-ui.md, « La session ») : une plaque de verre de 48 points sur l'image de la
//! session (écran principal), un seul coin coupé, tourné vers l'image, le symbole de KyberNow Link au milieu.
//! Elle se glisse et se lance : lâchée, elle rejoint le bord le plus proche, ou un coin à moins de 84 points.
//! Au repos depuis 2,8 s, elle s'efface à moitié ; ses signes (enregistrement, réseau faible, micro, caméra),
//! accolés du côté de l'image, jamais. Un clic ouvre la barre en colonne à côté d'elle. Sa place est gardée
//! pour l'ordinateur sur ce PC (`Computer::button_at`). Le bord haut n'ouvre plus la barre
//! (`window.rs`, `App::edge_ready`).
//!
//! Les règles (place, élan, ressort, dessin) sans rien de Windows, testées sur le Mac ; la fenêtre de Windows
//! dans [`win`]. Ses pièces viennent de la page de la barre ([`Face`]) : même tracé que les maquettes.

/// Côté de la pastille et marge aux bords, en points.
pub const SIZE_POINTS: f32 = 48.0;
pub const MARGIN_POINTS: f32 = 12.0;
/// Un appui suivi d'un déplacement de plus de 5 points est un glisser.
pub const DRAG_POINTS: f32 = 5.0;
/// Lâchée à moins de cette distance d'un coin, en points, elle y va.
const CORNER_POINTS: f32 = 84.0;
/// L'élan : elle continue pendant ce temps à sa vitesse, en millisecondes.
const THROW_MS: f32 = 140.0;
/// Écart entre la pastille et ses signes, en points.
const SIGNS_GAP_POINTS: f32 = 5.0;
/// Au repos, ce qui reste de la plaque et du symbole.
const REST_PLATE: f32 = 0.42;
const REST_MARK: f32 = 0.6;
/// Elle se range en ce temps.
pub const SETTLE_MS: f32 = 560.0;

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
}

/// Son côté en pixels, à cette échelle d'écran (1,5 : 150 %).
pub fn size_px(scale: f32) -> i32 {
    (SIZE_POINTS * scale).round().max(1.0) as i32
}

/// La place libre, marges comprises : son premier point et son étendue.
fn free(image: Rect, size: i32, scale: f32) -> ((i32, i32), (f32, f32)) {
    let m = (MARGIN_POINTS * scale).round() as i32;
    ((image.left + m, image.top + m), ((image.width() - 2 * m - size).max(0) as f32, (image.height() - 2 * m - size).max(0) as f32))
}

/// Son coin haut gauche (mêmes pixels que `image`) à sa place gardée (`at`, fractions de la place libre), en haut
/// à gauche sinon.
pub fn position(image: Rect, size: i32, scale: f32, at: Option<[f32; 2]>) -> (i32, i32) {
    let [fx, fy] = at.filter(|[x, y]| x.is_finite() && y.is_finite()).unwrap_or_default();
    let ((x, y), (w, h)) = free(image, size, scale);
    (x + (fx.clamp(0.0, 1.0) * w).round() as i32, y + (fy.clamp(0.0, 1.0) * h).round() as i32)
}

/// Pendant un glisser : à 4 points des bords au plus.
pub fn clamp(image: Rect, size: i32, scale: f32, (x, y): (i32, i32)) -> (i32, i32) {
    let m = (4.0 * scale).round() as i32;
    (x.clamp(image.left + m, (image.right - size - m).max(image.left + m)), y.clamp(image.top + m, (image.bottom - size - m).max(image.top + m)))
}

/// Un appui suivi de ce déplacement (pixels) est un glisser.
pub fn is_drag(dx: i32, dy: i32, scale: f32) -> bool {
    let limit = DRAG_POINTS * scale;
    ((dx * dx + dy * dy) as f32) > limit * limit
}

/// Lâchée ici avec cette vitesse (pixels par milliseconde) : la place où elle va se ranger, contre le bord le plus
/// proche, dans le coin s'il est tout près.
pub fn land(image: Rect, size: i32, scale: f32, (x, y): (i32, i32), (vx, vy): (f32, f32)) -> [f32; 2] {
    let ((x0, y0), (w, h)) = free(image, size, scale);
    let (w, h) = (w.max(1.0), h.max(1.0));
    let x = ((x - x0) as f32 + vx * THROW_MS).clamp(0.0, w);
    let y = ((y - y0) as f32 + vy * THROW_MS).clamp(0.0, h);
    let corner = CORNER_POINTS * scale;
    // Le long du bord choisi : le coin, s'il est à portée.
    let along = |v: f32, len: f32| if v < corner { 0.0 } else if len - v < corner { 1.0 } else { v / len };
    let near = x.min(w - x).min(y).min(h - y);
    if near == x || near == w - x {
        [if near == x { 0.0 } else { 1.0 }, along(y, h)]
    } else {
        [along(x, w), if near == y { 0.0 } else { 1.0 }]
    }
}

/// Un ressort amorti : la part du chemin faite à la part `t` du temps (0 à 1). Il se range sans rebondir.
pub fn spring(t: f32) -> f32 {
    if t >= 1.0 {
        return 1.0;
    }
    let (x, z) = (t.max(0.0) * 7.2, 0.8f32);
    let w = (1.0 - z * z).sqrt();
    1.0 - (-z * x).exp() * ((w * x).cos() + z / w * (w * x).sin())
}

/// Une image : pixels RVBA déjà multipliés par leur opacité.
#[derive(Clone, Default, PartialEq)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Bitmap {
    pub fn new(width: u32, height: u32, pixels: Vec<u8>) -> Option<Self> {
        (width <= 2048 && height <= 512 && pixels.len() == (width * height * 4) as usize).then_some(Self { width, height, pixels })
    }

    /// Pose `other` par-dessus, son coin haut gauche en `(x, y)`, à cette opacité.
    fn over(&mut self, other: &Bitmap, (x, y): (i32, i32), opacity: f32) {
        for sy in 0..other.height as i32 {
            for sx in 0..other.width as i32 {
                let (dx, dy) = (x + sx, y + sy);
                if dx < 0 || dy < 0 || dx >= self.width as i32 || dy >= self.height as i32 {
                    continue;
                }
                let s = ((sy as u32 * other.width + sx as u32) * 4) as usize;
                let d = ((dy as u32 * self.width + dx as u32) * 4) as usize;
                let left = 1.0 - f32::from(other.pixels[s + 3]) / 255.0 * opacity;
                for i in 0..4 {
                    let v = f32::from(other.pixels[s + i]) * opacity + f32::from(self.pixels[d + i]) * left;
                    self.pixels[d + i] = v.round().min(255.0) as u8;
                }
            }
        }
    }
}

/// La plaque : au repos ou vue, survolée, tenue ou barre ouverte.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Plate {
    #[default]
    Calm,
    Hover,
    Lit,
}

/// Les pièces de la pastille, dessinées par la page à l'échelle de l'écran.
#[derive(Clone, Default, PartialEq)]
pub struct Face {
    pub scale: f32,
    /// `Plate` × coin coupé en bas à droite, puis en haut à gauche.
    pub plates: Vec<Bitmap>,
    pub mark: Bitmap,
    /// Ses signes, côte à côte ; vide : aucun.
    pub signs: Bitmap,
}

/// La pastille entière, et où est sa plaque dedans : les signes sont du côté de l'image. `rest` : 0 vue, 1 au repos.
pub fn compose(face: &Face, plate: Plate, [fx, fy]: [f32; 2], rest: f32) -> (Bitmap, i32) {
    let size = size_px(face.scale);
    let gap = (SIGNS_GAP_POINTS * face.scale).round() as i32;
    let signs = if plate == Plate::Lit || face.signs.width == 0 { 0 } else { face.signs.width as i32 + gap };
    let left = if fx > 0.5 { signs } else { 0 };
    let (w, h) = ((size + signs) as u32, size as u32);
    let mut out = Bitmap { width: w, height: h, pixels: vec![0; (w * h * 4) as usize] };
    let faded = |to: f32| 1.0 + (to - 1.0) * rest.clamp(0.0, 1.0);
    let turned = usize::from(fx + fy > 1.0);
    if let Some(p) = face.plates.get(plate as usize * 2 + turned) {
        out.over(p, (left, 0), faded(REST_PLATE));
    }
    out.over(&face.mark, (left, 0), faded(REST_MARK));
    if signs > 0 {
        out.over(&face.signs, (if left > 0 { 0 } else { size + gap }, (size - face.signs.height as i32) / 2), 1.0);
    }
    (out, left)
}

/// La fenêtre de la pastille, sur le fil de la fenêtre de session qui la
/// porte (elle en reçoit les messages) : une fenêtre à couches sans
/// activation, posée au-dessus de l'image. Le clic et le glisser restent à
/// elle (rien ne part à l'ordinateur) ; elle les dit à la fenêtre qui la
/// porte par [`win::WM_APP_FLOATING`].
#[cfg(windows)]
pub mod win {
    use super::{Face, Plate, Rect, SETTLE_MS, clamp, compose, is_drag, land, position, size_px, spring};
    use std::cell::RefCell;
    use std::sync::{Arc, OnceLock};
    use std::time::Instant;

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
    /// Glissée puis relâchée : sa place est à garder ([`FloatingButton::at`]).
    pub const MOVED: usize = 1;
    /// L'infobulle vient après ce temps de survol.
    const TIMER_TIP: usize = 1;
    const TIP_DELAY_MS: u32 = 600;
    /// Personne ne l'approche : elle s'efface à moitié.
    const TIMER_REST: usize = 2;
    const REST_MS: u32 = 2800;
    /// Un geste court (elle se range, elle s'efface) : une image toutes les 16 ms, rien le reste du temps.
    const TIMER_MOVE: usize = 3;
    const FRAME_MS: u32 = 16;
    const FADE_MS: f32 = 500.0;

    /// Ce que la pastille sait d'elle (lu par ses messages).
    struct State {
        hwnd: isize,
        owner: isize,
        /// L'image de la session, en pixels de l'écran (le glisser y reste).
        image: Rect,
        face: Arc<Face>,
        /// Sa place (fractions de la place libre) et le coin haut gauche de sa plaque, en ce moment.
        at: [f32; 2],
        spot: (i32, i32),
        /// La barre est ouverte.
        active: bool,
        /// Appui en cours : le pointeur (écran) et le coin de la plaque à cet instant.
        press: Option<(POINT, (i32, i32))>,
        dragging: bool,
        /// Les derniers points du glisser : son élan.
        trail: Vec<(Instant, POINT)>,
        hover: bool,
        /// Elle se range : d'où elle part, et quand.
        settling: Option<((i32, i32), Instant)>,
        /// Son effacement : la part faite (0 vue, 1 au repos), et vers où il va depuis quand.
        rest: f32,
        fading: Option<(f32, f32, Instant)>,
        tip_text: String,
        tip: Option<Hint>,
    }

    impl State {
        fn plate(&self) -> Plate {
            if self.active || self.dragging {
                Plate::Lit
            } else if self.hover {
                Plate::Hover
            } else {
                Plate::Calm
            }
        }

        fn size(&self) -> i32 {
            size_px(self.face.scale)
        }

        fn paint(&self) {
            let (image, left) = compose(&self.face, self.plate(), self.at, self.rest);
            put(HWND(self.hwnd as *mut _), (self.spot.0 - left, self.spot.1), &image);
        }

        /// On l'approche, on la touche : elle se montre, puis le compte repart.
        fn wake(&mut self) {
            unsafe {
                SetTimer(Some(HWND(self.hwnd as *mut _)), TIMER_REST, REST_MS, None);
            }
            self.fade(0.0);
        }

        fn fade(&mut self, to: f32) {
            if self.fading.map_or(self.rest, |f| f.1) == to {
                return;
            }
            self.fading = Some((self.rest, to, Instant::now()));
            self.animate();
        }

        fn animate(&self) {
            unsafe {
                SetTimer(Some(HWND(self.hwnd as *mut _)), TIMER_MOVE, FRAME_MS, None);
            }
        }

        /// Va se ranger à sa place, en ressort, sauf « Animations réduites ».
        fn settle(&mut self, from: (i32, i32)) {
            if crate::system::calm() {
                self.spot = position(self.image, self.size(), self.face.scale, Some(self.at));
                self.paint();
            } else {
                self.settling = Some((from, Instant::now()));
                self.animate();
            }
        }

        /// Une image d'un geste ; faux quand il n'y en a plus.
        fn step(&mut self) -> bool {
            if let Some((from, since)) = self.settling {
                let to = position(self.image, self.size(), self.face.scale, Some(self.at));
                let t = since.elapsed().as_secs_f32() * 1000.0 / SETTLE_MS;
                let k = spring(t);
                self.spot = (from.0 + ((to.0 - from.0) as f32 * k).round() as i32, from.1 + ((to.1 - from.1) as f32 * k).round() as i32);
                if t >= 1.0 {
                    self.settling = None;
                }
            }
            if let Some((from, to, since)) = self.fading {
                let t = (since.elapsed().as_secs_f32() * 1000.0 / FADE_MS).min(1.0);
                self.rest = from + (to - from) * (1.0 - (1.0 - t) * (1.0 - t));
                if t >= 1.0 {
                    self.fading = None;
                }
            }
            self.paint();
            self.settling.is_some() || self.fading.is_some()
        }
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

    /// L'image de la pastille à sa place (pixels de l'écran).
    fn put(hwnd: HWND, (x, y): (i32, i32), image: &super::Bitmap) {
        let (width, height) = (image.width as i32, image.height as i32);
        if width == 0 || height == 0 {
            return;
        }
        unsafe {
            let screen = GetDC(None);
            let mem = CreateCompatibleDC(Some(screen));
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    // De haut en bas.
                    biHeight: -height,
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
                    // RVBA vers BVRA.
                    let out = std::slice::from_raw_parts_mut(bits as *mut u8, image.pixels.len());
                    for (o, i) in out.chunks_exact_mut(4).zip(image.pixels.chunks_exact(4)) {
                        o.copy_from_slice(&[i[2], i[1], i[0], i[3]]);
                    }
                }
                let old = SelectObject(mem, bmp.into());
                // AC_SRC_OVER, pixels à alpha prémultiplié (AC_SRC_ALPHA).
                let blend = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 };
                let dst = POINT { x, y };
                let sz = SIZE { cx: width, cy: height };
                let src = POINT { x: 0, y: 0 };
                let _ = UpdateLayeredWindow(hwnd, Some(screen), Some(&dst), Some(&sz), Some(mem), Some(&src), COLORREF(0), Some(&blend), ULW_ALPHA);
                SelectObject(mem, old);
                let _ = DeleteObject(bmp.into());
            }
            let _ = DeleteDC(mem);
            ReleaseDC(None, screen);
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
                        face: Arc::default(),
                        at: [0.0; 2],
                        spot: (0, 0),
                        active: false,
                        press: None,
                        dragging: false,
                        trail: Vec::new(),
                        hover: false,
                        settling: None,
                        rest: 0.0,
                        fading: None,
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

        /// Montrée sur l'image `image` (pixels de l'écran) à sa place gardée `at`, avec ses pièces ; `None` : cachée.
        /// `active` : la barre est ouverte. Rappelée quand la fenêtre qui la porte bouge ou change de taille, quand
        /// un signe vient ou part. Pendant un glisser ou un geste, seule l'image change.
        pub fn show(&mut self, image: Option<Rect>, at: Option<[f32; 2]>, face: &Arc<Face>, active: bool) {
            if !self.alive() {
                return;
            }
            let hwnd = self.hwnd();
            let Some(image) = image.filter(|_| !face.plates.is_empty()) else {
                unsafe {
                    if GetCapture() == hwnd {
                        let _ = ReleaseCapture();
                    }
                    let _ = KillTimer(Some(hwnd), TIMER_MOVE);
                    let _ = KillTimer(Some(hwnd), TIMER_REST);
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
                with_state(hwnd, |s| {
                    s.press = None;
                    s.dragging = false;
                    s.active = false;
                    s.settling = None;
                    leave(s);
                });
                return;
            };
            let visible = unsafe { IsWindowVisible(hwnd).as_bool() };
            with_state(hwnd, |s| {
                let changed = s.image != image || s.active != active || !Arc::ptr_eq(&s.face, face) || !visible;
                let lit = s.active != active;
                s.image = image;
                s.face = face.clone();
                s.active = active;
                if s.dragging || s.settling.is_some() {
                    return;
                }
                s.at = at.unwrap_or_default();
                let spot = position(image, s.size(), face.scale, at);
                if changed || spot != s.spot {
                    s.spot = spot;
                    s.paint();
                }
                if lit || !visible {
                    s.wake();
                }
            });
            if !visible {
                unsafe {
                    let _ = ShowWindow(hwnd, SW_SHOWNA);
                }
            }
            self.keep_above_owner();
        }

        /// Le pointeur passe à cet endroit de l'écran : à moins de 150 points, elle se montre.
        pub fn approach(&self, p: POINT) {
            with_state(self.hwnd(), |s| {
                let half = s.size() / 2;
                let (dx, dy) = ((p.x - s.spot.0 - half) as f32, (p.y - s.spot.1 - half) as f32);
                if s.rest > 0.0 && dx.hypot(dy) < 150.0 * s.face.scale {
                    s.wake();
                }
            });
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

        /// Sa plaque sur l'écran (pixels), si elle est montrée.
        pub fn rect(&self) -> Option<Rect> {
            if !self.alive() || !unsafe { IsWindowVisible(self.hwnd()).as_bool() } {
                return None;
            }
            with_state(self.hwnd(), |s| Rect { left: s.spot.0, top: s.spot.1, right: s.spot.0 + s.size(), bottom: s.spot.1 + s.size() })
        }

        /// Sa place à garder (fractions de la place libre).
        pub fn at(&self) -> Option<[f32; 2]> {
            with_state(self.hwnd(), |s| s.at)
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

    /// Plus de survol : l'infobulle part, le compte du repos reprend.
    fn leave(s: &mut State) {
        let was = std::mem::take(&mut s.hover);
        unsafe {
            let _ = KillTimer(Some(HWND(s.hwnd as *mut _)), TIMER_TIP);
        }
        hide_tip(s);
        if was && !s.face.plates.is_empty() {
            s.paint();
            s.wake();
        }
    }

    /// Lâchée : elle rejoint son bord avec l'élan des derniers points.
    fn release(s: &mut State) {
        let now = Instant::now();
        let speed = match (s.trail.first(), s.trail.last()) {
            // Tenue immobile avant d'être lâchée : pas d'élan.
            (Some(a), Some(b)) if now.duration_since(b.0).as_millis() < 80 => {
                let dt = b.0.duration_since(a.0).as_secs_f32().max(0.016) * 1000.0;
                ((b.1.x - a.1.x) as f32 / dt, (b.1.y - a.1.y) as f32 / dt)
            }
            _ => (0.0, 0.0),
        };
        s.at = land(s.image, s.size(), s.face.scale, s.spot, speed);
        s.trail.clear();
        s.dragging = false;
        s.settle(s.spot);
        s.wake();
    }

    fn hide_tip(s: &mut State) {
        if let Some(t) = s.tip.as_mut() {
            t.show(None);
        }
    }

    /// L'infobulle, sous la pastille (au-dessus dans la moitié basse de l'image).
    fn show_tip(s: &mut State) {
        let owner = HWND(s.owner as *mut _);
        let (left, top, size) = (s.spot.0, s.spot.1, s.size());
        let r = RECT { left, top, right: left + size, bottom: top + size };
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
                    if GetCursorPos(&mut p).is_ok() {
                        with_state(hwnd, |s| {
                            // Reprise au vol pendant qu'elle se range.
                            s.settling = None;
                            s.press = Some((p, s.spot));
                            s.dragging = false;
                            s.trail = vec![(Instant::now(), p)];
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
                            if !s.dragging && is_drag(dx, dy, s.face.scale) {
                                s.dragging = true;
                                s.wake();
                            }
                            if s.dragging {
                                s.trail.push((Instant::now(), p));
                                if s.trail.len() > 6 {
                                    s.trail.remove(0);
                                }
                                s.spot = clamp(s.image, s.size(), s.face.scale, (x0 + dx, y0 + dy));
                                s.paint();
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
                            s.paint();
                            s.wake();
                            SetTimer(Some(hwnd), TIMER_TIP, TIP_DELAY_MS, None);
                        }
                    });
                    LRESULT(0)
                }
                WM_LBUTTONUP => {
                    let ended = with_state(hwnd, |s| {
                        let what = s.press.take().map(|_| if s.dragging { MOVED } else { CLICKED });
                        if s.dragging {
                            release(s);
                        }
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
                            release(s);
                            post_owner(s, MOVED);
                        }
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
                WM_TIMER if wparam.0 == TIMER_REST => {
                    let _ = KillTimer(Some(hwnd), TIMER_REST);
                    with_state(hwnd, |s| {
                        if !s.active && !s.hover && s.press.is_none() {
                            s.fade(1.0);
                        }
                    });
                    LRESULT(0)
                }
                WM_TIMER if wparam.0 == TIMER_MOVE => {
                    if with_state(hwnd, |s| s.step()) != Some(true) {
                        let _ = KillTimer(Some(hwnd), TIMER_MOVE);
                    }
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
    fn place_gardee_et_place_au_depart() {
        assert_eq!(position(image(), 48, 1.0, None), (112, 62), "en haut à gauche, à 12 points des bords");
        assert_eq!(position(image(), 48, 1.0, Some([1.0, 1.0])), (2020 - 60, 1130 - 60));
        assert_eq!(position(image(), 72, 1.5, Some([1.0, 0.0])), (2020 - 18 - 72, 50 + 18), "à 150 %");
        assert_eq!(position(Rect { left: 0, top: 0, right: 40, bottom: 40 }, 48, 1.0, Some([1.0, 1.0])), (12, 12), "image minuscule");
        assert_eq!(position(image(), 48, 1.0, Some([f32::NAN, 0.0])), (112, 62));
    }

    #[test]
    fn lachee_elle_rejoint_un_bord() {
        let at = |x, y, v| land(image(), 48, 1.0, (x, y), v);
        assert_eq!(at(400, 500, (0.0, 0.0))[0], 0.0, "le bord gauche est le plus proche");
        assert_eq!(at(1000, 70, (0.0, 0.0))[1], 0.0, "le bord haut");
        assert_eq!(at(150, 100, (0.0, 0.0)), [0.0, 0.0], "à moins de 84 points d'un coin : le coin");
        assert_eq!(at(1000, 560, (9.0, 0.0))[0], 1.0, "lancée vers la droite, elle y va");
        let middle = at(400, 590, (0.0, 0.0))[1];
        assert!((0.45..0.6).contains(&middle), "elle garde sa hauteur : {middle}");
    }

    #[test]
    fn le_ressort_se_pose_sans_rebondir_loin() {
        assert_eq!(spring(1.0), 1.0);
        assert!(spring(0.0).abs() < 1e-6);
        assert!((0..=100).all(|i| spring(i as f32 / 100.0) < 1.02), "dépassement de 2 % au plus");
    }

    #[test]
    fn les_signes_sont_du_cote_de_l_image() {
        let solid = |w: u32, h: u32, v: u8| Bitmap::new(w, h, vec![v; (w * h * 4) as usize]).unwrap();
        let face = Face { scale: 1.0, plates: vec![solid(48, 48, 255); 6], mark: solid(48, 48, 0), signs: solid(28, 30, 200) };
        let (image, left) = compose(&face, Plate::Calm, [0.0, 0.0], 0.0);
        assert_eq!((image.width, left), (48 + 5 + 28, 0), "à droite de la plaque");
        let (_, left) = compose(&face, Plate::Calm, [1.0, 0.0], 0.0);
        assert_eq!(left, 33, "à gauche contre le bord droit");
        let (image, _) = compose(&face, Plate::Lit, [0.0, 0.0], 0.0);
        assert_eq!(image.width, 48, "barre ouverte : ses signes sont dans la barre");
        let (image, _) = compose(&face, Plate::Calm, [0.0, 0.0], 1.0);
        assert_eq!(image.pixels[3], 107, "au repos, la plaque garde 42 %");
        let sign = ((24 * image.width + 60) * 4 + 3) as usize;
        assert_eq!(image.pixels[sign], 200, "ses signes ne s'effacent jamais");
    }

    #[test]
    fn glisser() {
        assert!(!is_drag(3, 3, 1.0));
        assert!(is_drag(4, 4, 1.0));
        assert!(!is_drag(4, 4, 1.5));
        assert_eq!(clamp(image(), 48, 1.0, (0, 5000)), (104, 1130 - 52), "elle ne sort pas de l'image");
    }
}
