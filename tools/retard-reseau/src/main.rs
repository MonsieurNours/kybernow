//! Retard de l'image sur un réseau imparfait, à temps virtuel (README.md).
//!
//! Le vrai quinn-proto de Kyber, la vraie file de l'image et le vrai plancher
//! de Cubic (correctif 0101), la vraie réparation et le vrai débit automatique.
//! Rien ne dépend de la charge de la machine.
#![allow(dead_code)]

macro_rules! real {
    ($name:ident) => {
        mod $name {
            include!(concat!(env!("OUT_DIR"), "/", stringify!($name), ".rs"));
        }
    };
}
real!(flow);
real!(congestion);
real!(picture_queue);
real!(adaptive);
/// `runtime` : ce que kyproto prend à tokio.
mod runtime {
    pub use std::time::{Duration, Instant};
}
real!(repair);
mod i18n {
    #[derive(Clone, Copy)]
    pub enum Lang {
        Fr,
    }
    pub fn tr(_: Lang, key: &str, _: &[(&str, &str)]) -> String {
        key.into()
    }
}
mod latency {
    #[derive(Clone, Copy, Default)]
    pub struct Feedback {
        pub datagrams: u64,
        pub lost: u64,
    }
    #[derive(Clone, Default)]
    pub struct Second {
        pub feedback: Option<Feedback>,
        pub bytes: u64,
        pub lost_packets: u32,
        pub holes: u32,
        pub rtt_ms: Option<f64>,
        pub displayed: u32,
        pub target: Option<crate::adaptive::TargetBitrate>,
    }
}
mod encoder;
mod network;
mod outcome;
mod session;
mod tcp;

use outcome::Outcome;
use session::{Mode, Plan};

const AIDE: &str = "\
cargo run --release -- [clé=valeur…]
  mode=avant|court|file|apres|tous   avant : file de 8 Mio ; court : 3 Mio ; file : la file
                                     bornée sans le plancher ; apres : la file et le plancher
  mbit=20 ips=60 cle=1               débit de l'image, images par seconde, poids d'une image clé
  invalide=1                         l'encodeur répare sans image clé (0 : image clé)
  tout=0                             1 : images toutes seules (PyroWave)
  marque=1                           0 : images sans numéro (AV1)
  auto=1                             débit automatique de l'app
  rtt=48 perte=0 (en %)              aller-retour (ms), pertes isolées
  allonge=0 quand=20                 le chemin passe à cet aller-retour (ms) à cet instant (s)
  calme=0                            l'écran ne bouge presque pas N secondes, puis bouge autant
  rafale=0 rafalems=15               une rafale de pertes toutes les N secondes
  trou=0 troums=150                  le réseau s'arrête toutes les N secondes, sans rien perdre
  goulot=0 tampon=100                ligne (Mbit/s), file du routeur (ms)
  envoi=0                            place d'envoi du socket (Kio) : la file de la ligne est sur
                                     l'ordinateur, et retient la Station au lieu de jeter
  voisin=0                           un envoi de fichiers sur la même ligne (1 : QUIC ; 2 : TCP,
                                     garde=0.7 : ce qu'il garde de sa fenêtre à une perte)
  duree=60 graines=5 trace=0";

fn main() {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "aide" || a == "--help" || !a.contains('=')) {
        println!("{AIDE}");
        return;
    }
    let get = |key: &str, default: f64| {
        args.iter()
            .find_map(|a| a.strip_prefix(&format!("{key}=")))
            .map_or(default, |v| v.parse().unwrap_or_else(|_| panic!("{key} : nombre attendu")))
    };
    let modes: &[Mode] = match args.iter().find_map(|a| a.strip_prefix("mode=")).unwrap_or("tous") {
        "avant" => &[Mode::Before],
        "court" => &[Mode::Short],
        "file" => &[Mode::QueueOnly],
        "apres" => &[Mode::After],
        _ => &[Mode::Before, Mode::Short, Mode::QueueOnly, Mode::After],
    };
    let plan = Plan {
        mbit: get("mbit", 20.0),
        fps: get("ips", 60.0),
        key_weight: get("cle", 1.0),
        invalidates: get("invalide", 1.0) > 0.0,
        all_alone: get("tout", 0.0) > 0.0,
        marked: get("marque", 1.0) > 0.0,
        auto: get("auto", 1.0) > 0.0,
        neighbour: get("voisin", 0.0) == 1.0,
        tcp: if get("voisin", 0.0) == 2.0 { get("garde", 0.7) } else { 0.0 },
        seconds: get("duree", 60.0),
        calm: get("calme", 0.0),
        trace: get("trace", 0.0) > 0.0,
        net: network::Net {
            rtt_ms: get("rtt", 48.0),
            longer_ms: get("allonge", 0.0),
            longer_at_s: get("quand", if get("allonge", 0.0) > 0.0 { 20.0 } else { 0.0 }),
            loss: get("perte", 0.0) / 100.0,
            burst_every_s: get("rafale", 0.0),
            burst_ms: get("rafalems", 15.0),
            stall_every_s: get("trou", 0.0),
            stall_ms: get("troums", 150.0),
            line_mbit: get("goulot", 0.0),
            line_queue_ms: get("tampon", 100.0),
            send_buffer: get("envoi", 0.0) * 1024.0,
        },
    };
    let seeds = get("graines", 5.0) as u64;
    for &mode in modes {
        // Une graine par fil.
        let runs: Vec<Outcome> = std::thread::scope(|s| {
            let runs: Vec<_> = (1..=seeds).map(|seed| s.spawn(move || session::run(mode, plan, seed))).collect();
            runs.into_iter().map(|r| r.join().unwrap()).collect()
        });
        println!("{:<6} {}", mode.name(), Outcome::mean(&runs).line(plan.neighbour || plan.tcp > 0.0));
    }
}
