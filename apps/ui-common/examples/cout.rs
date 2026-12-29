//! Ce que coûte chaque geste de l'interface de la 0.90, étape par étape (sans le bloc, que la carte graphique dessine) :
//!   cargo run --release -p kybernow-ui --features vitrine --example cout [répétitions]
//! En millisecondes de processeur, sur un seul fil. Le budget de chaque appareil est dans le README.

fn main() {
    // `empreintes` : l'écran arrêté après chaque geste, à comparer d'une version du moteur à l'autre.
    if std::env::args().nth(1).as_deref() == Some("empreintes") {
        use kybernow_ui::{cristal::{Exact, cout}, vues::Place};
        for (place, titles) in [(Place::Tv, 10), (Place::Tv, 60), (Place::Desk, 10), (Place::Desk, 60)] {
            for exact in [Exact::Settled, Exact::Always] {
                for (what, print, apart) in cout::prints(place, titles, exact) { println!("{place:?} {titles} {exact:?} {what} : {print:016x} ({apart})") }
            }
        }
        return;
    }
    kybernow_ui::cristal::cout::report(std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(5));
}
