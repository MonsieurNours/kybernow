// Une session sur le cœur Rust (docs/coeur-apple.md) : le cœur prépare,
// connecte, choisit l'écran, relance l'image, reconnecte, finit ; Swift
// fournit ce qui dépend de l'appareil : la vue, le décodeur et le rendu
// Metal, le son, la chaîne d'entrées kynput, et reçoit états, mesures et
// avis. Mac, Apple TV, iPhone et iPad : la vue (StreamView) est celle de
// chaque plateforme.
//
// Les rappels du cœur arrivent sur ses fils (fil de session, fil réseau de
// Kyber pour les paquets) : ce qui touche l'interface remonte sur le fil
// principal, les paquets vont droit au décodeur.

#if os(macOS)
import AppKit
#else
import UIKit
#endif
import Foundation
@_implementationOnly import CKyber
@_implementationOnly import CKyberNow

public final class SessionEngine: @unchecked Sendable {
    /// Mode d'un écran : définition réelle et fréquence.
    public struct Mode: Equatable, Sendable {
        public var width: Int
        public var height: Int
        public var refresh: Int
        public init(width: Int, height: Int, refresh: Int) {
            self.width = width
            self.height = height
            self.refresh = refresh
        }
    }

    /// Réglages du flux, ceux d'un profil ou d'un réglage à la main.
    public struct Settings: Equatable, Sendable {
        /// `jeu`, `bureau`, `max`, `auto` ; nil : personnalisé (le débit reste tel quel).
        public var profile: String?
        public var codec: VideoCodec
        public var yuv444: Bool
        /// Débit de base en Mbit/s (calé sur la 4K à 60 Hz pour un profil).
        public var mbps: Int
        public var reliable: Bool
        /// Le choix « HDR » de cet ordinateur (`StreamSettings.hdr` du cœur) :
        /// le cœur ne demande le HDR que si l'écran de l'appareil l'est, que la
        /// Station le propose et que le décodeur suit ; il impose alors 4:2:0
        /// et HEVC ou AV1.
        public var hdr: Bool
        /// L'appareil est relié par câble au réseau de l'ordinateur
        /// (`StreamSettings.wired` du cœur) : « Auto » peut alors prendre
        /// PyroWave (docs/pyrowave.md).
        public var wired: Bool
        /// « Débit adaptatif » (`StreamSettings.adaptive` du cœur,
        /// docs/profil-auto.md) : le débit baisse quand le réseau sature, puis
        /// remonte ; coupé, il ne bouge jamais.
        public var adaptive: Bool
        /// Plafond de l'encodeur de l'ordinateur, Mbit/s par écran (`encoder_max`,
        /// docs/profil-auto.md, « L'encodeur de l'ordinateur ») ; nil : aucun connu.
        public var encoderMax: Int?
        public init(profile: String?, codec: VideoCodec, yuv444: Bool, mbps: Int, reliable: Bool, hdr: Bool = false, wired: Bool = false, adaptive: Bool = true, encoderMax: Int? = nil) {
            self.profile = profile
            self.codec = codec
            self.yuv444 = yuv444
            self.mbps = mbps
            self.reliable = reliable
            self.hdr = hdr
            self.wired = wired
            self.adaptive = adaptive
            self.encoderMax = encoderMax
        }

        var json: [String: Any] {
            var j: [String: Any] = ["codec": codec.rawValue, "yuv444": yuv444, "mbps": mbps, "reliable": reliable, "hdr": hdr, "wired": wired, "adaptive": adaptive]
            if let profile { j["profile"] = profile }
            if let encoderMax, encoderMax > 0 { j["encoder_max"] = encoderMax }
            return j
        }
    }

    /// Multi-écrans (docs/multi-ecrans.md) : les écrans de cet appareil et
    /// ce qui décide de leur nombre ; le cœur en tire le nombre d'écrans de
    /// la session, au départ et quand le profil change.
    public struct DeviceScreens: Equatable, Sendable {
        public struct Screen: Equatable, Sendable {
            /// Cadre dans le repère logique de l'appareil (points), y vers le bas.
            public var x: Double
            public var y: Double
            public var width: Double
            public var height: Double
            /// Définition native en pixels (avant « Au plus 4K »).
            public var pixelWidth: Int
            public var pixelHeight: Int
            public var refresh: Int
            public var primary: Bool
            /// L'écran est HDR (`DeviceScreen.hdr` du cœur) : l'écran de la
            /// session qu'il reçoit passe en HDR (docs/hdr.md).
            public var hdr: Bool
            /// Ses lumières (`DeviceScreen.luminance` : automatiques ou réglées
            /// à l'œil, `HDRCalibrationStore`) ; nil : valeurs par défaut.
            public var luminance: HDRLuminance?
            public init(x: Double, y: Double, width: Double, height: Double, pixelWidth: Int, pixelHeight: Int, refresh: Int, primary: Bool,
                        hdr: Bool = false, luminance: HDRLuminance? = nil) {
                (self.x, self.y, self.width, self.height) = (x, y, width, height)
                (self.pixelWidth, self.pixelHeight, self.refresh, self.primary, self.hdr) = (pixelWidth, pixelHeight, refresh, primary, hdr)
                self.luminance = luminance
            }
        }

        public var list: [Screen]
        /// « Cet écran » : l'écran de la fenêtre de l'app (index dans `list`).
        public var current: Int
        public var limit4K: Bool
        /// Définition sur mesure (ou session fenêtrée) : un seul écran.
        public var customResolution: Bool
        /// Réglage « Écrans » : `auto`, `this`, `all`.
        public var setting: String
        /// Écrans que la Station sait créer (1 : Station antérieure).
        public var maxScreens: Int
        /// L'écran virtuel de la Station est utilisable (`virtual_display.available`).
        public var virtualDisplayAvailable: Bool

        public init(list: [Screen], current: Int, limit4K: Bool, customResolution: Bool, setting: String, maxScreens: Int, virtualDisplayAvailable: Bool = true) {
            self.list = list
            self.current = current
            self.limit4K = limit4K
            self.customResolution = customResolution
            self.setting = setting
            self.maxScreens = maxScreens
            self.virtualDisplayAvailable = virtualDisplayAvailable
        }

        var json: [String: Any] {
            [
                "list": list.map { s -> [String: Any] in
                    var j: [String: Any] = ["x": s.x, "y": s.y, "width": s.width, "height": s.height, "pixel_width": s.pixelWidth,
                                            "pixel_height": s.pixelHeight, "refresh": s.refresh, "primary": s.primary, "hdr": s.hdr]
                    if let l = s.luminance { j["luminance"] = l.json }
                    return j
                },
                "current": current, "limit_4k": limit4K, "custom_resolution": customResolution,
                "setting": setting, "max_screens": maxScreens, "virtual_display_available": virtualDisplayAvailable,
            ]
        }

        var text: String {
            (try? JSONSerialization.data(withJSONObject: json)).flatMap { String(data: $0, encoding: .utf8) } ?? "{}"
        }

