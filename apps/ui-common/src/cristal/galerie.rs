//! Les images : celles que l'app donne, celles que la charte a, et ce que le dessin en tire (réduites, étirées, floutées).
//! Tout tient dans une mémoire bornée ([`set_memory`]) : une image se garde à la taille où elle se montre, pas à celle où
//! elle est arrivée, et les moins récentes laissent leur place.

use super::peint::Frame;
use super::pixels::{half, stretch};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use tiny_skia::{Mask, Pixmap, Transform};

/// Des calculs gardés tant qu'ils servent, les moins récents rendus les premiers. Leur nom ne dit pas où ils se posent : le
/// même texte, la même ombre servent partout.
struct Kept<T> {
    list: HashMap<(u64, i32, i32), (Rc<T>, usize, u64)>,
    bytes: usize,
    clock: u64,
}
impl<T> Default for Kept<T> {
    fn default() -> Self {
        Kept { list: HashMap::new(), bytes: 0, clock: 0 }
    }
}
impl<T> Kept<T> {
    fn get(&mut self, k: &(u64, i32, i32)) -> Option<Rc<T>> {
        self.clock += 1;
        let e = self.list.get_mut(k)?;
        e.2 = self.clock;
        Some(e.0.clone())
    }
    fn put(&mut self, k: (u64, i32, i32), v: Rc<T>, bytes: usize, most: usize) {
        self.clock += 1;
        if let Some(e) = self.list.insert(k, (v, bytes, self.clock)) { self.bytes -= e.1 }
        self.bytes += bytes;
        if self.bytes > most {
            // D'un coup jusqu'aux trois quarts : le tri ne revient pas à chaque ajout.
            let mut l: Vec<_> = self.list.iter().map(|(k, e)| (e.2, e.1, *k)).collect();
            l.sort_unstable_by_key(|e| e.0);
            for (_, n, k) in l {
                if self.bytes <= most / 4 * 3 || self.list.len() < 2 { break }
                self.list.remove(&k);
                self.bytes -= n;
            }
        }
    }
}

/// Une image gardée, réduite `level` fois de moitié depuis son arrivée.
struct Held {
    pix: Rc<Pixmap>,
    level: u32,
    /// Donnée par l'app : personne ne saurait la relire.
    given: bool,
    /// La plus grande taille où elle s'est montrée, dans le même compte.
    shown: Option<u32>,
    used: u64,
}
impl Held {
    fn bytes(&self) -> usize {
        self.pix.data().len()
    }
}

struct Pictures {
    sizes: HashMap<Rc<str>, Option<(u32, u32)>>,
    held: HashMap<Rc<str>, Held>,
    bytes: usize,
    clock: u64,
    /// À quelle taille se montrent d'habitude les images de ces dimensions : une jaquette qui arrive se range d'emblée ainsi.
    usual: HashMap<(u32, u32), u32>,
    /// Montrées plus grandes que ce qui en restait ([`wanted_pictures`]).
    wanted: Vec<Rc<str>>,
    versions: HashMap<Rc<str>, u64>,
    changes: u64,
    /// Les moitiés et les images prêtes à l'emploi.
    halves: Kept<Pixmap>,
    layers: Kept<Pixmap>,
    covers: Kept<Mask>,
    loader: Option<Rc<dyn Fn(&str) -> Option<Pixmap>>>,
    most: usize,
}

impl Default for Pictures {
    fn default() -> Self {
        Pictures { sizes: HashMap::new(), held: HashMap::new(), bytes: 0, clock: 0, usual: HashMap::new(), wanted: Vec::new(), versions: HashMap::new(), changes: 0, halves: Kept::default(), layers: Kept::default(), covers: Kept::default(), loader: None, most: usual_memory() }
    }
}

/// Une part de la mémoire de la machine : 38 Mo sur un Raspberry Pi 3 (1 Go), 128 au plus.
fn usual_memory() -> usize {
    let (n, p) = unsafe { (libc::sysconf(libc::_SC_PHYS_PAGES), libc::sysconf(libc::_SC_PAGESIZE)) };
    ((n.max(0) as u64 * p.max(0) as u64 / 24) as usize).clamp(32 << 20, 128 << 20)
}

thread_local! {
    static PICTURES: RefCell<Pictures> = RefCell::default();
}

impl Pictures {
    fn put(&mut self, name: &str, h: Held) {
        self.bytes += h.bytes();
        if let Some(o) = self.held.insert(name.into(), h) { self.bytes -= o.bytes() }
        self.fit();
    }
    fn remove(&mut self, name: &str) {
        if let Some(o) = self.held.remove(name) { self.bytes -= o.bytes() }
    }

