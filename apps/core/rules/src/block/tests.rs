//! Les scénarios de `scenarios.txt`, joués aussi par le calcul des pages
//! (brand/v3/tests/plongee.test.mjs) : même suite d'appels, mêmes nombres.
//!
//! Une ligne `@ nom forme teinte thème x y côté largeur hauteur densité` ouvre
//! un scénario, `- appel nombres…` le mène, `= …` est ce que rend le
//! `tick` d'avant. Un `tick` avance par pas de 50 ms au plus, comme une vraie
//! horloge ; un `jump`, d'un coup. Après un changement voulu : lancer l'essai avec
//! `SCENARIOS=<chemin de scenarios.txt>`, puis relire la différence.

use super::*;

fn describe(f: &Frame) -> String {
    let n = &f.n;
    let v = [n[2], n[3], n[4], n[5], n[6], n[7], n[8], n[11], n[12], n[13], n[14], n[16], n[24], n[25], n[26], n[27], n[29], if n[33] > 0.0 { n[32] } else { 0.0 }, n[33], f.fade, f.cover];
    let numbers: Vec<String> = v.iter().map(|v| format!("{:.3}", if v.abs() < 0.0005 { 0.0 } else { *v })).collect();
    format!("= {} {} {:?} {:?} {} {}", numbers.join(" "), f.width, f.program, f.phase, u8::from(f.capture), u8::from(f.moving)).to_lowercase()
}

fn play(text: &str) -> String {
    let mut out = String::new();
    let mut block: Option<Block> = None;
    let mut clock = 0.0;
    for line in text.lines() {
        if line.starts_with('=') {
            continue;
        }
        out.push_str(line);
        out.push('\n');
        let w: Vec<&str> = line.split_whitespace().collect();
        let v: Vec<f64> = w.iter().map(|w| w.parse().unwrap_or(f64::NAN)).collect();
        let at = |i: usize| Place { x: v[i], y: v[i + 1], side: v[i + 2] };
        let shape = |s: &str| if s == "stele" { Shape::Stele } else { Shape::Block };
        let tint = |s: &str| match s { "glacier" => Tint::Glacier, "rubis" => Tint::Rubis, _ => Tint::Spectre };
        if w.first() == Some(&"@") {
            let mut b = Block::new(shape(w[2]), tint(w[3]), w[4] == "dark", at(5));
            b.set_surface(v[8], v[9], v[10]);
            block = Some(b);
            clock = 0.0;
        }
        if w.first() != Some(&"-") {
            continue;
        }
        let b = block.as_mut().expect("un scénario commence par @");
        match w[1] {
            "tick" | "jump" => {
                while w[1] == "tick" && clock + 50.0 < v[2] {
                    clock += 50.0;
                    b.tick(clock);
                }
                clock = v[2];
                out.push_str(&describe(&b.tick(clock)));
                out.push('\n');
            }
            "picture" => b.set_picture((w[2] != "none").then(|| (v[2], v[3]))),
            "stage" => b.set_stage(Some(Rect { x: v[2], y: v[3], width: v[4], height: v[5] })),
            "surface" => b.set_surface(v[2], v[3], v[4]),
            "reduced" => b.set_reduced(true),
            "fixed" => b.set_fixed(true),
            "dark" => b.set_dark(w[2] == "on"),
            "look" => b.set_look(shape(w[2]), tint(w[3])),
            "alive" => b.set_alive(w[2] == "on"),
            "life" => b.set_life(v[2], v[3]),
            "part" => b.set_part(v[2], v[3]),
            "move" => b.move_to(at(2), v[5]),
            "pointer" => { b.pointer((w[2] != "none").then(|| (v[2], v[3]))); }
            "beam" => b.beam(v[2], v[3]),
            "step" => b.step(v[2] as u32, v[3] as u32),
            "open" => b.open(),
            "video" => b.video_ready(),
            "close" => b.close((w.len() > 2).then(|| at(2))),
            "startup" => b.startup(match w[2] { "first" => Startup::First, "title" => Startup::Title, _ => Startup::Normal }, at(3), at(6)),
            "still" => b.set_still(w[2] == "on"),
            "slow" => {
                for _ in 0..8 {
                    b.rendered(v[2]);
                }
            }
            other => panic!("appel inconnu : {other}"),
        }
    }
    out
}

#[test]
fn scenarios() {
    let text = include_str!("scenarios.txt");
    let got = play(text);
    if let Some(file) = std::env::var_os("SCENARIOS") {
        std::fs::write(file, &got).unwrap();
        return;
    }
    for (i, (g, w)) in got.lines().zip(text.lines()).enumerate() {
        assert_eq!(g, w, "scenarios.txt, ligne {}", i + 1);
    }
    assert_eq!(got.lines().count(), text.lines().count());
}

