//! Prendre la suite d'une session (docs/envoyer.md) : l'image d'abord, comme
//! un spectateur ; affichée, la session passe à cet appareil ; sa connexion
//! d'hôte s'ouvre ensuite, et prend le relais sur une image clé. L'app ne voit
//! qu'un flux et qu'une session.

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

use crate::media::{Packet, PacketHandler};

/// Où en est un passage vers cet appareil
/// ([`crate::session::Platform::on_passage`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// L'image se prépare ; la session est toujours à l'autre appareil.
    Watching,
    /// La session est à cet appareil : son et commandes arrivent.
    Taken,
    /// Rien n'a changé chez l'autre appareil ; le texte à montrer.
    Failed(String),
}

/// Le début d'un flux : ce qu'un décodeur doit avoir reçu avant une image clé.
#[derive(Default, PartialEq)]
struct Head {
    codec: Option<u32>,
    config: Vec<(u64, Vec<u8>)>,
    /// Une image est passée depuis : des réglages neufs remplacent ceux-ci.
    used: bool,
}

impl Head {
    /// Vrai : ce paquet fait partie du début.
    fn note(&mut self, packet: &Packet<'_>) -> bool {
        match packet {
            Packet::Codec { codec } => *self = Head { codec: Some(*codec), ..Head::default() },
            Packet::Media { is_config: true, pts, data, .. } => {
                if std::mem::take(&mut self.used) {
                    self.config.clear();
                }
                self.config.push((*pts, data.to_vec()));
            }
            Packet::Media { .. } => {
                self.used = true;
                return false;
            }
            Packet::Hole { .. } => return false,
        }
        true
    }

    fn same(&self, other: &Head) -> bool {
        self.codec == other.codec && self.config.iter().map(|c| &c.1).eq(other.config.iter().map(|c| &c.1))
    }
}

#[derive(Default)]
struct Heads {
    look: Head,
    host: Head,
}

/// Deux entrées, une sortie. Ce que regarde le spectateur passe, jusqu'à la
/// première image clé de la connexion d'hôte ; ensuite, elle seule.
pub(crate) struct Gate {
    out: Arc<dyn PacketHandler>,
    heads: Mutex<Heads>,
    turned: AtomicBool,
}

impl Gate {
    pub(crate) fn new(out: Arc<dyn PacketHandler>) -> Arc<Self> {
        Arc::new(Gate { out, heads: Mutex::default(), turned: AtomicBool::new(false) })
    }

    /// La connexion d'hôte donne l'image.
    pub(crate) fn turned(&self) -> bool {
        self.turned.load(Ordering::SeqCst)
    }

    pub(crate) fn look(self: &Arc<Self>) -> Arc<dyn PacketHandler> {
        Arc::new(Mouth { gate: self.clone(), host: false })
    }

    /// Un flux d'hôte qui commence : ce qu'un flux précédent avait laissé ne compte plus.
    pub(crate) fn host(self: &Arc<Self>) -> Arc<dyn PacketHandler> {
        self.heads.lock().unwrap().host = Head::default();
        Arc::new(Mouth { gate: self.clone(), host: true })
    }

    fn pass(&self, host: bool, source: u32, packet: Packet<'_>) {
        // Le verrou garde l'ordre entre les deux flux ; une fois tourné, la
        // connexion d'hôte ne le prend plus.
        if self.turned() {
            if host {
                self.out.packet_from(source, packet);
            }
            return;
        }
        let mut heads = self.heads.lock().unwrap();
        if !host {
            if !self.turned() {
                heads.look.note(&packet);
                self.out.packet_from(source, packet);
            }
            return;
        }
        if heads.host.note(&packet) || !matches!(packet, Packet::Media { is_key: true, .. }) {
            return;
        }
        // Le même encodage : le décodeur continue, sans être refait.
        if !heads.host.same(&heads.look) {
            if let Some(codec) = heads.host.codec {
                self.out.packet_from(source, Packet::Codec { codec });
            }
            for (pts, data) in &heads.host.config {
                self.out.packet_from(source, Packet::Media { is_config: true, is_key: false, pts: *pts, data, resume: None });
            }
        }
        self.out.packet_from(source, packet);
        self.turned.store(true, Ordering::SeqCst);
    }
}

struct Mouth {
    gate: Arc<Gate>,
    host: bool,
}

impl PacketHandler for Mouth {
    fn packet(&self, packet: Packet<'_>) {
        self.gate.pass(self.host, 0, packet);
    }

    fn packet_from(&self, source_id: u32, packet: Packet<'_>) {
        self.gate.pass(self.host, source_id, packet);
    }
}

/// L'image affichée est-elle celle du spectateur ? Partagé avec
/// [`crate::session::Session`] : tant que oui, elle ne compte pas pour la
/// connexion d'hôte.
#[derive(Default)]
pub(crate) struct Borrowed {
    gate: Mutex<Option<Arc<Gate>>>,
    on: AtomicBool,
    seen: AtomicBool,
}

impl Borrowed {
    pub(crate) fn begin(&self, gate: Arc<Gate>) {
        *self.gate.lock().unwrap() = Some(gate);
        self.seen.store(false, Ordering::SeqCst);
        self.on.store(true, Ordering::SeqCst);
    }

