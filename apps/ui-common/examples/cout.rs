//! Ce que coûte chaque image de l'interface de la 0.90 (sans le bloc, que la carte graphique dessine) :
//!   KYBERNOW_VITRINE_DONNEES=… KYBERNOW_VITRINE_IMAGES=… cargo run --release -p kybernow-ui --features vitrine --example cout

fn main() {
    kybernow_ui::vitrine::measure();
}
