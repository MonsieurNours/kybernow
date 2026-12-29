//! Débit automatique (docs/debit-automatique.md) : chaque seconde, la session
//! regarde l'aller-retour réseau, les paquets perdus et les trous de l'image,
//! et ajuste la part du débit du profil qu'elle demande à l'ordinateur.
//!
//! Le calcul tient ici, sans horloge ni réseau : la session lui donne la
//! seconde écoulée (`Second`) et applique la part rendue. On garde une part
//! (entre 0 et 1) plutôt qu'un débit, pour qu'un changement de définition ou
//! d'écrans garde la même marge par rapport au débit du profil.

use std::collections::VecDeque;

use crate::latency::Second;

/// Débit sous lequel on ne descend pas (bit/s) : le plancher de l'encodeur
/// de la Station (Admin › Débit minimum, 5 Mbit/s par défaut). Plus bas, il
/// le remonte de toute façon.
pub const FLOOR: u32 = 5_000_000;

/// Pourquoi le débit visé est ce qu'il est (Statistiques, ligne « Débit
/// visé », docs/link-ui.md). Quand plusieurs raisons jouent, c'est celle qui
/// fixe la valeur : le plafond de l'app, puis le repli, puis le débit
/// automatique, puis la nature du réglage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetReason {
    /// Un profil, au débit du profil (pas baissé).
    Auto,
    /// Le débit automatique l'a baissé sous celui du profil.
    Lowered,
    /// Débit réglé à la main (« Personnalisé »).
    Manual,
    /// PyroWave avec un profil : le débit automatique est en pause.
    PyroWavePaused,
    /// L'app plafonne le débit (`Session::set_bitrate_cap` : fenêtre
    /// cachée, app en arrière-plan).
    AppCapped,
    /// Flux allégé après un repli (`Recovery::fallback_bitrate`).
    Fallback,
    /// Plafond de l'encodeur de l'ordinateur (`StreamSettings::encoder_max`,
    /// ou débit redescendu pendant la session : docs/profil-auto.md).
    EncoderCap,
}

impl TargetReason {
    /// Code des ponts (C, JNI) : 0 Auto, 1 baissé, 2 à la main, 3 PyroWave,
    /// 4 plafond de l'app, 5 repli, 6 plafond de l'encodeur.
    pub fn code(self) -> u32 {
        match self {
            Self::Auto => 0,
            Self::Lowered => 1,
            Self::Manual => 2,
            Self::PyroWavePaused => 3,
            Self::AppCapped => 4,
            Self::Fallback => 5,
            Self::EncoderCap => 6,
        }
    }

    pub fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Auto,
            1 => Self::Lowered,
            2 => Self::Manual,
            3 => Self::PyroWavePaused,
            4 => Self::AppCapped,
            5 => Self::Fallback,
            6 => Self::EncoderCap,
            _ => return None,
        })
    }
}

/// Le débit que la session demande à l'ordinateur, et pourquoi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TargetBitrate {
    /// Débit demandé à Kyber, en bit/s.
    pub bitrate: u32,
    /// Débit du profil (ou réglé à la main), en bit/s, avant le débit
    /// automatique, le repli et le plafond de l'app ; PyroWave : celui dont
    /// l'image a besoin.
    pub profile: u32,
    pub reason: TargetReason,
}

/// Ce qui fixe le débit d'une session, dans l'ordre où la session
/// l'applique ([`TargetBitrate::compute`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TargetInputs {
    /// Débit du profil, ou réglé à la main (bit/s).
    pub base: u32,
    /// Le débit automatique joue : son débit pour `base`.
    pub adaptive: Option<u32>,
    /// Plafond du repli (flux allégé), bit/s.
    pub fallback_cap: Option<u32>,
    /// Plafond de l'encodeur de l'ordinateur, bit/s (tous les écrans).
    pub encoder_cap: Option<u32>,
    /// Plafond de l'app (fenêtre cachée), bit/s.
    pub app_cap: Option<u32>,
    /// Pas de profil : débit réglé à la main.
    pub manual: bool,
    /// PyroWave avec un profil : débit automatique en pause.
    pub pyrowave_paused: bool,
    /// Réparation des images envoyée par la Station, rapportée à l'image
    /// (canal de retour, docs/canal-de-retour.md). Au-delà de
    /// [`REPAIR_BUDGET`], le débit baisse pour que l'image et sa réparation
    /// tiennent dans ce que la session envoyait avant. En ‰ (300 = 30 %).
    pub repair_pm: Option<u32>,
}

/// Part de réparation que le débit d'un profil laisse déjà
/// (docs/profil-auto.md : « moins la correction d'erreurs (30 %) »).
pub const REPAIR_BUDGET: f64 = 0.3;

/// La part au plus que la réparation peut prendre au débit : ce que la Station
/// envoie pour une image ordinaire sur le pire réseau (la moitié de l'image).
const REPAIR_MOST: f64 = 0.5;
/// La part retenue redescend de ceci par seconde, une fois la perte passée.
const REPAIR_EASE: f64 = 0.05;

