//! Ce que coûte chaque geste de l'interface de la 0.90, étape par étape (sans le bloc, que la carte graphique dessine) :
//!   cargo run --release -p kybernow-ui --features vitrine --example cout [répétitions]
//! En millisecondes de processeur et en millions d'instructions, sur un seul fil. `cout budget` vérifie celui du README ;
//! `cout empreintes` dit à quoi ressemble l'écran arrêté après chaque geste.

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
    if std::env::args().nth(1).as_deref() == Some("etalon") {
        use kybernow_ui::cristal::cout::{etalon, work};
        println!("{:.1} Mi", (0..5).map(|_| { let a = work(); etalon(); work() - a }).fold(f64::INFINITY, f64::min));
        return;
    }
    // `marge` : la part de son budget que prend chaque geste, la plus grande d'abord.
    if std::env::args().nth(1).as_deref() == Some("marge") {
        let mut l = kybernow_ui::cristal::cout::shares(if cfg!(debug_assertions) { 4.0 } else { 1.0 }, 2);
        l.sort_by(|a, b| b.0.total_cmp(&a.0));
        l.iter().take(20).for_each(|(s, t)| println!("{:3.0} % {t}", s * 100.0));
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("budget") {
        let over = kybernow_ui::cristal::cout::over_budget(1.0, 3);
        over.iter().for_each(|o| println!("hors budget : {o}"));
        std::process::exit(!over.is_empty() as i32);
    }
    kybernow_ui::cristal::cout::report(std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(5));
}
