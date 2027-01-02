//! Ce que l'app sait d'une session, tel qu'il se montre. Rien ne se calcule ici : le débit que choisit un profil, les
//! formats possibles, la taille reçue viennent du cœur.

use super::super::Tint;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Role {
    #[default]
    Host,
    Guest(Right),
    /// Un ami a prêté cet ordinateur.
    Friend,
}

/// Ce qu'un invité peut faire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Right {
    #[default]
    Watch,
    Play,
    Keyboard,
    Both,
}

impl Right {
    pub fn of(pad: bool, keyboard: bool) -> Right {
        match (pad, keyboard) { (true, true) => Right::Both, (true, false) => Right::Play, (false, true) => Right::Keyboard, _ => Right::Watch }
    }
    pub fn key(self) -> &'static str {
        match self { Right::Watch => "session.role.spectator", Right::Play => "session.role.player", Right::Keyboard => "session.role.keyboardAndMouse", Right::Both => "session.role.playerKeyboardAndMouse" }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Link {
    #[default]
    Ok,
    Weak,
    Lost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Codec {
    #[default]
    Hevc,
    H264,
    Av1,
    PyroWave,
}

impl Codec {
    pub const ALL: [Codec; 4] = [Codec::Hevc, Codec::H264, Codec::Av1, Codec::PyroWave];
    /// Le nom de la valeur : le même que dans les réglages.
    pub fn id(self) -> &'static str {
        match self { Codec::Hevc => "hevc", Codec::H264 => "h264", Codec::Av1 => "av1", Codec::PyroWave => "pyrowave" }
    }
    pub fn name(self) -> &'static str {
        match self { Codec::Hevc => "HEVC", Codec::H264 => "H.264", Codec::Av1 => "AV1", Codec::PyroWave => "PyroWave" }
    }
    pub fn of(id: &str) -> Option<Codec> {
        Codec::ALL.into_iter().find(|c| c.id() == id)
    }
    /// Les couleurs qu'il ne transporte pas : texte net, HDR.
    pub fn refuses(self) -> [bool; 3] {
        match self { Codec::H264 => [false, true, true], Codec::Av1 => [false, true, false], _ => [false; 3] }
    }
    /// L'enregistrement de la session n'en veut pas.
    pub fn records(self) -> bool {
        !matches!(self, Codec::Av1 | Codec::PyroWave)
    }
}

/// L'image se relance : demandé, puis en cours (elle s'assombrit).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Restart {
    #[default]
    No,
    Asked,
    Now,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    /// Jeu, Bureau, Max, Auto.
    pub profile: usize,
    /// Combien de réglages s'écartent du profil.
    pub changed: usize,
    /// Le format choisi à la main ; celui que le profil choisit ; celui qui arrive.
    pub chosen: Option<Codec>,
    pub auto: Codec,
    pub codec: Codec,
    /// Les formats impossibles, et pourquoi.
    pub refused: Vec<(Codec, String)>,
    /// Les couleurs impossibles (leur rang), et pourquoi.
    pub colours_refused: Vec<(usize, String)>,
    /// Le profil Auto a déjà son test : le choisir ne le relance pas.
    pub tested: bool,
    /// Ce que dit « Auto » : 0 avec ce profil, 1 PyroWave demande un câble, 2 PyroWave, car relié par câble.
    pub auto_note: usize,
    /// PyroWave sans câble : `wifi` ou `relais`.
    pub risky: Option<&'static str>,
    /// Standard, Texte net, HDR.
    pub colours: usize,
    /// Le débit réglé (ou choisi par le profil), s'il l'est à la main, et le plus haut possible.
    pub bitrate: u32,
    pub by_hand: bool,
    pub max_bitrate: u32,
    /// Celui qui arrive vraiment ; celui que la session demande, quand l'app le sait (0 : le même).
    pub now: u32,
    pub aim: u32,
    pub adaptive: bool,
    /// Comme cet écran, Au plus 4K, Sur mesure, Comme la fenêtre ; la taille sur mesure.
    pub definition: usize,
    pub custom: usize,
    /// Les tailles « sur mesure » de cet écran ; vide : [`SIZES`].
    pub sizes: Vec<(u32, u32)>,
    /// L'écran de l'ordinateur peut suivre la fenêtre de cette session. « Adapter l'écran », quand il est à refaire : le nom
    /// de la commande, et ce que cela demande.
    pub follows: bool,
    pub fit: Option<(String, String)>,
    pub rate: usize,
    pub displays: usize,
    /// Agrandir l'image à la taille de l'écran, et sa netteté.
    pub upscale: bool,
    pub sharpness: u32,
    /// Coupé tout seul : l'appareil ne suivait pas.
    pub upscale_failed: bool,
    /// Éteint parce que l'appareil est sur batterie ; la personne n'a rien choisi.
    pub upscale_battery: bool,
    /// L'image est en HDR : elle reste étirée, et la ligne le dit.
    pub upscale_hdr: bool,
    /// L'image reçue : taille, images par seconde. L'écran d'ici.
    pub size: (u32, u32),
    pub fps: u32,
    pub screen: (u32, u32),
    /// Plus petite que l'écran d'ici.
    pub smaller: bool,
    pub restarting: Restart,
    /// L'image est allégée pour cette session ; `None` : la barre n'en parle pas.
    pub light: Option<bool>,
    /// L'image d'un invité : Auto, Comme l'hôte, 4K, 1080p, 720p.
    pub quality: usize,
    /// Les formats et les couleurs que cet appareil n'aura jamais : ils ne se montrent pas.
    pub absent: Vec<Codec>,
    pub colours_absent: Vec<usize>,
    /// Un conseil propre à cet appareil : son nom, sa phrase, son bouton, et la réponse que l'app reçoit alors.
    pub tip: Option<[String; 4]>,
}