/// La part de réparation à compter dans le débit demandé.
///
/// Celle que la Station a **envoyée**, rapportée au poids de l'image, ne dit
/// rien quand l'image ne pèse presque rien : une image de menu tient en 300
/// octets, son unique datagramme de réparation en fait 1 200, soit 390 % pour
/// 0,6 Mbit/s. Celle qu'elle **vise** pour une image ordinaire ne dépend que
/// des pertes : on retient la plus petite des deux.
#[derive(Debug, Clone, Copy, Default)]
pub struct RepairShare(Option<f64>);

impl RepairShare {
    /// Une seconde de plus. Monte tout de suite, redescend petit à petit : les
    /// pertes viennent par à-coups, le débit ne fait pas l'aller-retour avec.
    pub fn second(&mut self, sent: f64, aimed: Option<f64>) -> f64 {
        let now = sent.min(aimed.unwrap_or(REPAIR_MOST)).clamp(0.0, REPAIR_MOST);
        let share = self.0.map_or(now, |last| now.max(last - REPAIR_EASE));
        self.0 = Some(share);
        share
    }
}

impl TargetBitrate {
    /// Le débit visé et la raison qui le fixe : la dernière étape qui l'a
    /// baissé l'emporte (plafond de l'app, puis repli, puis débit
    /// automatique) ; sinon la nature du réglage (PyroWave en pause, à la
    /// main, Auto).
    pub fn compute(i: TargetInputs) -> Self {
        let mut b = i.base;
        let mut reason = if i.pyrowave_paused {
            TargetReason::PyroWavePaused
        } else if i.manual {
            TargetReason::Manual
        } else {
            TargetReason::Auto
        };
        if let Some(cap) = i.encoder_cap
            && cap < b
        {
            b = cap;
            reason = TargetReason::EncoderCap;
        }
        let base = b;
        if let Some(a) = i.adaptive
            && a < b
        {
            b = a;
            reason = TargetReason::Lowered;
        }
        // Réparation au-delà de sa part : image et réparation ensemble restent
        // à peu près dans le débit visé plus 30 % (docs/canal-de-retour.md).
        if let Some(r) = i.repair_pm.map(|pm| f64::from(pm) / 1000.0)
            && r > REPAIR_BUDGET
        {
            let cap = (f64::from(base) * (1.0 + REPAIR_BUDGET) / (1.0 + r)) as u32;
            if cap < b {
                b = cap;
                reason = TargetReason::Lowered;
            }
        }
        if let Some(cap) = i.fallback_cap
            && cap < b
        {
            b = cap;
            reason = TargetReason::Fallback;
        }
        if let Some(cap) = i.app_cap
            && cap < b
        {
            b = cap;
            reason = TargetReason::AppCapped;
        }
        Self { bitrate: b, profile: base, reason }
    }

    /// Mbit/s arrondis, comme les Statistiques les montrent.
    pub fn mbps(bitrate: u32) -> u32 {
        // En u64 : un débit à `u32::MAX` (plafond multi-écrans saturé) ne
        // déborde plus (COEUR-28).
        ((u64::from(bitrate) + 500_000) / 1_000_000) as u32
    }

    /// La ligne « Débit visé » des Statistiques : « 42 / 60 Mbit/s · baissé,
    /// réseau saturé », « 60 Mbit/s · Auto », « 80 Mbit/s · réglé à la
    /// main », « 320 Mbit/s · PyroWave, Auto en pause », « 20 Mbit/s ·
    /// fenêtre cachée », « 15 Mbit/s · flux allégé », « 440 Mbit/s ·
    /// plafond de l'encodeur ».
    pub fn text(&self, lang: crate::i18n::Lang) -> String {
        let target = Self::mbps(self.bitrate).to_string();
        let profile = Self::mbps(self.profile).to_string();
        let key = match self.reason {
            TargetReason::Auto => "bitrate.target_auto",
            TargetReason::Lowered => "bitrate.target_lowered",
            TargetReason::Manual => "bitrate.target_manual",
            TargetReason::PyroWavePaused => "bitrate.target_pyrowave",
            TargetReason::AppCapped => "bitrate.target_capped",
            TargetReason::Fallback => "bitrate.target_fallback",
            TargetReason::EncoderCap => "bitrate.target_encoder",
        };
        crate::i18n::tr(lang, key, &[("target", &target), ("profile", &profile)])
    }

    /// Le libellé de la ligne : « Débit visé » / “Target bitrate”.
    pub fn label(lang: crate::i18n::Lang) -> String {
        crate::i18n::tr(lang, "bitrate.target_label", &[])
    }
}

