//! Le socle visuel « Cristal » des apps qui dessinent elles-mêmes leur interface (Linux, Raspberry Pi, LG).
//!
//! Les écrans sont écrits en gabarits, avec les mêmes éléments et les mêmes feuilles de style que les maquettes validées
//! ([`dom`], [`css`]). Ce module les met en page ([`mise`], [`lignes`]) et les dessine ([`peint`], [`lettres`]), sans
//! navigateur : `taffy` pour les boîtes, HarfBuzz en Rust pour les lettres, `tiny-skia` pour les formes. Tout est en Rust
//! pur, sur le processeur ; seuls les cadres qui changent sont redessinés.

pub mod aire;
pub mod anime;
pub mod couches;
#[cfg(any(test, feature = "vitrine"))]
pub mod cout;
pub mod css;
pub mod dom;
pub mod fenetre;
pub mod galerie;
pub mod lettres;
pub mod lignes;
pub mod mise;
pub mod peint;
pub mod pixels;
pub mod style;
pub mod trait_svg;

pub use css::Live;
pub use fenetre::{Exact, Window};
pub use galerie::{Reader, memory, set_memory, set_reader, wanted_pictures};
pub use lettres::readable;
pub use dom::{Dom, Html, Id, NONE};
pub use mise::{Screen, Styler};
pub use peint::{Frame, Scene, Surface, load_picture, set_loader, set_picture, set_picture_once, version_of};

/// Une étape commence, pour la mesure ([`cout`]). Rien dans une app livrée.
macro_rules! step {
    ($s:ident) => {
        #[cfg(any(test, feature = "vitrine"))]
        $crate::cristal::cout::step($crate::cristal::cout::Step::$s);
    };
}
pub(crate) use step;

/// Une image d'écran, gardée d'un dessin à l'autre.
pub struct View {
    pub styler: Styler,
    pub surface: Surface,
    pub scene: Scene,
    pub dom: Dom,
    pub page: Option<mise::Page>,
    screen: Screen,
    drawn: bool,
}

impl View {
    pub fn new(css: &str, screen: Screen) -> View {
        let f = Frame { x0: 0, y0: 0, x1: screen.w as i32, y1: screen.h as i32 };
        View { styler: Styler::new(css), surface: Surface::new(f).expect("écran vide"), scene: Scene::default(), dom: Dom::default(), page: None, screen, drawn: false }
    }

    pub fn resize(&mut self, screen: Screen) {
        if self.screen != screen {
            let f = Frame { x0: 0, y0: 0, x1: screen.w.max(1.0) as i32, y1: screen.h.max(1.0) as i32 };
            self.surface = Surface::new(f).expect("écran vide");
            self.screen = screen;
            self.drawn = false;
        }
    }

    /// Dessine un écran ; rend les cadres redessinés.
    pub fn draw(&mut self, dom: Dom, live: &Live) -> Vec<Frame> {
        self.draw_with(dom, live, &peint::Still)
    }

    pub fn draw_with(&mut self, dom: Dom, live: &Live, tweak: &dyn peint::Tweak) -> Vec<Frame> {
        let page = mise::lay(&self.styler, &dom, live, self.screen, &|n| peint::size_of(n).map(|(w, h)| (w as f32, h as f32)), if self.drawn { self.page.as_ref() } else { None });
        let scene = peint::scene(&dom, &page, self.screen, tweak);
        let all = self.surface.frame();
        let cuts = if self.drawn { scene.damage(&self.scene, all) } else { vec![all] };
        for f in &cuts {
            if let Some(mut s) = Surface::new(*f) {
                s.draw(&scene.ops);
                self.surface.copy(&s, *f);
            }
        }
        (self.scene, self.dom, self.page, self.drawn) = (scene, dom, Some(page), true);
        cuts
    }
}