impl Default for Image {
    fn default() -> Image {
        Image {
            profile: 0,
            changed: 0,
            chosen: None,
            auto: Codec::Hevc,
            codec: Codec::Hevc,
            refused: Vec::new(),
            colours_refused: Vec::new(),
            tested: false,
            auto_note: 0,
            risky: None,
            colours: 0,
            bitrate: 50,
            by_hand: false,
            max_bitrate: 500,
            now: 50,
            aim: 0,
            adaptive: true,
            definition: 0,
            custom: 2,
            sizes: Vec::new(),
            follows: true,
            fit: None,
            rate: 0,
            displays: 0,
            upscale: true,
            sharpness: 40,
            upscale_failed: false,
            upscale_battery: false,
            upscale_hdr: false,
            size: (1920, 1080),
            fps: 60,
            screen: (1920, 1080),
            smaller: false,
            restarting: Restart::No,
            light: None,
            quality: 0,
            absent: Vec::new(),
            colours_absent: Vec::new(),
            tip: None,
        }
    }
}

/// Les tailles « sur mesure ».
pub const SIZES: [(u32, u32); 4] = [(3840, 2160), (2560, 1440), (1920, 1080), (1280, 720)];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sound {
    /// Auto, Stéréo, 5.1, 7.1, Sur l'ordinateur ; ce que donne Auto.
    pub channels: usize,
    pub surround: bool,
    pub muted: bool,
    /// Garder ce son quand une autre session passe devant.
    pub keep: bool,
    /// Cet appareil a un micro, une caméra.
    pub has_mic: bool,
    pub has_camera: bool,
    pub mic: bool,
    pub camera: bool,
    /// Pourquoi ils ne s'allument pas.
    pub mic_refused: Option<String>,
    pub camera_refused: Option<String>,
    /// Les caméras à choisir.
    pub cameras: Vec<String>,
    pub camera_at: usize,
    /// Les voies de cet appareil, quand ce ne sont pas celles du catalogue ; et le titre du panneau, sans caméra.
    pub names: Vec<String>,
    pub title: Option<String>,
}

/// Une manette branchée.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pad {
    pub name: String,
    /// Vue par les jeux : Auto, DualSense, Xbox.
    pub seen: usize,
    /// C'est une manette Xbox : les jeux la voient telle quelle.
    pub xbox: bool,
    /// Ce qui marche avec elle, et la raison d'un « non » (`pad_view::features`). Vide : l'ordinateur ne le dit pas.
    pub features: Vec<(String, bool, String)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Controls {
    /// Auto, Du bureau, Des jeux.
    pub mouse: usize,
    /// Stylet : pression, ou souris ; aucun stylet ici.
    pub pen: usize,
    pub no_pen: bool,
    /// En plein écran, Toujours, Jamais.
    pub immersive: usize,
    pub clipboard: bool,
    pub pads: Vec<Pad>,
    /// L'ordinateur ne prend pas de manette.
    pub pads_refused: bool,
    pub rumble: bool,
    /// À la télé : cet appareil a une télécommande ; elle, ou la manette, sert de souris.
    pub remote: bool,
    pub remote_mouse: bool,
    pub pad_mouse: bool,
    /// Au bureau aussi, la manette peut servir de souris.
    pub pad_mouse_here: bool,
    /// Cet appareil n'a pas de quoi taper du texte ; le clavier et la souris de l'ordinateur ne sont pas à cette personne.
    pub no_text: bool,
    pub no_keys: bool,
    /// Face à un Mac : ses touches, et Ctrl agit comme ⌘.
    pub mac: bool,
    pub ctrl_command: bool,
}

