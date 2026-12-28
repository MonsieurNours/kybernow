//! Les scénarios de `scenarios.txt`, joués aussi par le calcul des pages
//! (brand/v3/tests/etapes.test.mjs) : même suite d'appels, mêmes nombres.
//!
//! `@ nom chemin` ouvre un scénario (`reduced` en plus : mouvement réduit),
//! `- appel` le mène ; après chaque `- tick heure`, une ligne `= étape
//! redémarre prochain` puis une ligne `| …` par étape. Après un changement
//! voulu : `ETAPES=<chemin de scenarios.txt>`, puis relire la différence.

use super::*;

fn describe(v: &View) -> String {
    let next = if v.next.is_finite() { format!("{:.0}", v.next) } else { "jamais".into() };
    let mut out = format!("= {} {} {next}\n", v.current, u8::from(v.restarting));
    for r in &v.rows[..v.count as usize] {
        let n = [r.now, r.done, r.plaster_accent, r.plaster_fill, r.crystal_accent, r.crystal_fill, r.line, r.light, r.from, r.to, r.note_alpha].map(|v| format!("{:.3}", v + 0.0));
        out += &format!("| {} {:?} {:?} {:?}\n", n.join(" "), r.state, r.label, r.note).to_lowercase();
    }
    out
}

fn play(text: &str) -> String {
    let (mut out, mut steps) = (String::new(), None);
    for line in text.lines().filter(|l| !l.starts_with(['=', '|'])) {
        out += line;
        out.push('\n');
        let w: Vec<&str> = line.split_whitespace().collect();
        match w.first() {
            Some(&"@") => {
                let route = match w[2] { "console" => Route::Console, "asleep" => Route::ConsoleAsleep, _ => Route::Computer };
                steps = Some(Steps::new(route, w.get(3) == Some(&"reduced")));
            }
            Some(&"-") => {
                let s: &mut Steps = steps.as_mut().expect("un scénario commence par @");
                match w[1] {
                    "tick" => out += &describe(&s.tick(w[2].parse().unwrap())),
                    "preparing" => s.at(Stage::Preparing),
                    "connecting" => s.at(Stage::Connecting),
                    "frames" => s.at(Stage::FirstImages),
                    "restarting" => s.at(Stage::Restarting),
                    "picture" => s.picture(),
                    "reduced" => s.set_reduced(w[2] == "on"),
                    other => panic!("appel inconnu : {other}"),
                }
            }
            _ => {}
        }
    }
    out
}

#[test]
fn scenarios() {
    let text = include_str!("scenarios.txt");
    let got = play(text);
    if let Some(file) = std::env::var_os("ETAPES") {
        std::fs::write(file, &got).unwrap();
        return;
    }
    for (i, (a, b)) in got.lines().zip(text.lines()).enumerate() {
        assert_eq!(a, b, "scenarios.txt, ligne {}", i + 1);
    }
    assert_eq!(got.lines().count(), text.lines().count());
}

/// Rappelle `tick` quand il le demande ; rend les étapes vues et leur durée.
fn run(s: &mut Steps, from: f64, to: f64) -> Vec<(u8, f64)> {
    let (mut now, mut seen): (f64, Vec<(u8, f64)>) = (from, Vec::new());
    while now < to {
        let v = s.tick(now);
        if seen.last().is_none_or(|l| l.0 != v.current) {
            seen.push((v.current, now));
        }
        now += v.next.max(4.0);
    }
    seen
}

#[test]
fn une_etape_franchie_d_un_coup_se_voit() {
    let mut s = Steps::new(Route::Computer, false);
    s.tick(1000.0);
    s.at(Stage::Connecting);
    s.at(Stage::FirstImages);
    let seen = run(&mut s, 1000.0, 2000.0);
    assert_eq!(seen.iter().map(|s| s.0).collect::<Vec<_>>(), [0, 1, 2]);
    assert!(seen.windows(2).all(|w| (180.0..190.0).contains(&(w[1].1 - w[0].1))), "{seen:?}");
}

#[test]
fn l_image_n_attend_pas_l_affichage() {
    let mut s = Steps::new(Route::Computer, false);
    s.tick(0.0);
    s.at(Stage::FirstImages);
    s.picture();
    assert_eq!(run(&mut s, 10.0, 3000.0), [(0, 10.0)]);
    let v = s.tick(3000.0);
    assert!(v.next.is_infinite() && v.rows[0].light == 0.0 && v.rows[0].note_alpha == 0.0);
}

/// Rien ne tourne pour rien : le repos de la boucle, et tout en mouvement réduit.
#[test]
fn les_images_demandees() {
    let mut s = Steps::new(Route::Computer, false);
    run(&mut s, 0.0, 1400.0);
    assert_eq!(s.tick(1400.0).next, 200.0);
    let mut s = Steps::new(Route::Computer, true);
    let v = s.tick(0.0);
    assert_eq!((v.next, v.rows[0].crystal_fill, v.rows[0].light), (8000.0, 1.0, 0.0));
    s.tick(8000.0);
    assert!(s.tick(8001.0).next.is_infinite());
}

/// Les textes cités existent dans les deux langues.
#[test]
fn les_cles_existent() {
    let files = [
        ("link", include_str!("../../../src/i18n/ecrans/link.fr.json"), include_str!("../../../src/i18n/ecrans/link.en.json")),
        ("games", include_str!("../../../src/i18n/ecrans/games.fr.json"), include_str!("../../../src/i18n/ecrans/games.en.json")),
    ];
    assert!(Label::ALL.iter().enumerate().all(|(i, l)| *l as usize == i));
    for key in Label::ALL.iter().flat_map(|l| [l.key(), l.note_key()]).chain([SPOKEN_KEY]) {
        let (file, path) = key.split_once(':').unwrap();
        let (_, fr, en) = files.iter().find(|f| f.0 == file).unwrap();
        for text in [fr, en] {
            // Une lecture sommaire : chaque nom se trouve après le précédent.
            let mut at = 0;
            for name in path.split('.') {
                at += text[at..].find(&format!("\"{name}\":")).unwrap_or_else(|| panic!("{key} absente"));
            }
        }
    }
}