/// Fenêtre où l'on cherche l'aller-retour du réseau au repos.
const BASE_WINDOW: usize = 10;
/// Aller-retour au-dessus du repos qui annonce une file qui se remplit : le
/// plus grand de 15 ms et de la moitié du repos.
const QUEUE_MS: f64 = 15.0;
/// Perte (en % des paquets reçus) qui compte comme une seconde chargée.
const LOSS_PCT: f64 = 2.0;
/// Perte qui fait baisser tout de suite, sans attendre la seconde suivante.
const HEAVY_LOSS_PCT: f64 = 10.0;
/// Paquets perdus en dessous desquels une perte ne compte pas (une image
/// de bureau immobile envoie peu : un paquet perdu y pèse trop lourd).
const MIN_LOST: u32 = 3;
/// Taille moyenne d'un datagramme d'image, pour estimer le nombre de paquets.
const PACKET_BYTES: u64 = 1200;
/// Baisse d'un cran.
const DOWN: f64 = 0.7;
/// Hausse d'un cran, et hausse prudente près du débit qui a déjà chargé.
const UP: f64 = 1.15;
const UP_NEAR: f64 = 1.05;
/// Secondes propres avant une hausse.
const CLEAN_BEFORE_UP: u32 = 4;
/// Une seconde est trop légère pour compter comme propre sous cette part du
/// débit demandé, et avec moins de [`STILL_IMAGES`] images : un écran immobile
/// ou presque ne dit pas que le réseau tiendrait un débit plus haut.
const LIGHT: f64 = 0.25;
/// L'affinage d'une image immobile (Station Mac 0097) en montre sept au plus
/// dans une seconde. Un film en montre 24 : la Station plafonne chacune à sa
/// part du débit (0030), il reste donc sous [`LIGHT`] même quand toutes en
/// manquent. Images de l'écran principal, les seules que l'app compte.
const STILL_IMAGES: u32 = 10;
/// Secondes sans charge avant une hausse sans autre preuve : une lecture, une
/// page de temps en temps, retrouve son débit petit à petit.
const QUIET_BEFORE_UP: u32 = 60;
/// Une seconde chargée compte encore après tant de secondes légères ou vides :
/// une page sur trois secondes suffit à charger une ligne trop petite.
const LOADED_MEMORY: u32 = 4;
/// Secondes sans décision après un changement (le réseau et l'encodeur
/// s'y font).
const HOLD: u32 = 2;
/// Durée pendant laquelle on se souvient du débit qui a chargé.
const REMEMBER: u32 = 60;

/// Ce que la seconde écoulée dit du réseau.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Load {
    /// Rien à signaler, avec assez d'image pour le savoir.
    Clean,
    /// Rien à signaler, mais presque rien n'est passé : la seconde ne compte
    /// ni pour une hausse, ni pour une baisse.
    Light,
    /// File qui se remplit ou pertes.
    Loaded,
    /// Pertes lourdes : on baisse sans attendre.
    Heavy,
    /// Pas assez de mesures pour juger (pas d'image, pas d'aller-retour).
    Unknown,
}

#[derive(Debug, Clone)]
pub struct AdaptiveBitrate {
    /// Part du débit du profil demandée, entre `floor` et 1.
    share: f64,
    /// Allers-retours des dernières secondes (ms), pour le repos.
    rtts: VecDeque<f64>,
    /// Secondes chargées d'affilée, secondes propres d'affilée.
    loaded: u32,
    clean: u32,
    /// Secondes depuis la dernière chargée, et sans charge ni changement.
    since_loaded: u32,
    quiet: u32,
    /// Secondes restantes sans décision.
    hold: u32,
    /// Part qui a chargé le réseau la dernière fois, et depuis combien de
    /// secondes.
    loaded_at: Option<(f64, u32)>,
}

impl Default for AdaptiveBitrate {
    fn default() -> Self {
        Self::new()
    }
}

impl AdaptiveBitrate {
    /// Départ au débit du profil : sur le réseau local, il passe d'emblée.
    pub fn new() -> Self {
        Self { share: 1.0, rtts: VecDeque::new(), loaded: 0, clean: 0, since_loaded: 0, quiet: 0, hold: 0, loaded_at: None }
    }

    /// Part du débit du profil à demander.
    pub fn share(&self) -> f64 {
        self.share
    }

    /// Débit à demander pour un débit de profil `need` (bit/s).
    pub fn bitrate(&self, need: u32) -> u32 {
        let floor = FLOOR.min(need);
        ((need as f64 * self.share).round() as u32).clamp(floor, need)
    }

    /// Le chemin a changé (flux relancé, relais) : l'aller-retour au repos
    /// est à réapprendre ; la part reste.
    pub fn new_path(&mut self) {
        self.rtts.clear();
        self.loaded = 0;
        self.clean = 0;
        self.quiet = 0;
        self.hold = HOLD;
    }