/// Entré, l'image est exactement où la session montrera la vidéo.
#[test]
fn finit_a_la_place_de_la_video() {
    let mut b = Block::new(Shape::Block, Tint::Spectre, true, Place { x: 232.0, y: 250.0, side: 318.0 });
    b.set_surface(1280.0, 800.0, 1.0);
    b.set_stage(Some(Rect { x: 0.0, y: 0.0, width: 1280.0, height: 800.0 }));
    b.set_picture(Some((1920.0, 1080.0)));
    b.open();
    let mut now = 0.0;
    while b.tick(now).moving {
        now += 8.0;
    }
    let f = b.tick(now);
    assert_eq!(f.phase, Phase::Inside);
    assert_eq!(f.n[24..28], [0.0, 40.0, 1280.0, 720.0]);
    assert!(!f.moving, "dans l'image, rien ne tourne");
    b.video_ready();
    assert_eq!(b.tick(now).cover, 1.0, "la surface part de pleine");
}

/// Une connexion où rien ne peut être dessiné va au bout, et revient.
#[test]
fn sans_dessin_les_phases_avancent() {
    let mut b = Block::new(Shape::Block, Tint::Spectre, true, Place { x: 232.0, y: 250.0, side: 318.0 });
    b.set_still(true);
    b.open();
    b.video_ready();
    let run = |b: &mut Block, from: f64| {
        let mut now = from;
        let mut last = b.tick(now);
        while last.moving {
            now += 16.0;
            last = b.tick(now);
            assert_eq!(last.program, Program::Still);
        }
        assert!(now - from < 1000.0, "{now} ms");
        last.phase
    };
    // Même sans surface ni image : l'app compte sur ces phases.
    assert_eq!(run(&mut b, 0.0), Phase::Gone);
    b.close(None);
    assert_eq!(run(&mut b, 5000.0), Phase::Rest);
}

/// Mouvement réduit, retour de session : l'image de la session d'abord, gardée, puis son fondu de 200 ms.
#[test]
fn retour_en_mouvement_reduit() {
    let mut b = Block::new(Shape::Block, Tint::Spectre, true, Place { x: 232.0, y: 250.0, side: 318.0 });
    b.set_surface(1280.0, 800.0, 1.0);
    b.set_reduced(true);
    b.set_picture(Some((1920.0, 1080.0)));
    b.tick(0.0);
    b.open();
    b.video_ready();
    let mut now = 0.0;
    while b.tick(now).moving {
        now += 16.0;
    }
    assert_eq!(b.phase(), Phase::Gone);
    b.close(None);
    let f = b.tick(5000.0);
    assert_eq!((f.n[6], f.capture, f.cover), (1.0, false, 1.0), "l'image, pleine");
    let f = b.tick(5016.0);
    assert_eq!((f.n[6], f.capture, f.fade), (0.0, true, 1.0), "le bloc, sous l'image gardée");
    let mut now = 5016.0;
    while b.tick(now).fade > 0.0 {
        now += 4.0;
    }
    assert!((now - 5216.0).abs() <= 4.0, "{} ms", now - 5016.0);
}

/// Une vignette n'est jamais dessinée par la carte.
#[test]
fn vignettes_fixes() {
    for (side, want) in [(42.0, Program::Still), (96.0, Program::Still), (196.0, Program::Live)] {
        let mut b = Block::new(Shape::Block, Tint::Spectre, true, Place { x: 0.0, y: 0.0, side });
        b.set_still(false);
        assert_eq!(b.program(), want, "{side} points");
    }
}

/// Créé trop petit, ou à zéro avant la mise en page : vivant dès qu'il grandit, et pour de bon.
#[test]
fn une_vignette_qui_grandit() {
    for first in [0.0, 42.0, 96.0] {
        for act in [|b: &mut Block, p| b.set_place(p), |b: &mut Block, p| b.move_to(p, 300.0), |b: &mut Block, p| b.startup(Startup::First, Place { side: 40.0, ..p }, p)] {
            let mut b = Block::new(Shape::Block, Tint::Spectre, true, Place { side: first, ..Default::default() });
            b.set_surface(1280.0, 800.0, 1.0);
            assert!(b.program() == Program::Still && !b.wants_live() && !b.wants_pictures());
            b.tick(0.0);
            act(&mut b, Place { x: 300.0, y: 300.0, side: 318.0 });
            assert!(b.wants_live(), "depuis {first}");
            b.tick(16.0);
            while b.tick(b.last.map_or(1e4, |l| l + 16.0)).moving {}
            assert_eq!((b.program(), b.place().side), (Program::Live, 318.0));
            b.move_to(Place { x: 0.0, y: 0.0, side: 60.0 }, 100.0);
            assert_eq!(b.program(), Program::Live, "rapetisser n'est qu'un geste");
            // Une panne, elle, l'emporte toujours.
            b.set_still(true);
            assert_eq!(b.program(), Program::Still);
        }
    }
}