impl Default for Controls {
    fn default() -> Controls {
        Controls { mouse: 0, pen: 0, no_pen: false, immersive: 0, clipboard: true, pads: Vec::new(), pads_refused: false, rumble: true, remote: true, remote_mouse: false, pad_mouse: false, pad_mouse_here: false, no_text: false, no_keys: false, mac: false, ctrl_command: true }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Guest {
    pub name: String,
    pub pad: bool,
    pub keyboard: bool,
    /// « iPhone ou iPad · hors de chez vous · moins d'une minute »
    pub about: String,
}

/// Un QR code : son dessin et son côté en modules.
pub type Qr = (String, u32);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Share {
    pub code: String,
    pub qr: Option<Qr>,
    /// Une personne demande à rejoindre : son nom, d'où.
    pub request: Option<(String, String)>,
    pub guests: Vec<Guest>,
    pub speak: bool,
    /// La Station ne sait pas laisser parler les invités.
    pub silent: bool,
    /// Le partage est impossible ici : pourquoi. Ce qui se dit sous le code : un refus, le relais qui ne répond pas. Le lien
    /// n'est pas encore prêt.
    pub refused: Option<String>,
    pub note: Option<String>,
    pub waits: Option<String>,
    /// Le prêt en attente ; les mêmes empêchements.
    pub lend_code: String,
    pub lend_qr: Option<Qr>,
    pub lend_refused: Option<String>,
    pub lend_note: Option<String>,
    pub lend_waits: Option<String>,
    /// L'enregistrement est coupé sur l'ordinateur : ce qu'il en dit.
    pub record_refused: Option<String>,
}

/// Un autre ordinateur, à côté de celui-ci.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Other {
    pub id: String,
    pub name: String,
    pub tint: Tint,
    pub online: bool,
    pub waking: bool,
    /// Sa session est ouverte aussi.
    pub open: bool,
}

/// Un appareil de la personne ; `kind` : `tv`, `tablet`, `phone` ou `laptop`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Apparatus {
    pub id: String,
    pub name: String,
    pub kind: &'static str,
    /// Déjà pris ailleurs : il se voit, sans se choisir.
    pub busy: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Computer {
    /// Sa Station prend un autre appareil comme écran pendant cette session.
    pub adds: bool,
    /// Ses écrans : la taille de chacun ; celui que l'on voit.
    pub displays: Vec<(u32, u32)>,
    pub shown: usize,
    /// Qui regarde peut choisir l'écran qu'il voit.
    pub guest_chooses: bool,
    pub others: Vec<Other>,
    /// Les appareils qui peuvent devenir un écran, ou prendre la suite.
    pub devices: Vec<Apparatus>,
    /// L'appareil devenu un écran ; vrai : sa réponse est attendue. À droite, ou à gauche.
    pub added: Option<(Apparatus, bool)>,
    pub added_left: bool,
    /// Sa Station sait passer cette session à un autre appareil, et à ceux-ci.
    pub passes: bool,
    pub takers: Vec<Apparatus>,
    /// La session part vers cet appareil : sa réponse est attendue.
    pub going: Option<Apparatus>,
    /// Une fenêtre continue ailleurs : laquelle, où.
    pub elsewhere: Option<(String, Apparatus)>,
    /// Les fenêtres que l'on peut envoyer.
    pub windows: Vec<String>,
}

/// Les mesures, une par seconde.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    /// Le trajet d'une image, en millisecondes : capture, encodage, envoi, réseau, décodage, affichage. Négatif : pas mesuré.
    pub steps: [f64; 6],
    /// Les trente dernières secondes, la plus récente à la fin.
    pub latency: Vec<f64>,
    pub bitrate: Vec<f64>,
    pub round_trip: f64,
    /// « tampon 20 ms · sortie 12 ms »
    pub sound: String,
    pub lost_frames: u32,
    pub lost_packets: u32,
    pub keyframes: u32,
    /// Les autres lignes que l'app sait dire : leur nom, leur valeur.
    pub more: Vec<(String, String)>,
}

