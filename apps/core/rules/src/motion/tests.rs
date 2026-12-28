//! Le calcul contre les relevés de la maquette (`vectors.rs`, produit depuis
//! `brand/v3/source/mouvement-vecteurs.json`).

#[path = "vectors.rs"]
mod vectors;

use super::*;
use vectors::*;

/// Un centième de point : la maquette est lue au millième, et Chrome résout
/// ses courbes à un cent-millième près.
fn near(got: f64, want: f64, what: &str) {
    assert!((got - want).abs() < 0.02, "{what} : {got} au lieu de {want}");
}

fn command(v: &FrontVector) -> Option<Area> {
    v.command.map(|[x, y, width, height]| Area { x, y, width, height })
}

#[test]
fn ouvre_comme_la_maquette() {
    for (i, v) in OPEN.iter().enumerate() {
        let f = Front::open(v.size[0], v.size[1], v.chamfer, command(v), None, None);
        assert_eq!(f.from_end, v.from_end, "sens, cas {i}");
        near(f.duration, v.duration, "durée");
        for &[ms, d, fade] in v.samples {
            near(f.distance_at(ms), d, &format!("cas {i}, distance à {ms} ms"));
            near(f.fade_at(ms), fade, "trait");
        }
        let clip = f.clip(v.clip_at);
        for (k, p) in v.clip.iter().enumerate() {
            near(clip[k].x, p[0], &format!("cas {i}, coupe {k} x"));
            near(clip[k].y, p[1], &format!("cas {i}, coupe {k} y"));
        }
        for (r, want) in v.items {
            let e = f.item(Area { x: r[0], y: r[1], width: r[2], height: r[3] });
            near(e.delay, want[0], "retard");
            near(e.duration, want[1], "durée d'un élément");
            near(e.shift.x, want[2], "décalage x");
            near(e.shift.y, want[3], "décalage y");
        }
    }
}

#[test]
fn ferme_comme_la_maquette() {
    for (i, v) in CLOSE.iter().enumerate() {
        let f = Front::close(v.size[0], v.size[1], v.chamfer, command(v), None);
        assert_eq!(f.from_end, v.from_end, "sens, cas {i}");
        near(f.duration, v.duration, "durée");
        for &[ms, d, fade] in v.samples {
            near(f.distance_at(ms), d, &format!("cas {i}, distance à {ms} ms"));
            near(f.fade_at(ms), fade, "opacité");
        }
    }
}

#[test]
fn interruption_repart_d_ou_elle_est() {
    for v in RESUME {
        let c = v.command.map(|[x, y, width, height]| Area { x, y, width, height });
        let (w, h) = (v.size[0], v.size[1]);
        let a = Front::open(w, h, v.chamfer, c, None, None);
        let r = a.resume_at(a.duration * 0.3);
        near(r.distance, v.opened_at, "ouverture à 30 %");
        let b = Front::close(w, h, v.chamfer, c, Some(r));
        near(b.start, v.closing[0], "départ de la fermeture");
        near(b.end, v.closing[1], "arrivée de la fermeture");
        let r = b.resume_at(68.0);
        near(r.distance, v.closed_at, "fermeture à 68 ms");
        let o = Front::open(w, h, v.chamfer, c, Some(r), None);
        assert_eq!(o.from_end, a.from_end, "le sens ne change pas en route");
        near(o.start, v.reopening[0], "départ de la réouverture");
        near(o.end, v.reopening[1], "arrivée de la réouverture");
        near(o.duration, v.duration, "durée de la réouverture");
    }
}