/// Le repli : ni les premiers rendus, ni une lenteur passagère ; et une nouvelle chance à chaque connexion.
#[test]
fn repli_et_nouvelle_chance() {
    let mut b = Block::new(Shape::Block, Tint::Spectre, true, Place { x: 232.0, y: 250.0, side: 318.0 });
    b.set_surface(1280.0, 800.0, 1.0);
    b.set_picture(Some((1920.0, 1080.0)));
    b.tick(0.0);
    for _ in 0..WARM_UP {
        assert!(!b.rendered(150.0), "la mise en route ne compte pas");
    }
    for ms in [20.0, 20.0, 4.0, 20.0, 20.0, 4.0] {
        assert!(!b.rendered(ms));
    }
    for run in 1..=TIRED_MAX {
        b.beam(0.2, 0.0);
        assert_eq!(b.program(), Program::Live, "connexion {run}");
        b.tick(f64::from(run) * 1e4);
        let mut fell = false;
        for _ in 0..WARM_UP + SLOW_RUN {
            fell |= b.rendered(30.0);
        }
        assert!(fell);
        assert_eq!(b.program(), Program::Pictures);
        while b.tick(b.last.map_or(1e6, |l| l + 16.0)).moving {}
        // Les étapes suivantes de la même connexion n'insistent pas.
        b.beam(0.4, 0.0);
        b.step(2, 3);
        assert_eq!(b.program(), Program::Pictures, "connexion {run}, étape suivante");
        b.close(None);
    }
    b.beam(0.4, 0.0);
    assert_eq!(b.program(), Program::Pictures, "trop de fois : on n'insiste plus");
}

/// Trois images par seconde : la connexion dure à peine plus que les gestes. Un seul figement, lui, est pardonné.
#[test]
fn appareil_tres_lent() {
    let run = |steps: &mut dyn FnMut() -> f64| {
        let mut b = Block::new(Shape::Block, Tint::Spectre, true, Place { x: 232.0, y: 250.0, side: 318.0 });
        b.set_surface(1280.0, 800.0, 1.0);
        b.set_picture(Some((1920.0, 1080.0)));
        b.tick(0.0);
        b.open();
        let mut now = 0.0;
        while b.tick(now).phase != Phase::Inside {
            now += steps();
        }
        now
    };
    let slow = run(&mut || 330.0);
    assert!(slow <= 1050.0 + 3.0 * 330.0, "{slow} ms");
    let mut n = 0;
    let once = run(&mut || { n += 1; if n == 30 { 500.0 } else { 16.0 } });
    assert!((once - 1050.0 - 400.0).abs() < 40.0, "{once} ms");
}

/// Durée des gestes de docs/mouvement.md, à une image près.
#[test]
fn durees() {
    let lasts = |shape, act: &dyn Fn(&mut Block)| {
        let mut b = Block::new(shape, Tint::Spectre, true, Place { x: 100.0, y: 100.0, side: 100.0 });
        b.set_surface(400.0, 300.0, 1.0);
        b.set_picture(Some((16.0, 9.0)));
        b.tick(0.0);
        act(&mut b);
        let mut now = 1.0;
        while b.tick(now).moving {
            now += 1.0;
        }
        now - 1.0
    };
    let near = |got: f64, want: f64| assert!((got - want).abs() <= 3.0, "{got} ms au lieu de {want}");
    near(lasts(Shape::Block, &|b| b.open()), 360.0 + 690.0);
    near(lasts(Shape::Stele, &|b| b.open()), 300.0 + 720.0);
    near(lasts(Shape::Block, &|b| { b.pose(1.0, 1.0); b.close(None) }), 640.0 + 360.0);
    near(lasts(Shape::Block, &|b| b.set_alive(false)), 700.0);
    near(lasts(Shape::Block, &|b| { b.set_reduced(true); b.open() }), 220.0);
}