    /// Revient sous la limite, des images les moins récentes aux autres : chacune à la taille où elle se montre (rien ne se
    /// voit), puis celles qui se relisent s'en vont, puis les données par l'app se réduisent encore.
    fn fit(&mut self) {
        if self.bytes <= self.most { return }
        let mut l: Vec<(u64, Rc<str>)> = self.held.iter().map(|(n, h)| (h.used, n.clone())).collect();
        l.sort_unstable();
        let goal = self.most / 8 * 7;
        for step in 0..8 {
            for (_, n) in &l {
                if self.bytes <= goal { return }
                let size = self.sizes.get(n).copied().flatten().unwrap_or((1, 1));
                let Some(h) = self.held.get_mut(n) else { continue };
                let fits = h.shown.or_else(|| self.usual.get(&size).copied());
                let to = match (step, fits) {
                    (0, Some(k)) => k,
                    (0, None) => continue,
                    (1, _) if !h.given => { self.remove(n); continue }
                    (1, _) => continue,
                    _ => h.level + 1,
                };
                while h.level < to && h.pix.width().min(h.pix.height()) > 32 {
                    let Some(p) = half(&h.pix) else { break };
                    self.bytes -= h.bytes();
                    (h.pix, h.level) = (Rc::new(p), h.level + 1);
                    self.bytes += h.bytes();
                }
            }
        }
    }
}

/// La mémoire des images, en octets. Par défaut, une part de celle de la machine. Ce que le dessin en tire en a la moitié
/// en plus.
pub fn set_memory(most: usize) {
    PICTURES.with_borrow_mut(|s| { s.most = most; s.fit() });
}

/// Les octets des images gardées, et de ce que le dessin en tire.
pub fn memory() -> (usize, usize) {
    PICTURES.with_borrow(|s| (s.bytes, s.halves.bytes + s.layers.bytes + s.covers.bytes))
}

/// Des images données par l'app, réduites faute de place, et qui se montrent maintenant plus grandes : à donner de nouveau
/// ([`set_picture`]), relues sur un autre fil. En attendant, elles se voient un peu floues.
pub fn wanted_pictures() -> Vec<String> {
    PICTURES.with_borrow_mut(|s| std::mem::take(&mut s.wanted)).iter().map(|n| n.to_string()).collect()
}

/// D'où viennent les images : un nom, une image prémultipliée.
pub fn set_loader(f: impl Fn(&str) -> Option<Pixmap> + 'static) {
    PICTURES.with_borrow_mut(|p| *p = Pictures { loader: Some(Rc::new(f)), most: p.most, ..Pictures::default() });
}

/// Pose ou remplace une image (dernière image d'un ordinateur, jaquette reçue).
pub fn set_picture(name: &str, p: Option<Pixmap>) {
    PICTURES.with_borrow_mut(|s| {
        *s.versions.entry(name.into()).or_default() += 1;
        s.changes += 1;
        s.clock += 1;
        s.sizes.insert(name.into(), p.as_ref().map(|p| (p.width(), p.height())));
        let shown = s.held.get(name).and_then(|h| h.shown);
        match p { Some(p) => { let h = Held { pix: Rc::new(p), level: 0, given: true, shown, used: s.clock }; s.put(name, h) } None => s.remove(name) }
    });
}

/// Une image que l'app dessine elle-même, refaite seulement quand `key` change.
pub fn set_picture_once(name: &str, key: u32, draw: impl FnOnce() -> Option<Pixmap>) {
    thread_local!(static KEYS: RefCell<HashMap<String, u32>> = RefCell::default());
    if KEYS.with_borrow_mut(|k| k.insert(name.into(), key)) != Some(key) { set_picture(name, draw()) }
}

