//! Ce que coûte un écran : premier dessin, dessin complet, et un seul changement (survol d'un bouton).
//!   cargo run --release -p kybernow-ui --example cout -- <liste.json> <écran> …
use kybernow_ui::cristal::{Dom, Frame, Live, Screen, Styler, Surface, View, mise, peint, set_loader};
use std::path::PathBuf;
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cristal = root.join("docs/refonte-0.90/cristal");
    let index = std::fs::read_to_string(cristal.join("index.html")).unwrap();
    let css: String = index.split("href=\"").skip(1).filter_map(|s| s.split('"').next()).filter(|s| s.contains(".css")).map(|f| std::fs::read_to_string(cristal.join(f)).unwrap_or_default() + "\n").collect();
    let images = PathBuf::from(&a[0]).with_file_name("images");
    set_loader(move |n| tiny_skia::Pixmap::load_png(images.join(n.trim_start_matches("img/").replace(".webp", ".png"))).ok());
    let list: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&a[0]).unwrap()).unwrap();
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1e3;
    let t = Instant::now();
    let _ = Styler::new(&css);
    println!("lire les feuilles ({} Ko) : {:.1} ms", css.len() / 1024, ms(t));
    for name in &a[1..] {
        let Some(e) = list.as_array().unwrap().iter().find(|e| e["ecran"] == name.as_str()) else { println!("{name} : inconnu"); continue };
        let html = std::fs::read_to_string(e["html"].as_str().unwrap()).unwrap();
        let (w, h) = if name.starts_with("tv") { (1920.0, 1080.0) } else { (1280.0, 800.0) };
        let screen = Screen { w, h, k: 1.0, reduced: false };
        let live = Live::default();
        let mut v = View::new(&css, screen);
        let t = Instant::now();
        v.draw(Dom::parse(&html), &live);
        let first = ms(t);
        let n: usize = std::env::var("TOURS").ok().and_then(|v| v.parse().ok()).unwrap_or(15);
        let mut part = [0.0f64; 5];
        for _ in 0..n {
            let t = Instant::now();
            let d = Dom::parse(&html);
            part[0] += ms(t);
            let t = Instant::now();
            let p = mise::lay(&v.styler, &d, &live, screen, &|n| peint::size_of(n).map(|(w, h)| (w as f32, h as f32)), None);
            part[1] += ms(t);
            let t = Instant::now();
            let s = peint::scene(&d, &p, screen, &peint::Still);
            part[2] += ms(t);
            let t = Instant::now();
            let mut o = Surface::new(Frame { x0: 0, y0: 0, x1: w as i32, y1: h as i32 }).unwrap();
            o.draw(&s.ops);
            part[3] += ms(t);
        }
        // Un survol : le même arbre, un bouton de plus sous le pointeur.
        let d = Dom::parse(&html);
        let b = d.nodes.iter().position(|n| n.has_class("bt") || n.has_class("t-it")).unwrap_or(0);
        v.draw(Dom::parse(&html), &Live { hover: b, ..live });
        let (mut hover, mut area) = (0.0, 0);
        for i in 0..n {
            let l = Live { hover: if i % 2 == 0 { kybernow_ui::cristal::NONE } else { b }, ..live };
            let t = Instant::now();
            let f = v.draw(Dom::parse(&html), &l);
            hover += ms(t);
            area = f.iter().map(|f| f.area()).sum::<i64>().max(area);
        }
        let n = n as f64;
        println!("{name} : premier {first:.1} ms ; complet {:.2} = lecture {:.2} + mise en page {:.2} + gestes {:.2} + peinture {:.2} ; un survol {:.2} ms ({} pixels)", part.iter().sum::<f64>() / n, part[0] / n, part[1] / n, part[2] / n, part[3] / n, hover / n, area);
    }
}
