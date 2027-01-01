//! La place des fenêtres quand un écran arrive ou part (docs/ecran-en-plus.md,
//! « Aucune fenêtre ne bouge »).
//!
//! On relève les places juste avant, on suit les fenêtres le temps que le
//! système finisse de les ranger, puis on remet celles qu'il a changées. Ce que
//! la personne déplace au même moment reste où elle l'a mis. L'agent du Mac
//! suit la même règle en Swift (`extra.swift`, `Settling`).
//!
//! Le bureau est derrière [`Desk`] : Windows en vrai, un faux bureau dans les
//! essais.

use std::collections::{HashMap, HashSet};

/// Le temps que met le système à finir de ranger.
pub const SETTLE_MS: u32 = 1500;
const STEP_MS: u32 = 80;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn center(&self) -> (i32, i32) {
        (self.x + self.w / 2, self.y + self.h / 2)
    }
    pub fn holds(&self, (x, y): (i32, i32)) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

/// Où est une fenêtre, et si le système l'a agrandie. Agrandie, elle se rend à
/// cet état sur le même écran ; sa place, elle, appartient au système.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub rect: Rect,
    pub maximized: bool,
}

pub type Places = HashMap<isize, Place>;

pub trait Desk {
    /// Les fenêtres ordinaires qui se voient, réduites exceptées.
    fn windows(&mut self) -> Places;
    fn screens(&mut self) -> Vec<Rect>;
    /// Un bouton de la souris ou une touche de raccourci est enfoncé : ce qui
    /// bouge en ce moment est à la personne.
    fn busy(&mut self) -> bool;
    /// Remet une fenêtre ; faux si l'app ou le système refuse.
    fn put(&mut self, id: isize, to: Place) -> bool;
    fn wait(&mut self, ms: u32);
}

/// Suit les fenêtres après un changement d'écrans, puis remet celles que le
/// système a changées depuis `before`. Un essai par fenêtre. Rend combien.
pub fn settle(desk: &mut impl Desk, before: &Places) -> usize {
    if before.is_empty() {
        return 0;
    }
    let (mut last, mut hers) = (before.clone(), HashSet::new());
    let mut spent = 0;
    loop {
        let (now, busy) = (desk.windows(), desk.busy());
        if busy {
            hers.extend(now.iter().filter(|(id, p)| last.get(id).is_some_and(|l| l != *p)).map(|(id, _)| *id));
        }
        last = now;
        if spent >= SETTLE_MS {
            break;
        }
        desk.wait(STEP_MS);
        spent += STEP_MS;
    }
    let back = to_restore(before, &last, &hers, &desk.screens());
    back.into_iter().filter(|(id, to)| desk.put(*id, *to)).count()
}

/// Ni les fenêtres qui remplissaient un écran (plein écran : au système), ni
/// celles dont l'écran n'est plus là, ni celles fermées entre-temps.
fn to_restore(before: &Places, now: &Places, hers: &HashSet<isize>, screens: &[Rect]) -> Places {
    let wanted = |(id, home): &(&isize, &Place)| {
        let moved = now.get(id).is_some_and(|p| p != *home);
        let full = !home.maximized && screens.contains(&home.rect);
        moved && !full && !hers.contains(id) && screens.iter().any(|s| s.holds(home.rect.center()))
    };
    before.iter().filter(wanted).map(|(id, p)| (*id, *p)).collect()
}

/// Où poser un écran de taille `w` × `h` collé à gauche ou à droite des
/// `others` : contre le plus à gauche (ou à droite), centré sur lui en hauteur,
/// pour que le pointeur passe au milieu de l'un comme de l'autre. Deux écrans
/// l'un sur l'autre : à côté du principal, celui qui est en (0, 0).
pub fn beside(others: &[Rect], (w, h): (i32, i32), left: bool) -> (i32, i32) {
    let edge = |o: &Rect| if left { -o.x } else { o.x + o.w };
    let Some(far) = others.iter().map(edge).max() else { return (0, 0) };
    let next = others.iter().filter(|o| edge(o) == far).max_by_key(|o| (o.x, o.y) == (0, 0));
    (if left { -far - w } else { far }, next.map_or(0, |o| o.y + (o.h - h) / 2))
}

