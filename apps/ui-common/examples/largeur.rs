//! Largeur d'un texte en unités de la police : `largeur <graisse> <largeur> <texte>`
use kybernow_ui::cristal::{lettres, style::FontSpec};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let f = FontSpec { mono: false, size: 25.0, weight: a[0].parse().unwrap(), width: a[1].parse().unwrap(), slant: 0.0, tabular: true };
    let g = lettres::shape(&f, false, &a[2]);
    for z in [14.0f32, 16.0, 20.0, 25.6, 26.0, 26.4, 30.0] { print!("{z}:{:?} ", lettres::metrics(&FontSpec { size: z, ..f })); }
    println!();
    println!("{:.4} px à 25, {:?}", g.iter().map(|g| g.advance).sum::<f32>() * 25.0, g.iter().map(|g| (g.id, (g.advance * 1000.0 * 100.0).round() / 100.0)).collect::<Vec<_>>());
}