        /// Le même JSON, rendu par le cœur (`kn_screens_for_extra_session`).
        init?(text: String) {
            guard let data = text.data(using: .utf8), let j = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any],
                  let list = j["list"] as? [[String: Any]] else { return nil }
            func number(_ v: Any?) -> Double { (v as? NSNumber)?.doubleValue ?? 0 }
            self.list = list.map { s in
                Screen(x: number(s["x"]), y: number(s["y"]), width: number(s["width"]), height: number(s["height"]),
                       pixelWidth: Int(number(s["pixel_width"])), pixelHeight: Int(number(s["pixel_height"])),
                       refresh: Int(number(s["refresh"])), primary: s["primary"] as? Bool ?? false, hdr: s["hdr"] as? Bool ?? false,
                       luminance: (s["luminance"] as? [String: Any]).map { l in
                           HDRLuminance(max: number(l["max"]), fullFrame: number(l["full_frame"]), min: number(l["min"]), sdrWhite: number(l["sdr_white"]))
                       })
            }
            current = Int(number(j["current"]))
            limit4K = j["limit_4k"] as? Bool ?? false
            customResolution = j["custom_resolution"] as? Bool ?? false
            setting = j["setting"] as? String ?? "auto"
            maxScreens = Int(number(j["max_screens"]))
            virtualDisplayAvailable = j["virtual_display_available"] as? Bool ?? true
        }
    }

    /// Un écran virtuel que la session demandera (`sessionPlan`).
    public struct PlannedScreen: Equatable, Sendable {
        /// Index de l'écran de cet appareil.
        public let device: Int
        public let width: Int
        public let height: Int
        public let refresh: Int
        public let primary: Bool
    }

    /// Un écran de l'ordinateur pris par la session, et l'écran de cet
    /// appareil qui le montre.
    public struct StreamScreen: Equatable, Sendable {
        /// Index de l'écran de cet appareil.
        public let index: Int
        /// L'écran de l'ordinateur (taille en pixels : repère des entrées).
        public let display: KyberDisplay
        public let refresh: Int
        public let primary: Bool
    }

    /// Les écrans que prendra la session, ou nil pour un écran : la ligne de
    /// l'accueil et les fenêtres à ouvrir, avec le même calcul que la session.
    public static func sessionPlan(_ screens: DeviceScreens, profile: String?, virtualDisplay: Bool, codec: VideoCodec) -> [PlannedScreen]? {
        guard let out = kn_screens_session_plan(screens.text, profile ?? "", virtualDisplay, codec.rawValue),
              let text = Core.take(out), let data = text.data(using: .utf8),
              let list = (try? JSONSerialization.jsonObject(with: data)) as? [[String: Any]] else { return nil }
        let plan = list.map { e in
            PlannedScreen(device: e["device"] as? Int ?? 0, width: e["width"] as? Int ?? 0, height: e["height"] as? Int ?? 0,
                          refresh: e["refresh"] as? Int ?? 0, primary: e["primary"] as? Bool ?? false)
        }
        return plan.count >= 2 ? plan : nil
    }

    /// Le réglage « Écrans » se change ; sinon inactif, sur « Cet écran ».
    public static func screensSettingEnabled(customResolution: Bool, virtualDisplay: Bool) -> Bool {
        kn_screens_setting_enabled(customResolution, virtualDisplay)
    }

    public struct Params: Sendable {
        public var host: String
        public var consolePort: UInt16
        public var username: String
        public var password: String
        public var consoleFingerprint: String?
        public var mode: Mode
        /// 0 : son laissé sur l'ordinateur.
        public var audioChannels: Int
        public var virtualDisplay: Bool
        public var settings: Settings
        public var autoReconnect = true
        /// « Connexion directe hors de chez vous » de cet ordinateur
        /// (docs/connexion-directe.md) : éteinte au départ, sans effet pour un
        /// invité, un ami, ni sur le réseau de l'ordinateur.
        public var direct = false
        public var gamepadAsXbox360 = true
        public var clipboard = true
        /// Sans image en 4 s : débit ramené à ce plafond, puis 4:2:0 (cette session seulement).
        public var fallbackBitrate: UInt32? = 250_000_000
        /// Synchro verticale du rendu.
        public var vsync = true
        /// Session à un écran : l'écran de l'appareil est HDR
        /// (`SessionParams.screen_hdr` du cœur). Multi-écrans : `screens.list[i].hdr`.
        public var screenHDR = false
        /// Session à un écran : ses lumières (`SessionParams.screen_luminance` du
        /// cœur ; `HDRCalibrationStore`) ; nil : valeurs par défaut.
        public var screenLuminance: HDRLuminance?
        /// Ce que la Station dit du HDR (`hdr` de son info), pour la règle du cœur.
        public var hdrOffer: HDROffer?
        /// Multi-écrans : les écrans de cet appareil (Mac) ; nil : une session
        /// à un écran, comme avant.
        public var screens: DeviceScreens?
        /// Plusieurs ordinateurs (Mac) : le nom de l'ordinateur ; la session
        /// s'inscrit au registre des sessions du cœur dès son départ
        /// (`kn_focus_register`), qui dit ensuite si elle est active et si on
        /// l'entend. Nil : hors registre, une session seule (Apple TV, iPhone, iPad).
        public var focusName: String?
        /// KyberNow Share : session d'invité (rejoint par un code ou un
        /// lien), sans compte ni écran virtuel ; `host`, `consolePort` et
        /// `consoleFingerprint` sont ceux de la Station qui a accepté le code.
        public var guest: Guest?
        /// Prêter l'ordinateur : session d'emprunt (docs/pret.md), sur l'écran
        /// virtuel que la Station a fait pour l'appareil ; `host`,
        /// `consolePort` et `consoleFingerprint` sont ceux de la Station du
        /// prêt. Par le relais si l'emprunt y est passé (la route voyage avec
        /// le prêt).
        public var borrower: LendLoan?
        /// Cet appareil est devenu un écran de l'ordinateur
        /// (docs/ecran-en-plus.md) : les autres champs sont ceux d'une session
        /// ordinaire ; le cœur coupe le son, le presse-papiers et le HDR.
        /// La session d'un autre appareil vient ici (docs/envoyer.md) : une
        /// session d'hôte ordinaire, qui commence par son image (`onPassage`).
        public var near: NearOpened?
        /// Aucune fenêtre ne montre la session : l'accueil en prend des images (`snapshot`).
        public var offscreen = false
        /// Hors de chez soi (docs/relais.md) : la route de l'ordinateur par son
        /// relais (`Relay.route`). La session passe d'abord par le réseau (Admin
        /// répond-il en 1,5 s ?), sinon par le relais ; une empreinte changée ne
        /// bascule jamais. Nil : toujours sur le réseau. Un invité venu par le
        /// relais y reste de lui-même (la route voyage avec `guest`).
        public var relay: RelayRoute?
        /// Le nom de l'ordinateur (celui de l'ordinateur du partage pour un
        /// invité), pour les refus du relais : si la session finit faute de
        /// joindre l'ordinateur par le relais, la raison de la fin le dit avec
        /// ce nom (« {nom} n'est pas joignable hors de chez vous (accès coupé
        /// dans Admin). »).
        public var computerName: String?
        /// Un ordinateur d'un compte KyberNow (docs/comptes.md) : le compte et
        /// la Station (`account` du JSON de la session, `user` et `password`
        /// vides), et par où passer. Le cœur demande le jeton d'accès au relais.
        public var account: AccountSession?
        /// « Micro » de cet ordinateur (docs/micro.md) : le choix retenu par
        /// l'app, coupé par défaut, donné au cœur juste après le départ.
        public var microphone = false
        /// « Stylet : Pression / Souris » de cet ordinateur (docs/link-ui.md,
        /// « Stylet ») : le choix retenu par l'app, Pression par défaut, donné
        /// au cœur juste après le départ.
        public var penMode: PenMode = .pressure
        /// « Manette vue par les jeux » : `auto`, `dualsense`, `xbox` ou `asis`.
        public var padView = "auto"
        /// « Ouvrir le clavier tout seul » (docs/clavier-automatique.md) :
        /// iPhone et iPad ; le Mac et l'Apple TV n'ouvrent rien d'eux-mêmes.
        public var autoKeyboard = false
        /// Le titre choisi à l'accueil (docs/titres.md, `HomeTitle.id`) : il
        /// s'ouvre à la place de l'app du début de session. Ordinateurs de
        /// l'app seulement ; pour un prêt, il part avec la demande.
        public var title: String?

        /// Session d'invité : la Station trouvée par `Share.joinAnywhere`, ce que
        /// l'appareil décode (le format de l'image est celui de l'hôte) et les
        /// réglages de repli (transport ; format si l'image de l'hôte n'a pas
        /// démarré). Pas de profil : un invité ne change rien chez l'hôte.
        public init(guest found: ShareFound, audioChannels: Int, settings: Settings) {
            self.init(host: found.target.host, consolePort: found.target.port, username: "", password: "",
                      consoleFingerprint: found.target.fingerprint, mode: Mode(width: 0, height: 0, refresh: 0),
                      audioChannels: audioChannels, virtualDisplay: false, settings: settings)
            guest = Guest(found: found, capabilities: .current)
            clipboard = false
            autoReconnect = true
        }

        /// Session d'emprunt : le prêt rendu par `Lend.borrow` ou `Lend.wait`.
        /// Clavier, souris et manettes, jamais le presse-papiers ; rien de
        /// changé sur l'ordinateur (ni profil, ni écran).
        public init(borrower loan: LendLoan, audioChannels: Int, settings: Settings) {
            let mode = loan.display.map { Mode(width: $0.width, height: $0.height, refresh: $0.refresh) } ?? Mode(width: 0, height: 0, refresh: 0)
            self.init(host: loan.target.host, consolePort: loan.target.port, username: "", password: "",
                      consoleFingerprint: loan.target.fingerprint, mode: mode,
                      audioChannels: audioChannels, virtualDisplay: true, settings: settings)
            borrower = loan
            clipboard = false
            autoReconnect = true
        }

        public init(host: String, consolePort: UInt16, username: String, password: String, consoleFingerprint: String?, mode: Mode, audioChannels: Int, virtualDisplay: Bool, settings: Settings) {
            self.host = host
            self.consolePort = consolePort
            self.username = username
            self.password = password
            self.consoleFingerprint = consoleFingerprint
            self.mode = mode
            self.audioChannels = audioChannels
            self.virtualDisplay = virtualDisplay
            self.settings = settings
        }
    }

    /// Ce que la session d'un ordinateur du compte tient du compte (`Params.account`).
    public struct AccountSession: Sendable {
        /// `{account, station}`.
        public let access: AccountAccess
        /// La route par le relais (`Accounts.route`) ; nil sans empreinte d'Admin
        /// connue : la session ne passe alors que par le réseau.
        public let relay: RelayRoute?
        /// L'ordinateur est vu sur le réseau (Bonjour, même empreinte d'Admin) :
        /// le réseau d'abord, puis le relais (`auto`) ; sinon le relais seul.
        public let onNetwork: Bool

        public init(access: AccountAccess, relay: RelayRoute?, onNetwork: Bool) {
            self.access = access
            self.relay = relay
            self.onNetwork = onNetwork
        }
    }

    /// Ce que la session d'un invité tient de « Rejoindre » (`Params.guest`).
    public struct Guest: Sendable {
        public let found: ShareFound
        public let capabilities: DecoderCapabilities
    }

    /// Départ refusé avant toute connexion.
    public enum StartError: Error {
        /// Le registre des sessions est plein (`kn_focus_max`, quatre).
        case tooManyComputers
    }

    public enum Phase: Equatable, Sendable {
        case preparing, connecting, starting, streaming
        case reconnecting(attempt: Int, of: Int)
        case ending
        case ended(error: String?, report: EndReport?)
    }

    /// Ce que la session montre dans une capsule ou dans la barre.
    public enum Notice: Equatable, Sendable {
        /// L'image a été relancée.
        case relaunched
        /// L'écran affiché a changé de taille sur l'ordinateur ; `back` : revenu au mode du départ.
        case modeChanged(width: Int, height: Int, back: Bool)
        /// Flux allégé pour cette session : 1 = débit ramené à `mbps`, 2 = 4:2:0.
        case fallback(level: Int, mbps: Int)
        case adapting(width: Int, height: Int)
        case adapted(width: Int, height: Int)
        case adaptFailed(String)
        /// « Remettre W × H » à proposer dans la barre, ou plus rien (nil).
        case restoreOffer(Mode?)
        /// Dernier recours de la connexion : l'image ne venait pas, la Station
        /// redémarre (une fois) ; l'écran de connexion dit « La Station
        /// redémarre… » jusqu'à la phase suivante (préparation, ou fin).
        case stationRestarting
        /// HDR : Windows a refusé le HDR d'un écran ; son image est en SDR.
        /// Le texte à montrer, une fois par session (« L'ordinateur n'a pas pu
        /// passer en HDR : image en SDR. »).
        case hdrRefused(String)
    }

    // Rappels, tous sur le fil principal.
    public var onPhase: ((Phase) -> Void)?
    public var onNotice: ((Notice) -> Void)?
    /// PyroWave : la définition est ramenée (le texte du bandeau, « Définition
    /// ramenée à {l} × {h} pour tenir dans {n} Mbit/s. », langue de l'app), ou
    /// revenue à celle de l'appareil (nil, nil).
    public var onLowered: ((LoweredMode?, String?) -> Void)?
    /// PyroWave : le réseau sature depuis 5 s (bandeau « Le réseau sature »,
    /// « Passer en HEVC ») ; une fois par session, pour l'hôte seulement.
    public var onPyroWaveStrained: (() -> Void)?
    /// PyroWave n'a pas pu démarrer sur cet appareil (`pyrowaveFailed`) :
    /// l'image repart dans ce format pour la session ; le texte est l'avis
    /// bref de link-ui (« Image en HEVC : PyroWave n'a pas pu démarrer sur
    /// cet appareil. »), à montrer une fois.
    public var onPyroWaveFallback: ((VideoCodec, String) -> Void)?
    /// L'encodeur de l'ordinateur a refusé l'image au départ : le débit a dû
    /// redescendre jusqu'à ce plafond (Mbit/s par écran), à garder pour cet
    /// ordinateur (`Settings.encoderMax`) ; rien à l'écran.
    public var onEncoderCeiling: ((Int) -> Void)?
    /// « Comme la fenêtre » (docs/ecran-fenetre.md), textes dans la langue de l'app.
    public enum FollowNotice: Equatable, Sendable {
        /// L'écran est à refaire : « Adapter l'écran », dans un avis discret et
        /// dans le panneau Image (`followAnswer(true)`). Refermer l'avis n'est
        /// pas une réponse : le panneau garde la commande.
        case offer(Mode, text: String)
        /// « Adapter l'écran à cette fenêtre ? », et ce que cela gêne.
        case question(Mode, text: String)
        /// Plus rien à proposer ni à demander.
        case cleared
        /// L'ordinateur a gardé cette taille ; `stopped` : il ne suit plus la fenêtre.
        case failed(Mode, stopped: Bool, text: String)
    }
    public var onFollow: ((FollowNotice) -> Void)?
    /// Les écrans annoncés par Kyber (choix dans la barre, sans écran virtuel).
    public var onDisplays: (([KyberDisplay]) -> Void)?
    /// L'écran affiché (aussi quand sa taille change).
    public var onShownDisplay: ((KyberDisplay) -> Void)?
    /// Mode de l'écran de la session, et si c'est un écran virtuel.
    public var onMode: ((Mode, Bool) -> Void)?
    /// Mesures de l'image, une fois par seconde.
    public var onVideoStats: ((VideoStats) -> Void)?
    public var onAudioStats: ((AudioStats) -> Void)?
    /// L1 + R1 + START + SELECT : la manette passe de l'ordinateur à l'app, ou revient.
    public var onGamepadCombo: (() -> Void)?
    public var onGamepadNavigate: ((PadKey) -> Void)?
    /// Un jeu est en plein écran sur l'ordinateur (les vues en sont déjà prévenues).
    public var onGameFullscreen: ((Bool) -> Void)?
    /// Multi-écrans : les écrans pris par la session (principal en premier)
    /// et ceux que l'ordinateur n'a pas pu créer, à chaque démarrage de
    /// l'image ; avant que leurs images arrivent. Les vues de ces écrans
    /// doivent être données (`setScreenViews`) dans ce rappel.
    public var onScreens: (([StreamScreen], [Int]) -> Void)?
    /// Multi-écrans : la première image d'un écran est décodée.
    public var onScreenImage: ((Int) -> Void)?
    /// Mac : rien ne s'affiche depuis 2 s sur l'écran `index`. Son rendu attend déjà ; à l'app de
    /// dire si l'écran est bloqué, ou s'il dort (`setScreenStuck(false, …)` : il repart). Fil principal.
    public var onScreenStuck: ((Int) -> Void)?
    /// La première image décodée de l'écran principal, à chaque flux (l'accueil
    /// entre dans l'image à ce moment-là, docs/plongee.md).
    public var onPicture: (() -> Void)?
    /// KyberNow Share, session d'hôte : le partage ouvert et ses invités
    /// quand cela change (signe de vie) ; nil : plus de partage.
    public var onGuests: ((ShareState?) -> Void)?
    /// KyberNow Share, session d'invité : son rôle au départ (`previous`
    /// nil, avant la connexion), puis quand l'hôte le change.
    public var onShareRole: ((ShareRole, _ previous: ShareRole?) -> Void)?
    /// Ce qui met fin à la session, connu dès `.ending` ; nil : aucune raison donnée
    /// (demandée d'ici, par Admin ou par un autre appareil). Fil principal.
    public private(set) var endingError: String?
    /// KyberNow Share, session d'invité finie par le partage, juste avant
    /// `.ending` : la raison à montrer (celle de la fin), jamais « Reprendre la main ».
    public var onShareEnd: ((ShareEnd, String) -> Void)?
    /// KyberNow Share, session d'invité : l'image qu'il reçoit, au départ si la
    /// Station la dit déjà puis quand elle change ; `previous` : celle d'avant
    /// (nil au départ) ; `notice` : l'avis bref du cœur (« Image allégée pour
    /// suivre. », « L'ordinateur ne peut pas faire une image de plus : vous
    /// recevez {qualité}. »), nil sinon.
    public var onShareImage: ((ShareImage, _ previous: ShareImage?, _ notice: String?) -> Void)?
    /// Par où passe la session (docs/relais.md) : au départ, puis quand le chemin
    /// change (cinq secondes au plus). Puce « Par le relais » de la barre, ligne
    /// « Chemin » des statistiques.
    public var onRoute: ((RouteInfo) -> Void)?
    /// HDR : à chaque démarrage de l'image, les écrans de la session en HDR,
    /// dans l'ordre des écrans pris (un seul élément pour un écran). Le rendu
    /// de chaque écran en est déjà prévenu (`Platform::on_hdr` du cœur).
    public var onHDR: (([Bool]) -> Void)?
    /// Prêt de l'ordinateur, session d'emprunt : le préavis de 2 minutes, une
    /// fois par préavis, avec le texte de link-ui (« {hôte} reprend
    /// l'ordinateur dans 2 min : sauvegardez votre partie. »).
    public var onLendNotice: ((LendNotice, String) -> Void)?
    /// Session d'emprunt finie par le prêt, juste avant `.ending` : la fin et
    /// son texte (vide pour `.left`, l'ordinateur rendu).
    public var onLendEnd: ((LendEnd, String) -> Void)?
    /// Session d'hôte : la vue du prêt de l'ordinateur, quand elle change (nil
    /// quand il n'y a rien à dire).
    public var onLend: ((LendView?) -> Void)?
    /// L'enregistrement de la session (docs/enregistrement.md), hôte comme
    /// invité, quand il change ; l'avis bref de link-ui à montrer (nil :
    /// rien à dire). Une Station qui n'enregistre pas ne l'appelle jamais.
    public var onRecording: ((RecordingState, String?) -> Void)?
    /// La connexion directe hors de chez soi, à chaque changement ; jamais sur
    /// le réseau, ni face à une Station d'avant.
    public var onDirect: ((DirectPath) -> Void)?
    /// L'avis bref du changement de chemin, une fois par session chacun.
    public var onDirectNotice: ((String) -> Void)?
    /// La session d'un autre appareil vient ici.
    public var onPassage: ((Passage) -> Void)?
    /// Elle continue sur cet appareil : dit avant que l'image s'arrête.
    public var onMoved: ((NearWho) -> Void)?
    /// Ce que devient le titre choisi (docs/titres.md), à chaque changement.
    public var onTitle: ((TitleProgress) -> Void)?
    /// Le micro de l'appareil (docs/micro.md) : à chaque changement d'état,
    /// sur le fil principal ; la capture suit déjà (captée tant que `capturing`).
    public var onMicrophone: ((MicState) -> Void)?
    /// L'état du micro au dernier changement (fil principal).

    // MARK: Clavier de l'appareil (docs/clavier-automatique.md)

    /// Le clavier à ouvrir avec ces touches (ou les touches à changer), à
    /// refermer (nil). Une app qui ne l'ouvre pas le dit par `keyboardByHand(false)`.
    public var onKeyboard: ((KeyboardKeys?) -> Void)?

    // MARK: Sessions inactives (docs/sessions-inactives.md)

    /// « Vous êtes toujours là ? » à montrer sur l'image, barre et menus
    /// fermés, ou à enlever (nil). À chaque appel, une fois la personne
    /// prévenue : `idleWarned(id)`, sans quoi le décompte n'avance pas.
    /// « Rester » appelle `stay()`. Les deux
    /// rappels posés avant `start` disent que l'app sait prévenir ; sans eux,
    /// l'ordinateur ne ferme jamais la session.
    public var onIdle: ((IdleNotice?) -> Void)?
    /// La session se ferme faute d'activité, juste avant sa fin.
    public var onIdleEnd: ((IdleEnd) -> Void)?

    // MARK: Caméra de l'appareil (docs/webcam.md)

    /// L'ordinateur propose la caméra pour cette image (entrée « Caméra »).
    public var onCameraOffer: ((Bool) -> Void)?
    /// L'état de la caméra : éteinte, en cours d'allumage, envoyée (voyant), en pause.
    public var onCameraState: ((CameraState) -> Void)?
    /// Un avis bref (refus de l'ordinateur, problème de l'appareil).
    public var onCameraNotice: ((String) -> Void)?
    public private(set) var cameraOffered = false
    public private(set) var cameraState: CameraState = .off
    /// La caméra choisie (nil : celle par défaut) et la définition.
    public private(set) var cameraID: String?
    private var cameraResolution1080 = false
    private let camera = CameraCapture()
    private var cameraTimer: DispatchSourceTimer?

    public let view: StreamView
    private let lock = NSLock()
    private var session: OpaquePointer?
    private var platform = KnPlatform()
    private var params: Params?
    /// Un décodeur et un lecteur par flux (le cœur numérote les flux ; un
    /// ancien flux peut finir de livrer après le démarrage du suivant).
    private var videos: [UInt64: VideoPipeline] = [:]
    private var audios: [UInt64: AudioPlayer] = [:]
    private var shownStream: UInt64?
    /// Multi-écrans : la vue de chaque écran de cet appareil, l'écran de
    /// chaque flux, l'écran principal (nil : session sans `screens`), les
    /// écrans pris par la session.
    private var screenViews: [Int: StreamView] = [:]
    private var streamScreens: [UInt64: Int] = [:]
    private var primaryScreen: Int?
    private var takenScreens: [StreamScreen] = []
    /// Multi-écrans : écrans dont la fenêtre est occultée (leur rendu attend).
    private var occludedScreens: Set<Int> = []
    /// Écrans qui n'affichent plus rien : plus d'image vers eux (`setScreenStuck`).
    private var stuckScreens: Set<Int> = []
    /// Vue encore derrière le bloc de cristal : son rendu attend (`setCovered`).
    private weak var coveredView: StreamView?
    #if os(macOS)
    private var fading: (fade: OverlayFade, view: StreamView)?
    #endif
    private var input: InputPipeline?
    private var lastDisplay: KyberDisplay?
    private var lastSecond: LatencySecond?
    /// Format du dernier paquet de codec (`receivedCodec`), sous `lock`.
    private var receivedCodecValue: VideoCodec?
    private var padCaptured = false
    private var occluded = false
    /// PyroWave n'a pas pu s'ouvrir dans cette session (dit une fois au cœur).
    private var pyrowaveFailed = false
    private var vsync = true
    private var topMarker = false
    /// Agrandissement net de l'image : une règle pour la session, tous écrans
    /// compris ; nil tant que l'app ne l'a pas demandé.
    private var upscale: UpscaleRule?
    private var upscaleAsked: UpscaleSettings?
    private var signals: CGImage?
    private var signalsTop: CGFloat = 14
    private var volume: Float = 1
    private var ended = false
    /// Par le relais : pourquoi la session a fini faute de joindre l'ordinateur (`on_relay_error`).
    private var relayFailure: RelayFailure?
    /// Le texte du cœur qui l'accompagne : seul à dire un refus du relais
    /// (relais privé : « … attend l'accord de son gestionnaire… », « … a
    /// refusé cet appareil. »), que le code 30 ne distingue pas d'un relais muet.
    private var relayFailureText: String?
    #if os(macOS) || os(iOS)
    /// La capture du micro, tant que le cœur dit `waiting` ou `on` (fil principal).
    private var microphoneCapture: MicrophoneCapture?
    #endif

    public init(view: StreamView) {
        Core.install()
        self.view = view
    }

    // MARK: - Déroulé

    /// Ouvre la session : `onPhase` suit, jusqu'à `.ended`.
    public func start(_ p: Params) throws {
        guard RealNetwork.reaches(p.host) else { throw ConsoleError.network(RealNetwork.refusal) }
        // Plusieurs ordinateurs : pas de session de plus que le registre n'en tient.
        if p.focusName != nil, Self.focusCount >= Self.focusMax { throw StartError.tooManyComputers }
        lock.lock()
        params = p
        vsync = p.vsync
        relayFailure = nil
        relayFailureText = nil
        lock.unlock()
        var json: [String: Any] = [
            "console_host": p.host, "console_port": Int(p.consolePort),
            "device": ConsoleClient.thisDevice,
            "audio_channels": p.audioChannels, "virtual_display": p.virtualDisplay,
            "settings": p.settings.json,
            "auto_reconnect": p.autoReconnect, "direct": p.direct, "gamepad_xbox360": p.gamepadAsXbox360, "clipboard": p.clipboard,
            "screen_hdr": p.screenHDR,
            "capabilities": Self.capabilitiesJSON(.current),
        ]
        if let loan = p.borrower {
            // Un ami qui emprunte : la réponse de `Lend.borrow`, telle quelle (l'écran virtuel est déjà là).
            json["borrower"] = ["borrowed": loan.borrowed]
        } else if let guest = p.guest {
            // Un invité n'a ni compte ni mode : la réponse de `Share.joinAnywhere`, telle quelle.
            let caps = guest.capabilities
            json["guest"] = ["joined": guest.found.joined, "capabilities": Self.capabilitiesJSON(caps)]
        } else {
            json["user"] = p.username
            json["password"] = p.password
            json["mode"] = ["width": p.mode.width, "height": p.mode.height, "refresh": p.mode.refresh]
        }
        if let fp = p.consoleFingerprint { json["console_fingerprint"] = fp }
        // Hors de chez soi : le réseau d'abord, sinon le relais (`auto`).
        if let relay = p.relay, p.guest == nil, p.borrower == nil {
            json["route"] = "auto"
            json["relay"] = relay.dictionary
        }
        // Un ordinateur d'un compte KyberNow : le compte et la Station, sans
        // compte Kyber ; le réseau d'abord s'il y est vu, sinon le relais.
        if let account = p.account, p.guest == nil, p.borrower == nil, let access = AccountJSON.object(account.access.json) {
            json["account"] = access
            json["user"] = ""
            json["password"] = ""
            if let relay = account.relay {
                json["route"] = account.onNetwork ? "auto" : "relay"
                json["relay"] = relay.dictionary
            } else {
                json["route"] = "direct"
                json.removeValue(forKey: "relay")
            }
        }
        if let near = p.near { json["near"] = try? JSONSerialization.jsonObject(with: Data(near.json.utf8)) } else if let title = p.title, p.guest == nil, p.borrower == nil { json["title"] = title }
        if let screens = p.screens { json["screens"] = screens.json }
        if let luminance = p.screenLuminance { json["screen_luminance"] = luminance.json }
        // HDR au départ : ce que l'app dit au cœur (le cœur décide avec la Station).
        let hdrScreens = p.screens.map { $0.list.map { s in s.hdr ? (s.luminance.map(Self.describe) ?? "HDR") : "SDR" } }
            ?? [p.screenHDR ? (p.screenLuminance.map(Self.describe) ?? "HDR") : "SDR"]
        KyberLog.app.notice("HDR au départ : choix \(p.settings.hdr ? "allumé" : "éteint", privacy: .public), écrans \(hdrScreens.joined(separator: ", "), privacy: .public), décodeur \(DecoderCapabilities.current.hdr ? "HDR" : "SDR", privacy: .public)")
        var recovery: [String: Any] = ["watch_image": true]
        if let cap = p.fallbackBitrate { recovery["fallback_bitrate"] = Int(cap) }
        json["recovery"] = recovery
        let data = try JSONSerialization.data(withJSONObject: json)
        let text = String(data: data, encoding: .utf8) ?? "{}"

        platform = KnPlatform()
        platform.userdata = Unmanaged.passRetained(self).toOpaque()
        // Rendu par le cœur quand plus rien ne peut rappeler (session finie,
        // dernier flux lâché par Kyber), sur le fil principal (MAC-01).
        platform.release_userdata = { ud in
            guard let ud else { return }
            let bits = UInt(bitPattern: ud)
            DispatchQueue.main.async {
                Unmanaged<SessionEngine>.fromOpaque(UnsafeMutableRawPointer(bitPattern: bits)!).release()
            }
        }
        platform.window_handle = UInt64(UInt(bitPattern: Unmanaged.passUnretained(view.videoView).toOpaque()))
        platform.has_audio = p.audioChannels > 0
        platform.input_pipeline = { ud in SessionEngine.from(ud).makeInputPipeline() }
        platform.video_packet = { ud, packet in
            guard let packet else { return }
            SessionEngine.from(ud).videoPacket(packet.pointee)
        }
        platform.audio_packet = { ud, packet in
            guard let packet else { return }
            SessionEngine.from(ud).audioPacket(packet.pointee)
        }
        platform.on_status = { ud, status in
            guard let status else { return }
            SessionEngine.from(ud).status(status.pointee)
        }
        platform.on_display = { ud, d in SessionEngine.from(ud).display(d) }
        platform.on_displays = { ud, list, count in
            let displays = (0..<Int(count)).map { KyberDisplay(list![$0]) }
            let me = SessionEngine.from(ud)
            DispatchQueue.main.async { me.onDisplays?(displays) }
        }
        platform.on_mode = { ud, mode, virtualDisplay in
            let me = SessionEngine.from(ud)
            let m = Mode(width: Int(mode.width), height: Int(mode.height), refresh: Int(mode.refresh))
            DispatchQueue.main.async { me.onMode?(m, virtualDisplay) }
        }
        platform.on_stream_started = { ud in SessionEngine.from(ud).streamStarted() }
        platform.on_stream_stopped = { ud in SessionEngine.from(ud).streamStopped() }
        platform.on_input_connected = { ud in
            let me = SessionEngine.from(ud)
            DispatchQueue.main.async {
                KyberLog.app.notice("entrées reliées à l'ordinateur")
                me.currentInput?.networkConnected()
                me.allViews.forEach { $0.inputConnected() }
            }
        }
        platform.on_second = { ud, second in
            guard let second else { return }
            SessionEngine.from(ud).second(second.pointee)
        }
        platform.on_game_fullscreen = { ud, game in
            let me = SessionEngine.from(ud)
            DispatchQueue.main.async {
                me.allViews.forEach { $0.pcGameFullscreen = game }
                me.onGameFullscreen?(game)
            }
        }
        platform.on_notice = { ud, notice in
            guard let notice else { return }
            SessionEngine.from(ud).notice(notice.pointee)
        }
        platform.on_screens = { ud, list, count, missing, missingCount in
            let screens = (0..<Int(count)).map { i -> StreamScreen in
                let s = list![i]
                return StreamScreen(index: Int(s.screen), display: KyberDisplay(s.display), refresh: Int(s.refresh), primary: s.primary)
            }
            let notCreated = (0..<Int(missingCount)).map { Int(missing![$0]) }
            SessionEngine.from(ud).screensTaken(screens, notCreated)
        }
        platform.on_guests = { ud, share in
            let state = ShareState(json: share.map { String(cString: $0) })
            let me = SessionEngine.from(ud)
            DispatchQueue.main.async { me.onGuests?(state) }
        }
        platform.on_share_role = { ud, role, previous in
            guard let role = ShareRole(code: role) else { return }
            let me = SessionEngine.from(ud)
            let before = ShareRole(code: previous)
            DispatchQueue.main.async { me.onShareRole?(role, before) }
        }
        platform.on_share_image = { ud, image, previous, notice in
            guard let image, let now = ShareImage(json: String(cString: image)) else { return }
            let before = previous.flatMap { ShareImage(json: String(cString: $0)) }
            let text = notice.map { String(cString: $0) }
            let me = SessionEngine.from(ud)
            DispatchQueue.main.async { me.onShareImage?(now, before, text) }
        }
        platform.on_share_end = { ud, end, text in
            let me = SessionEngine.from(ud)
            let kind = ShareEnd(code: end)
            let reason = text.map { String(cString: $0) } ?? ""
            DispatchQueue.main.async { me.onShareEnd?(kind, reason) }
        }
        platform.on_lend_notice = { ud, notice, text in
            guard let notice = LendNotice(json: notice.map { String(cString: $0) }) else { return }
            let me = SessionEngine.from(ud)
            let message = text.map { String(cString: $0) } ?? ""
            DispatchQueue.main.async { me.onLendNotice?(notice, message) }
        }
        platform.on_lend_end = { ud, end, text in
            let me = SessionEngine.from(ud)
            let kind = LendEnd(code: end)
            let message = text.map { String(cString: $0) } ?? ""
            DispatchQueue.main.async { me.onLendEnd?(kind, message) }
        }
        platform.on_lend = { ud, lend in
            let me = SessionEngine.from(ud)
            let view = LendView(json: lend.map { String(cString: $0) })
            DispatchQueue.main.async { me.onLend?(view) }
        }
        platform.on_recording = { ud, json, notice in
            guard let state = RecordingState(json: json.map { String(cString: $0) }) else { return }
            let text = notice.map { String(cString: $0) }
            let me = SessionEngine.from(ud)
            DispatchQueue.main.async { me.onRecording?(state, text) }
        }
        platform.on_direct = { ud, state, text in
            let path = DirectPath(state: DirectPath.State(rawValue: Int(state)) ?? .off, text: text.map { String(cString: $0) } ?? "")
            let me = SessionEngine.from(ud)
            DispatchQueue.main.async { me.onDirect?(path) }
        }
        platform.on_direct_notice = { ud, text in
            guard let line = text.map({ String(cString: $0) }) else { return }
            let me = SessionEngine.from(ud)
            DispatchQueue.main.async { me.onDirectNotice?(line) }
        }
        platform.on_passage = { ud, step, text in
            let now: Passage = step == 0 ? .watching : step == 1 ? .taken : .failed(text.map { String(cString: $0) } ?? "")
            let me = SessionEngine.from(ud)
            DispatchQueue.main.async { me.onPassage?(now) }
        }
        platform.on_moved = { ud, json in
            guard let json, let o = try? JSONSerialization.jsonObject(with: Data(String(cString: json).utf8)) as? [String: Any], let to = NearWho(o["to"]) else { return }
            let me = SessionEngine.from(ud)
            DispatchQueue.main.async { me.onMoved?(to) }
        }
        platform.on_title = { ud, json in
            guard let json else { return }
            let progress = TitleProgress(json: String(cString: json))
            let me = SessionEngine.from(ud)
            DispatchQueue.main.async { me.onTitle?(progress) }
        }
        platform.on_hdr = { ud, list, count in
            let screens = (0..<Int(count)).map { list![$0] }
            SessionEngine.from(ud).hdrStarted(screens)
        }
        platform.on_microphone = { ud, json in
            let state = MicState(json: json.map { String(cString: $0) })
            let me = SessionEngine.from(ud)
            DispatchQueue.main.async { me.microphoneChanged(state) }
        }
        platform.on_pyrowave_fallback = { ud, codec, text in
            let format = VideoCodec(rawValue: codec.map { String(cString: $0) } ?? "") ?? .hevc
            let line = text.map { String(cString: $0) } ?? ""
            let me = SessionEngine.from(ud)
            DispatchQueue.main.async { me.onPyroWaveFallback?(format, line) }
        }
        platform.on_route = { ud, route in
            guard let info = RouteInfo(json: route.map { String(cString: $0) }) else { return }
            let me = SessionEngine.from(ud)
            DispatchQueue.main.async { me.onRoute?(info) }
        }
        // Par le relais, la session finit faute de joindre l'ordinateur : le code du
        // cœur (jamais le texte d'Admin), dit juste avant la fin ; `status` en fait
        // la raison de la fin, avec le nom de l'ordinateur.
        platform.sends_camera = CameraCapture.available
        platform.on_camera_offer = { ud, offered in
            let me = SessionEngine.from(ud)
            DispatchQueue.main.async { me.cameraOfferChanged(offered) }
        }
        platform.opens_keyboard = p.autoKeyboard
        platform.on_keyboard = { ud, keys in
            let order = keys.map { KeyboardKeys(rawValue: String(cString: $0)) ?? .text }
            let me = SessionEngine.from(ud)
            DispatchQueue.main.async { me.onKeyboard?(order) }
        }
        if onIdle != nil, onIdleEnd != nil {
            platform.on_idle = { ud, json in
                let notice = json.flatMap { IdleNotice(json: String(cString: $0)) }
                let me = SessionEngine.from(ud)
                DispatchQueue.main.async { me.onIdle?(notice) }
            }
            platform.on_idle_end = { ud, json in
                guard let end = json.flatMap({ IdleEnd(json: String(cString: $0)) }) else { return }
                let me = SessionEngine.from(ud)
                DispatchQueue.main.async { me.onIdleEnd?(end) }
            }
        }
        platform.on_relay_error = { ud, code, text in
            SessionEngine.from(ud).relayError(code, text: text.map { String(cString: $0) })
        }

        var error: UnsafeMutablePointer<CChar>?
        let s = withUnsafePointer(to: &platform) { kn_session_start(text, $0, &error) }
        guard let s else {
            Unmanaged<SessionEngine>.fromOpaque(platform.userdata!).release()
            throw ConsoleError.network(Core.take(error) ?? String(localized: "session impossible", bundle: .kyberKit))
        }
        lock.lock()
        session = s
        let hidden = occluded
        lock.unlock()
        // Fenêtre déjà cachée au départ : débit plafonné, la veille d'image du cœur attend.
        if hidden { kn_session_set_background(s, true) }
        // Le micro retenu pour cet ordinateur (proposé même coupé : l'ordinateur répond dès le début).
        kn_session_set_microphone(s, p.microphone)
        // « Stylet : Pression / Souris » retenu pour cet ordinateur.
        kn_session_set_pen_mode(s, p.penMode.rawValue)
        // « Manette vue par les jeux » retenu pour cet ordinateur.
        kn_session_set_pad_view(s, p.padView)
        hasSession = true
        // Plusieurs ordinateurs : inscrite, elle devient la session active ;
        // refusée (registre plein), elle s'arrête aussitôt, jamais hors registre.
        if let name = p.focusName {
            let id = kn_focus_register(s, name)
            guard id > 0 else {
                KyberLog.app.error("registre des sessions : \(name, privacy: .public) refusé")
                kn_session_stop(s)
                throw StartError.tooManyComputers
            }
            focusID = id
        }
    }

    /// « HDR 600/600/0/203 nits » : un écran HDR et ses valeurs, pour le journal.
    static func describe(_ l: HDRLuminance) -> String {
        "HDR \(Int(l.max))/\(Int(l.fullFrame))/\(l.min)/\(Int(l.sdrWhite)) nits"
    }

    /// Ce que l'appareil décode (`Capabilities` du cœur).
    static func capabilitiesJSON(_ caps: DecoderCapabilities) -> [String: Any] {
        ["hevc": caps.hevc, "hevc444": caps.hevc444, "av1": caps.av1, "hdr": caps.hdr, "pyrowave": caps.pyrowave]
    }

    /// La session du cœur a démarré (`kn_session_start`) : `onPhase` ira
    /// jusqu'à `.ended`. Faux si le départ a été refusé avant.
    public private(set) var hasSession = false

    // MARK: - Plusieurs ordinateurs (registre du cœur)

    /// L'identifiant de la session dans le registre des sessions du cœur
    /// (`kn_focus_register`), nil hors registre ou une fois désinscrite.
    /// Le registre est la seule source de « qui est active » : il coupe ou
    /// rend lui-même les entrées, le son, le presse-papiers et les manettes
    /// de chaque session inscrite (fil principal).
    public private(set) var focusID: Int64?

    /// La fenêtre de cette session passe au premier plan : elle devient active.
    public func focusActivate() {
        if let id = focusID { kn_focus_activate(id) }
    }

    /// « Couper le son ici » : cet appareil se tait, l'ordinateur continue.
    public var muted: Bool {
        get { lock.lock(); defer { lock.unlock() }; return volume == 0 }
        set {
            lock.lock()
            volume = newValue ? 0 : 1
            let players = Array(audios.values), v = volume
            lock.unlock()
            players.forEach { $0.volume = v }
        }
    }

    /// « Garder le son » : la session reste audible sans être active.
    public var keepSound: Bool {
        get { focusID.map { kn_focus_keep_sound($0) } ?? false }
        set { if let id = focusID { kn_focus_set_keep_sound(id, newValue) } }
    }

    /// Fin de la session (« Se déconnecter », fenêtre fermée, fin venue de
    /// l'ordinateur) : hors du registre, la session d'avant reprend la main.
    private func unregisterFocus() {
        guard let id = focusID else { return }
        focusID = nil
        kn_focus_unregister(id)
    }

    /// La session active du registre (son identifiant), nil sans session inscrite.
    public static var focusActiveID: Int64? {
        let id = kn_focus_active()
        return id > 0 ? id : nil
    }

    /// « Ordinateur suivant » : la session ouverte après l'active, dans l'ordre d'ouverture.
    public static var focusNextID: Int64? {
        let id = kn_focus_next()
        return id > 0 ? id : nil
    }

    /// Sessions inscrites, et au plus (quatre).
    public static var focusCount: Int { Int(kn_focus_count()) }
    public static var focusMax: Int { Int(kn_focus_max()) }

    /// Plusieurs ordinateurs : les écrans d'une session ouverte pendant
    /// qu'une autre tourne (« Cet écran », quel que soit le réglage), règle du
    /// cœur (`kn_screens_for_extra_session`) ; `current` : l'écran de la
    /// fenêtre active, où s'ouvre la nouvelle.
    public static func screensForExtraSession(_ screens: DeviceScreens) -> DeviceScreens {
        guard let out = kn_screens_for_extra_session(screens.text), let text = Core.take(out),
              let extra = DeviceScreens(text: text) else { return screens }
        return extra
    }

    /// La fenêtre d'une session de plus (`kn_screens_extra_session_window`).
    public struct ExtraWindow: Equatable, Sendable {
        /// Cadre de la zone d'image, dans le repère logique de l'appareil (points, y vers le bas).
        public let x: Double
        public let y: Double
        public let width: Double
        public let height: Double
        /// Le mode à demander à l'ordinateur : la zone d'image en pixels de l'écran.
        public let mode: Mode
    }

    /// « Centrée, aux deux tiers de cet écran, en 16:9 », sur l'écran
    /// `current`, règle du cœur ; nil si les écrans sont illisibles.
    public static func extraSessionWindow(_ screens: DeviceScreens) -> ExtraWindow? {
        var w = KnExtraWindow()
        guard kn_screens_extra_session_window(screens.text, &w) else { return nil }
        return ExtraWindow(x: w.x, y: w.y, width: w.width, height: w.height,
                           mode: Mode(width: Int(w.mode.width), height: Int(w.mode.height), refresh: Int(w.mode.refresh)))
    }

    private static func from(_ ud: UnsafeMutableRawPointer?) -> SessionEngine {
        Unmanaged<SessionEngine>.fromOpaque(ud!).takeUnretainedValue()
    }

    private var live: OpaquePointer? {
        lock.lock()
        defer { lock.unlock() }
        return session
    }

    private var currentInput: InputPipeline? {
        lock.lock()
        defer { lock.unlock() }
        return input
    }

    /// Demande la fin de la session : `.ending` puis `.ended` suivent.
    public func stop() {
        unregisterFocus()
        cameraOff()
        if let s = live { kn_session_stop(s) }
    }

    // MARK: - Caméra de l'appareil (docs/webcam.md)

    /// « Allumer la caméra », ou une autre caméra choisie dans la liste (sans
    /// éteindre). `resolution1080` : le réglage « Définition de la caméra ».
    public func cameraOn(id: String?, resolution1080: Bool) {
        guard cameraOffered else { return }
        cameraID = id
        cameraResolution1080 = resolution1080
        cameraRequest += 1
        let request = cameraRequest
        cameraStartTimeout?.cancel()
        setCameraState(.starting)
        camera.send = { [weak self] bytes, pts, key in
            guard let self, let s = self.live, let base = bytes.baseAddress else { return Int32(KN_CAMERA_OFF) }
            return kn_camera_frame(s, base.assumingMemoryBound(to: UInt8.self), UInt(bytes.count), pts, key)
        }
        camera.targetBitrate = { [weak self] in
            guard let s = self?.live else { return 0 }
            return kn_camera_target_bitrate(s)
        }
        camera.onProblem = { [weak self] problem in
            DispatchQueue.main.async { self?.cameraProblem(problem) }
        }
        camera.onInterrupted = { [weak self] interrupted in
            guard let s = self?.live else { return }
            if interrupted { kn_camera_pause(s) }
            DispatchQueue.main.async { self?.setCameraState(interrupted ? .paused : .sending) }
        }
        Task { @MainActor in
            let opened = await camera.open(id: id, resolution1080: resolution1080)
            // Éteinte pendant l'ouverture (demande d'accès du premier usage,
            // fin de session) : la capture ne repart pas (MAC-15, IOS-11). Une
            // autre caméra demandée entre-temps : c'est son ouverture qui compte.
            guard request == cameraRequest else { return }
            guard cameraState != .off, live != nil else {
                camera.close()
                return
            }
            switch opened {
            case let .success((w, h)):
                guard let s = live, kn_camera_start(s, false, UInt32(w), UInt32(h), resolution1080, ConsoleClient.thisDevice["name"] as? String ?? "") else {
                    // Refusée par le cœur (session qui finit, ordinateur qui ne la
                    // propose plus) : on le dit, au lieu de repasser muet à « éteinte ».
                    camera.close()
                    setCameraState(.off)
                    onCameraNotice?(CameraText.notStarted)
                    return
                }
                startCameraPolling()
                // Ni « started » ni « failed » de la Station à temps : éteinte, et dit.
                let timeout = DispatchWorkItem { [weak self] in
                    guard let self, request == self.cameraRequest, self.cameraState == .starting else { return }
                    self.cameraOff()
                    self.onCameraNotice?(CameraText.noAnswer)
                }
                cameraStartTimeout = timeout
                DispatchQueue.main.asyncAfter(deadline: .now() + CoreValues.current.cameraAnswerWait, execute: timeout)
            case let .failure(problem):
                cameraProblem(problem)
            }
        }
    }

    /// « Éteindre la caméra » (et fin de session).
    public func cameraOff() {
        cameraRequest += 1
        cameraStartTimeout?.cancel()
        cameraStartTimeout = nil
        camera.close()
        cameraTimer?.cancel()
        cameraTimer = nil
        if let s = live { kn_camera_stop(s) }
        setCameraState(.off)
    }

    /// Le réglage « Définition de la caméra » changé en session : la caméra
    /// allumée repart à la nouvelle définition (une image clé).
    public func cameraSetResolution(_ resolution1080: Bool) {
        guard cameraState != .off, resolution1080 != cameraResolution1080 else { return }
        cameraOn(id: cameraID, resolution1080: resolution1080)
    }

    /// Numéro de la dernière demande (allumer, éteindre) : une ouverture
    /// dépassée par une autre demande ne fait plus rien.
    private var cameraRequest = 0
    /// « Caméra… » sans réponse de la Station : éteinte au bout de
    /// `CoreValues.cameraAnswerWait`.
    private var cameraStartTimeout: DispatchWorkItem?

    /// La ligne « Caméra » des statistiques (nil : éteinte).
    public var cameraStatsLine: String? {
        guard let s = live else { return nil }
        return Core.take(kn_camera_stats_line(s))
    }

    private func setCameraState(_ state: CameraState) {
        guard state != cameraState else { return }
        cameraState = state
        onCameraState?(state)
    }

    private func cameraProblem(_ problem: CameraProblem) {
        // Débranchée : la suivante de la liste prend la relève, sinon on éteint.
        if case .unplugged = problem, cameraState != .off,
           let next = CameraCapture.cameras().first(where: { $0.id != cameraID }) {
            onCameraNotice?(problem.notice)
            cameraOn(id: next.id, resolution1080: cameraResolution1080)
            return
        }
        cameraOff()
        onCameraNotice?(problem.notice)
    }

    private func cameraOfferChanged(_ offered: Bool) {
        guard offered != cameraOffered else { return }
        cameraOffered = offered
        onCameraOffer?(offered)
    }

    /// Les réponses de l'ordinateur, quatre fois par seconde tant qu'elle est allumée.
    private func startCameraPolling() {
        cameraTimer?.cancel()
        let t = DispatchSource.makeTimerSource(queue: .main)
        t.schedule(deadline: .now(), repeating: .milliseconds(250))
        t.setEventHandler { [weak self] in self?.pollCamera() }
        cameraTimer = t
        t.resume()
    }

    private func pollCamera() {
        guard let s = live else { return }
        let name = params?.computerName ?? params?.focusName ?? ""
        guard let json = Core.take(kn_camera_poll(s, name)),
              let events = try? JSONSerialization.jsonObject(with: Data(json.utf8)) as? [[String: Any]] else { return }
        for e in events {
            switch e["event"] as? String {
            case "started": setCameraState(.sending)
            case "busy", "failed":
                camera.close()
                cameraTimer?.cancel()
                cameraTimer = nil
                setCameraState(.off)
                if let notice = e["notice"] as? String { onCameraNotice?(notice) }
            case "keyframe": camera.forceKeyframe()
            case "offer": cameraOfferChanged(e["offered"] as? Bool ?? false)
            default: break
            }
        }
    }

    /// Session d'emprunt : « Rendre l'ordinateur », après sa confirmation. Le
    /// prêt finit, puis la session (`onLendEnd(.left)`, sans erreur). `stop`
    /// ne rend pas l'ordinateur (l'ami peut revenir pendant 15 minutes).
    public func giveBack() {
        if let s = live { kn_session_give_back(s) }
    }

    /// Change de profil ou de réglages en cours de session : le débit change
    /// en direct, le format, le 4:4:4 ou le transport relancent l'image.
    public func setSettings(_ settings: Settings) {
        guard let s = live, let data = try? JSONSerialization.data(withJSONObject: settings.json),
              let text = String(data: data, encoding: .utf8) else { return }
        kn_session_set_settings(s, text)
    }

    /// « HDR » de la barre ou du menu de l'icône : le cœur le demande à la
    /// Station pour tous les écrans de la session qui sont HDR, puis relance
    /// l'image (étape « Premières images »). Le choix reste à l'app
    /// (réglages de l'ordinateur).
    /// « Connexion directe » allumée ou éteinte pendant la session : tout de
    /// suite, sans arrêter l'image ; `onDirect` suit.
    public func setDirect(_ on: Bool) {
        lock.lock()
        params?.direct = on
        lock.unlock()
        if let s = live { kn_session_set_direct(s, on) }
    }

    public func setHDR(_ on: Bool) {
        lock.lock()
        params?.settings.hdr = on
        lock.unlock()
        KyberLog.app.notice("HDR \(on ? "allumé" : "éteint", privacy: .public) en session")
        if let s = live { kn_session_set_hdr(s, on) }
    }

    /// L'écran `screen` de cet appareil gagne ou perd le HDR (fenêtre glissée
    /// sur un autre écran, téléviseur qui coupe le HDR), ou ses valeurs
    /// changent (`luminance` : celles de l'écran où est l'image maintenant ;
    /// nil : par défaut) : le cœur fait repasser son image en SDR ou en HDR,
    /// sans message, et donne les valeurs à la Station. Session à un écran : `screen` 0.
    public func screenHDRChanged(_ screen: Int, hdr: Bool, luminance: HDRLuminance? = nil) {
        // Le rendu de cet écran suit déjà (surface) : une image PQ y est
        // ramenée en SDR jusqu'à ce que le cœur la relance.
        KyberLog.app.notice("écran \(screen) de l'appareil : \(hdr ? "HDR" : "SDR", privacy: .public)")
        guard let s = live else { return }
        if var l = luminance?.kn {
            kn_session_screen_hdr_changed(s, UInt32(max(0, screen)), hdr, &l)
        } else {
            kn_session_screen_hdr_changed(s, UInt32(max(0, screen)), hdr, nil)
        }
    }

    // MARK: - Micro (docs/micro.md)

    /// « Micro » de la barre, de la tuile ou des réglages de l'ordinateur :
    /// allumé ou coupé, sans rien relancer ; l'état suit par `onMicrophone`.
    /// L'autorisation du système est à demander avant (`MicrophoneAccess`).
    public func setMicrophone(_ on: Bool) {
        lock.lock()
        params?.microphone = on
        lock.unlock()
        KyberLog.app.notice("micro \(on ? "allumé" : "coupé", privacy: .public) en session")
        if let s = live { kn_session_set_microphone(s, on) }
    }

    // MARK: - Clavier de l'appareil (docs/clavier-automatique.md)

    /// L'ouverture automatique en cours de session : coupée tant qu'un
    /// clavier physique est branché.
    public func setAutoKeyboard(_ on: Bool) {
        if let s = live { kn_session_set_auto_keyboard(s, on) }
    }

    /// L'écran en plus de l'ordinateur (docs/ecran-en-plus.md) : son numéro
    /// chez Kyber (`NearExtra.display`), nul quand il n'y en a pas.
    public func setExtraDisplay(_ display: UInt32?) {
        if let s = live { kn_session_set_extra_display(s, display ?? 0) }
    }

    /// « Rester », et toute action que l'ordinateur ne reçoit pas : barre et
    /// menus ; touches, clics et touchers de qui regarde sans jouer.
    public func stay() {
        if let s = live { kn_session_stay(s) }
    }

    /// L'avis est affiché, ou, la session pas à l'écran (`visible` faux), dit
    /// autrement : notification du système, avis au-dessus de l'autre session.
    public func idleWarned(_ id: UInt64) {
        if let s = live { kn_session_idle_warned(s, id) }
    }

    /// La personne a ouvert ou replié le clavier elle-même.
    public func keyboardByHand(_ open: Bool) {
        if let s = live { kn_session_keyboard_by_hand(s, open) }
    }

    /// Clavier ouvert, un toucher sur l'image va à l'ordinateur au lieu de le replier.
    public var keyboardTapGoesThrough: Bool {
        guard let s = live else { return false }
        return kn_session_keyboard_tap_goes_through(s)
    }

    /// « ABC » sur le pavé du code PIN : vrai, passer aux touches `.password`.
    public func keyboardLetters() -> Bool {
        guard let s = live else { return false }
        return kn_session_keyboard_letters(s)
    }

    // MARK: - Manette vue par les jeux (docs/dualsense.md)

    /// Le choix change tout de suite ; la manette se reconnecte un instant.
    public func setPadView(_ view: String) {
        lock.lock()
        params?.padView = view
        lock.unlock()
        if let s = live { kn_session_set_pad_view(s, view) }
    }

    /// Ce que les jeux voient de chaque manette et ce qui marche, en JSON.
    public func padChoice() -> String? {
        guard let s = live else { return nil }
        return Core.take(kn_session_pad_choice_json(s))
    }

    // MARK: - Stylet : Pression / Souris (docs/link-ui.md, « Stylet »)

    /// La ligne « Stylet » du menu « Souris », la tuile, ⌃⌥⌘P ou le réglage
    /// de l'ordinateur : le stylet part en vrai stylet ou en souris, tout de
    /// suite (le cœur le lève d'abord s'il était près de la surface).
    public func setPenMode(_ mode: PenMode) {
        lock.lock()
        params?.penMode = mode
        lock.unlock()
        KyberLog.app.notice("stylet : \(mode.rawValue, privacy: .public) en session")
        if let s = live { kn_session_set_pen_mode(s, mode.rawValue) }
    }

    /// La ligne « Stylet » de cette session, dans la langue de l'app :
    /// montrée (`shown`) quand un stylet a servi ou que l'appareil en a un
    /// (`deviceHasPen`), et que l'ordinateur le reçoit. Sans session : rien
    /// de montré.
    public func penView(deviceHasPen: Bool) -> PenView {
        guard let s = live, let p = kn_session_pen_choice_json(s, deviceHasPen) else { return PenView() }
        defer { kn_string_free(p) }
        return PenView(json: String(cString: p)) ?? PenView()
    }

    /// Réglages de l'app changés (micro choisi, « Réduire l'écho et le
    /// bruit ») : la capture en cours reprend avec eux.
    public func microphoneSettingsChanged() {
        #if os(macOS) || os(iOS)
        guard let capture = microphoneCapture else { return }
        capture.stop()
        do { try capture.start() } catch {
            KyberLog.app.error("micro : reprise impossible (\(error.localizedDescription, privacy: .public))")
        }
        #endif
    }

    /// Le cœur dit l'état du micro : la capture démarre ou s'arrête, puis l'app le sait.
    private func microphoneChanged(_ state: MicState) {
        guard !ended else { return }
        #if os(macOS) || os(iOS)
        if state.capturing, microphoneCapture == nil {
            let capture = MicrophoneCapture { [weak self] samples, count, rate in
                guard let s = self?.live else { return }
                kn_session_push_microphone(s, samples, UInt(count), rate)
            }
            do {
                try capture.start()
                microphoneCapture = capture
            } catch {
                capture.stop()
                KyberLog.app.error("micro : capture impossible (\(error.localizedDescription, privacy: .public))")
            }
        } else if !state.capturing, let capture = microphoneCapture {
            capture.stop()
            microphoneCapture = nil
        }
        #endif
        onMicrophone?(state)
    }

    private func stopMicrophone() {
        #if os(macOS) || os(iOS)
        microphoneCapture?.stop()
        microphoneCapture = nil
        #endif
    }

    /// Les écrans de la session en HDR, au démarrage de l'image (rappel
    /// `on_hdr` du cœur) : chaque rendu le sait, puis l'app.
    func hdrStarted(_ screens: [Bool]) {
        lock.lock()
        let streams = videos.map { ($0.value.renderer, streamScreens[$0.key]) }
        let taken = takenScreens
        lock.unlock()
        for (renderer, screen) in streams {
            let i = screen.flatMap { s in taken.firstIndex(where: { $0.index == s }) } ?? 0
            renderer.streamHDR = i < screens.count ? screens[i] : false
        }
        DispatchQueue.main.async { [self] in onHDR?(screens) }
    }

    /// KyberNow Share, session d'invité : change sa « Qualité de l'image » en
    /// cours de session. Le cœur relance l'image de l'invité seulement, jamais
    /// celle de l'hôte ; l'image reçue arrive par `onShareImage`.
    public func setShareQuality(_ quality: ShareQuality) {
        if let s = live { _ = kn_session_set_share_quality(s, Int32(quality.rawValue)) }
    }

    /// Regarder : « Écran » choisi dans la barre (un `ShareWatchScreen.id`) ; la
    /// session se reconnecte sur cet écran (étapes « Premières images »,
    /// `onMode`). Sans effet si l'écran de ce partage ne se change pas.
    public func watchScreen(_ id: UInt32) {
        if let s = live { kn_session_watch_screen(s, id) }
    }

    /// Regarder : l'écran regardé (coché dans « Écran ») ; 0 hors d'une
    /// session de qui regarde. Il suit aussi le choix d'un autre spectateur.
    public var watchDisplay: UInt32 {
        guard let s = live else { return 0 }
        return kn_session_watch_display(s)
    }

    /// PyroWave (« Définition ramenée ») : le débit que l'appareil sait tenir
    /// vers l'ordinateur, en Mbit/s ; nil : inconnu.
    public func setLinkMbps(_ mbps: UInt32?) {
        if let s = live { kn_session_set_link_mbps(s, mbps ?? 0) }
    }

    /// Multi-écrans : toutes les vues d'un coup, par écran de cet appareil
    /// (fil principal) ; les vues qui n'y sont plus sont détachées.
    public func setScreenViews(_ views: [Int: StreamView]) {
        lock.lock()
        let old = Array(screenViews.values)
        screenViews = views
        lock.unlock()
        updatePauses()
        for v in old where v !== view && !views.values.contains(where: { $0 === v }) {
            v.detach()
            v.surface.show(nil)
        }
    }

    /// Multi-écrans : les écrans de cet appareil ont changé ; la session se
    /// refait avec eux si le nombre ou la disposition change.
    public func setScreens(_ screens: DeviceScreens) {
        if let s = live { kn_session_set_screens(s, screens.text) }
    }

    /// La vue de l'écran `screen` (celle de `init` sans multi-écrans).
    private func view(for screen: Int?) -> StreamView {
        lock.lock()
        defer { lock.unlock() }
        return screen.flatMap { screenViews[$0] } ?? view
    }

    /// Toutes les vues de la session.
    private var allViews: [StreamView] {
        lock.lock()
        defer { lock.unlock() }
        var views = [view]
        for v in screenViews.values where !views.contains(where: { $0 === v }) { views.append(v) }
        return views
    }

    /// Sans écran virtuel : afficher un autre écran de l'ordinateur.
    public func pickDisplay(_ id: UInt32) {
        if let s = live { kn_session_pick_display(s, id) }
    }

    /// Un titre de l'accueil, la session déjà ouverte ; la suite : `onTitle`.
    public func openTitle(_ id: String) {
        if let s = live { kn_session_open_title(s, id) }
    }

    /// L'écran de ce Mac a changé de mode : la console refait l'écran virtuel.
    public func setMode(_ mode: Mode) {
        if let s = live { kn_session_set_mode(s, KnMode(width: UInt32(mode.width), height: UInt32(mode.height), refresh: UInt32(mode.refresh))) }
    }

    // « Comme la fenêtre » (docs/ecran-fenetre.md).

    /// L'écran de l'ordinateur suit la fenêtre, jusqu'à `max` (en pixels),
    /// à `scale` pixels par point ; nil : il garde sa taille.
    public func followWindow(max: (width: Int, height: Int)?, scale: Int = 1) {
        if let s = live { kn_session_follow_window(s, UInt32(max?.width ?? 0), UInt32(max?.height ?? 0), UInt32(scale)) }
    }

    /// La zone de l'image dans la fenêtre, en pixels.
    public func windowSize(width: Int, height: Int) {
        if width > 0, height > 0, let s = live { kn_session_window_size(s, UInt32(width), UInt32(height)) }
    }

    /// La souris prend, puis lâche le bord de la fenêtre.
    public func windowDragging(_ on: Bool) {
        if let s = live { kn_session_window_dragging(s, on) }
    }

    public func windowFullScreen(_ on: Bool) {
        if let s = live { kn_session_window_full_screen(s, on) }
    }

    /// « Adapter l'écran », ou la réponse à la question.
    public func followAnswer(_ yes: Bool) {
        if let s = live { kn_session_follow_answer(s, yes) }
    }

    /// « Remettre » : le mode du début de session redemandé à la console.
    public func restoreMode() {
        if let s = live { kn_session_restore_mode(s) }
    }

    /// L'app rend la manette à l'ordinateur (barre fermée) ou la garde.
    public func setGamepadCaptured(_ captured: Bool) {
        lock.lock()
        padCaptured = captured
        let input = self.input
        lock.unlock()
        input?.gamepad.setCaptured(captured)
    }

    /// « Agrandir l'image à la taille de l'écran » et sa netteté
    /// (docs/agrandissement.md), tout de suite ; nil : coupé par la personne.
    /// Réglage de cet appareil. `again` : la personne vient de le rallumer, une
    /// coupure s'efface ; jamais pour un changement de profil.
    public func setUpscale(_ settings: UpscaleSettings?, again: Bool = false) {
        lock.lock()
        // Rien de changé : ne rien redessiner.
        guard upscale == nil || settings != upscaleAsked || again else { return lock.unlock() }
        upscaleAsked = settings
        let rule = upscale ?? UpscaleRule()
        if upscale == nil {
            rule.onCut = { [weak self] in DispatchQueue.main.async { self?.onUpscaleCut?() } }
            upscale = rule
        }
        let renderers = videos.map { ($0.value.renderer, streamScreens[$0.key] ?? 0) }
        lock.unlock()
        rule.set(settings)
        if again { rule.retry() }
        for (renderer, screen) in renderers {
            renderer.setUpscale(rule, screen: screen)
            renderer.redraw()
        }
    }

    /// Où en est l'agrandissement de l'écran montré, et l'aide du réglage ;
    /// nil : ne pas le proposer. `window` : l'image est dans une fenêtre.
    public func upscaleHelp(window: Bool) -> String? {
        lock.lock()
        let (rule, screen) = (upscale, shownStream.flatMap { streamScreens[$0] } ?? 0)
        lock.unlock()
        return rule?.help(screen: screen, window: window)
    }

    public var upscaleReport: UpscaleReport? {
        lock.lock()
        let (rule, screen) = (upscale, shownStream.flatMap { streamScreens[$0] } ?? 0)
        lock.unlock()
        return rule?.report(screen: screen)
    }

    /// L'agrandissement s'est coupé tout seul (fil principal), une fois :
    /// montrer `UpscaleRule.cutNotice`.
    public var onUpscaleCut: (() -> Void)?

    /// Trait de repère de la barre, tracé dans l'image (Mac) : allumé quand le
    /// geste qui ouvre la barre est possible. Repris par chaque flux d'image.
    public func setTopMarker(_ on: Bool) {
        lock.lock()
        topMarker = on
        let renderers = videos.values.map(\.renderer)
        lock.unlock()
        renderers.forEach { $0.topMarker = on }
    }

    /// Les témoins de la session (enregistrement, caméra, micro), tracés dans
    /// l'image en haut à gauche : ils durent, et une couche par-dessus la vidéo
    /// l'empêcherait d'aller droit à l'écran.
    public func setSignals(_ image: CGImage?, top: CGFloat = 14) {
        lock.lock()
        signals = image
        signalsTop = top
        let renderers = videos.values.map(\.renderer)
        lock.unlock()
        renderers.forEach { $0.setSignals(image, top: top) }
    }

    /// PyroWave ne s'ouvre pas sur cet appareil : le cœur relance l'image,
    /// pour cette session, dans le format de repli (`kn_session_pyrowave_failed`,
    /// une fois) ; son avis vient par `onPyroWaveFallback`.
    private func pyrowaveUnavailable() {
        lock.lock()
        let first = !pyrowaveFailed
        pyrowaveFailed = true
        let s = session
        lock.unlock()
        guard first, let s else { return }
        kn_session_pyrowave_failed(s)
    }

    /// L'image n'est plus regardée (fenêtre cachée ou réduite sur Mac, app en
    /// arrière-plan sur iPhone, iPad et Apple TV), puis l'est de nouveau
    /// (TRANS-40, `Session::set_background` du cœur) : plus de rendu (le
    /// décodeur continue), débit plafonné à celui de cet appareil (20 Mbit/s
    /// sur Mac, 8 sur iPhone, iPad et Apple TV, `CoreValues.backgroundBitrate`)
    /// et image figée qui n'est pas une panne ; tout revient au retour.
    public func setBackground(_ background: Bool) {
        lock.lock()
        self.occluded = background
        let s = session
        lock.unlock()
        updatePauses()
        if let s { kn_session_set_background(s, background) }
    }

    /// Multi-écrans : la fenêtre d'un écran est occultée (autre espace,
    /// recouverte, passage en plein écran) ou visible : seul son rendu
    /// attend ; la dernière image arrivée est rendue à la reprise.
    public func setScreenOccluded(_ occluded: Bool, screen: Int) {
        lock.lock()
        if occluded { occludedScreens.insert(screen) } else { occludedScreens.remove(screen) }
        lock.unlock()
        updatePauses()
    }

    /// Cette vue est derrière une autre couche Metal (le bloc de cristal) : son rendu attend, le
    /// décodeur continue. Nil : elle paraît, sa dernière image d'abord.
    public func setCovered(_ covered: StreamView?) {
        lock.lock()
        let changed = coveredView !== covered
        coveredView = covered
        lock.unlock()
        if changed { updatePauses() }
    }

    /// Mac : cet écran n'affiche plus ce qu'on lui envoie, ou on réessaie.
    /// `rearm` : ce n'était pas une panne (l'écran dort…), ou la personne réessaie ; la surveillance repart entière.
    public func setScreenStuck(_ stuck: Bool, screen: Int, rearm: Bool = false) {
        lock.lock()
        if stuck { stuckScreens.insert(screen) } else { stuckScreens.remove(screen) }
        let renderers = rearm ? videos.filter { streamScreens[$0.key] == screen }.map(\.value.renderer) : []
        lock.unlock()
        renderers.forEach { $0.rearmStuck() }
        updatePauses()
    }

    /// Ce rendu attend-il ? Sous `lock`.
    private func waits(_ screen: Int?) -> Bool {
        if occluded { return true }
        if let screen, occludedScreens.contains(screen) || stuckScreens.contains(screen) { return true }
        guard let coveredView else { return false }
        return shows(screen, coveredView)
    }

    /// L'écran dont l'image va dans cette vue (sous `lock`).
    private func shows(_ screen: Int?, _ wanted: StreamView) -> Bool {
        let target = primaryScreen == nil ? view : screen.flatMap { screenViews[$0] ?? ($0 == primaryScreen ? view : nil) }
        return target === wanted
    }

    #if os(macOS)
    /// L'image du bloc qui s'efface sur la vidéo de cette vue, au départ ; nil : fini.
    public func setFade(_ fade: OverlayFade?, on view: StreamView) {
        lock.lock()
        fading = fade.map { ($0, view) }
        let renderers = videos.map { ($0.value.renderer, shows(streamScreens[$0.key], view) ? fade : nil) }
        lock.unlock()
        for (renderer, fade) in renderers { renderer.setFade(fade) }
    }
    public static var overlaysWork: Bool { VideoRenderer.overlaysWork }
    #endif

    private func updatePauses() {
        lock.lock()
        let renderers = videos.map { ($0.value.renderer, waits(streamScreens[$0.key])) }
        lock.unlock()
        for (renderer, wait) in renderers where renderer.paused != wait { renderer.paused = wait }
    }

    /// Multi-écrans : la fenêtre d'un écran vient de devenir visible ou de
    /// finir son passage en plein écran : son image est redessinée en place,
    /// et une image clé est demandée (le cœur attend les premières données de
    /// chaque flux avant de la demander).
    public func refreshScreen(_ screen: Int) {
        lock.lock()
        let renderers = videos.filter { streamScreens[$0.key] == screen }.map(\.value.renderer)
        let s = session
        lock.unlock()
        renderers.forEach { $0.redraw() }
        if let s, !renderers.isEmpty { kn_session_request_keyframe(s) }
    }

    /// Latence de la session : médiane des secondes et 95e centile, en ms.
    public var sessionLatency: (median: Double, p95: Double)? {
        guard let s = live else { return nil }
        var median = 0.0, p95 = 0.0
        guard kn_session_latency(s, &median, &p95) else { return nil }
        return (median, p95)
    }

    /// Photographie de l'image affichée en ce moment, au plus `maxWidth` pixels de large.
    public func snapshot(maxWidth: Int = 1600) -> CGImage? {
        lock.lock()
        let pipeline = shownStream.flatMap { videos[$0] }
        lock.unlock()
        return pipeline?.renderer.snapshot(maxWidth: maxWidth)
    }

    // MARK: - Rappels du cœur

    /// Le refus du relais qui termine la session (`on_relay_error`).
    private func relayError(_ code: Int32, text: String?) {
        guard let failure = RelayFailure(rawValue: code) else { return }
        lock.lock()
        relayFailure = failure
        relayFailureText = text.flatMap { $0.isEmpty ? nil : $0 }
        lock.unlock()
    }

    /// La raison de la fin quand la session finit par un refus du relais : le
    /// texte de link-ui avec le nom de l'ordinateur, choisi par le code ; pour
    /// le code 30, le texte du cœur tel quel (relais muet, refus du relais,
    /// appareil en attente de l'accord du gestionnaire ou refusé).
    private func relayEndText() -> String? {
        lock.lock()
        let failure = relayFailure
        let text = relayFailureText
        let name = params?.computerName
        lock.unlock()
        if failure == .unreachable, let text { return text }
        return failure?.text(name: name)
    }

    private func status(_ s: KnStatus) {
        let phase: Phase
        var why: String?
        // Les constantes de l'en-tête C (`#define`) arrivent en Int32 dans Swift.
        switch Int32(s.kind) {
        case KN_STATUS_PREPARING: phase = .preparing
        case KN_STATUS_CONNECTING: phase = .connecting
        case KN_STATUS_FIRST_IMAGES: phase = .starting
        case KN_STATUS_STREAMING: phase = .streaming
        case KN_STATUS_RECONNECTING: phase = .reconnecting(attempt: Int(s.attempt), of: Int(s.max))
        case KN_STATUS_ENDING:
            phase = .ending
            why = relayEndText() ?? s.error.map { String(cString: $0) }
        default:
            // Fin par le relais (accès coupé dans Admin, ordinateur éteint ou en veille,
            // relais muet) : le texte de link-ui avec le nom de l'ordinateur.
            let error = relayEndText() ?? s.error.map { String(cString: $0) }
            let report = s.has_report ? EndReport(displayRestored: s.display_restored, audioRestored: s.audio_restored, error: s.report_error.map { String(cString: $0) }) : nil
            phase = .ended(error: error, report: report)
        }
        DispatchQueue.main.async { [self] in
            if phase == .ending { endingError = why }
            if case .ended = phase { finish() }
            onPhase?(phase)
        }
    }

    /// Fin : la vue est détachée, les décodeurs arrêtés ; cet objet vit
    /// jusqu'à ce que Kyber ait fermé ses flux (`release_userdata`).
    private func finish() {
        lock.lock()
        guard !ended else {
            lock.unlock()
            return
        }
        ended = true
        let s = session
        session = nil
        lock.unlock()
        // Avant `kn_session_free` (fil principal, comme les autres appels au registre).
        unregisterFocus()
        stopMicrophone()
        lock.lock()
        let videos = Array(self.videos.values)
        let audios = Array(self.audios.values)
        let input = self.input
        self.input = nil
        var views = [view]
        for v in screenViews.values where !views.contains(where: { $0 === v }) { views.append(v) }
        lock.unlock()
        for v in views {
            v.detach()
            v.surface.show(nil)
        }
        input?.stop()
        input?.shutdown()
        DispatchQueue.main.asyncAfter(deadline: .now() + 2) {
            videos.forEach { $0.stop() }
            audios.forEach { $0.stop() }
        }
        // La session du cœur est rendue 30 s plus tard (un fil de la caméra
        // ou du son a pu lire son adresse juste avant) ; cet objet, lui, est
        // rendu par le cœur (`release_userdata`) quand plus rien ne peut le
        // rappeler, Kyber eût-il gardé un flux plus longtemps (MAC-01).
        DispatchQueue.main.asyncAfter(deadline: .now() + 30) {
            if let s { kn_session_free(s) }
        }
    }

    private func display(_ d: KnDisplay) {
        let display = KyberDisplay(d)
        lock.lock()
        lastDisplay = display
        let attached = input != nil
        // Multi-écrans : les tailles passent par `on_screens`, qui suit.
        let multi = primaryScreen != nil
        lock.unlock()
        DispatchQueue.main.async { [self] in
            if attached, !multi { view.setHostSize(CGSize(width: display.width, height: display.height)) }
            onShownDisplay?(display)
        }
    }

    /// Multi-écrans : les écrans pris par la session (fil de session du
    /// cœur, avant `input_pipeline` et les premières images).
    private func screensTaken(_ screens: [StreamScreen], _ notCreated: [Int]) {
        lock.lock()
        takenScreens = screens
        primaryScreen = screens.first(where: \.primary)?.index ?? screens.first?.index
        let attached = input
        lock.unlock()
        KyberLog.app.notice("écrans de la session : \(screens.map { "\($0.index) → \($0.display.id) \($0.display.width)×\($0.display.height)" }.joined(separator: ", "), privacy: .public)\(notCreated.isEmpty ? "" : " ; non créés : \(notCreated)", privacy: .public)")
        DispatchQueue.main.async { [self] in
            onScreens?(screens, notCreated)
            // Taille d'un écran changée en cours de session.
            if let attached {
                for s in screens { view(for: s.index).setHostSize(CGSize(width: s.display.width, height: s.display.height)) }
                attached.setScreens(inputScreens(screens))
            }
        }
    }

    /// Les écrans pour la chaîne d'entrées, avec la couche de pointeur de leur vue.
    private func inputScreens(_ screens: [StreamScreen]) -> [InputPipeline.Screen] {
        screens.map { s in
            InputPipeline.Screen(index: s.index, displayID: s.display.id, hostSize: CGSize(width: s.display.width, height: s.display.height),
                                 pointer: view(for: s.index).pointer)
        }
    }

    /// La chaîne d'entrées de l'image qui démarre (fil de session du cœur).
    private func makeInputPipeline() -> UnsafeMutableRawPointer? {
        lock.lock()
        let display = lastDisplay ?? KyberDisplay(id: 0, width: 0, height: 0, x: 0, y: 0)
        let clipboard = params?.clipboard ?? true
        let captured = padCaptured
        let old = input
        let screens = primaryScreen != nil ? takenScreens : []
        let primaryView = primaryScreen.flatMap { screenViews[$0] } ?? view
        lock.unlock()
        let input = InputPipeline(displayID: display.id, hostSize: CGSize(width: display.width, height: display.height), pointer: primaryView.pointer, clipboard: clipboard)
        if !screens.isEmpty { input.setScreens(inputScreens(screens)) }
        // Déjà sur le fil principal (InputCore) : un seul saut avant la barre (MAC-30).
        input.gamepad.onCombo = { [weak self] in self?.onGamepadCombo?() }
        input.gamepad.onNavigate = { [weak self] key in DispatchQueue.main.async { self?.onGamepadNavigate?(key) } }
        // Une seule image à la fois : deux chaînes d'entrées se disputeraient
        // les manettes (SDL n'en sert qu'une).
        old?.stop()
        old?.shutdown()
        input.gamepad.setCaptured(captured)
        lock.lock()
        self.input = input
        lock.unlock()
        DispatchQueue.main.async { [self] in
            // Session finie entre-temps : la vue, déjà détachée, le reste
            // (sinon la souris relative pourrait se rallumer à la fermeture).
            lock.lock()
            let over = ended
            lock.unlock()
            if over { return }
            guard !screens.isEmpty else {
                view.attach(input: input, hostSize: CGSize(width: display.width, height: display.height))
                return
            }
            // Multi-écrans : chaque vue sur son écran de l'ordinateur ; les
            // fenêtres ouvertes par `onScreens` ont maintenant leur vue.
            for s in screens {
                let v = view(for: s.index)
                #if os(macOS)
                v.screenIndex = s.index
                #endif
                v.attach(input: input, hostSize: CGSize(width: s.display.width, height: s.display.height))
            }
            input.setScreens(inputScreens(screens))
        }
        return input.kynputRef()
    }

    private func streamStarted() {
        currentInput?.startClipboard()
    }

    private func streamStopped() {
        lock.lock()
        let old = input
        input = nil
        lock.unlock()
        old?.stop()
        // Kyber arrête lui-même la chaîne d'entrées de la session, sauf si la
        // connexion était déjà perdue : on s'en assure (manettes libérées).
        old?.shutdown()
    }

    /// Le format de l'image reçue (dernier paquet de codec, tous écrans) :
    /// celui que la Station envoie vraiment, PyroWave ou son repli.
    public var receivedCodec: VideoCodec? {
        lock.lock()
        defer { lock.unlock() }
        return receivedCodecValue
    }

    static func codec(fourcc: UInt32) -> VideoCodec? {
        switch VideoDecoder.Codec(rawValue: fourcc) {
        case .h264?: return .h264
        case .hevc?: return .hevc
        case .av1?: return .av1
        case .pyrowave?: return .pyrowave
        case nil: return nil
        }
    }

    private func second(_ s: KnSecond) {
        var second = LatencySecond()
        second.latencyMs = s.has_latency ? s.latency_ms : nil
        if s.has_chain {
            var c = ChainTimes()
            (c.capture, c.encode, c.send, c.network, c.decode, c.display) = (s.chain.0, s.chain.1, s.chain.2, s.chain.3, s.chain.4, s.chain.5)
            second.chain = c
        }
        second.displayed = Int(s.displayed)
        second.measured = Int(s.measured)
        second.rejected = Int(s.rejected)
        second.lostFrames = Int(s.lost_frames)
        second.holes = Int(s.holes)
        second.keyframeRequests = Int(s.keyframe_requests)
        second.lostPackets = Int(s.lost_packets)
        second.rttMs = s.has_rtt ? s.rtt_ms : nil
        second.bytes = Int(s.bytes)
        if s.lowered {
            second.lowered = LoweredMode(width: Int(s.lowered_width), height: Int(s.lowered_height), refresh: Int(s.lowered_refresh), mbps: Int(s.lowered_mbps))
        }
        if s.has_target {
            second.target = TargetBitrate(bitrate: s.target_bitrate, profile: s.target_profile, reason: s.target_reason)
        }
        lock.lock()
        lastSecond = second
        lock.unlock()
    }

    private func notice(_ n: KnNotice) {
        let notice: Notice
        switch Int32(n.kind) {
        case KN_NOTICE_RELAUNCHED: notice = .relaunched
        case KN_NOTICE_MODE_CHANGED: notice = .modeChanged(width: Int(n.width), height: Int(n.height), back: n.back)
        case KN_NOTICE_FALLBACK: notice = .fallback(level: Int(n.level), mbps: Int(n.bitrate_mbps))
        case KN_NOTICE_ADAPTING: notice = .adapting(width: Int(n.width), height: Int(n.height))
        case KN_NOTICE_ADAPTED: notice = .adapted(width: Int(n.width), height: Int(n.height))
        case KN_NOTICE_ADAPT_FAILED: notice = .adaptFailed(n.error.map { String(cString: $0) } ?? "")
        case KN_NOTICE_RESTORE_OFFER: notice = .restoreOffer(n.has_mode ? Mode(width: Int(n.width), height: Int(n.height), refresh: 0) : nil)
        case KN_NOTICE_STATION_RESTARTING: notice = .stationRestarting
        case KN_NOTICE_HDR_REFUSED: notice = .hdrRefused(n.error.map { String(cString: $0) } ?? "")
        case KN_NOTICE_RESOLUTION_LOWERED:
            // À part des autres avis (`onLowered`) : les `switch` des apps restent tels quels.
            let mode = n.has_mode ? LoweredMode(width: Int(n.width), height: Int(n.height), refresh: 0, mbps: Int(n.bitrate_mbps)) : nil
            let text = n.has_mode ? n.error.map { String(cString: $0) } : nil
            DispatchQueue.main.async { [self] in onLowered?(mode, text) }
            return
        case KN_NOTICE_PYROWAVE_STRAINED:
            // À part aussi (`onPyroWaveStrained`), comme `onLowered`.
            DispatchQueue.main.async { [self] in onPyroWaveStrained?() }
            return
        case KN_NOTICE_FOLLOW_OFFER, KN_NOTICE_FOLLOW_QUESTION, KN_NOTICE_FOLLOW_CLEARED, KN_NOTICE_FOLLOW_FAILED:
            let size = Mode(width: Int(n.width), height: Int(n.height), refresh: 0), text = n.error.map { String(cString: $0) } ?? ""
            let follow: FollowNotice = switch Int32(n.kind) {
            case KN_NOTICE_FOLLOW_OFFER: .offer(size, text: text)
            case KN_NOTICE_FOLLOW_QUESTION: .question(size, text: text)
            case KN_NOTICE_FOLLOW_FAILED: .failed(size, stopped: n.back, text: text)
            default: .cleared
            }
            return DispatchQueue.main.async { [self] in onFollow?(follow) }
        case KN_NOTICE_ENCODER_CEILING:
            let mbps = Int(n.bitrate_mbps)
            KyberLog.app.notice("plafond de l'encodeur de l'ordinateur : \(mbps) Mbit/s par écran")
            DispatchQueue.main.async { [self] in onEncoderCeiling?(mbps) }
            return
        default: return
        }
        DispatchQueue.main.async { [self] in onNotice?(notice) }
    }

    // MARK: - Paquets (fil réseau de Kyber)

    private func videoPipeline(for stream: UInt64, screen: Int) -> VideoPipeline? {
        lock.lock()
        if let p = videos[stream] {
            lock.unlock()
            return p
        }
        // Multi-écrans : latence, taille décodée et mesures viennent de l'écran principal.
        let primary = primaryScreen.map { $0 == screen } ?? true
        guard let pipeline = VideoPipeline() else {
            lock.unlock()
            KyberLog.video.error("rendu Metal indisponible : image ignorée")
            return nil
        }
        pipeline.renderer.vsync = vsync
        // Blanc SDR réglé pour cet écran (calibrage HDR, couche `linear`) :
        // celui de l'écran de la session ; plusieurs écrans : 203 nits (MAC-36).
        if primaryScreen == nil, let white = params?.screenLuminance?.sdrWhite, white > 0 {
            pipeline.renderer.sdrWhite = white
        }
        pipeline.renderer.paused = waits(screen)
        pipeline.renderer.offscreen = params?.offscreen == true
        if primaryScreen != nil { pipeline.renderer.label = "écran \(screen)" }
        pipeline.renderer.topMarker = topMarker
        if let upscale { pipeline.renderer.setUpscale(upscale, screen: screen) }
        if signals != nil { pipeline.renderer.setSignals(signals, top: signalsTop) }
        #if os(macOS)
        if let fading, shows(screen, fading.view) { pipeline.renderer.setFade(fading.fade) }
        #endif
        if primary {
            pipeline.renderer.latency = self
            pipeline.renderer.onStats = { [weak self] stats in self?.videoStats(stats) }
        }
        let several = primaryScreen != nil
        if several || primary {
            pipeline.onFirstFrame = { [weak self] in
                DispatchQueue.main.async {
                    if several { self?.onScreenImage?(screen) }
                    if primary { self?.onPicture?() }
                }
            }
        }
        #if os(macOS)
        pipeline.renderer.onStuck = { [weak self] in
            // Tout de suite, sur le fil de rendu : plus une image vers cet écran.
            self?.setScreenStuck(true, screen: screen)
            DispatchQueue.main.async { self?.onScreenStuck?(screen) }
        }
        #else
        pipeline.renderer.onStuck = { [weak self] in
            DispatchQueue.main.async { self?.view.surface.heal() }
        }
        #endif
        pipeline.decoder.onLostReference = { [weak self] in
            if let s = self?.live { kn_session_keyframe_lost(s) }
        }
        pipeline.decoder.onRecovered = { [weak self] in
            if let s = self?.live { kn_session_keyframe_recovered(s) }
        }
        pipeline.decoder.onPyroWaveUnavailable = { [weak self] in self?.pyrowaveUnavailable() }
        videos[stream] = pipeline
        streamScreens[stream] = screen
        if primary { shownStream = stream }
        let multi = primaryScreen != nil
        lock.unlock()
        KyberLog.video.notice("image décodée par l'app (VideoToolbox, Metal), flux \(stream)\(multi ? ", écran \(screen)" : "", privacy: .public)")
        DispatchQueue.main.async { [self] in
            guard multi else {
                view.surface.show(pipeline.renderer)
                return
            }
            // Un écran sans vue (fenêtre fermée entre-temps) : l'image n'est
            // montrée nulle part, jamais à la place d'un autre écran.
            lock.lock()
            let target = screenViews[screen] ?? (screen == primaryScreen ? view : nil)
            lock.unlock()
            if let target { target.surface.show(pipeline.renderer) } else { KyberLog.video.notice("écran \(screen) sans fenêtre : image ignorée") }
        }
        return pipeline
    }

    private func videoPacket(_ p: KnPacket) {
        switch Int32(p.kind) {
        case KN_PACKET_CLOSED:
            // Plus aucun paquet ne viendra : le pipeline peut être arrêté.
            lock.lock()
            let pipeline = videos.removeValue(forKey: p.stream)
            if let screen = streamScreens.removeValue(forKey: p.stream), !streamScreens.values.contains(screen) { upscale?.forget(screen: screen) }
            lock.unlock()
            pipeline?.stop()
        case KN_PACKET_CODEC:
            lock.lock()
            receivedCodecValue = Self.codec(fourcc: p.codec)
            lock.unlock()
            videoPipeline(for: p.stream, screen: Int(p.screen))?.decoder.setCodec(p.codec)
        case KN_PACKET_MEDIA:
            guard let data = p.data, p.len > 0, let pipeline = videoPipeline(for: p.stream, screen: Int(p.screen)) else { return }
            if let s = live { kn_session_bytes_received(s, p.len) }
            pipeline.decoder.decode(UnsafeBufferPointer(start: data, count: Int(p.len)), isConfig: p.is_config, isKey: p.is_key, pts: p.pts,
                                    resume: p.resume_bound == UInt64.max ? nil : p.resume_bound)
        case KN_PACKET_HOLE:
            // Données perdues (le cœur voit les images sautées à leurs
            // numéros) : l'image suivante n'a plus sa référence.
            if let s = live { kn_session_hole(s) }
            videoPipeline(for: p.stream, screen: Int(p.screen))?.decoder.dataLost()
        default:
            break
        }
    }

    private func videoStats(_ stats: VideoStats) {
        if stats.width > 0, stats.height > 0, let s = live {
            kn_session_decoded_size(s, UInt32(stats.width), UInt32(stats.height))
        }
        DispatchQueue.main.async { [self] in onVideoStats?(stats) }
    }

    private func audioPlayer(for stream: UInt64) -> AudioPlayer {
        lock.lock()
        defer { lock.unlock() }
        if let p = audios[stream] { return p }
        let player = AudioPlayer()
        player.volume = volume
        player.onStats = { [weak self] stats in self?.onAudioStats?(stats) }
        // Son coupé ou rendu par la session (registre des sessions, plusieurs ordinateurs).
        if let session { kn_session_attach_audio(session, player.core) }
        audios[stream] = player
        return player
    }

    private func audioPacket(_ p: KnPacket) {
        switch Int32(p.kind) {
        case KN_PACKET_CLOSED:
            lock.lock()
            let player = audios.removeValue(forKey: p.stream)
            lock.unlock()
            player?.stop()
        case KN_PACKET_MEDIA:
            guard let data = p.data, p.len > 0 else { return }
            let buffer = UnsafeBufferPointer(start: data, count: Int(p.len))
            let player = audioPlayer(for: p.stream)
            if p.is_config { player.configure(opusHead: buffer) } else { player.decode(buffer) }
        case KN_PACKET_HOLE:
            audioPlayer(for: p.stream).conceal(samples: Int(p.missing_samples))
        default:
            break
        }
    }
}