#[test]
fn cascade_et_passage_comme_la_maquette() {
    for (i, want) in CASCADE.iter().enumerate() {
        match (list_item(i), want) {
            (Some(e), Some([delay, duration, x])) => {
                near(e.delay, *delay, "retard");
                near(e.duration, *duration, "durée");
                near(e.shift.x, *x, "décalage");
            }
            (None, None) => {}
            (got, want) => panic!("élément {i} : {got:?} au lieu de {want:?}"),
        }
    }
    for v in SWAP {
        let dir = if v.forward { Direction::Forward } else { Direction::Back };
        near(SWAP_LEAVE_DURATION, v.leave[0], "départ");
        near(swap_leaving_at(v.leave[0], dir).1.x, v.leave[1], "décalage du départ");
        let t = swap_size(v.size[1], v.size[2]).expect("la taille change");
        near(t.duration, v.size[0], "durée de la taille");
        for (i, want) in v.enter.iter().enumerate() {
            let e = swap_item(i, dir).unwrap();
            near(e.delay, want[0], "retard");
            near(e.duration, want[1], "durée");
            near(e.shift.x, want[2], "décalage");
        }
    }
    assert_eq!(swap_size(200.0, 201.0), None);
}

#[test]
fn deplie_et_repere_comme_la_maquette() {
    for v in EXPAND {
        let t = expand(v.open, 120.0, v.travel[0]);
        near(t.duration, v.duration, "durée");
        near(t.to, v.travel[1], "arrivée");
        near(t.from / 120.0, v.opacity[0], "opacité de départ");
        for &[ms, height] in v.samples {
            // Hauteur posée par Chrome : arrondie au soixante-quatrième de point.
            assert!((t.at(ms) - height).abs() < 0.04, "hauteur à {ms} ms : {} au lieu de {height}", t.at(ms));
        }
    }
    let (x, w) = (marker(MARKER.from[0], MARKER.to[0]), marker(MARKER.from[2], MARKER.to[2]));
    for &[ms, left, width] in MARKER.samples {
        near(x.at(ms), left, "repère, x");
        assert!((w.at(ms) - width).abs() < 0.04, "repère, largeur");
    }
}

#[test]
fn trait_en_deca_de_la_coupe() {
    let c = Some(Area { x: 340.0, y: 330.0, width: 40.0, height: 40.0 });
    for f in [Front::open(392.0, 300.0, 16.0, None, None, None), Front::open(392.0, 300.0, 16.0, c, None, None)] {
        let clip = f.clip(200.0);
        let beam = f.beam(200.0);
        for (b, k) in beam.iter().zip([1, 2]) {
            let gap = (clip[k].x - b.x).abs() + (clip[k].y - b.y).abs();
            near(gap, 2.0 * FRONT_INSET, "écart du trait à la coupe");
        }
        // À 45° : autant en x qu'en y.
        near((beam[1].x - beam[0].x).abs(), (beam[1].y - beam[0].y).abs(), "pente");
    }
}

#[test]
fn bloc_repris_dure_ce_qui_reste() {
    let (beam, split) = block_open(0.25, 0.0);
    near(beam.duration, 270.0, "trait");
    near(split.duration, 690.0, "ouverture");
    let (join, off) = block_close(1.0, 1.0);
    near(join.duration, 640.0, "fermeture");
    near(off.duration, 360.0, "extinction");
    near(block_close(0.1, 1.0).0.duration, 192.0, "fermeture, au moins 30 %");
    near(split.at(690.0), 1.0, "ouvert");
}

#[test]
fn courbes_aux_bornes() {
    for c in [CURVE_OUT, CURVE_SYM, CURVE_BEAM, CURVE_SPLIT, CURVE_JOIN, Curve::LINEAR] {
        assert_eq!(c.at(-1.0), 0.0);
        assert_eq!(c.at(2.0), 1.0);
        let mut last = 0.0;
        for i in 1..=100 {
            let y = c.at(i as f64 / 100.0);
            assert!(y >= last, "courbe qui recule");
            last = y;
        }
    }
    near(Curve::LINEAR.at(0.3), 0.3, "droite");
}

#[test]
fn surface_sans_taille() {
    // Une vue pas encore mesurée ne doit rien casser (la maquette ne l'anime pas).
    let f = Front::open(0.0, 0.0, 0.0, Some(Area::default()), None, None);
    assert!(f.duration.is_finite() && f.distance_at(10.0).is_finite());
}