/// L'écran en plus : le bloc glisse vers le bord, s'y ouvre, et s'y referme.
#[test]
fn l_image_entre_par_le_bord_qui_touche_l_ordinateur() {
    let sizes = [(1366.0, 1024.0), (1024.0, 1366.0), (852.0, 393.0), (393.0, 852.0), (1920.0, 1080.0), (3440.0, 1440.0)];
    for (w, h) in sizes {
        let (l, r) = (edge_place(Edge::Left, w, h), edge_place(Edge::Right, w, h));
        assert_eq!((l.x, r.x, l.y, l.side), (0.0, w, h / 2.0, r.side));
        // À cheval : une moitié du bloc se voit en entier, le haut et le bas aussi.
        assert!(l.side / 2.0 < w && l.y - l.side / 2.0 > 0.0 && l.side > 0.3 * w.min(h), "{w} × {h} : {l:?}");
    }
    let mut b = Block::new(Shape::Block, Tint::Spectre, true, Place { x: 232.0, y: 250.0, side: 318.0 });
    b.set_surface(1366.0, 1024.0, 2.0);
    b.set_picture(Some((1920.0, 1080.0)));
    b.tick(0.0);
    let at = edge_place(Edge::Left, 1366.0, 1024.0);
    b.move_to(at, EDGE_MOVE);
    b.open();
    let play = |b: &mut Block, from: u32, to: u32| (from..=to).step_by(8).map(|t| b.tick(f64::from(t))).last().unwrap();
    play(&mut b, 0, 368);
    assert_eq!((b.place(), b.phase()), (at, Phase::Opening), "au bord quand les moitiés s'écartent");
    b.video_ready();
    play(&mut b, 368, 1500);
    assert_eq!(b.phase(), Phase::Gone);
    b.close(Some(at));
    play(&mut b, 1500, 3000);
    assert_eq!((b.place(), b.phase(), b.beam_and_opening()), (at, Phase::Rest, (0.0, 0.0)));
}

/// Le plein écran se quitte pendant que le bloc se referme : il arrive à sa place dans la nouvelle fenêtre, et y reste.
#[test]
fn la_fenetre_change_pendant_qu_il_se_referme() {
    let (home, small) = (Place { x: 552.0, y: 390.0, side: 318.0 }, Place { x: 232.0, y: 250.0, side: 318.0 });
    let mut b = Block::new(Shape::Block, Tint::Spectre, true, home);
    b.set_surface(1920.0, 1080.0, 1.0);
    b.set_picture(Some((1920.0, 1080.0)));
    b.tick(0.0);
    let play = |b: &mut Block, from: u32, to: u32| (from..=to).step_by(8).map(|t| b.tick(f64::from(t))).last().unwrap();
    b.land(small);
    assert_eq!(b.place(), home, "rien ne se referme : rien ne bouge");
    b.open();
    b.video_ready();
    play(&mut b, 0, 1500);
    assert_eq!(b.phase(), Phase::Gone);
    b.close(Some(home));
    play(&mut b, 1500, 1600);
    assert_eq!(b.phase(), Phase::Closing);
    b.set_surface(1280.0, 800.0, 1.0);
    b.land(small);
    b.set_place(small);
    play(&mut b, 1600, 3000);
    assert_eq!((b.place(), b.phase()), (small, Phase::Rest));
}

/// Mouvement réduit : au bord tout de suite, sans glisser.
#[test]
fn au_bord_sans_deplacement_en_mouvement_reduit() {
    let mut b = Block::new(Shape::Block, Tint::Spectre, true, Place { x: 232.0, y: 250.0, side: 318.0 });
    b.set_surface(1280.0, 800.0, 2.0);
    b.set_reduced(true);
    b.tick(0.0);
    let at = edge_place(Edge::Right, 1280.0, 800.0);
    b.move_to(at, EDGE_MOVE);
    assert_eq!(b.place(), at);
}

/// Le test du profil Auto : la coupe s'écarte d'une part et y reste, sans
/// plonger ; aucune image derrière le bloc.
#[test]
fn ecarte_sans_plonger() {
    let mut b = Block::new(Shape::Block, Tint::Spectre, true, Place { x: 195.0, y: 122.0, side: 118.0 });
    b.set_surface(390.0, 244.0, 3.0);
    b.set_backdrop(false);
    b.set_picture(Some((1920.0, 1080.0)));
    b.split(0.4, 600.0);
    let mut f = b.tick(0.0);
    for ms in 1..=40 {
        f = b.tick(f64::from(ms) * 25.0);
    }
    assert_eq!((f.n[6], f.n[8], f.phase), (0.4, 0.0, Phase::Rest));
    // Refermée, puis une vraie ouverture : la coupe écartée ne gêne pas.
    b.split(0.0, 0.0);
    b.open();
    b.split(0.4, 0.0);
    assert_eq!(b.beam_and_opening().1, 0.0);
}