    /// Ce que dit une seconde, d'après l'aller-retour au repos connu.
    pub fn judge(&self, s: &Second) -> Load {
        // Canal de retour (docs/canal-de-retour.md) : les datagrammes de la
        // Station et ceux perdus, comptés exactement par l'app. Sinon,
        // l'estimation d'avant : pertes de QUIC sur les paquets déduits des
        // octets reçus.
        let (packets, lost_packets) = match s.feedback {
            Some(f) if f.datagrams > 0 => (f.datagrams, f.lost),
            _ => (s.bytes / PACKET_BYTES + u64::from(s.lost_packets), u64::from(s.lost_packets)),
        };
        let loss = if packets > 0 { lost_packets as f64 * 100.0 / packets as f64 } else { 0.0 };
        let lost = lost_packets >= u64::from(MIN_LOST);
        if lost && loss >= HEAVY_LOSS_PCT {
            return Load::Heavy;
        }
        if (lost && loss >= LOSS_PCT) || s.holes > 0 {
            return Load::Loaded;
        }
        let Some(rtt) = s.rtt_ms else {
            return Self::unloaded(s);
        };
        if let Some(base) = self.base() {
            if rtt > base + QUEUE_MS.max(base / 2.0) {
                return Load::Loaded;
            }
        }
        Self::unloaded(s)
    }

    /// Une seconde sans signe de charge : propre si l'image a pris une part
    /// nette du débit demandé ou a vraiment bougé, légère sinon.
    fn unloaded(s: &Second) -> Load {
        let light = s.displayed < STILL_IMAGES && s.target.is_some_and(|t| ((s.bytes * 8) as f64) < f64::from(t.bitrate) * LIGHT);
        match s.bytes {
            0 => Load::Unknown,
            _ if light => Load::Light,
            _ => Load::Clean,
        }
    }

    fn base(&self) -> Option<f64> {
        self.rtts.iter().copied().reduce(f64::min)
    }

    /// Juge une seconde et apprend son aller-retour, sans toucher à la part :
    /// en pause (PyroWave), le réseau reste observé.
    pub fn watch(&mut self, s: &Second) -> Load {
        let load = self.judge(s);
        // L'aller-retour entre dans le repos après le jugement : une seconde
        // chargée ne se compare pas à elle-même.
        if let Some(rtt) = s.rtt_ms {
            self.rtts.push_back(rtt);
            while self.rtts.len() > BASE_WINDOW {
                self.rtts.pop_front();
            }
        }
        load
    }

