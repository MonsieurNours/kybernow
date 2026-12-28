//! Vérifie le moteur de dessin contre Chrome : dessine les arbres sortis des maquettes par `outils/dom.mjs` et écrit
//! les images là où le banc les compare. Un écart ici est une faute du moteur, pas d'un écran de l'app.
//!
//!   cargo run --release -p kybernow-ui --example maquettes -- <liste.json> <sortie> [filtre]

use kybernow_ui::cristal::{css, Dom, Frame, Live, Screen, Surface, View, set_loader};
use std::path::PathBuf;
use std::time::Instant;
use tiny_skia::Pixmap;

const ORDER: [&str; 15] = ["coque", "style", "scenes", "site", "identite", "reglages", "session", "titres", "acces", "systeme", "parcours", "jeux", "suite", "portail", "demarrage"];
/// Ce que le banc ajoute aux maquettes pour les photographier à l'échelle 1.
const BENCH: &str = "#coque,.sc-tete,.h-outils{display:none!important}.scene.cadre.on{inset:0!important;display:block!important;overflow:visible!important}.scene.cadre>.boite{position:fixed!important;left:0;top:0;margin:0!important}.scene.cadre>.boite>.ecran{transform:none!important;border-radius:0!important;box-shadow:none!important}.sc-boite{position:fixed!important;left:0;top:0}.sc-app{transform:none!important;border-radius:0!important;box-shadow:none!important}";

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cristal = root.join("docs/refonte-0.90/cristal");
    let index = std::fs::read_to_string(cristal.join("index.html")).unwrap();
    let order: Vec<String> = index.split("href=\"").skip(1).filter_map(|s| s.split('"').next()).filter(|s| s.contains(".css")).map(|s| s.split(".css").next().unwrap().to_string()).collect();
    let order = if order.is_empty() { ORDER.map(String::from).to_vec() } else { order };
    let mouv = std::fs::read_to_string(cristal.join("mouvement.js")).unwrap();
    let css: String = order.iter().map(|f| std::fs::read_to_string(cristal.join(format!("{f}.css"))).unwrap_or_default() + "\n").collect::<String>() + mouv.split("st.textContent=`").nth(1).unwrap().split('`').next().unwrap() + BENCH;
    let list: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&a[0]).unwrap()).unwrap();
    let out = PathBuf::from(&a[1]);
    std::fs::create_dir_all(&out).unwrap();
    let images = PathBuf::from(&a[0]).with_file_name("images");
    set_loader(move |n| {
        let n = n.trim_start_matches("img/").replace(".webp", ".png");
        Pixmap::load_png(if n.starts_with('/') { PathBuf::from(&n) } else { images.join(&n) }).map_err(|e| eprintln!("image {n} : {e}")).ok()
    });
    let mut views: Vec<(u64, View)> = Vec::new();
    let (mut total, mut n) = (0.0, 0);
    for e in list.as_array().unwrap() {
        let s = |k: &str| e[k].as_str().unwrap_or("").to_string();
        let name = format!("{}.{}.{}", s("cle").split_once('/').unwrap().1.rsplitn(3, '.').nth(2).unwrap(), s("langue"), s("theme"));
        if a.get(2).is_some_and(|f| !name.contains(f.as_str())) {
            continue;
        }
        let Ok(mut html) = std::fs::read_to_string(s("html")) else { continue };
        if let (Some(i), true) = (html.find("<canvas"), std::path::Path::new(&s("fond")).exists()) {
            let end = html[i..].find("</canvas>").unwrap() + i;
            let tag = html[i..end].replacen("<canvas", "<img", 1).trim_end_matches('>').to_string();
            html.replace_range(i..end + 9, &format!("{tag} src=\"{}\" style=\"object-fit:cover\"></img>", s("fond")));
        }
        let k = e["densite"].as_f64().unwrap_or(1.0) as f32;
        let (w, h) = (e["cadre"][0].as_f64().unwrap() as f32, e["cadre"][1].as_f64().unwrap() as f32);
        let screen = Screen { w: w * k, h: h * k, k, reduced: false };
        let id = (w as u64) << 32 | (h as u64) << 8 | (k * 10.0) as u64;
        if !views.iter().any(|v| v.0 == id) {
            views.push((id, View::new(&css, screen)));
            for u in &views.last().unwrap().1.styler.sheet.unknown { eprintln!("sélecteur inconnu : {u}"); }
        }
        let v = &mut views.iter_mut().find(|v| v.0 == id).unwrap().1;
        let t = Instant::now();
        let dom = Dom::parse(&html);
        let mut live = Live::default();
        if let Some(f) = dom.nodes.iter().position(|n| n.attr("data-focus").is_some_and(|_| n.tag != "body")) {
            live = Live { focus: f, ring: dom.nodes[f].attr("data-focus") == Some("visible"), ..live };
        }
        let cuts = v.draw(dom, &live);
        let ms = t.elapsed().as_secs_f64() * 1e3;
        total += ms;
        n += 1;
        let reference = tiny_skia::Pixmap::load_png(s("png")).ok();
        let (rw, rh) = reference.map_or((w * k, h * k), |p| (p.width() as f32, p.height() as f32));
        let mut c = Surface::new(Frame { x0: 0, y0: 0, x1: rw as i32, y1: rh as i32 }).unwrap();
        c.pix.fill(tiny_skia::Color::BLACK);
        // Le cadre photographié par le banc, là où il se trouve dans la page.
        let sel = css::Sheet::parse(&format!("{}{{a:b}}", s("sel")));
        let page = v.page.as_ref().unwrap();
        let at = page.tree.boxes.iter().find(|b| b.pseudo == css::Pseudo::None && b.node != kybernow_ui::cristal::NONE && b.node != 0 && sel.touches(&v.dom, b.node)).map_or((0.0, 0.0), |b| (b.x.round(), b.y.round()));
        c.ox = at.0 as i32;
        c.oy = at.1 as i32;
        let f = c.frame();
        c.copy(&v.surface, f);
        c.pix.save_png(out.join(format!("{name}.png"))).unwrap();
        // `BOITES=<classe>` : les places calculées sous le premier élément de cette classe.
        if let Ok(c) = std::env::var("BOITES") {
            let p = v.page.as_ref().unwrap();
            for b in &p.tree.boxes {
                let mut n = b.node;
                while n != kybernow_ui::cristal::NONE && !v.dom.nodes[n].has_class(&c) { n = v.dom.nodes[n].parent; }
                if n != kybernow_ui::cristal::NONE {
                    let m = b.layout.margin;
                    println!("{:7.1} {:7.1} {:7.1} {:7.1}  m {:.1}/{:.1}/{:.1}/{:.1} {}.{} {:?}", b.x, b.y, b.w(), b.h(), m.top, m.right, m.bottom, m.left, v.dom.nodes[b.node].tag, v.dom.nodes[b.node].attr("class").unwrap_or(""), b.style.disp);
                }
            }
        }
        if std::env::var("BAVARD").is_ok() {
            println!("{name} : {ms:.1} ms, {} cadres, {} boîtes", cuts.len(), v.page.as_ref().unwrap().tree.boxes.len());
        }
    }
    for (_, v) in &views { for u in v.styler.unknown.borrow().iter() { eprintln!("valeur inconnue : {u}"); } }
    println!("{n} écrans, {:.1} ms en moyenne", total / n.max(1) as f64);
}