// MARK: - Latence : le rendu parle au cœur

extension SessionEngine: LatencyReporting {
    func skipped(pts: UInt64) {
        if let s = live { kn_session_frame_skipped(s, pts) }
    }

    func displayed(pts: UInt64, received: Int64, decoded: Int64, at micros: Int64) {
        if let s = live { kn_session_frame_displayed(s, pts, received, decoded, micros) }
    }

    func drain() -> LatencySecond {
        lock.lock()
        defer { lock.unlock() }
        return lastSecond.map { s in
            lastSecond = nil
            return s
        } ?? LatencySecond()
    }
}

private extension KyberDisplay {
    init(_ d: KnDisplay) {
        self.init(id: d.id, width: Int(d.width), height: Int(d.height), x: Int(d.x), y: Int(d.y))
    }
}

// MARK: - Clavier de l'appareil (docs/clavier-automatique.md)

/// Les touches du clavier de l'écran, selon le champ de l'ordinateur
/// (`rules::keyboard::Keys` du cœur).
public enum KeyboardKeys: String, Sendable {
    /// Le clavier de toujours, aussi celui qu'on ouvre à la main.
    case text
    /// Des lettres, sans rien proposer ni retenir.
    case password
    case number
    /// Entrée dit « Rechercher ».
    case search
    /// Un pavé de chiffres, avec « ABC » pour revenir aux lettres.
    case pin
}