    /// Une seconde de plus. Rend la nouvelle part quand elle change.
    /// `need` est le débit du profil (bit/s), pour le plancher.
    pub fn second(&mut self, s: &Second, need: u32) -> Option<f64> {
        let load = self.watch(s);
        if let Some((_, age)) = &mut self.loaded_at {
            *age += 1;
            if *age > REMEMBER {
                self.loaded_at = None;
            }
        }
        self.since_loaded = self.since_loaded.saturating_add(1);
        self.quiet = self.quiet.saturating_add(1);
        if self.since_loaded > LOADED_MEMORY {
            self.loaded = 0;
        }
        match load {
            Load::Unknown => return None,
            Load::Clean => {
                self.loaded = 0;
                self.clean += 1;
            }
            // Le compte des secondes propres attend, sans repartir de zéro :
            // un bureau où l'on lit et défile remonte au fil de ses gestes.
            Load::Light => {}
            Load::Loaded | Load::Heavy => {
                self.clean = 0;
                self.quiet = 0;
                self.since_loaded = 0;
                self.loaded += 1;
            }
        }
        if self.hold > 0 {
            self.hold -= 1;
            // Des pertes lourdes n'attendent pas la fin du répit.
            if load != Load::Heavy {
                return None;
            }
        }
        let floor = (f64::from(FLOOR.min(need)) / f64::from(need.max(1))).min(1.0);
        let before = self.share;
        if load == Load::Heavy || self.loaded >= 2 {
            self.loaded_at = Some((self.share, 0));
            self.share = (self.share * DOWN).max(floor);
            self.loaded = 0;
        } else if (self.clean >= CLEAN_BEFORE_UP || self.quiet >= QUIET_BEFORE_UP) && self.share < 1.0 {
            let near = self.loaded_at.is_some_and(|(at, _)| self.share * UP >= at * 0.9);
            self.share = (self.share * if near { UP_NEAR } else { UP }).min(1.0);
            self.clean = 0;
        }
        if (self.share - before).abs() < 1e-9 {
            return None;
        }
        self.hold = HOLD;
        self.quiet = 0;
        Some(self.share)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEED: u32 = 60_000_000;

    fn sec(rtt: f64, lost: u32, mbps: u64) -> Second {
        Second { rtt_ms: Some(rtt), lost_packets: lost, bytes: mbps * 1_000_000 / 8, ..Default::default() }
    }

    fn run(a: &mut AdaptiveBitrate, s: &Second, n: usize) {
        for _ in 0..n {
            a.second(s, NEED);
        }
    }

    /// COEUR-28 : pas de débordement près de `u32::MAX`.
    #[test]
    fn mbps_sans_debordement() {
        assert_eq!(TargetBitrate::mbps(u32::MAX), 4295);
        assert_eq!(TargetBitrate::mbps(59_600_000), 60);
    }

    #[test]
    fn reseau_local_propre_debit_du_profil() {
        let mut a = AdaptiveBitrate::new();
        run(&mut a, &sec(2.0, 0, 60), 60);
        assert_eq!(a.bitrate(NEED), NEED);
    }

    #[test]
    fn file_qui_monte_baisse_apres_deux_secondes() {
        let mut a = AdaptiveBitrate::new();
        run(&mut a, &sec(2.0, 0, 60), 10);
        assert_eq!(a.second(&sec(40.0, 0, 60), NEED), None, "une seconde seule ne suffit pas");
        assert_eq!(a.second(&sec(40.0, 0, 60), NEED), Some(0.7));
        assert_eq!(a.bitrate(NEED), 42_000_000);
    }

    #[test]
    fn pic_wifi_isole_sans_effet() {
        let mut a = AdaptiveBitrate::new();
        for i in 0..60 {
            let rtt = if i % 7 == 0 { 80.0 } else { 3.0 };
            a.second(&sec(rtt, 0, 60), NEED);
        }
        assert_eq!(a.bitrate(NEED), NEED);
    }

    #[test]
    fn pertes_lourdes_baisse_immediate() {
        let mut a = AdaptiveBitrate::new();
        run(&mut a, &sec(2.0, 0, 60), 5);
        // 60 Mb/s ≈ 6 250 paquets : 1 000 perdus, c'est 14 %.
        assert_eq!(a.second(&sec(2.0, 1000, 60), NEED), Some(0.7));
        assert!(a.second(&sec(2.0, 1000, 42), NEED).is_some(), "pas de répit pour des pertes lourdes");
    }

    #[test]
    fn quelques_pertes_bureau_immobile_ignorees() {
        let mut a = AdaptiveBitrate::new();
        // Image immobile : 0,1 Mb/s (10 paquets), 2 paquets perdus (17 %).
        let still = Second { bytes: 12_500, ..sec(2.0, 2, 0) };
        run(&mut a, &still, 20);
        assert_eq!(a.share(), 1.0);
    }

    #[test]
    fn jamais_sous_le_plancher() {
        let mut a = AdaptiveBitrate::new();
        run(&mut a, &sec(2.0, 0, 60), 3);
        run(&mut a, &sec(2.0, 2000, 60), 30);
        assert_eq!(a.bitrate(NEED), FLOOR);
        assert_eq!(a.bitrate(3_000_000), 3_000_000, "un profil sous le plancher garde son débit");
    }

    #[test]
    fn remonte_quand_le_reseau_redevient_propre() {
        let mut a = AdaptiveBitrate::new();
        run(&mut a, &sec(2.0, 0, 60), 10);
        run(&mut a, &sec(40.0, 0, 60), 2);
        assert!(a.share() < 1.0);
        run(&mut a, &sec(2.0, 0, 42), 60);
        assert_eq!(a.share(), 1.0);
    }

    /// Une seconde de `mbps` Mbit/s, demandée à la part en cours.
    fn asked(a: &AdaptiveBitrate, rtt: f64, mbps: f64) -> Second {
        let target = TargetBitrate { bitrate: a.bitrate(NEED), profile: NEED, reason: TargetReason::Auto };
        Second { rtt_ms: Some(rtt), bytes: (mbps * 125_000.0) as u64, target: Some(target), ..Default::default() }
    }

    /// Un profil à 60 Mbit/s tombé à 21, comme après trois baisses.
    fn lowered() -> AdaptiveBitrate {
        let mut a = AdaptiveBitrate::new();
        run(&mut a, &sec(2.0, 0, 60), 10);
        run(&mut a, &sec(40.0, 0, 60), 8);
        run(&mut a, &sec(2.0, 0, 60), 1);
        assert!((20..=22).contains(&(a.bitrate(NEED) / 1_000_000)), "{}", a.bitrate(NEED));
        a
    }

    /// L'affinage d'une image immobile (sept images au plus dans une seconde)
    /// ne dit pas que le réseau tiendrait plus : une hausse par minute, pas plus.
    #[test]
    fn un_ecran_immobile_remonte_a_peine() {
        let mut a = lowered();
        let low = a.share();
        for i in 0..110 {
            let s = Second { displayed: 7, ..asked(&a, 2.0, if i % 3 == 0 { 4.0 } else { 0.1 }) };
            assert_eq!(a.judge(&s), Load::Light);
            a.second(&s, NEED);
        }
        assert!(a.share() <= low * UP * 1.001, "{} {low}", a.share());
        // Plus rien ne bouge du tout : rien ne remonte.
        let share = a.share();
        run(&mut a, &Second { rtt_ms: Some(2.0), ..Default::default() }, 600);
        assert_eq!(a.share(), share);
        // L'image qui bouge vraiment, elle, fait remonter.
        for _ in 0..90 {
            let s = asked(&a, 2.0, f64::from(a.bitrate(NEED)) / 1e6);
            a.second(&s, NEED);
        }
        assert_eq!(a.share(), 1.0);
    }

    /// Deux minutes de film, et la part atteinte. `hz` : l'écran de la session ;
    /// `screens` : ses écrans, un seul bouge. Chaque image est à son plafond,
    /// une part du débit de son écran (0030).
    fn film(hz: f64, screens: f64) -> f64 {
        let mut a = lowered();
        for _ in 0..120 {
            let mbps = f64::from(a.bitrate(NEED)) / 1e6 / screens * 24.0 / hz;
            let s = Second { displayed: 24, ..asked(&a, 2.0, mbps) };
            assert!(((s.bytes * 8) as f64) < f64::from(a.bitrate(NEED)) * LIGHT, "l'essai porte sur moins du quart du débit");
            assert_eq!(a.judge(&s), Load::Clean);
            a.second(&s, NEED);
        }
        a.share()
    }

    #[test]
    fn un_film_a_24_images_en_120_hz_remonte() {
        assert_eq!(film(120.0, 1.0), 1.0);
    }

    #[test]
    fn un_film_a_cote_d_un_ecran_immobile_remonte() {
        assert_eq!(film(60.0, 2.0), 1.0);
    }

    /// Une page toutes les cinq secondes : le débit revient, un cran par minute.
    #[test]
    fn une_lecture_remonte_lentement() {
        let mut a = lowered();
        let mut last = a.share();
        let mut minutes = 0;
        while a.share() < 1.0 {
            minutes += 1;
            assert!(minutes <= 12, "{}", a.share());
            for i in 0..60 {
                let s = match i % 5 {
                    0 => Second { displayed: 7, ..asked(&a, 2.0, 3.0) },
                    1 => Second { displayed: 5, ..asked(&a, 2.0, 0.1) },
                    _ => Second { rtt_ms: Some(2.0), ..Default::default() },
                };
                a.second(&s, NEED);
            }
            assert!(a.share() <= last * UP * 1.001);
            last = a.share();
        }
        assert!(minutes >= 6, "{minutes} minutes");
    }

    /// Une seconde pleine sur trois, sur une ligne trop petite : le débit
    /// baisse. Une seule, sans suite, s'oublie.
    #[test]
    fn des_secondes_chargees_espacees_font_baisser() {
        let mut a = AdaptiveBitrate::new();
        run(&mut a, &sec(2.0, 0, 60), 10);
        for i in 0..6 {
            let s = asked(&a, if i % 3 == 0 { 60.0 } else { 2.0 }, if i % 3 == 0 { 50.0 } else { 0.5 });
            a.second(&s, NEED);
        }
        assert!(a.share() < 1.0);
        let mut a = AdaptiveBitrate::new();
        run(&mut a, &sec(2.0, 0, 60), 10);
        for i in 0..60 {
            let s = asked(&a, if i % 6 == 0 { 60.0 } else { 2.0 }, 0.5);
            a.second(&s, NEED);
        }
        assert_eq!(a.share(), 1.0);
    }

    /// Un bureau où l'on défile de temps en temps remonte aussi : les
    /// secondes légères ne remettent pas le compte à zéro.
    #[test]
    fn un_bureau_remonte_au_fil_des_gestes() {
        let mut a = AdaptiveBitrate::new();
        run(&mut a, &sec(2.0, 0, 60), 10);
        run(&mut a, &sec(40.0, 0, 60), 2);
        let low = a.share();
        for i in 0..30 {
            let s = asked(&a, 2.0, if i % 5 == 0 { 20.0 } else { 0.5 });
            a.second(&s, NEED);
        }
        assert!(a.share() > low, "{} > {low}", a.share());
        // Une file qui monte pendant une seconde légère compte toujours.
        let s = asked(&a, 60.0, 0.5);
        assert_eq!(a.judge(&s), Load::Loaded);
    }

    #[test]
    fn remonte_doucement_pres_du_debit_qui_a_charge() {
        let mut a = AdaptiveBitrate::new();
        run(&mut a, &sec(2.0, 0, 60), 10);
        run(&mut a, &sec(40.0, 0, 60), 2); // 1,0 → 0,7, chargé à 1,0
        let mut steps = Vec::new();
        for _ in 0..40 {
            if let Some(s) = a.second(&sec(2.0, 0, 42), NEED) {
                steps.push(s);
            }
        }
        // 0,7 × 1,15 = 0,805 ; puis 0,805 × 1,15 ≥ 0,9 : pas de 5 %.
        assert!((steps[0] - 0.805).abs() < 1e-9, "{steps:?}");
        assert!((steps[1] - 0.805 * 1.05).abs() < 1e-9, "{steps:?}");
    }

    #[test]
    fn sans_image_aucune_decision() {
        let mut a = AdaptiveBitrate::new();
        run(&mut a, &Second::default(), 20);
        assert_eq!(a.share(), 1.0);
    }

    #[test]
    fn nouveau_chemin_aller_retour_reappris() {
        let mut a = AdaptiveBitrate::new();
        run(&mut a, &sec(2.0, 0, 60), 10);
        // Passage par le relais : 30 ms au repos, ce n'est pas une file.
        a.new_path();
        run(&mut a, &sec(30.0, 0, 60), 20);
        assert_eq!(a.share(), 1.0);
    }

    #[test]
    fn trous_de_l_image_comptent() {
        let mut a = AdaptiveBitrate::new();
        run(&mut a, &sec(2.0, 0, 60), 10);
        let s = Second { holes: 2, ..sec(2.0, 0, 60) };
        a.second(&s, NEED);
        assert_eq!(a.second(&s, NEED), Some(0.7));
    }

    #[test]
    fn debit_vise_et_sa_raison() {
        use crate::i18n::Lang;
        let m = |v: u32| v * 1_000_000;
        let base = TargetInputs { base: m(60), adaptive: Some(m(60)), ..Default::default() };
        let t = TargetBitrate::compute(base);
        assert_eq!((t.bitrate, t.profile, t.reason), (m(60), m(60), TargetReason::Auto));
        assert_eq!(t.text(Lang::Fr), "60 Mbit/s · adaptatif");
        assert_eq!(t.text(Lang::En), "60 Mbit/s · adaptive");
        // Baissé par le débit automatique.
        let t = TargetBitrate::compute(TargetInputs { adaptive: Some(m(42)), ..base });
        assert_eq!((t.bitrate, t.reason), (m(42), TargetReason::Lowered));
        assert_eq!(t.text(Lang::Fr), "42 / 60 Mbit/s · baissé, réseau saturé");
        assert_eq!(t.text(Lang::En), "42 / 60 Mbit/s · lowered, network saturated");
        // Débit adaptatif coupé (fixe), PyroWave en pause.
        let t = TargetBitrate::compute(TargetInputs { base: m(80), manual: true, ..Default::default() });
        assert_eq!(t.reason, TargetReason::Manual);
        assert_eq!(t.text(Lang::Fr), "80 Mbit/s · fixe");
        assert_eq!(t.text(Lang::En), "80 Mbit/s · fixed");
        let t = TargetBitrate::compute(TargetInputs { base: m(320), pyrowave_paused: true, ..Default::default() });
        assert_eq!(t.reason, TargetReason::PyroWavePaused);
        assert_eq!(t.text(Lang::Fr), "320 Mbit/s · PyroWave, adaptatif en pause");
        assert_eq!(t.text(Lang::En), "320 Mbit/s · PyroWave, adaptive paused");
        // Plafond de l'app, repli : celui qui fixe la valeur l'emporte.
        let t = TargetBitrate::compute(TargetInputs { adaptive: Some(m(42)), fallback_cap: Some(m(15)), app_cap: Some(m(20)), ..base });
        assert_eq!((t.bitrate, t.reason), (m(15), TargetReason::Fallback));
        assert_eq!(t.text(Lang::Fr), "15 Mbit/s · flux allégé");
        assert_eq!(t.text(Lang::En), "15 Mbit/s · lightened stream");
        let t = TargetBitrate::compute(TargetInputs { adaptive: Some(m(42)), fallback_cap: Some(m(30)), app_cap: Some(m(20)), ..base });
        assert_eq!((t.bitrate, t.reason), (m(20), TargetReason::AppCapped));
        assert_eq!(t.text(Lang::Fr), "20 Mbit/s · fenêtre cachée");
        assert_eq!(t.text(Lang::En), "20 Mbit/s · window hidden");
        // Un plafond au-dessus du débit ne fixe rien.
        let t = TargetBitrate::compute(TargetInputs { adaptive: Some(m(42)), fallback_cap: Some(m(50)), app_cap: Some(m(42)), ..base });
        assert_eq!((t.bitrate, t.reason), (m(42), TargetReason::Lowered));
        let t = TargetBitrate::compute(TargetInputs { manual: true, app_cap: Some(m(90)), ..base });
        assert_eq!(t.reason, TargetReason::Manual);
        assert_eq!(TargetBitrate::label(Lang::Fr), "Débit visé");
        assert_eq!(TargetBitrate::label(Lang::En), "Target bitrate");
        // Plafond de l'encodeur : sous le profil, il le remplace (le débit
        // automatique part de lui) ; un repli plus bas l'emporte.
        let t = TargetBitrate::compute(TargetInputs { base: m(593), encoder_cap: Some(m(440)), adaptive: None, ..base });
        assert_eq!((t.bitrate, t.profile, t.reason), (m(440), m(440), TargetReason::EncoderCap));
        assert_eq!(t.text(Lang::Fr), "440 Mbit/s · plafond de l'encodeur");
        assert_eq!(t.text(Lang::En), "440 Mbit/s · encoder ceiling");
        let t = TargetBitrate::compute(TargetInputs { base: m(593), encoder_cap: Some(m(440)), adaptive: Some(m(300)), ..base });
        assert_eq!((t.bitrate, t.profile, t.reason), (m(300), m(440), TargetReason::Lowered));
        let t = TargetBitrate::compute(TargetInputs { base: m(60), encoder_cap: Some(m(440)), ..base });
        assert_eq!(t.reason, TargetReason::Auto, "plafond au-dessus : rien");
        for c in 0..7 {
            assert_eq!(TargetReason::from_code(c).map(TargetReason::code), Some(c));
        }
        assert_eq!(TargetReason::from_code(7), None);
    }

    #[test]
    fn reparation_dans_le_budget_du_debit() {
        let m = |v: u32| v * 1_000_000;
        let base = TargetInputs { base: m(60), adaptive: Some(m(60)), ..Default::default() };
        // Sous les 30 % que le profil laisse : rien ne change.
        let t = TargetBitrate::compute(TargetInputs { repair_pm: Some(50), ..base });
        assert_eq!((t.bitrate, t.reason), (m(60), TargetReason::Auto));
        let t = TargetBitrate::compute(TargetInputs { repair_pm: Some(300), ..base });
        assert_eq!(t.bitrate, m(60));
        // Au-delà : image et réparation tiennent dans 60 × 1,3.
        let t = TargetBitrate::compute(TargetInputs { repair_pm: Some(500), ..base });
        assert_eq!((t.bitrate, t.reason), (52_000_000, TargetReason::Lowered));
        // Un débit automatique déjà plus bas l'emporte.
        let t = TargetBitrate::compute(TargetInputs { adaptive: Some(m(40)), repair_pm: Some(500), ..base });
        assert_eq!(t.bitrate, m(40));
    }

    /// Une image de menu : 390 % de réparation sur un câble parfait (mesuré
    /// avec le calcul de la Station), rien à retirer au débit.
    #[test]
    fn une_image_presque_vide_ne_coupe_pas_le_debit() {
        let mut r = RepairShare::default();
        for (sent, aimed) in [(0.04, 0.06), (3.93, 0.06), (0.07, 0.06), (7.8, 0.06), (0.0, 0.06)] {
            assert!(r.second(sent, Some(aimed)) <= 0.06, "{sent}");
        }
        // Avant les premiers rapports, la Station revient à 30 %, deux
        // datagrammes au moins : 780 % pour la même image.
        assert!(RepairShare::default().second(7.8, Some(0.3)) <= REPAIR_BUDGET);
        // Sans la part visée, jamais plus que la moitié.
        assert_eq!(RepairShare::default().second(3.93, None), REPAIR_MOST);
    }

    /// De vraies pertes : la réparation prend sa part tout de suite, puis la
    /// rend petit à petit.
    #[test]
    fn de_vraies_pertes_baissent_encore_le_debit() {
        let mut r = RepairShare::default();
        r.second(0.04, Some(0.06));
        let s = r.second(0.5, Some(0.5));
        assert_eq!(s, 0.5);
        let shares: Vec<f64> = (0..10).map(|_| r.second(0.04, Some(0.06))).collect();
        assert!((shares[0] - 0.45).abs() < 1e-9 && shares.windows(2).all(|w| w[1] <= w[0]), "{shares:?}");
        assert!(shares[4] <= REPAIR_BUDGET && shares[9] <= 0.06, "{shares:?}");
        // Une perte de plus pendant le retour : il repart de là.
        r.second(0.4, Some(0.4));
        assert_eq!(r.second(0.4, Some(0.4)), 0.4);
    }

    #[test]
    fn pertes_exactes_du_canal_de_retour() {
        use crate::latency::Feedback;
        let a = AdaptiveBitrate::new();
        // 60 Mb/s : l'estimation d'avant voit 6 250 paquets ; 100 perdus,
        // c'est 1,6 %, propre. Le canal compte 2 000 datagrammes : 5 %.
        let mut s = sec(2.0, 100, 60);
        assert_eq!(a.judge(&s), Load::Clean);
        s.feedback = Some(Feedback { datagrams: 2_000, lost: 100, ..Default::default() });
        assert_eq!(a.judge(&s), Load::Loaded);
        // Le canal sans perte l'emporte sur les compteurs de QUIC.
        s.feedback = Some(Feedback { datagrams: 2_000, lost: 0, ..Default::default() });
        assert_eq!(a.judge(&s), Load::Clean);
        // Un canal qui n'a rien vu cette seconde : l'estimation d'avant.
        s.feedback = Some(Feedback::default());
        assert_eq!(a.judge(&s), Load::Clean);
    }
}