/// L'écran contre lequel `extra` est posé, sinon n'importe lequel.
pub fn next_to(extra: Rect, others: &[Rect]) -> Option<Rect> {
    let shared = |r: &Rect| {
        let touches = r.x == extra.x + extra.w || r.x + r.w == extra.x;
        if touches { (r.y + r.h).min(extra.y + extra.h) - r.y.max(extra.y) } else { i32::MIN }
    };
    others.iter().copied().max_by_key(shared)
}

/// Avant le retrait de l'écran `extra` : ses fenêtres reviennent à leur
/// dernière place (`homes`) ou, à défaut, au même endroit en proportion sur
/// `next`. Rend combien.
pub fn bring_back(desk: &mut impl Desk, extra: Rect, homes: &Places, next: Rect) -> usize {
    let screens: Vec<Rect> = desk.screens().into_iter().filter(|s| *s != extra).collect();
    let there: Vec<(isize, Place)> = desk.windows().into_iter().filter(|(_, p)| extra.holds(p.rect.center())).collect();
    there
        .into_iter()
        .filter(|(id, p)| {
            let home = homes.get(id).copied().filter(|h| screens.iter().any(|s| s.holds(h.rect.center())));
            desk.put(*id, home.unwrap_or(Place { rect: carried(p.rect, extra, next), maximized: p.maximized }))
        })
        .count()
}

/// Le même endroit, en proportion, d'un écran à l'autre ; réduite s'il le faut.
fn carried(r: Rect, from: Rect, to: Rect) -> Rect {
    let (w, h) = (r.w.min(to.w), r.h.min(to.h));
    let along = |at: i32, size: i32, start: i32, room: i32, onto: i32, space: i32, fit: i32| {
        let free = room - size;
        let share = if free > 0 { (f64::from(at - start) / f64::from(free)).clamp(0.0, 1.0) } else { 0.0 };
        onto + (share * f64::from(space - fit)).round() as i32
    };
    Rect { x: along(r.x, r.w, from.x, from.w, to.x, to.w, w), y: along(r.y, r.h, from.y, from.h, to.y, to.h, h), w, h }
}

#[cfg(windows)]
pub mod windows {
    //! Le bureau de Windows, vu par l'agent de la session.

    use std::time::Duration;