// MARK: - Stylet : Pression / Souris (docs/link-ui.md, « Stylet »)

/// « Stylet : Pression / Souris » d'un ordinateur (`input::PenMode` du cœur) :
/// retenu par ordinateur, comme le micro, et synchronisé avec le compte (clé
/// `pen`). « Pression » envoie le vrai stylet ; « Souris », le stylet comme
/// une souris en position absolue (pointe : clic gauche, bouton : clic droit).
public enum PenMode: String, Codable, CaseIterable, Sendable {
    case pressure, mouse

    /// ⌃⌥⌘P et la tuile basculent.
    public var toggled: PenMode { self == .mouse ? .pressure : .mouse }

    /// L'avis bref du raccourci, pour ce choix qui vient d'être pris :
    /// « Stylet : souris » / « Stylet : pression » (catalogue du cœur).
    public var notice: String {
        guard let p = kn_pen_notice(rawValue) else { return "" }
        defer { kn_string_free(p) }
        return String(cString: p)
    }
}

/// La ligne « Stylet » (menu « Souris » de la barre, tuile, réglage de
/// l'ordinateur), textes du cœur dans la langue de l'app.
public struct PenView: Equatable, Sendable {
    public struct Choice: Equatable, Sendable, Hashable {
        public let mode: PenMode
        /// « Pression », « Souris ».
        public let label: String
    }