/// Une image telle qu'on l'a gardée, et combien de fois elle a été réduite. `want` : ce qu'il en faut pour la montrer.
fn held(name: &str, want: Option<u32>) -> Option<(Rc<Pixmap>, u32)> {
    let found = PICTURES.with_borrow_mut(|s| {
        s.clock += 1;
        let (now, size) = (s.clock, s.sizes.get(name).copied().flatten());
        let h = s.held.get_mut(name)?;
        h.used = now;
        if let Some(level) = want {
            h.shown = Some(h.shown.map_or(level, |v| v.min(level)));
            if h.level > level && h.given && !s.wanted.iter().any(|n| &**n == name) { s.wanted.push(name.into()) }
            if let Some(z) = size { let k = s.usual.entry(z).or_insert(level); *k = (*k).min(level) }
        }
        let h = &s.held[name];
        Some((h.pix.clone(), h.level, h.given))
    });
    match found { Some((p, l, given)) if given || want.is_none_or(|w| l <= w) => return Some((p, l)), _ => {} }
    let l = PICTURES.with_borrow(|s| s.loader.clone())?;
    let p = Rc::new(l(name)?);
    PICTURES.with_borrow_mut(|s| {
        s.clock += 1;
        let h = Held { pix: p.clone(), level: 0, given: false, shown: want, used: s.clock };
        s.put(name, h);
    });
    Some((p, 0))
}

/// Change chaque fois que l'image de ce nom est remplacée.
pub fn version_of(name: &str) -> u64 {
    PICTURES.with_borrow(|s| s.versions.get(name).copied().unwrap_or(0))
}

/// Change chaque fois qu'une image est posée ou remplacée.
pub fn pictures_changed() -> u64 {
    PICTURES.with_borrow(|s| s.changes)
}

/// Une image entière, par son nom.
pub fn load_picture(name: &str) -> Option<Rc<Pixmap>> {
    held(name, Some(0)).map(|h| h.0)
}

pub fn size_of(name: &str) -> Option<(u32, u32)> {
    if let Some(s) = PICTURES.with_borrow(|s| s.sizes.get(name).copied()) {
        return s;
    }
    let s = held(name, None).map(|(p, _)| (p.width(), p.height()));
    PICTURES.with_borrow_mut(|p| p.sizes.insert(name.into(), s));
    s
}

/// Une image réduite `level` fois de moitié, comme Chrome la prépare : sa taille s'arrondit au-dessus, et elle se tire de
/// la moitié exacte la plus proche. Mesuré sur les maquettes : tout autre filtre s'écarte davantage.
fn reduced(name: &Rc<str>, level: u32) -> Option<Rc<Pixmap>> {
    let (w, h) = size_of(name)?;
    let (tw, th) = (w.div_ceil(1 << level), h.div_ceil(1 << level));
    let base = (0.5 * ((w as f64 / tw as f64).log2() + (h as f64 / th as f64).log2()) + 1e-9).floor() as u32;
    let q = halved(name, base)?;
    if (q.width(), q.height()) == (tw, th) { return Some(q) }
    kept((name, level), || stretch(&q, Transform::from_scale(tw as f32 / q.width() as f32, th as f32 / q.height() as f32), Frame { x0: 0, y0: 0, x1: tw as i32, y1: th as i32 }).map(Rc::new))
}

/// Des moitiés successives. Moins fine que voulu si la mémoire a manqué.
fn halved(name: &Rc<str>, level: u32) -> Option<Rc<Pixmap>> {
    let (mut p, mut at) = held(name, Some(level))?;
    while at < level {
        // Rangées à part des images préparées.
        p = kept((name, 100 + at + 1), || half(&p).map(Rc::new))?;
        at += 1;
    }
    Some(p)
}

fn kept((name, level): (&Rc<str>, u32), make: impl FnOnce() -> Option<Rc<Pixmap>>) -> Option<Rc<Pixmap>> {
    let k = PICTURES.with_borrow(|s| {
        use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
        let have = s.held.get(name).map_or(0, |h| h.level);
        (BuildHasherDefault::<DefaultHasher>::default().hash_one((name, s.versions.get(name), have)), level as i32, 0)
    });
    if let Some(p) = PICTURES.with_borrow_mut(|s| s.halves.get(&k)) { return Some(p) }
    let p = make()?;
    PICTURES.with_borrow_mut(|s| { let n = s.most / 8; s.halves.put(k, p.clone(), p.data().len(), n) });
    Some(p)
}

/// Une image à sa place dans l'écran, comme les navigateurs la réduisent : par moitiés tant que l'on reste au-dessus de
/// la taille voulue, puis une interpolation à la position exacte.
pub(super) fn sample(name: &Rc<str>, dst: &[f32; 4], t: Transform, f: Frame) -> Option<Pixmap> {
    let (w, h) = size_of(name)?;
    let (kx, ky) = (dst[2] * t.sx.hypot(t.ky) / w as f32, dst[3] * t.sy.hypot(t.kx) / h as f32);
    if kx <= 0.0 || ky <= 0.0 {
        return None;
    }
    let level = (1.0 / kx.max(ky)).log2().floor().max(0.0) as u32;
    let q = reduced(name, level)?;
    stretch(&q, t.pre_translate(dst[0], dst[1]).pre_scale(dst[2] / q.width() as f32, dst[3] / q.height() as f32), f)
}

