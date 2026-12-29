//! L'image du démarrage, tirée de l'app elle-même : `cargo run -p kybernow-ui --example demarrage -- sortie.png [largeur] [hauteur] [--os]`.
//! `apps/webos/webos/splash.png` en vient ; KyberNow Link OS fait la sienne par `kybernow --splash`.

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n = |i: usize, d: u32| a.get(i).and_then(|v| v.parse().ok()).unwrap_or(d);
    let out = a.get(1).map(String::as_str).unwrap_or("splash.png");
    let p = kybernow_ui::eteint::boot(n(2, 1920), n(3, 1080), a.iter().any(|x| x == "--os")).expect("image du bloc");
    p.save_png(out).expect("écriture");
    println!("{out}");
}