    /// La ligne a sa place dans la barre (jamais pour le réglage, toujours montré).
    public var shown = false
    public var mode: PenMode = .pressure
    /// « Stylet ».
    public var title = ""
    /// Le choix en cours : « Pression » ou « Souris » (sous-titre de la tuile).
    public var label = ""
    public var choices: [Choice] = []
    /// « Pression : le stylet arrive comme un vrai stylet, pour dessiner. Souris : … »
    public var help = ""

    public init() {}

    init?(json text: String) {
        guard let j = (try? JSONSerialization.jsonObject(with: Data(text.utf8))) as? [String: Any] else { return nil }
        shown = j["shown"] as? Bool ?? false
        mode = (j["mode"] as? String).flatMap(PenMode.init(rawValue:)) ?? .pressure
        title = j["title"] as? String ?? ""
        label = j["label"] as? String ?? ""
        choices = (j["choices"] as? [[String: Any]] ?? []).compactMap { c in
            guard let mode = (c["key"] as? String).flatMap(PenMode.init(rawValue:)), let label = c["label"] as? String else { return nil }
            return Choice(mode: mode, label: label)
        }
        help = j["help"] as? String ?? ""
    }

    /// Les textes du réglage « Stylet » des réglages de l'ordinateur
    /// (rubrique « Commandes », montré même sans stylet), `mode` coché.
    public static func settings(_ mode: PenMode) -> PenView {
        guard let p = kn_pen_texts_json(mode.rawValue) else { return PenView() }
        defer { kn_string_free(p) }
        return PenView(json: String(cString: p)) ?? PenView()
    }