    use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
    use windows_sys::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_LBUTTON, VK_LWIN, VK_MENU, VK_RWIN};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GWL_EXSTYLE, GW_OWNER, GetWindow, GetWindowLongPtrW, GetWindowRect, IsIconic, IsWindowVisible, IsZoomed, SW_MAXIMIZE, SW_SHOWNOACTIVATE,
        SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER, SetWindowPos, ShowWindowAsync, WS_EX_TOOLWINDOW,
    };

    use super::{Desk, Place, Places, Rect};

    fn rect(r: &RECT) -> Rect {
        Rect { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top }
    }

    unsafe extern "system" fn window(hwnd: HWND, list: LPARAM) -> i32 {
        unsafe {
            let mut r: RECT = std::mem::zeroed();
            // Une fenêtre d'un autre bureau virtuel est « voilée » : pas à nous.
            let mut cloaked = 0u32;
            DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), 4);
            let plain = IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0 && cloaked == 0 && GetWindow(hwnd, GW_OWNER).is_null();
            if plain && GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW == 0 && GetWindowRect(hwnd, &mut r) != 0 {
                let rect = rect(&r);
                if rect.w >= 40 && rect.h >= 40 {
                    (*(list as *mut Places)).insert(hwnd as isize, Place { rect, maximized: IsZoomed(hwnd) != 0 });
                }
            }
        }
        1
    }

    unsafe extern "system" fn monitor(_: HMONITOR, _: HDC, r: *mut RECT, list: LPARAM) -> i32 {
        unsafe { (*(list as *mut Vec<Rect>)).push(rect(&*r)) };
        1
    }

    pub struct Session;

    impl Desk for Session {
        fn windows(&mut self) -> Places {
            let mut all = Places::new();
            unsafe { EnumWindows(Some(window), &raw mut all as LPARAM) };
            all
        }

        fn screens(&mut self) -> Vec<Rect> {
            let mut all: Vec<Rect> = vec![];
            unsafe { EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(monitor), &raw mut all as LPARAM) };
            all
        }

        fn busy(&mut self) -> bool {
            [VK_LBUTTON, VK_LWIN, VK_RWIN, VK_CONTROL, VK_MENU].iter().any(|k| unsafe { GetAsyncKeyState(i32::from(*k)) } < 0)
        }

        fn put(&mut self, id: isize, to: Place) -> bool {
            let (hwnd, r) = (id as HWND, to.rect);
            // Sans attendre l'app : une fenêtre figée ne retient pas les autres.
            let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS;
            unsafe {
                if !to.maximized && IsZoomed(hwnd) == 0 {
                    return SetWindowPos(hwnd, std::ptr::null_mut(), r.x, r.y, r.w, r.h, flags) != 0;
                }
                // Agrandie : d'abord sur le bon écran, puis agrandie là.
                ShowWindowAsync(hwnd, SW_SHOWNOACTIVATE);
                let moved = SetWindowPos(hwnd, std::ptr::null_mut(), r.x, r.y, r.w, r.h, flags) != 0;
                if to.maximized {
                    ShowWindowAsync(hwnd, SW_MAXIMIZE);
                }
                moved
            }
        }

        fn wait(&mut self, ms: u32) {
            std::thread::sleep(Duration::from_millis(ms.into()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAIN: Rect = Rect { x: 0, y: 0, w: 2560, h: 1440 };
    const SIDE: Rect = Rect { x: 2560, y: 0, w: 1920, h: 1080 };
    const IPAD: Rect = Rect { x: 4480, y: 0, w: 2752, h: 2064 };

    fn at(x: i32, y: i32, w: i32, h: i32) -> Place {
        Place { rect: Rect { x, y, w, h }, maximized: false }
    }

    /// Un bureau qui fait, à ces instants, ce que feraient le système et la personne.
    struct Fake {
        screens: Vec<Rect>,
        windows: Places,
        /// Instant (ms), fenêtre, sa nouvelle place (rien : fermée), et si la personne tient la souris.
        script: Vec<(u32, isize, Option<Place>, bool)>,
        refuses: HashSet<isize>,
        clock: u32,
        held: bool,
        put: Vec<isize>,
    }

    impl Fake {
        fn new(windows: &[(isize, Place)], script: Vec<(u32, isize, Option<Place>, bool)>) -> Fake {
            Fake { screens: vec![MAIN, SIDE, IPAD], windows: windows.iter().copied().collect(), script, refuses: HashSet::new(), clock: 0, held: false, put: vec![] }
        }
    }

    impl Desk for Fake {
        fn windows(&mut self) -> Places {
            self.held = false;
            for (at, id, to, person) in self.script.extract_if(.., |s| s.0 <= self.clock).collect::<Vec<_>>() {
                let _ = at;
                self.held |= person;
                match to {
                    Some(p) => self.windows.insert(id, p),
                    None => self.windows.remove(&id),
                };
            }
            self.windows.clone()
        }
        fn screens(&mut self) -> Vec<Rect> {
            self.screens.clone()
        }
        fn busy(&mut self) -> bool {
            self.held
        }
        fn put(&mut self, id: isize, to: Place) -> bool {
            self.put.push(id);
            !self.refuses.contains(&id) && self.windows.insert(id, to).is_some()
        }
        fn wait(&mut self, ms: u32) {
            self.clock += ms;
        }
    }

    #[test]
    fn ce_que_le_systeme_recale_revient() {
        // Une fenêtre qui dépassait, une agrandie de quelques points, une posée
        // sur le nouvel écran, en deux temps ; une que rien ne touche.
        let homes = [(1, at(400, 50, 2400, 1300)), (2, at(2560, 0, 1904, 1040)), (3, at(300, 200, 900, 700)), (4, at(100, 100, 800, 600))];
        let script = vec![
            (0, 1, Some(at(160, 50, 2400, 1300)), false),
            (240, 2, Some(at(2560, 0, 1920, 1043)), false),
            (400, 3, Some(at(3000, 0, 900, 700)), false),
            (900, 3, Some(at(4600, 200, 900, 700)), false),
        ];
        let mut desk = Fake::new(&homes, script);
        assert_eq!(settle(&mut desk, &homes.into_iter().collect()), 3);
        assert_eq!(desk.windows, homes.into_iter().collect());
        assert!(!desk.put.contains(&4), "on ne touche pas à ce qui n'a pas bougé");
    }

    #[test]
    fn la_place_de_l_ecran_en_plus() {
        assert_eq!(beside(&[MAIN], (2752, 2064), false), (2560, -312));
        assert_eq!(beside(&[MAIN], (2752, 2064), true), (-2752, -312));
        assert_eq!(beside(&[MAIN, SIDE], (1920, 1200), false), (4480, -60), "contre le plus à droite");
        let above = Rect { y: -1440, ..MAIN };
        assert_eq!(beside(&[above, MAIN], (1920, 1200), true), (-1920, 120), "à côté du principal");
        assert_eq!(next_to(IPAD, &[MAIN, SIDE]), Some(SIDE));
        assert_eq!(next_to(IPAD, &[]), None);
    }

    #[test]
    fn ce_que_la_personne_bouge_reste() {
        let homes = [(1, at(100, 100, 800, 600)), (2, at(900, 100, 800, 600))];
        // La même fenêtre, recalée par le système puis reprise par la personne ;
        // l'autre se recale pendant que la souris est relâchée.
        let hers = at(1500, 700, 800, 600);
        let mut desk = Fake::new(&homes, vec![(80, 1, Some(at(120, 100, 800, 600)), false), (560, 1, Some(hers), true), (800, 2, Some(at(880, 100, 800, 600)), false)]);
        assert_eq!(settle(&mut desk, &homes.into_iter().collect()), 1);
        assert_eq!((desk.windows[&1], desk.windows[&2]), (hers, homes[1].1));
    }

    #[test]
    fn ce_qui_reste_au_systeme() {
        let full = Place { rect: MAIN, maximized: false };
        let homes = [(1, full), (2, at(9000, 0, 800, 600)), (3, at(100, 100, 800, 600)), (4, at(200, 200, 800, 600))];
        let mut desk = Fake::new(&homes, vec![(0, 1, Some(at(0, 0, 800, 600)), false), (0, 2, Some(at(0, 0, 800, 600)), false), (80, 3, None, false), (80, 4, Some(at(0, 0, 800, 600)), false)]);
        desk.refuses.insert(4);
        assert_eq!(settle(&mut desk, &homes.into_iter().collect()), 0);
        assert_eq!(desk.put, [4], "plein écran, écran disparu, fermée : rien ; refusée : un seul essai");
    }

    #[test]
    fn une_fenetre_agrandie_retrouve_son_etat() {
        let big = Place { rect: Rect { x: -8, y: -8, w: 2576, h: 1416 }, maximized: true };
        let mut desk = Fake::new(&[(1, big)], vec![(160, 1, Some(at(40, 40, 1200, 800)), false)]);
        assert_eq!(settle(&mut desk, &HashMap::from([(1, big)])), 1);
        assert_eq!(desk.windows[&1], big);
    }

    #[test]
    fn au_retrait_chacune_revient() {
        let homes: Places = [(1, at(300, 200, 900, 700)), (3, at(-4000, 0, 800, 600))].into_iter().collect();
        let mut desk = Fake::new(&[(1, at(4600, 100, 900, 700)), (2, at(4480, 0, 2752, 2064)), (3, at(IPAD.x + IPAD.w - 800, IPAD.h - 600, 800, 600)), (4, at(10, 10, 500, 400))], vec![]);
        assert_eq!(bring_back(&mut desk, IPAD, &homes, SIDE), 3);
        assert_eq!(desk.windows[&1], homes[&1], "à sa dernière place");
        assert_eq!(desk.windows[&2].rect, SIDE, "réduite pour tenir");
        assert_eq!(desk.windows[&3].rect, Rect { x: SIDE.x + SIDE.w - 800, y: SIDE.h - 600, w: 800, h: 600 }, "sa place n'existe plus : le même coin");
        assert_eq!(desk.windows[&4], at(10, 10, 500, 400));
    }
}