impl Stats {
    pub fn last(&self) -> f64 {
        self.latency.last().copied().unwrap_or(0.0)
    }
}

/// Une partie sur une console PlayStation : ses propres mesures, ses propres commandes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Console {
    pub account: String,
    pub model: String,
    /// Une PS4 : H.264 seul.
    pub ps4: bool,
    pub hdr: bool,
    /// Ses réglages s'ouvrent aussi à la télé.
    pub settings: bool,
    /// Une manette joue ; sinon le clavier et la souris.
    pub pad: bool,
    pub captured: bool,
    /// À la prochaine partie : Auto, 1080p, 720p, 540p ; 60 ou 30 ; Auto, H.264, H.265.
    pub definition: usize,
    pub rate: usize,
    pub format: usize,
    pub rumble: u32,
    pub triggers: u32,
    /// Reçu : images par seconde, débit ; le débit demandé ; images réparées.
    pub fps: u32,
    pub bitrate: f64,
    pub asked: u32,
    pub repaired: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Session {
    pub name: String,
    pub tint: Tint,
    pub role: Role,
    /// Qui prête l'ordinateur, et le temps qui reste (« 1 h 20 »).
    pub friend: String,
    pub left: String,
    /// Le prêt n'a pas d'heure de fin : `left` est toute la phrase.
    pub endless: bool,
    /// Qui partage, pour un invité.
    pub host: String,
    pub link: Link,
    pub relay: bool,
    /// Hors de chez soi : le chemin se choisit.
    pub away: bool,
    pub direct: bool,
    /// Ce réseau permet la connexion directe (vitrine).
    pub direct_works: bool,
    /// La phrase du cœur sous l'interrupteur, et s'il sert ; `None` : la session n'en dit rien (sur le réseau, une
    /// Station d'avant), il ne se montre pas.
    pub direct_said: Option<(String, bool)>,
    pub console: Option<Console>,
    /// Le menu de session est un bouton flottant ; sa place, de 0 à 1 dans chaque sens.
    pub floating: bool,
    pub button: (f32, f32),
    /// Une manette est branchée.
    pub pad: bool,
    pub image: Image,
    pub sound: Sound,
    pub controls: Controls,
    pub share: Share,
    pub computer: Computer,
    pub stats: Stats,
    /// L'enregistrement en cours, en secondes.
    pub recording: Option<u32>,
    /// Latence, images par seconde et débit restent à l'écran.
    pub pinned: bool,
    pub full_screen: bool,
    /// La console ne diffuse pas ce qu'elle affiche.
    pub wall: bool,
    /// Une question qui attend une réponse : coupure, reprise ailleurs, session inactive.
    pub question: Option<super::Modal>,
    /// Combien de secondes la dernière coupure a duré, quand l'app le sait ; sinon, le temps passé depuis qu'elle l'a dite.
    pub outage: Option<u32>,
    /// Le verre floute ce qui est dessous. L'image de la session n'est pas dans cette surface : l'app s'en passe.
    pub glass: bool,
}

impl Session {
    pub fn host(&self) -> bool {
        self.role == Role::Host
    }
    pub fn guest(&self) -> bool {
        matches!(self.role, Role::Guest(_))
    }
    pub fn friend(&self) -> bool {
        self.role == Role::Friend
    }
    pub fn watching(&self) -> bool {
        self.role == Role::Guest(Right::Watch)
    }
    pub fn mic_here(&self) -> bool {
        self.sound.has_mic && self.console.is_none() && !self.watching()
    }
    pub fn camera_here(&self) -> bool {
        self.sound.has_camera && self.console.is_none() && !self.guest()
    }
    /// Le débit que la session demande.
    pub fn aim(&self) -> u32 {
        if self.image.aim > 0 { self.image.aim } else { self.image.now }
    }
    /// L'enregistrement que la personne peut voir et arrêter : pas celui d'un prêt.
    pub fn recorded(&self) -> Option<u32> {
        self.recording.filter(|_| !self.friend())
    }
    /// L'ordinateur, tel que la barre le nomme.
    pub fn title(&self) -> String {
        match self.role { Role::Guest(_) => super::n("session.guest.guestOn", &self.name), Role::Friend => super::n("session.borrower.lentBy", &self.friend), Role::Host => self.name.clone() }
    }
}