    /// L'appareil a un stylet : une tablette graphique vue par l'app (Mac),
    /// un Apple Pencil qui a servi dans l'app (iPad ; iPadOS ne dit pas si
    /// un Pencil est associé). Retenu sur l'appareil, d'une session à l'autre.
    public static var deviceHasPen: Bool {
        get { UserDefaults.standard.bool(forKey: deviceHasPenKey) }
        set { UserDefaults.standard.set(newValue, forKey: deviceHasPenKey) }
    }

    private static let deviceHasPenKey = "penDeviceSeen"
}

/// « Vous êtes toujours là ? » (docs/sessions-inactives.md), textes du cœur dans
/// la langue de l'app.
public struct IdleNotice: Sendable, Equatable {
    /// Le même tant que c'est le même avis.
    public let id: UInt64
    /// Secondes avant la fin ; nil : elle attend l'enregistrement en cours.
    public let endsIn: Int?
    /// La session est à l'écran ; sinon, prévenir autrement, avec `away`.
    public let visible: Bool
    public let title: String
    /// « {ordinateur} : vous êtes toujours là ? »
    public let away: String
    public let text: String
    /// « Rester »
    public let stay: String
    /// « Il reste {time} » : l'app y met le temps qu'elle compte.
    public let left: String

    public init?(json: String) {
        guard let j = LendJSON.object(json), let id = (j["id"] as? NSNumber)?.uint64Value else { return nil }
        self.id = id
        endsIn = (j["ends_in"] as? NSNumber)?.intValue
        visible = j["visible"] as? Bool ?? true
        title = j["title"] as? String ?? ""
        away = j["away"] as? String ?? title
        text = j["text"] as? String ?? ""
        stay = j["stay"] as? String ?? ""
        left = j["left"] as? String ?? ""
    }
}

/// La session s'est fermée faute d'activité : ni une panne, ni l'hôte.
public struct IdleEnd: Sendable, Equatable {
    /// « Session fermée après 30 minutes sans activité. »
    public let text: String
    /// « Revenir », ou nil : l'ordinateur prêté a été rendu.
    public let comeBack: String?

    public init?(json: String) {
        guard let j = LendJSON.object(json), let text = j["text"] as? String else { return nil }
        self.text = text
        comeBack = j["come_back"] as? String
    }
}
