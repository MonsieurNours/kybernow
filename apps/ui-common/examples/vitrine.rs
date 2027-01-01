//! La vitrine seule, sans l'app : `cargo run --release -p kybernow-ui --features vitrine --example vitrine -- <liste.json>`.
//! Le banc passe par les apps (`--preview`) ; ceci sert à travailler un écran vite.

fn main() {
    // `parcours` : chaque écran de télé, à la télécommande, aller et retour.
    if std::env::args().nth(1).as_deref() == Some("parcours") {
        let bad = kybernow_ui::vitrine::tours(&std::env::args().nth(2).unwrap_or_default());
        bad.iter().for_each(|b| println!("✗ {b}"));
        std::process::exit(!bad.is_empty() as i32);
    }
    let n = kybernow_ui::vitrine::run(std::path::Path::new(&std::env::args().nth(1).expect("liste")));
    println!("{n} écrans");
}
