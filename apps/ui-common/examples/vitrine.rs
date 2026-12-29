//! La vitrine seule, sans l'app : `cargo run --release -p kybernow-ui --features vitrine --example vitrine -- <liste.json>`.
//! Le banc passe par les apps (`--preview`) ; ceci sert à travailler un écran vite.

fn main() {
    let n = kybernow_ui::vitrine::run(std::path::Path::new(&std::env::args().nth(1).expect("liste")));
    println!("{n} écrans");
}