    pub(crate) fn end(&self) {
        self.on.store(false, Ordering::SeqCst);
        *self.gate.lock().unwrap() = None;
    }

    /// Une image vient d'être affichée. Vrai : celle du spectateur.
    pub(crate) fn shown(&self) -> bool {
        if !self.on.load(Ordering::Relaxed) {
            return false;
        }
        self.seen.store(true, Ordering::SeqCst);
        self.gate.lock().unwrap().as_ref().is_some_and(|g| !g.turned())
    }

    pub(crate) fn seen(&self) -> bool {
        self.seen.load(Ordering::SeqCst)
    }
}

/// Le spectateur, le temps du passage.
pub(crate) struct Look {
    pub(crate) session: Arc<crate::session::Session>,
    pub(crate) gate: Arc<Gate>,
    /// La Station n'attend pas plus longtemps.
    pub(crate) until: Instant,
    /// Il ne reçoit plus rien : la connexion d'hôte fait tout.
    pub(crate) over: bool,
    /// Dernière image clé demandée pour la connexion d'hôte.
    pub(crate) asked: Instant,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Seen(Mutex<Vec<String>>);

    impl PacketHandler for Seen {
        fn packet(&self, _: Packet<'_>) {
            unreachable!("la source est toujours donnée")
        }
        fn packet_from(&self, source: u32, p: Packet<'_>) {
            self.0.lock().unwrap().push(match p {
                Packet::Codec { codec } => format!("{source} format {codec}"),
                Packet::Media { is_config: true, data, .. } => format!("{source} réglages {data:?}"),
                Packet::Media { is_key, pts, .. } => format!("{source} {} {pts}", if is_key { "clé" } else { "image" }),
                Packet::Hole { .. } => format!("{source} perte"),
            });
        }
    }

    fn config(data: &[u8]) -> Packet<'_> {
        Packet::Media { is_config: true, is_key: false, pts: 0, data, resume: None }
    }

    fn frame(is_key: bool, pts: u64) -> Packet<'static> {
        Packet::Media { is_config: false, is_key, pts, data: &[], resume: None }
    }

    fn opened() -> (Arc<Seen>, Arc<Gate>, Arc<dyn PacketHandler>) {
        let seen = Arc::new(Seen::default());
        let gate = Gate::new(seen.clone());
        let look = gate.look();
        look.packet_from(1, Packet::Codec { codec: 7 });
        look.packet_from(1, config(&[1, 2]));
        look.packet_from(1, frame(true, 10));
        (seen, gate, look)
    }

    #[test]
    fn la_connexion_d_hote_prend_le_relais_sur_une_image_cle() {
        let (seen, gate, look) = opened();
        let host = gate.host();
        for p in [Packet::Codec { codec: 7 }, config(&[1, 2]), frame(false, 11), Packet::Hole { missing_samples: 0 }] {
            host.packet_from(2, p);
        }
        look.packet_from(1, frame(false, 11));
        assert!(!gate.turned());
        host.packet_from(2, frame(true, 12));
        assert!(gate.turned());
        look.packet_from(1, frame(true, 12));
        look.packet_from(1, Packet::Codec { codec: 7 });
        host.packet_from(2, frame(false, 13));
        // Même format, mêmes réglages : le décodeur ne les revoit pas.
        assert_eq!(*seen.0.lock().unwrap(), ["1 format 7", "1 réglages [1, 2]", "1 clé 10", "1 image 11", "2 clé 12", "2 image 13"]);
    }

    #[test]
    fn un_autre_format_se_dit_avant_son_image() {
        for (codec, sets) in [(8, vec![1, 2]), (7, vec![3])] {
            let (seen, gate, _look) = opened();
            let host = gate.host();
            host.packet_from(2, Packet::Codec { codec });
            host.packet_from(2, config(&sets));
            host.packet_from(2, frame(true, 12));
            assert_eq!(seen.0.lock().unwrap()[3..], [format!("2 format {codec}"), format!("2 réglages {sets:?}"), "2 clé 12".into()]);
        }
    }

    #[test]
    fn un_flux_d_hote_refait_repart_de_zero() {
        let (seen, gate, _look) = opened();
        gate.host().packet_from(2, Packet::Codec { codec: 9 });
        let host = gate.host();
        host.packet_from(3, Packet::Codec { codec: 7 });
        host.packet_from(3, config(&[5]));
        // Des réglages neufs remplacent ceux d'avant, sans s'y ajouter.
        host.packet_from(3, frame(false, 11));
        host.packet_from(3, config(&[1, 2]));
        host.packet_from(3, frame(true, 12));
        assert_eq!(seen.0.lock().unwrap()[3..], ["3 clé 12"]);
    }

    #[test]
    fn l_image_du_spectateur_ne_compte_pas_pour_l_hote() {
        let (_, gate, _look) = opened();
        let b = Borrowed::default();
        assert!(!b.shown() && !b.seen(), "session ordinaire");
        b.begin(gate.clone());
        assert!(b.shown() && b.seen());
        gate.host().packet_from(2, frame(true, 12));
        assert!(!b.shown());
        b.end();
        assert!(!b.shown());
    }
}