/// Une copie à une autre taille (image rangée dans un fichier, vignette).
pub fn resize(p: &Pixmap, w: u32, h: u32) -> Option<Pixmap> {
    set_picture("\u{1}copie", Some(p.clone()));
    let o = sample(&"\u{1}copie".into(), &[0.0, 0.0, w as f32, h as f32], Transform::identity(), Frame { x0: 0, y0: 0, x1: w as i32, y1: h as i32 });
    set_picture("\u{1}copie", None);
    o
}

/// Un calque coûteux (image à sa taille, dégradé, flou), gardé tant qu'il sert.
pub(super) fn layer(sig: u64, f: Frame, make: impl FnOnce() -> Option<Pixmap>) -> Option<Rc<Pixmap>> {
    let k = (sig, f.w(), f.h());
    if let Some(p) = PICTURES.with_borrow_mut(|s| s.layers.get(&k)) { return Some(p) }
    let p = Rc::new(make()?);
    PICTURES.with_borrow_mut(|s| { let n = s.most / 4; s.layers.put(k, p.clone(), p.data().len(), n) });
    Some(p)
}

/// De même pour une couverture : une ombre, un halo.
pub(super) fn cover(sig: u64, w: i32, h: i32, make: impl FnOnce() -> Option<Mask>) -> Option<Rc<Mask>> {
    let k = (sig, w, h);
    if let Some(p) = PICTURES.with_borrow_mut(|s| s.covers.get(&k)) { return Some(p) }
    let p = Rc::new(make()?);
    PICTURES.with_borrow_mut(|s| { let n = s.most / 8; s.covers.put(k, p.clone(), p.data().len(), n) });
    Some(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cristal::cout::cover as painted;

    fn shown(name: &str) -> Pixmap {
        sample(&name.into(), &[0.0, 0.0, 192.0, 288.0], Transform::identity(), Frame { x0: 0, y0: 0, x1: 192, y1: 288 }).unwrap()
    }

    #[test]
    fn trois_cents_jaquettes_tiennent_dans_la_memoire_voulue() {
        let budget = 128 << 20;
        let exact: Vec<Pixmap> = { set_memory(1 << 30); (0..300).map(|i| { let n = format!("j{i}"); set_picture(&n, Some(painted(i, 480, 720))); let p = shown(&n); set_picture(&n, None); p }).collect() };
        set_loader(|_| None);
        set_memory(budget);
        for i in 0..300u32 {
            set_picture(&format!("j{i}"), Some(painted(i, 480, 720)));
            // La première montrée apprend aux autres leur taille.
            if i == 0 { shown("j0"); }
            assert!(memory().0 <= budget, "{i} : {} Mo", memory().0 >> 20);
        }
        for i in 0..300 { assert!(shown(&format!("j{i}")).data() == exact[i].data(), "la jaquette {i} n'est plus la même") }
        assert!(memory().0 <= budget && memory().1 <= budget / 2 && wanted_pictures().is_empty());
    }

    #[test]
    fn une_petite_memoire_reduit_encore_puis_redemande() {
        set_loader(|_| None);
        set_memory(8 << 20);
        for i in 0..60u32 { set_picture(&format!("j{i}"), Some(painted(i, 480, 720))) }
        assert!(memory().0 <= 8 << 20);
        shown("j0");
        assert_eq!(wanted_pictures(), ["j0"]);
        // Relue par l'app, elle est de nouveau nette, et reste bornée.
        set_picture("j0", Some(painted(0, 480, 720)));
        let p = shown("j0");
        assert!(wanted_pictures().is_empty() && memory().0 <= 8 << 20);
        set_loader(|_| None);
        set_memory(1 << 30);
        set_picture("j0", Some(painted(0, 480, 720)));
        assert!(shown("j0").data() == p.data());
    }

    #[test]
    fn une_image_que_l_on_sait_relire_s_en_va_la_premiere() {
        thread_local!(static READ: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
        set_loader(|n| { READ.set(READ.get() + 1); n.starts_with('l').then(|| painted(3, 480, 720)) });
        set_memory(6 << 20);
        for i in 0..40 { assert_eq!(size_of(&format!("l{i}")), Some((480, 720))) }
        assert!(memory().0 <= 6 << 20);
        let n = READ.get();
        assert!(load_picture("l0").unwrap().width() == 480 && READ.get() == n + 1);
    }
}
