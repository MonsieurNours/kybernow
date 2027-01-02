// Ordinateurs enregistrés, réglages de connexion et Trousseau.

import Foundation
import KyberKit
import Security

enum Profile: String, Codable, CaseIterable, Identifiable {
    /// Auto (docs/profil-auto.md) : les réglages choisis par le test des
    /// conditions, gardés pour chaque ordinateur (`ConnectionSettings.autoResult`).
    case jeu, bureau, max, auto

    var id: String { rawValue }

    var label: String {
        switch self {
        case .jeu: return String(localized: "Jeu")
        case .bureau: return String(localized: "Bureau")
        case .max: return "Max"
        case .auto: return String(localized: "Auto")
        }
    }

    /// Icône du profil (Phosphor, `Icons/…` des catalogues) ; Auto : la baguette.
    var icon: String {
        switch self {
        case .jeu: return "game-controller"
        case .bureau: return "article"
        case .max: return "lightning"
        case .auto: return "sparkle"
        }
    }

    /// Phrase du profil, sous le sélecteur (accueil et réglages ; docs/link-ui.md).
    var hint: String {
        switch self {
        case .jeu: return String(localized: "La réactivité d'abord, pour jouer.")
        case .bureau: return String(localized: "Un texte net, pour travailler.")
        case .max: return String(localized: "La meilleure image que cet appareil affiche.")
        case .auto: return String(localized: "Les meilleurs réglages pour ce réseau et cet appareil.")
        }
    }

    /// Phrase d'un profil, ou de « Personnalisé » (`nil`).
    static func hint(_ profile: Profile?) -> String {
        profile?.hint ?? String(localized: "Vos propres réglages.")
    }

    /// Nom d'un profil, ou « Personnalisé » (`nil`).
    static func label(_ profile: Profile?) -> String {
        profile?.label ?? String(localized: "Personnalisé")
    }
}

enum DisplayChoice: String, Codable, CaseIterable {
    /// Écran virtuel à la taille et à la fréquence de l'écran de ce Mac.
    case match
    /// Écran virtuel à la taille de la fenêtre KyberNow (session fenêtrée).
    case window
    /// Écran virtuel au mode choisi.
    case custom
    /// Pas d'écran virtuel : les écrans de l'ordinateur tels quels.
    case physical
}

enum Transport: String, Codable, CaseIterable {
    case fast, reliable

    var label: String { self == .fast ? String(localized: "Rapide") : String(localized: "Fiable") }

    /// Aide du réglage « Transport de l'image » (docs/link-ui.md).
    static var help: String {
        String(localized: "Rapide convient au réseau local et au jeu. Fiable renvoie ce qui se perd, au prix d'un peu de délai.")
    }
}

/// Souris pendant la session.
/// Réglage « Écrans » (apps Mac, Windows et Linux, docs/multi-ecrans.md) :
/// Auto (tous les écrans en Bureau et Max, un seul en Jeu et en
/// Personnalisé), Cet écran, Tous les écrans. Le cœur décide avec les mêmes
/// règles partout ; changer ce réglage ne rend pas le profil « Personnalisé ».
enum ScreensChoice: String, Codable, CaseIterable {
    case auto, this, all

    var label: String {
        switch self {
        case .auto: return String(localized: "Auto")
        case .this: return String(localized: "Cet écran")
        case .all: return String(localized: "Tous les écrans")
        }
    }
}

/// Mode immersif (docs/link-ui.md) : tout le clavier, raccourcis du Mac
/// compris, va à l'ordinateur.
enum ImmersiveChoice: String, Codable, CaseIterable {
    case fullScreen
    case always
    case never

    var label: String {
        switch self {
        case .fullScreen: return String(localized: "En plein écran")
        case .always: return String(localized: "Toujours")
        case .never: return String(localized: "Jamais")
        }
    }
}

/// « Menu de session » (docs/link-ui.md, « Bouton flottant ») : la barre
/// au bord haut de l'image, ou un bouton flottant qui l'ouvre. Les valeurs
/// sont celles de la clé synchronisée `menu` (`MENU` du cœur). Libellés sur
/// Mac seulement (SettingsView.swift) : les autres apps Apple gardent ce
/// champ sans s'en servir.
enum SessionMenuChoice: String, Codable, CaseIterable {
    case bar
    case button
}

enum MouseChoice: String, Codable, CaseIterable {
    /// Mode jeu quand un jeu est en plein écran sur l'ordinateur.
    case auto
    /// Pointeur du Mac, positions absolues : le bureau, les vidéos.
    case desktop
    /// Déplacements bruts, pointeur du Mac caché : viser dans un jeu.
    case game

    var label: String {
        switch self {
        case .auto: return String(localized: "Auto")
        case .desktop: return String(localized: "Souris du bureau")
        case .game: return String(localized: "Souris des jeux")
        }
    }

    var hint: String {
        switch self {
        case .auto: return String(localized: "Souris des jeux dès qu'un jeu est en plein écran sur l'ordinateur et cache son pointeur ; souris du bureau le reste du temps. Les navigateurs et lecteurs vidéo en plein écran gardent la souris du bureau.")
        case .desktop: return String(localized: "Le pointeur du Mac, toujours : bureau, vidéos, jeux à la souris (stratégie, cartes).")
        case .game: return String(localized: "Déplacements bruts de la souris, sans l'accélération de macOS, pointeur caché : pour viser.")
        }
    }

    var streamMode: MouseMode {
        switch self {
        case .auto: return .auto
        case .desktop: return .desktop
        case .game: return .game
        }
    }
}

enum AudioChoice: String, Codable, CaseIterable {
    case auto, stereo, surround51, surround71, off

    var label: String {
        switch self {
        case .auto: return String(localized: "Auto")
        case .stereo: return String(localized: "Stéréo")
        case .surround51: return "5.1"
        case .surround71: return "7.1"
        case .off: return String(localized: "Sur l'ordinateur")
        }
    }

    var hint: String {
        switch self {
        case .auto: return String(localized: "Auto : stéréo, quelle que soit la sortie de ce Mac.")
        case .stereo: return String(localized: "Deux canaux : idéal au casque ou sur les haut-parleurs du Mac.")
        case .surround51: return String(localized: "Six canaux. Il faut une sortie 5.1 sur ce Mac (ampli HDMI, barre de son).")
        case .surround71: return String(localized: "Huit canaux. Il faut une sortie 7.1 sur ce Mac.")
        case .off: return String(localized: "Le son reste sur l'ordinateur.")
        }
    }

    var channels: Int {
        switch self {
        case .auto: return AudioOutput.channels()
        case .stereo: return 2
        case .surround51: return 6
        case .surround71: return 8
        case .off: return 0
        }
    }
}

/// L'ancien réglage de la manette, encore écrit pour les apps d'avant la 0.90 ; le choix
/// est `PadView` (Cristal/ManetteRegles.swift). Manette vue par l'ordinateur (`gamepad_force_xbox360` de la session, qui
/// prime sur le réglage de la console ; celui-ci ne reste qu'un défaut pour
/// les autres clients).
enum GamepadChoice: String, Codable, CaseIterable {
    /// Toujours une manette Xbox 360 : celle que tous les jeux reconnaissent.
    case xbox360
    /// Le modèle réel : une manette Sony devient une DualShock 4 (pavé
    /// tactile, barre lumineuse, pour les jeux qui s'en servent).
    case faithful

    var label: String {
        switch self {
        case .xbox360: return "Xbox 360"
        case .faithful: return String(localized: "Fidèle")
        }
    }

    var hint: String {
        switch self {
        case .xbox360: return String(localized: "Toutes les manettes, PlayStation comprises, deviennent des manettes Xbox 360 sur l'ordinateur : celles que tous les jeux reconnaissent.")
        case .faithful: return String(localized: "Une manette Sony reste une DualShock 4 sur l'ordinateur (pavé tactile, barre lumineuse pour les jeux qui s'en servent) ; les autres restent des Xbox 360. Certains jeux anciens ne la voient pas.")
        }
    }
}

/// Manette à l'écran (iPhone, iPad, Android ; docs/link-ui.md) : ses deux
/// dispositions fixes. Les libellés sont dans l'app qui l'affiche.
enum ScreenPadLayout: String, Codable, CaseIterable {
    /// Une manette Xbox entière.
    case full
    /// Le stick gauche, la croix, A, B, X, Y et Menu.
    case simple
}

enum ScreenPadSize: String, Codable, CaseIterable {
    case small, medium, large
}

/// Retour haptique de la manette à l'écran.
enum ScreenPadHaptics: String, Codable, CaseIterable {
    case off, light, medium, strong
}

/// Réglages de connexion d'un ordinateur. Un profil remplit l'image et le
/// réseau ; toucher à l'un de ces réglages rend le profil « Personnalisé ».
struct ConnectionSettings: Codable, Hashable {
    /// `nil` : Personnalisé.
    var profile: Profile? = .jeu
    var display: DisplayChoice = .match
    var customWidth = 2560
    var customHeight = 1440
    var customRefresh = 60
    var codec: VideoCodec = .hevc
    var yuv444 = false
    var bitrateMbps = 60
    var transport: Transport = .fast
    var autoReconnect = true
    /// Connexion directe hors de chez soi : éteinte au départ, elle montre l'adresse IP.
    var direct = false
    var commandAsControl = true
    /// Mode immersif : En plein écran, Toujours, Jamais.
    var immersive: ImmersiveChoice = .fullScreen
    /// Menu de session (Mac) : barre en haut ou bouton flottant.
    var menu: SessionMenuChoice = .bar
    var audio: AudioChoice = .auto
    /// Synchro verticale : sans elle, chaque image s'affiche dès qu'elle est
    /// décodée, quitte à couper l'écran en deux (déchirure).
    var vsync = true
    /// « Comme cet écran » ramené à la 4K au plus (écrans 5K, 6K).
    var limit4K = false
    /// Écrans de la session (Mac) : Auto, Cet écran, Tous les écrans.
    var screens: ScreensChoice = .auto
    /// Souris : Auto (jeu en plein écran), Bureau ou Jeu.
    var mouse: MouseChoice = .auto
    /// Presse-papiers partagé avec l'ordinateur (texte).
    var clipboard = true
    /// « Définition de la caméra » (docs/webcam.md) : 1080p, sinon 720p.
    /// Hors profil (comme le HDR) : la changer ne fait pas « Personnalisé ».
    var camera1080 = false
    /// Garder la dernière image de la session sur ce Mac (fond de l'accueil).
    var keepLastImage = true
    /// Manette vue par l'ordinateur : Xbox 360 (compatible) ou fidèle.
    /// « Manette vue par les jeux » (docs/dualsense.md).
    var padView = PadView.auto {
        didSet {
            let former: GamepadChoice = padView.formerXbox ? .xbox360 : .faithful
            if gamepad != former { gamepad = former }
        }
    }
    /// L'ancienne clé, qui suit la nouvelle : une app d'avant la lit encore. Changée
    /// ici par un écran pas encore refait, c'est un vrai choix.
    var gamepad: GamepadChoice = .xbox360 {
        didSet { if padView.formerXbox != (gamepad == .xbox360) { padView = gamepad == .xbox360 ? .xbox : .asis } }
    }
    /// Manette à l'écran (iPhone, iPad) : affichée (bouton de la barre de
    /// session), sa disposition, sa taille, son opacité (0,2 à 1) et son
    /// retour haptique. Les autres apps lisent et gardent ces champs sans
    /// s'en servir.
    var screenPad = false
    var screenPadLayout: ScreenPadLayout = .full
    var screenPadSize: ScreenPadSize = .medium
    var screenPadOpacity = 0.6
    var screenPadHaptics: ScreenPadHaptics = .medium
    /// HDR (docs/hdr.md) : le choix de cet ordinateur, allumé la première
    /// fois (le HDR est automatique), gardé ensuite. À part du profil : le
    /// changer ne fait pas passer en « Personnalisé ». Le cœur ne le demande
    /// que sur un écran HDR, à une Station qui le propose (`hdrState`).
    var hdr = true
    /// « Micro » (docs/micro.md) : le micro de cet appareil envoyé à cet
    /// ordinateur pendant la session ; coupé la première fois, gardé ensuite
    /// (puce de la barre, tuile, rubrique Son). À part du profil. L'Apple TV
    /// le lit et le garde sans s'en servir.
    var microphone = false
    /// « Stylet : Pression / Souris » (docs/link-ui.md, « Stylet ») : le
    /// stylet de cet appareil (tablette graphique, Apple Pencil) part en vrai
    /// stylet ou en souris ; Pression par défaut, gardé pour cet ordinateur
    /// (ligne du menu « Souris », tuile, ⌃⌥⌘P, rubrique Commandes) et
    /// synchronisé (clé `pen`). À part du profil. L'Apple TV le lit et le
    /// garde sans s'en servir.
    var pen: PenMode = .pressure
    /// « Débit adaptatif » (docs/profil-auto.md) : allumé par défaut, gardé
    /// pour cet ordinateur ; le débit baisse quand le réseau sature, puis
    /// remonte. À part du profil : le changer ne fait pas passer en « Personnalisé ».
    var adaptive = true
    /// « Agrandir l'image à la taille de l'écran » (docs/agrandissement.md) : ce
    /// que la personne a choisi ; nil tant qu'elle n'a rien touché, la valeur
    /// d'office suit alors le profil (`upscales`, éteint en Jeu).
    var upscale: Bool? {
        // D'où qu'on l'allume, session ouverte ou non : une coupure retenue s'efface.
        didSet { if upscale == true, oldValue != true { UpscaleRule.forget(upscaleProfile) } }
    }
    private var upscaleProfile: String { (profile ?? profileBase)?.rawValue ?? "" }
    #if os(macOS)
    /// Éteint d'office dans tous les profils, le temps de l'essai de l'auteur
    /// (docs/agrandissement.md, « Sur Mac, pour l'instant »).
    var upscales: Bool { upscale ?? false }
    /// Pourquoi il est éteint sans choix de la personne (batterie, coupure retenue) : jamais ici, il l'est d'office.
    var upscaleHeld: (help: String, cut: Bool)? { nil }
    #else
    var upscales: Bool { UpscaleRule.on(choice: upscale, profile: profile?.rawValue, base: profileBase?.rawValue) }
    var upscaleHeld: (help: String, cut: Bool)? { UpscaleRule.held(choice: upscale, profile: profile?.rawValue, base: profileBase?.rawValue) }
    #endif
    /// Sa netteté, de 0 à 100.
    var sharpness = UpscaleSettings.defaultSharpness
    var upscaleSettings: UpscaleSettings? { upscales ? UpscaleSettings(sharpness: Float(sharpness) / 100, profile: upscaleProfile, chosen: upscale == true) : nil }
    /// Le résultat du test du profil Auto pour cet ordinateur (`AutoResult` du
    /// cœur en JSON), gardé à « Appliquer » ; nil : jamais testé.
    var autoResult: String?
    /// Plafond de l'encodeur de cet ordinateur, en Mbit/s par écran
    /// (docs/profil-auto.md, « L'encodeur de l'ordinateur ») : trouvé par le
    /// test Auto ou par une session qui a dû redescendre ; la session ne
    /// demande jamais plus. À part du profil ; nil : aucun connu.
    var encoderMax: Int?
    /// PyroWave choisi à la main : son débit suit l'écran (définition,
    /// fréquence, 4:4:4) tant qu'on n'a pas bougé le curseur du débit
    /// (`PyroWaveRules.mbps`, le cœur) ; le curseur le fige.
    var pyrowaveRateFollows = false
    /// Le profil dont on est parti en réglant à la main (« Personnalisé, à
    /// partir de Jeu ») ; nil : profil suivi, ou réglé avant la 0.90.
    var profileBase: Profile?

    /// Le résultat gardé du test du profil Auto, lu.
    var auto: AutoTestResult? { autoResult.flatMap(AutoTestResult.init(json:)) }

    /// Le profil prend PyroWave par câble (`Profile::takes_pyrowave` du
    /// cœur) : Max, et Auto quand son test l'a choisi ; Jeu et Bureau restent en HEVC.
    var takesPyroWave: Bool { profile == .max || (profile == .auto && codec == .pyrowave) }

    /// Les bornes du débit réglé à la main dans ce format, sur cet appareil
    /// (le cœur, `rules::limits` : de 5 à 500 Mbit/s, jusqu'à 2 500 en PyroWave).
    static func bitrateRange(_ codec: VideoCodec) -> ClosedRange<Int> {
        CoreValues.current.manualMin...CoreValues.current.manualMax(codec)
    }

    /// Le pas du débit réglé à la main (Mbit/s).
    static var bitrateStep: Int { CoreValues.current.manualStep }

    /// Applique un profil, tel que le cœur le fait pour ce que l'appareil
    /// décode en matériel (`StreamSettings::for_profile`) : sans HEVC, du
    /// H.264 ; sans 4:4:4 matériel, du 4:2:0 avec un peu plus de débit.
    mutating func apply(_ profile: Profile) {
        // Auto : les réglages du test gardé ; sans test, rien ne change (l'app
        // ouvre alors le panneau du test, `AutoProfile.choose`).
        if profile == .auto {
            if let r = auto { apply(auto: r) }
            return
        }
        self.profile = profile
        profileBase = nil
        let values = CoreValues.current
        let p: CoreValues.ProfileValues
        switch profile {
        case .jeu: p = values.jeu
        case .bureau: p = values.bureau
        case .max, .auto: p = values.max
        }
        codec = p.codec
        yuv444 = p.yuv444
        bitrateMbps = p.mbps
        transport = p.reliable ? .reliable : .fast
    }

    /// Auto avec ce résultat du test : le profil, ses réglages
    /// (`AutoResult::settings` du cœur : format, 4:4:4, débit, transport), le
    /// débit adaptatif allumé, et la définition et la fréquence choisies
    /// (« Comme cet écran » quand le test a gardé celles de l'écran, sinon
    /// une définition sur mesure). Le résultat est gardé pour cet ordinateur.
    mutating func apply(auto r: AutoTestResult) {
        // Un nouveau résultat seulement : le plafond trouvé par une session
        // après le test est plus récent que le résultat gardé.
        if r.json != autoResult { encoderMax = r.nextEncoderMax(previous: encoderMax) }
        autoResult = r.json
        profile = .auto
        profileBase = nil
        let s = r.settings(wired: NetworkLink.shared.wired)
        codec = s?.codec ?? r.codec
        yuv444 = s?.yuv444 ?? r.yuv444
        bitrateMbps = CoreValues.clampManual(s?.mbps ?? r.mbps, codec: codec)
        transport = (s?.reliable ?? r.reliable) ? .reliable : .fast
        adaptive = true
        if r.matchesDisplay {
            if display == .custom { display = .match }
        } else {
            display = .custom
            (customWidth, customHeight, customRefresh) = (r.width, r.height, r.refresh)
        }
    }

    /// Le 4:4:4 n'est proposé que si ce Mac le décode en matériel. En AV1,
    /// les décodeurs Apple ne lisent que le profil Main (4:2:0) : un flux
    /// 4:4:4 (profil High) ne s'ouvrirait pas, toutes les images seraient perdues.
    static func decodes444(_ codec: VideoCodec) -> Bool {
        switch codec {
        case .hevc: return DecoderCapabilities.current.hevc444
        // PyroWave : 4:4:4 presque sans coût, décodé par le GPU (docs/pyrowave.md).
        case .pyrowave: return DecoderCapabilities.current.pyrowave
        case .av1, .h264: return false
        }
    }

    /// Débit de la session pour `w` × `h` à `hz` (le cœur,
    /// `StreamSettings::bitrate`) : un profil suit le nombre de pixels par
    /// seconde (moins que proportionnellement : l'encodeur profite des
    /// détails plus fins), un débit réglé à la main reste tel quel.
    func bitrate(width w: Int, height h: Int, refresh hz: Int) -> Int {
        guard profile != nil, w > 0, h > 0, hz > 0 else { return bitrateMbps }
        return CoreBitrate.session(engineSettings(), width: w, height: h, refresh: hz)
    }

    /// Le même débit pour plusieurs écrans dont les pixels par seconde font
    /// ensemble `pixelRate` (multi-écrans).
    func bitrate(pixelRate: Double) -> Int {
        guard profile != nil, pixelRate > 0 else { return bitrateMbps }
        return CoreBitrate.session(engineSettings(), pixelRate: pixelRate)
    }

    /// Les réglages de l'image pour le cœur (`settings` de `kn_session_start`) :
    /// AV1 seulement si l'appareil le décode ; `codecOverride` (« Passer en
    /// HEVC ») : ce format pour cette session seulement, sans profil, au débit
    /// de HEVC au plus. `wired` : l'appareil est relié par câble, pour Auto et
    /// PyroWave (docs/pyrowave-client-apple.md).
    func engineSettings(codecOverride: VideoCodec? = nil) -> SessionEngine.Settings {
        let caps = DecoderCapabilities.current
        var codec = codecOverride ?? self.codec
        if codec == .av1, !caps.av1 { codec = caps.hevc ? .hevc : .h264 }
        return SessionEngine.Settings(
            profile: codecOverride == nil ? profile?.rawValue : nil,
            codec: codec,
            yuv444: yuv444 && Self.decodes444(codec),
            mbps: codecOverride == nil ? bitrateMbps : CoreValues.mbpsAfterPyroWave(bitrateMbps),
            reliable: transport == .reliable,
            hdr: hdr,
            wired: NetworkLink.shared.wired,
            adaptive: adaptive,
            encoderMax: encoderMax
        )
    }

    var profileLabel: String { Profile.label(profile) }

    /// La puce « HDR » de cet ordinateur sur un écran HDR ou non : cachée,
    /// active, ou inactive avec sa raison (le format choisi compte : H.264 n'a pas de HDR).
    func hdrState(_ info: HostInfo?, screenHDR: Bool) -> HDRState {
        HDRSupport.state(offer: info?.hdr, profile: profile?.rawValue, codec: codec, screenHDR: screenHDR)
    }

    /// Le HDR sera demandé : « Texte net (4:4:4) » inactif, le profil Bureau
    /// en 4:2:0 (le HDR n'existe qu'en 4:2:0 ; le cœur l'impose aussi).
    func hdrOn(_ info: HostInfo?, screenHDR: Bool) -> Bool {
        hdrState(info, screenHDR: screenHDR).on(hdr)
    }

    /// Profil dit à la console (activité, fil des événements) : toujours le
    /// libellé français, quelle que soit la langue de l'interface.
    var consoleProfile: String {
        switch profile {
        case .jeu?: return "Jeu"
        case .bureau?: return "Bureau"
        case .max?: return "Max"
        case .auto?: return "Auto"
        case nil: return "Personnalisé"
        }
    }

}

extension ConnectionSettings {
    // Lecture tolérante : un réglage ajouté par une version récente garde
    // sa valeur par défaut au lieu de faire perdre les ordinateurs enregistrés.
    private enum Keys: String, CodingKey {
        case profile, display, customWidth, customHeight, customRefresh, codec, yuv444, bitrateMbps, transport
        case autoReconnect, direct, commandAsControl, immersive, menu, audio, vsync, limit4K, screens, mouse, clipboard, keepLastImage, gamepad, padView
        case screenPad, screenPadLayout, screenPadSize, screenPadOpacity, screenPadHaptics, hdr
        case adaptive, autoResult, encoderMax, pyrowaveRateFollows, microphone, camera1080, pen, profileBase, upscale, sharpness
    }

    init(from decoder: Decoder) throws {
        self.init()
        let c = try decoder.container(keyedBy: Keys.self)
        profile = try? c.decodeIfPresent(Profile.self, forKey: .profile)
        profileBase = try? c.decodeIfPresent(Profile.self, forKey: .profileBase)
        display = (try? c.decodeIfPresent(DisplayChoice.self, forKey: .display)) ?? display
        customWidth = (try? c.decodeIfPresent(Int.self, forKey: .customWidth)) ?? customWidth
        customHeight = (try? c.decodeIfPresent(Int.self, forKey: .customHeight)) ?? customHeight
        customRefresh = (try? c.decodeIfPresent(Int.self, forKey: .customRefresh)) ?? customRefresh
        codec = (try? c.decodeIfPresent(VideoCodec.self, forKey: .codec)) ?? codec
        yuv444 = (try? c.decodeIfPresent(Bool.self, forKey: .yuv444)) ?? yuv444
        bitrateMbps = (try? c.decodeIfPresent(Int.self, forKey: .bitrateMbps)) ?? bitrateMbps
        transport = (try? c.decodeIfPresent(Transport.self, forKey: .transport)) ?? transport
        autoReconnect = (try? c.decodeIfPresent(Bool.self, forKey: .autoReconnect)) ?? autoReconnect
        direct = (try? c.decodeIfPresent(Bool.self, forKey: .direct)) ?? direct
        commandAsControl = (try? c.decodeIfPresent(Bool.self, forKey: .commandAsControl)) ?? commandAsControl
        immersive = (try? c.decodeIfPresent(ImmersiveChoice.self, forKey: .immersive)) ?? immersive
        menu = (try? c.decodeIfPresent(SessionMenuChoice.self, forKey: .menu)) ?? menu
        audio = (try? c.decodeIfPresent(AudioChoice.self, forKey: .audio)) ?? audio
        vsync = (try? c.decodeIfPresent(Bool.self, forKey: .vsync)) ?? vsync
        limit4K = (try? c.decodeIfPresent(Bool.self, forKey: .limit4K)) ?? limit4K
        screens = (try? c.decodeIfPresent(ScreensChoice.self, forKey: .screens)) ?? screens
        mouse = (try? c.decodeIfPresent(MouseChoice.self, forKey: .mouse)) ?? mouse
        clipboard = (try? c.decodeIfPresent(Bool.self, forKey: .clipboard)) ?? clipboard
        keepLastImage = (try? c.decodeIfPresent(Bool.self, forKey: .keepLastImage)) ?? keepLastImage
        let former = (try? c.decodeIfPresent(GamepadChoice.self, forKey: .gamepad)) ?? .xbox360
        padView = .kept(try? c.decodeIfPresent(String.self, forKey: .padView), formerXbox: former == .xbox360)
        gamepad = padView.formerXbox ? .xbox360 : .faithful
        screenPad = (try? c.decodeIfPresent(Bool.self, forKey: .screenPad)) ?? screenPad
        screenPadLayout = (try? c.decodeIfPresent(ScreenPadLayout.self, forKey: .screenPadLayout)) ?? screenPadLayout
        screenPadSize = (try? c.decodeIfPresent(ScreenPadSize.self, forKey: .screenPadSize)) ?? screenPadSize
        screenPadOpacity = (try? c.decodeIfPresent(Double.self, forKey: .screenPadOpacity)).map { min(1, max(0.2, $0)) } ?? screenPadOpacity
        screenPadHaptics = (try? c.decodeIfPresent(ScreenPadHaptics.self, forKey: .screenPadHaptics)) ?? screenPadHaptics
        hdr = (try? c.decodeIfPresent(Bool.self, forKey: .hdr)) ?? hdr
        adaptive = (try? c.decodeIfPresent(Bool.self, forKey: .adaptive)) ?? adaptive
        microphone = (try? c.decodeIfPresent(Bool.self, forKey: .microphone)) ?? microphone
        pen = (try? c.decodeIfPresent(PenMode.self, forKey: .pen)) ?? pen
        upscale = try? c.decodeIfPresent(Bool.self, forKey: .upscale)
        sharpness = (try? c.decodeIfPresent(Int.self, forKey: .sharpness)).map { min(100, max(0, $0)) } ?? sharpness
        autoResult = try? c.decodeIfPresent(String.self, forKey: .autoResult)
        encoderMax = (try? c.decodeIfPresent(Int.self, forKey: .encoderMax)).flatMap { $0 > 0 ? $0 : nil }
        pyrowaveRateFollows = (try? c.decodeIfPresent(Bool.self, forKey: .pyrowaveRateFollows)) ?? pyrowaveRateFollows
        camera1080 = (try? c.decodeIfPresent(Bool.self, forKey: .camera1080)) ?? camera1080
        // Auto sans test lisible (résultat perdu) : Personnalisé, réglages gardés.
        if profile == .auto, auto == nil { profile = nil }
    }
}

struct Host: Codable, Identifiable, Hashable {
    var id = UUID()
    var name: String
    var address: String
    var consolePort: UInt16
    var username: String
    /// Port du flux Kyber, appris auprès de la console.
    var streamPort: UInt16?
    /// Empreinte du certificat de la console, retenue au premier contact.
    var consoleFingerprint: String?
    var settings = ConnectionSettings()
    /// Début de la dernière session (l'ordre de l'accueil, « jamais ouvert »).
    var lastSession: Date?
    /// Dernière session d'au moins 3 s (rubrique Statistiques) : latence
    /// médiane et 95e centile en millisecondes, durée.
    var lastLatencyMs: Double?
    var lastLatencyP95Ms: Double?
    var lastDuration: TimeInterval?
    /// Ce qu'elle a transmis : définition, fréquence, format, débit en Mbit/s.
    var lastWidth: Int?
    var lastHeight: Int?
    var lastRefresh: Int?
    var lastCodec: VideoCodec?
    var lastMbps: Int?
    /// Nombre d'écrans de la dernière session (absent : un).
    var lastScreens: Int?
    /// Un écran au moins de la dernière session était en HDR (absent : non).
    var lastHDR: Bool?
    /// L'ordinateur a proposé la caméra à la dernière session (docs/webcam.md) :
    /// « Définition de la caméra » apparaît dans ses réglages.
    var cameraOffered: Bool?
    /// Par où elle est passée : sur le réseau ou par le relais (ligne « Chemin » de
    /// la « Dernière session » ; absent : une session d'avant le relais).
    var lastRoute: RouteInfo.Transport?
    /// Ajouté par code à six chiffres : un compte propre à cet appareil,
    /// créé par Admin à l'accord.
    var pairedByCode: Bool?
    /// Cartes réseau de l'ordinateur, pour le réveiller par le réseau :
    /// apprises d'Admin à chaque info (gardées si la nouvelle liste est vide).
    var wake: [WakeTarget]?
    /// Le relais de l'ordinateur (`relay` de `info`, docs/relais.md) : appris
    /// d'Admin à chaque info, suivi tel qu'il le dit ; hors de chez soi, la
    /// session et la présence passent par lui (« Hors de chez vous »).
    var relay: RelayInfo?
    /// Le système de l'ordinateur (`os` de `info`, « macOS 26.1 ») : appris
    /// d'Admin à chaque info. Face à une Station Mac, ⌘ part comme ⌘ et les
    /// touches proposées sont celles du Mac (docs/link-ui.md).
    var os: String?
    /// L'ordinateur ne crée pas les manettes de l'appareil (`gamepads` de
    /// `info`, Station Mac sans le droit d'Apple) : appris à chaque info.
    var gamepadsUnavailable: Bool?
    /// Un ordinateur d'un compte KyberNow (docs/comptes.md), pas appairé sur
    /// cet appareil : le compte qui le donne et sa Station chez le relais.
    /// Ni mot de passe ni iCloud : le compte ouvre la console et la session
    /// (Accounts.swift) ; il quitte l'accueil avec le compte.
    var account: AccountLink?
    /// La teinte du cristal de cet ordinateur sur cet appareil (0.90) :
    /// `spectre` ou `glacier` ; nil : Spectre. Un nom inconnu n'est pas perdu.
    var tint: String?

    /// Une Station Mac (règle du cœur, `keymap::station_is_mac`).
    var isMac: Bool { Keymap.stationIsMac(os) }
    /// « ⌘ envoyée comme Ctrl » tel qu'il s'applique : jamais face à un Mac ;
    /// le réglage gardé pour les PC ne change pas.
    var commandAsControl: Bool { Keymap.commandAsControl(settings.commandAsControl, os: os) }
    /// « Manettes indisponibles sur cet ordinateur » (docs/link-ui.md).
    var gamepadsAvailable: Bool { gamepadsUnavailable != true }

    /// La route de l'ordinateur par son relais : celle de sa Station, avec
    /// l'empreinte d'Admin retenue ; nil sans relais, ou sans empreinte (jamais
    /// de premier contact par le relais).
    var relayRoute: RelayRoute? {
        relay.flatMap { Relay.route(for: $0, adminFingerprint: consoleFingerprint) }
    }

    /// La route que prend la session quand le réseau de l'ordinateur ne répond
    /// pas. C'est le relais (et son Admin) qui dit si l'accès hors de chez soi est
    /// coupé, par un refus typé (code 32 : « {nom} n'est pas joignable hors de chez
    /// vous (accès coupé dans Admin). ») : jamais déduit ici de ce que `info` disait.
    var sessionRelay: RelayRoute? { relayRoute }

    init(name: String, address: String, consolePort: UInt16, username: String) {
        self.name = name
        self.address = address
        self.consolePort = consolePort
        self.username = username
    }

    /// Fin d'une session commencée à `start` (l'image arrivée) : une session
    /// de moins de 3 s ne remplace pas la précédente dans les Statistiques.
    mutating func recordSession(start: Date, latency: (median: Double, p95: Double)?, width: Int, height: Int, refresh: Int, codec: VideoCodec, mbps: Int, screens: Int = 1, route: RouteInfo.Transport? = nil, hdr: Bool = false) {
        let duration = Date().timeIntervalSince(start)
        guard duration >= 3 else { return }
        lastSession = start
        lastDuration = duration
        lastLatencyMs = latency?.median
        lastLatencyP95Ms = latency?.p95
        lastWidth = width > 0 ? width : nil
        lastHeight = height > 0 ? height : nil
        lastRefresh = refresh > 0 ? refresh : nil
        lastCodec = codec
        lastMbps = mbps > 0 ? mbps : nil
        lastScreens = screens > 1 ? screens : nil
        lastRoute = route
        lastHDR = hdr ? true : nil
    }

    // Lecture tolérante : les ordinateurs enregistrés par les versions
    // précédentes n'avaient qu'un profil, ni le détail de la dernière session.
    private enum CodingKeys: String, CodingKey {
        case id, name, address, consolePort, username, streamPort, consoleFingerprint, settings, lastSession, lastLatencyMs, lastLatencyP95Ms, lastDuration, profile
        case lastWidth, lastHeight, lastRefresh, lastCodec, lastMbps, lastScreens, lastRoute, lastHDR, pairedByCode, wake, relay, cameraOffered
        case os, gamepadsUnavailable, account, tint
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(UUID.self, forKey: .id)
        name = try c.decode(String.self, forKey: .name)
        address = try c.decode(String.self, forKey: .address)
        consolePort = try c.decode(UInt16.self, forKey: .consolePort)
        username = try c.decode(String.self, forKey: .username)
        streamPort = try c.decodeIfPresent(UInt16.self, forKey: .streamPort)
        consoleFingerprint = try c.decodeIfPresent(String.self, forKey: .consoleFingerprint)
        lastSession = try c.decodeIfPresent(Date.self, forKey: .lastSession)
        lastLatencyMs = try c.decodeIfPresent(Double.self, forKey: .lastLatencyMs)
        lastLatencyP95Ms = try c.decodeIfPresent(Double.self, forKey: .lastLatencyP95Ms)
        lastDuration = try c.decodeIfPresent(TimeInterval.self, forKey: .lastDuration)
        lastWidth = try? c.decodeIfPresent(Int.self, forKey: .lastWidth)
        lastHeight = try? c.decodeIfPresent(Int.self, forKey: .lastHeight)
        lastRefresh = try? c.decodeIfPresent(Int.self, forKey: .lastRefresh)
        lastCodec = try? c.decodeIfPresent(VideoCodec.self, forKey: .lastCodec)
        lastMbps = try? c.decodeIfPresent(Int.self, forKey: .lastMbps)
        lastScreens = try? c.decodeIfPresent(Int.self, forKey: .lastScreens)
        lastRoute = try? c.decodeIfPresent(RouteInfo.Transport.self, forKey: .lastRoute)
        lastHDR = try? c.decodeIfPresent(Bool.self, forKey: .lastHDR)
        cameraOffered = try? c.decodeIfPresent(Bool.self, forKey: .cameraOffered)
        pairedByCode = try? c.decodeIfPresent(Bool.self, forKey: .pairedByCode)
        wake = try? c.decodeIfPresent([WakeTarget].self, forKey: .wake)
        relay = try? c.decodeIfPresent(RelayInfo.self, forKey: .relay)
        os = try? c.decodeIfPresent(String.self, forKey: .os)
        gamepadsUnavailable = try? c.decodeIfPresent(Bool.self, forKey: .gamepadsUnavailable)
        account = try? c.decodeIfPresent(AccountLink.self, forKey: .account)
        tint = try? c.decodeIfPresent(String.self, forKey: .tint)
        if let s = try c.decodeIfPresent(ConnectionSettings.self, forKey: .settings) {
            settings = s
        } else if let p = try c.decodeIfPresent(Profile.self, forKey: .profile) {
            settings.apply(p)
        }
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(id, forKey: .id)
        try c.encode(name, forKey: .name)
        try c.encode(address, forKey: .address)
        try c.encode(consolePort, forKey: .consolePort)
        try c.encode(username, forKey: .username)
        try c.encodeIfPresent(streamPort, forKey: .streamPort)
        try c.encodeIfPresent(consoleFingerprint, forKey: .consoleFingerprint)
        try c.encode(settings, forKey: .settings)
        try c.encodeIfPresent(lastSession, forKey: .lastSession)
        try c.encodeIfPresent(lastLatencyMs, forKey: .lastLatencyMs)
        try c.encodeIfPresent(lastLatencyP95Ms, forKey: .lastLatencyP95Ms)
        try c.encodeIfPresent(lastDuration, forKey: .lastDuration)
        try c.encodeIfPresent(lastWidth, forKey: .lastWidth)
        try c.encodeIfPresent(lastHeight, forKey: .lastHeight)
        try c.encodeIfPresent(lastRefresh, forKey: .lastRefresh)
        try c.encodeIfPresent(lastCodec, forKey: .lastCodec)
        try c.encodeIfPresent(lastMbps, forKey: .lastMbps)
        try c.encodeIfPresent(lastScreens, forKey: .lastScreens)
        try c.encodeIfPresent(lastRoute, forKey: .lastRoute)
        try c.encodeIfPresent(lastHDR, forKey: .lastHDR)
        try c.encodeIfPresent(cameraOffered, forKey: .cameraOffered)
        try c.encodeIfPresent(pairedByCode, forKey: .pairedByCode)
        try c.encodeIfPresent(wake, forKey: .wake)
        try c.encodeIfPresent(relay, forKey: .relay)
        try c.encodeIfPresent(os, forKey: .os)
        try c.encodeIfPresent(gamepadsUnavailable, forKey: .gamepadsUnavailable)
        try c.encodeIfPresent(account, forKey: .account)
        try c.encodeIfPresent(tint, forKey: .tint)
    }
}

/// Ce qui empêche d'entrer dans un ordinateur qui répond pourtant.
enum HostProblem: Equatable {
    /// Admin refuse le compte (mot de passe changé ou compte retiré).
    case passwordRefused
    /// Le certificat d'Admin n'est plus celui retenu (Station réinstallée).
    case certificateChanged
    // Hors de chez soi, l'accueil ne dit que l'état (« Hors de chez vous », « Hors
    // ligne ») : les refus du relais (accès coupé dans Admin, ordinateur éteint ou
    // en veille) se disent à l'ouverture de l'ordinateur, à la place de la
    // connexion, avec son nom (`SessionEngine.Params.computerName`).
}

/// État d'un ordinateur vu depuis cet appareil, rafraîchi en continu.
struct HostStatus: Equatable {
    var online: Bool
    var info: HostInfo?
    var problem: HostProblem? = nil
    /// Joignable seulement par le relais (hors de chez soi) : l'accueil dit
    /// « Hors de chez vous » à la place de « En ligne » (`online` est alors vrai :
    /// on peut se connecter, par le relais).
    var away = false
}

/// Par où une console parle à un ordinateur.
enum ConsoleRoute {
    /// Par le relais si l'ordinateur n'est joignable que par lui (`HostStatus.away`), sinon sur le réseau.
    case auto
    /// Sur le réseau seulement (le sondage de l'accueil).
    case direct
    /// Par le relais (la session passe par lui).
    case relay
}

@MainActor
final class HostStore: ObservableObject {
    @Published private(set) var hosts: [Host] = []
    @Published private(set) var status: [UUID: HostStatus] = [:]
    /// Redémarrage ou mise à jour de la Station en cours, par ordinateur
    /// (rubrique « Station », LinkUI.swift).
    @Published var stationTasks: [UUID: StationTask] = [:]
    /// Ordinateurs dont la session passe par le relais (la session le dit avec son
    /// chemin, `setSessionViaRelay`) : ni redémarrage ni mise à jour de la Station
    /// depuis l'app, Admin les refuse par le relais (`viaRelay`).
    @Published var relaySessions: Set<UUID> = []
    /// Un appareil est en session : « Redémarrer quand même » à confirmer.
    @Published var stationConfirm: StationConfirm?
    /// Mise à jour des Stations proposée par l'app (LinkUI.swift) : « Plus
    /// tard » et la dernière vérification, par ordinateur, gardés dans les
    /// préférences de l'app (`stationOffers`).
    @Published var stationMemory: [UUID: StationOffer.Memory] = [:]
    /// Leur annonce lue « Hors de chez vous », gardée de même.
    @Published var stationAway: [UUID: StationAway] = [:]
    /// Ce que cet appareil peut y faire, lu par le relais.
    @Published var awayRights: [UUID: ComputerRights] = [:]
    /// Un ami parti sans rendre l'ordinateur, et depuis quand.
    var lendGone: [UUID: Date] = [:]
    /// L'ordinateur est de nouveau à l'hôte.
    var onLendBack: ((UUID) -> Void)?
    /// Chaque vue du prêt reçue, d'où qu'elle vienne.
    var onLendView: ((UUID, LendView?) -> Void)?
    /// Mises à jour lancées depuis le bandeau de l'accueil : le bandeau en
    /// montre la suite (pendant, en place, échec).
    @Published var stationBannerFollow: Set<UUID> = []
    /// L'avis après une mise à jour de l'app (« {nom} a aussi une mise à jour »).
    @Published var stationNotice: StationNotice?
    /// Une session de cet appareil est ouverte (l'app le dit) : ni bandeau, ni
    /// vérification, ni avis ; l'avis attend le retour à l'accueil.
    @Published var sessionOpen = false {
        didSet { if oldValue, !sessionOpen { showPendingStationNotice() } }
    }
    /// Vérifications des Stations en cours (`stationCheck`).
    var stationChecking: Set<UUID> = []
    /// L'avis est prêt mais une session est ouverte.
    var pendingStationNotice: StationNotice?
    /// Réveil par le réseau en cours (« Réveil de l'ordinateur… »), par ordinateur.
    @Published private(set) var waking: Set<UUID> = []
    /// Réveil demandé, sans réponse au bout de deux minutes : l'accueil le dit,
    /// et ce qu'il faut vérifier. Oublié dès que l'ordinateur répond.
    @Published private(set) var unanswered: Set<UUID> = []
    /// L'autre ordinateur qui a envoyé la demande (docs/reveil.md) ; absent :
    /// cet appareil, ou rien n'est parti. Change avec `wakeNotes`.
    private(set) var wakeHelpers: [UUID: String] = [:]
    /// Aucune demande n'est partie : `wakeNotes` dit pourquoi.
    private(set) var wakeUnsent: Set<UUID> = []
    /// Qui a envoyé la demande de réveil, puis ce qu'il faut vérifier si
    /// l'ordinateur ne revient pas (textes du cœur, docs/reveil.md).
    @Published private(set) var wakeNotes: [UUID: String] = [:]
    /// Prêter l'ordinateur : la vue du prêt de chaque ordinateur dont la
    /// Station le connaît (« Prêté à {prénom} » sur l'accueil), relue avec le
    /// sondage ; absente sans prêt possible.
    @Published private(set) var lends: [UUID: LendView] = [:]
    /// « Réessayer » cherche en ce moment.
    @Published private(set) var looking: Set<UUID> = []
    /// Image de chaque ordinateur sur l'accueil.
    let imagery = HostImagery()
    private let key = "hosts"
    private var polling: Task<Void, Never>?
    /// Intervalle du sondage des ordinateurs : 8 s ; l'app Mac le passe à 30 s
    /// quand sa fenêtre est fermée (elle ne vit plus que dans la barre des menus).
    var pollInterval: TimeInterval = 8
    /// Fin du dernier tour de sondage.
    private(set) var lastPoll = Date.distantPast
    /// Ordinateurs de démonstration (`-demo YES`, en Debug) : leurs propres
    /// préférences, mots de passe en mémoire, états posés par l'app, aucun
    /// appel réseau.
    let demo: Bool
    let defaults: UserDefaults
    private var demoPasswords: [UUID: String] = [:]
    /// En démonstration, le seul ordinateur vraiment joint (`KN_ESSAI_STATION`, Debug).
    private(set) var trialHost: UUID?
    /// Appelé après chaque ajout, modification ou retrait : l'app Mac publie
    /// ses ordinateurs dans iCloud pour l'Apple TV (CloudPublisher).
    var didSave: (([Host]) -> Void)?
    /// Le mot de passe d'un ordinateur a changé (sans autre changement).
    var passwordChanged: ((UUID) -> Void)?
    /// Présence des ordinateurs chez leur relais (accueil : « Hors de chez
    /// vous »), par relais : une connexion brève à chaque interrogation, donc
    /// une fois toutes les 30 s au plus, pour tous les ordinateurs d'un relais.
    private var presenceResults: [String: (at: Date, present: [String: Bool])] = [:]
    private var presenceTasks: [String: Task<[String: Bool]?, Never>] = [:]
    private static let presenceInterval: TimeInterval = 30
    /// Les consoles PlayStation que voit la Station d'un ordinateur sur le
    /// réseau (`GET /api/consoles`, docs/relais.md) : données aux consoles
    /// (PlayStationStore), qui retiennent par quelle Station passer hors de
    /// chez soi. Demandé une fois par minute au plus par ordinateur.
    var onConsoles: ((UUID, [PlayStation.StationConsole]) -> Void)?
    /// L'ordinateur vient de répondre : ses jeux et ses apps (Cristal/Titles.swift).
    var onAnswer: ((UUID, ConsoleClient) -> Void)?
    /// L'ordinateur n'est plus dans l'app.
    var onRemoved: ((UUID) -> Void)?
    private var consolesAsked: [UUID: Date] = [:]
    /// Les comptes KyberNow de l'appareil (Accounts.swift) : la console et la
    /// session de leurs ordinateurs, leur état hors du réseau.
    weak var accounts: AccountStore?

    init(demo: Bool = false) {
        self.demo = demo
        defaults = demo ? (UserDefaults(suiteName: AppSpace.demoSuite) ?? .standard) : .standard
        if let data = defaults.data(forKey: key),
           let saved = try? JSONDecoder().decode([Host].self, from: data) {
            hosts = saved
        }
        stationMemory = Self.loadStationMemory(defaults)
        stationAway = Self.loadStationAway(defaults)
        if !demo {
            // « Réveillé par » choisi pendant qu'un ordinateur dormait (docs/reveil.md).
            for wake in hosts.compactMap(\.wake) { Wake.remember(wake) }
            startPolling()
        }
    }

    #if DEBUG
    /// Une vraie Station d'essai dans la démonstration : l'adresse, le compte et
    /// le mot de passe viennent de l'environnement et restent en mémoire, sans
    /// trousseau. `KN_ESSAI_STATION=hôte:port`, `KN_ESSAI_COMPTE`, `KN_ESSAI_MDP` ;
    /// `KN_ESSAI_EMPREINTE`, celle d'Admin, pour les appareils proches.
    func joinTrialStation() {
        let e = ProcessInfo.processInfo.environment
        guard let (address, port) = e["KN_ESSAI_STATION"].flatMap({ CoreAddress.parse($0, defaultPort: Int(Host.adminPort)) }), let user = e["KN_ESSAI_COMPTE"], let password = e["KN_ESSAI_MDP"] else { return }
        var host = Host(name: "Station d'essai", address: address, consolePort: UInt16(port), username: user)
        host.lastSession = Date()
        host.consoleFingerprint = e["KN_ESSAI_EMPREINTE"]
        trialHost = host.id
        demoPasswords[host.id] = password
        hosts.insert(host, at: 0)
        Task { while !Task.isCancelled { await refresh(host); try? await Task.sleep(for: .seconds(5)) } }
    }
    #endif

    /// Le plus récemment utilisé d'abord.
    var ordered: [Host] {
        hosts.sorted { ($0.lastSession ?? .distantPast) > ($1.lastSession ?? .distantPast) }
    }

    private func save() {
        if let data = try? JSONEncoder().encode(hosts) {
            defaults.set(data, forKey: key)
        }
        // Les ordinateurs d'un compte restent sur cet appareil : ni iCloud, ni Apple TV par le Mac.
        didSave?(hosts.filter { $0.account == nil })
    }

    /// Les ordinateurs d'un compte à l'accueil (`AccountStore.sync`) : ajoutés,
    /// mis à jour ou retirés d'un coup, réglages et statistiques gardés.
    func setAccountHosts(_ list: [Host]) {
        let ids = Set(list.map(\.id))
        let gone = hosts.filter { $0.account != nil && !ids.contains($0.id) }
        let added = list.filter { h in !hosts.contains { $0.id == h.id } }
        // L'ordre de la liste gardé : chacun à sa place, les nouveaux à la fin.
        let next = hosts.compactMap { h -> Host? in
            guard h.account != nil else { return h }
            return list.first { $0.id == h.id }
        } + added
        guard next != hosts else { return }
        for h in gone {
            imagery.forget(h)
            onRemoved?(h.id)
            status[h.id] = nil
            stationTasks[h.id] = nil
            lends[h.id] = nil
        }
        hosts = next
        save()
        for h in added { Task { await refresh(h) } }
    }

    func add(_ host: Host, password: String) {
        hosts.append(host)
        setPassword(password, for: host.id)
        save()
        Task { await refresh(host) }
    }

    /// Un ordinateur ajouté par une invitation (docs/invitations.md) : gardé
    /// comme un ordinateur appairé par code (compte propre à cet appareil au
    /// trousseau, empreinte d'Admin épinglée, relais pour l'ouvrir hors de chez
    /// soi). Le même ordinateur déjà là (même empreinte d'Admin) n'est pas
    /// ajouté deux fois : il prend le nouvel accès (compte, adresse, relais),
    /// en gardant ses réglages et ses statistiques. `computer` : le nom donné
    /// par « Rejoindre », quand la Station ne dit pas le sien. Rend l'ordinateur,
    /// à sélectionner sur l'accueil.
    @discardableResult
    func addInvited(_ invited: Invited, computer: String) -> Host {
        let name = !invited.hostname.isEmpty ? invited.hostname : (computer.isEmpty ? invited.address : computer)
        if let known = same(invited.fingerprint) {
            return renew(known, address: invited.address, port: invited.port, username: invited.username, password: invited.password, relay: invited.relay, byCode: true)
        }
        // Sans port dit par Admin : celui d'Admin par défaut.
        var host = Host(name: name, address: invited.address, consolePort: invited.port != 0 ? invited.port : Host.adminPort, username: invited.username)
        host.consoleFingerprint = invited.fingerprint
        host.relay = invited.relay
        // Compte créé par Admin pour cet appareil, comme à l'accord d'un appairage par code.
        host.pairedByCode = true
        add(host, password: invited.password)
        return host
    }

    /// L'ordinateur déjà là, reconnu à l'empreinte d'Admin.
    func same(_ fingerprint: String?) -> Host? {
        guard let fingerprint else { return nil }
        return hosts.first { $0.consoleFingerprint.map { Fingerprint.same($0, fingerprint) } ?? false }
    }

    /// Un nouvel accès à un ordinateur déjà là : il garde son nom, ses réglages
    /// et ses statistiques. Adresse vide, port 0 : ceux d'avant.
    func renew(_ known: Host, address: String, port: UInt16, username: String, password: String, relay: RelayInfo? = nil, byCode: Bool) -> Host {
        var host = known
        host.username = username
        if !address.isEmpty {
            host.address = address
            if port != 0 { host.consolePort = port }
        }
        if let relay { host.relay = relay }
        host.pairedByCode = byCode
        // Le mot de passe d'abord : `update` publie, avec lui.
        setPassword(password, for: host.id)
        update(host)
        Task { await refresh(host) }
        return host
    }

    func update(_ host: Host) {
        guard let i = hosts.firstIndex(where: { $0.id == host.id }) else { return }
        let old = hosts[i]
        hosts[i] = host
        save()
        // Réglages synchronisés d'un ordinateur du compte (Accounts.swift) : les clés changées partent au relais.
        // « Garder la dernière image » coupé, d'où que ce soit : elle part tout de suite.
        if old.settings.keepLastImage, !host.settings.keepLastImage { imagery.forgetLast(host) }
        if old.settings.direct != host.settings.direct { PlayStation.directChanged(of: host.id, host.settings.direct) }
        if old.settings != host.settings { accounts?.settingsChanged(from: old, to: host) }
    }

    func host(_ id: UUID) -> Host? {
        hosts.first { $0.id == id }
    }

    func remove(_ host: Host) {
        imagery.forget(host)
        onRemoved?(host.id)
        hosts.removeAll { $0.id == host.id }
        status[host.id] = nil
        stationTasks[host.id] = nil
        lends[host.id] = nil
        if demo { demoPasswords[host.id] = nil } else { Keychain.delete(host.id) }
        save()
    }

    func password(for host: Host) -> String? {
        // Un ordinateur d'un compte n'a pas de compte Kyber : le jeton d'accès suffit.
        if host.account != nil { return "" }
        return demo ? demoPasswords[host.id] : Keychain.get(host.id)
    }

    private func setPassword(_ password: String, for id: UUID) {
        if demo { demoPasswords[id] = password } else { Keychain.set(password, for: id) }
        // Le nouveau mot de passe repart vers iCloud (Apple TV, iPhone : MAC-13).
        passwordChanged?(id)
    }

    /// Nouveau mot de passe (rubrique Station, « Mot de passe refusé ») :
    /// gardé, puis vérifié tout de suite auprès d'Admin.
    func updatePassword(_ password: String, for host: Host) {
        setPassword(password, for: host.id)
        Task { await refresh(host) }
    }

    /// Nouvelle empreinte acceptée (Station réinstallée, empreinte comparée
    /// à celle d'Admin) : retenue à la place de l'ancienne.
    func trust(fingerprint: String, for host: Host) {
        guard var h = self.host(host.id) else { return }
        h.consoleFingerprint = fingerprint
        update(h)
        Task { await refresh(h) }
    }

    /// Empreinte que présente Admin en ce moment, sans la comparer à celle retenue.
    func presentedFingerprint(of host: Host) async -> String? {
        #if DEBUG
        // Démonstration : une Station « réinstallée », pour l'écran de l'empreinte.
        if demo { return "sha256:c41be0f2d79a3e58b6014c7dd2e95a1f03b8c6e4927d5a0f1e3b6c8d9a2f4e71" }
        #endif
        guard !demo else { return nil }
        let probe = ConsoleClient(host: host.address, port: host.consolePort, username: host.username, password: password(for: host) ?? "", fingerprint: nil)
        return await probe.probeFingerprint()
    }

    // MARK: - En ligne ou pas

    /// Un tour de sondage toutes les `pollInterval` secondes ; l'attente se
    /// compte par seconde, pour qu'un intervalle raccourci s'applique tout de suite.
    private func startPolling() {
        polling = Task { [weak self] in
            while !Task.isCancelled {
                guard let self else { return }
                await self.refreshAll()
                while !Task.isCancelled, Date().timeIntervalSince(self.lastPoll) < self.pollInterval {
                    try? await Task.sleep(for: .seconds(1))
                }
            }
        }
    }

    /// Tous les ordinateurs sondés en même temps (aussi à l'ouverture du menu
    /// de la barre des menus, sur Mac).
    func refreshAll() async {
        // Un tour à la fois (menu de l'icône ouvert pendant le sondage
        // régulier) : le suivant attend celui en cours (MAC-19).
        if let pollRound { return await pollRound.value }
        let round = Task {
            await withTaskGroup(of: Void.self) { group in
                for host in hosts {
                    group.addTask { await self.refresh(host) }
                }
            }
            lastPoll = Date()
        }
        pollRound = round
        await round.value
        if pollRound == round { pollRound = nil }
    }

    /// Le tour de sondage en cours.
    private var pollRound: Task<Void, Never>?

    /// L'état sondé, seulement pour un ordinateur encore là : retiré pendant
    /// l'attente, rien n'est recréé pour lui (MAC-19).
    func setStatus(_ s: HostStatus, for id: UUID) {
        guard host(id) != nil else { return }
        status[id] = s
        if s.online { unanswered.remove(id) }
    }

    /// L'adresse d'Admin d'un ordinateur (« Ouvrir Admin », son QR code) :
    /// celle de sa console (relais compris), sinon celle de son adresse et de
    /// son port (démonstration, mot de passe absent), par le cœur (crochets
    /// d'une IPv6 posés une fois).
    func adminURL(for host: Host) -> URL? {
        console(for: host)?.adminURL ?? CoreAddress.adminURL(host: host.address, port: Int(host.consolePort))
    }

    /// La console de l'ordinateur : sur le réseau, ou par son relais quand il
    /// n'est joignable que par lui (`route`).
    func console(for host: Host, route: ConsoleRoute = .auto) -> ConsoleClient? {
        let current = self.host(host.id) ?? host
        // Un ordinateur d'un compte : la console du compte (réseau ou relais).
        if current.account != nil {
            guard !demo else { return nil }
            let viaRelay = route == .relay || (route == .auto && status[host.id]?.away == true)
            return accounts?.console(for: current, viaRelay: viaRelay)
        }
        guard !demo || host.id == trialHost, let password = password(for: host) else { return nil }
        let viaRelay = route == .relay || (route == .auto && status[host.id]?.away == true)
        return ConsoleClient(host: current.address, port: current.consolePort, username: current.username, password: password,
                             fingerprint: current.consoleFingerprint, relay: viaRelay ? current.relayRoute : nil)
    }

    /// « Réessayer » : le sondage tout de suite, y compris chez le relais (le
    /// cache de présence est passé).
    func retry(_ host: Host) async {
        guard looking.insert(host.id).inserted else { return }
        #if DEBUG
        // Démonstration : le temps de voir la recherche.
        if demo { try? await Task.sleep(for: .seconds(4)) }
        #endif
        await refresh(host, explicit: true)
        looking.remove(host.id)
    }

    func refresh(_ host: Host, explicit: Bool = false) async {
        // Un ordinateur d'un compte pas vu sur le réseau par Bonjour : ses
        // adresses locales connues essayées en même temps que sa présence
        // chez le relais (docs/comptes.md, « Sur le réseau ou « Hors de chez
        // vous » ») ; la première adresse qui répond le fait « sur le réseau ».
        if host.account != nil, let accounts, !demo, !accounts.isOnNetwork(host) {
            async let near = accounts.reachOnNetwork(host)
            let away = await accounts.awayStatus(host, previous: status[host.id])
            guard await near else {
                setStatus(away, for: host.id)
                stationAwayIfDue(host)
                return
            }
        }
        guard let console = console(for: host, route: .direct) else { return }
        do {
            let info = try await console.info()
            guard self.host(host.id) != nil else { return }
            setStatus(HostStatus(online: true, info: info), for: host.id)
            // Mise à jour des Stations : demander à la Station de vérifier, quand c'est le moment (LinkUI.swift).
            stationCheckIfDue(host)
            onAnswer?(host.id, console)
            // Le prêt de l'ordinateur (Station 0.9.0 et suivantes) : « Prêté à {prénom} » sur l'accueil.
            if info.lend?.available == true {
                if let view = try? await console.lendState(), self.host(host.id) != nil { setLend(view, for: host.id) }
            } else {
                setLend(nil, for: host.id)
            }
            // Le relais de l'ordinateur, tel que sa Station le dit (absent : plus de relais).
            if var h = self.host(host.id), h.relay != info.relay {
                h.relay = info.relay
                update(h)
            }
            // Le système et les manettes de l'ordinateur, gardés pour lui (une
            // Station sans `os` garde le précédent).
            let unavailable: Bool? = info.gamepadsAvailable ? nil : true
            if var h = self.host(host.id), (info.os != nil && h.os != info.os) || h.gamepadsUnavailable != unavailable {
                h.os = info.os ?? h.os
                h.gamepadsUnavailable = unavailable
                update(h)
            }
            // Les cartes réseau pour le réveil : une liste vide (Station
            // plus ancienne, carte absente) garde la précédente.
            if !info.wake.isEmpty, var h = self.host(host.id), h.wake != info.wake {
                h.wake = info.wake
                update(h)
            }
            // Jamais ouvert depuis cet appareil (ou image non gardée) : un aperçu à jour.
            if imagery.wantsPreview(host) { await imagery.fetchPreview(for: host, console: console) }
            // Les consoles que voit sa Station (une Station d'avant les consoles répond 404).
            if let onConsoles, Date().timeIntervalSince(consolesAsked[host.id] ?? .distantPast) > 60 {
                consolesAsked[host.id] = Date()
                if let list = try? await console.consoles(), !list.isEmpty { onConsoles(host.id, list) }
            }
            if host.consoleFingerprint == nil, let fp = console.fingerprint, var h = self.host(host.id) {
                h.consoleFingerprint = fp
                update(h)
            }
        } catch ConsoleError.http(404, _) {
            // Console d'une version précédente, sans /api/stream/info : elle répond, donc en ligne.
            setStatus(HostStatus(online: true, info: nil), for: host.id)
        } catch ConsoleError.http(401, _) {
            // Elle répond, mais refuse le compte.
            setStatus(HostStatus(online: true, info: status[host.id]?.info, problem: .passwordRefused), for: host.id)
        } catch ConsoleError.certificateChanged {
            setStatus(HostStatus(online: true, info: status[host.id]?.info, problem: .certificateChanged), for: host.id)
        } catch let ConsoleError.account(failure, message) {
            // Un ordinateur d'un compte : session de l'appareil fermée, ou
            // ordinateur qui n'est plus au compte (le compte le retire de l'accueil).
            accounts?.refused(host, failure: failure, message: message)
            setStatus(HostStatus(online: false, info: status[host.id]?.info), for: host.id)
        } catch {
            // Un ordinateur du compte joint à une adresse connue qui ne répond plus.
            if host.account != nil { accounts?.lostOnNetwork(host) }
            setStatus(await unreachableOnNetwork(host, explicit: explicit), for: host.id)
            stationAwayIfDue(host)
        }
    }

    // MARK: - Hors de chez soi (docs/relais.md)

    /// Le réseau ne répond pas : l'ordinateur est peut-être joignable par son
    /// relais. Présent chez lui : « Hors de chez vous » (on peut se connecter) ;
    /// sinon « Hors ligne ». L'accueil ne dit que cet état : les refus du relais
    /// (accès coupé dans Admin, éteint ou en veille) se disent à l'ouverture de
    /// l'ordinateur, avec son nom, d'après le code du cœur (jamais le texte d'Admin).
    /// `explicit` (« Réessayer ») passe le cache de présence.
    private func unreachableOnNetwork(_ host: Host, explicit: Bool) async -> HostStatus {
        let info = status[host.id]?.info
        let offline = HostStatus(online: false, info: info)
        // Un ordinateur d'un compte : ce que le relais en dit (liste du compte).
        if host.account != nil, let accounts, !demo { return await accounts.awayStatus(host, previous: status[host.id]) }
        guard !demo, Relay.mode != .off, let known = self.host(host.id), let relay = known.relay else { return offline }
        // Jamais de premier contact par le relais : il faut l'empreinte d'Admin.
        guard known.relayRoute != nil, let present = await presence(of: relay, force: explicit) else { return offline }
        return present ? HostStatus(online: true, info: info, away: true) : offline
    }

    /// L'ordinateur est-il chez son relais ? nil si le relais ne répond pas.
    /// Tous les ordinateurs d'un même relais (le même si les formes normales de
    /// leurs adresses sont égales) sont demandés d'un coup, une fois toutes les
    /// 30 s (tout de suite avec `force`).
    private func presence(of relay: RelayInfo, force: Bool) async -> Bool? {
        let server = Relay.normalize(relay.server)
        if !force, let r = presenceResults[server], Date().timeIntervalSince(r.at) < Self.presenceInterval, let known = r.present[relay.id] {
            return known
        }
        if let running = presenceTasks[server] { return await running.value?[relay.id] }
        let ids = Array(Set(hosts.compactMap { $0.relay.flatMap { Relay.normalize($0.server) == server ? $0.id : nil } }).prefix(16))
        let task = Task { () -> [String: Bool]? in
            guard let list = try? await Relay.presence(server: server, stations: ids), list.count == ids.count else { return nil }
            return Dictionary(uniqueKeysWithValues: zip(ids, list))
        }
        presenceTasks[server] = task
        let result = await task.value
        presenceTasks[server] = nil
        if let result { presenceResults[server] = (Date(), result) }
        return result?[relay.id]
    }

    // MARK: - Réveil par le réseau

    /// L'app connaît une carte réseau de l'ordinateur : « Réveiller l'ordinateur ».
    func canWake(_ host: Host) -> Bool {
        !(self.host(host.id)?.wake ?? host.wake ?? []).isEmpty
    }

    /// « Réveiller l'ordinateur » : la demande part d'un autre ordinateur
    /// allumé de son réseau, sinon de cet appareil, puis l'ordinateur est
    /// sondé toutes les 2 s, 2 min au plus, jusqu'à ce qu'il soit en ligne.
    /// `by` : « Essayer le réveil », la demande part de cet ordinateur-là seulement.
    func wake(_ host: Host, by helper: Host? = nil) {
        guard !waking.contains(host.id), let targets = self.host(host.id)?.wake, !targets.isEmpty else { return }
        waking.insert(host.id)
        unanswered.remove(host.id)
        wakeHelpers[host.id] = nil
        wakeNotes[host.id] = nil
        Task {
            var silent: String?
            if !demo {
                // Rien de parti : l'ordinateur est attendu quand même (il a pu s'allumer seul).
                // Hors de chez soi, ses autres ordinateurs ne se joignent que par le relais.
                let from = helper.flatMap { console(for: $0) }
                let away = helper != nil ? [] : hosts.filter { $0.id != host.id && status[$0.id]?.away == true }.compactMap { console(for: $0, route: .relay) }
                let outcome = if let from { await Wake.from(from, targets, name: host.name) } else { await Wake.run(targets, name: host.name, away: away) }
                wakeHelpers[host.id] = outcome.by ?? (outcome.sent ? helper?.name : nil)
                if !outcome.text.isEmpty { wakeNotes[host.id] = outcome.text }
                if !outcome.sent { wakeUnsent.insert(host.id) } else { wakeUnsent.remove(host.id) }
                silent = outcome.sent ? outcome.silent : outcome.text
            }
            let start = Date()
            while Date().timeIntervalSince(start) < 120, self.host(host.id) != nil, waking.contains(host.id) {
                try? await Task.sleep(for: .seconds(2))
                #if DEBUG
                if demo, Date().timeIntervalSince(start) > 8, let info = status[host.id]?.info {
                    setDemoStatus(HostStatus(online: true, info: info), for: host.id)
                }
                #endif
                await refresh(host)
                if status[host.id]?.online == true { break }
            }
            // Retiré entre-temps : « Ne plus attendre ».
            guard waking.contains(host.id) else { return }
            wakeNotes[host.id] = status[host.id]?.online == true ? nil : silent
            waking.remove(host.id)
            if status[host.id]?.online != true { unanswered.insert(host.id) }
            #if os(macOS) || os(iOS)
            UISounds.shared.woken(status[host.id]?.online == true)
            #endif
        }
    }

    /// « Ne plus attendre » : le réveil est parti, on ne le guette plus.
    func stopWaking(_ host: Host) {
        waking.remove(host.id)
        unanswered.remove(host.id)
        wakeNotes[host.id] = nil
    }

    #if DEBUG
    func setDemoWake(_ id: UUID, waking on: Bool, unanswered none: Bool, by helper: String? = nil) {
        wakeHelpers[id] = helper
        if on { waking.insert(id) } else { waking.remove(id) }
        if none { unanswered.insert(id) } else { unanswered.remove(id) }
    }
    #endif

    /// La vue du prêt de cet ordinateur (sondage, réponse d'Admin, signe de vie de sa session).
    /// Ce que la Station annonce après `stationCheck` : remplace `station` de
    /// son dernier état (le sondage suivant le relira).
    func setStation(_ station: StationInfo, for id: UUID) {
        guard var s = status[id], var info = s.info else { return }
        info.station = station
        s.info = info
        if status[id] != s { status[id] = s }
    }

    func setLend(_ view: LendView?, for id: UUID) {
        onLendView?(id, view)
        let old = lends[id]
        guard old != view else { return }
        lends[id] = view
        #if os(macOS) || os(iOS)
        if let view, let host = host(id) { for r in view.requests where !r.slot { UISounds.shared.knock(r.id, person: r.name, borrows: true, host: host) } }
        #endif
        // L'ami n'est plus là : son prêt reste ouvert un quart d'heure.
        if view?.isLent == true, view?.borrower?.connected == false { if old?.borrower?.connected == true { lendGone[id] = Date() } } else { lendGone[id] = nil }
        if old?.isLent == true, view?.isLent != true { onLendBack?(id) }
    }

    #if DEBUG
    func forgetDemo(_ id: UUID) { hosts.removeAll { $0.id == id } }
    /// Vitrine : ces ordinateurs, en mémoire seulement.
    func setDemo(_ list: [Host]) {
        hosts = list
        status = [:]
        lends = [:]
    }

    /// Démonstration : l'état d'un ordinateur, posé par l'app.
    func setDemoStatus(_ s: HostStatus?, for id: UUID) {
        status[id] = s
    }

    /// Démonstration : la vue du prêt d'un ordinateur.
    func setDemoLend(_ view: LendView?, for id: UUID) {
        lends[id] = view
    }
    #endif
}

enum Keychain {
    private static let service = AppSpace.service

    private static func query(_ account: String) -> [String: Any] {
        [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service, kSecAttrAccount as String: account]
    }

    static func set(_ password: String, for id: UUID) { set(password, account: id.uuidString) }
    static func get(_ id: UUID) -> String? { get(account: id.uuidString) }
    static func delete(_ id: UUID) { delete(account: id.uuidString) }

    /// Les secrets déjà lus : le sondage (toutes les 8 s, chaque ordinateur)
    /// ne repasse plus par le Trousseau sur le fil principal (MAC-14).
    private static let cache = SecretCache()

    /// Secret rangé sous un nom (consoles PlayStation : association, compte PSN).
    static func set(_ password: String, account: String) {
        let status = KeychainWrite.upsert(query(account), data: Data(password.utf8), label: "KyberNow")
        if status == errSecSuccess {
            cache.set(password, for: account)
        } else {
            // L'ancien secret reste en place (rien n'est effacé avant d'écrire).
            cache.set(nil, for: account)
            KyberLog.app.error("Trousseau : \(status, privacy: .public)")
        }
    }

    static func get(account: String) -> String? {
        if let known = cache.get(account) { return known }
        var q = query(account)
        q[kSecReturnData as String] = true
        q[kSecMatchLimit as String] = kSecMatchLimitOne
        var out: CFTypeRef?
        guard SecItemCopyMatching(q as CFDictionary, &out) == errSecSuccess, let data = out as? Data,
              let secret = String(data: data, encoding: .utf8) else { return nil }
        cache.set(secret, for: account)
        return secret
    }

    static func delete(account: String) {
        cache.set(nil, for: account)
        SecItemDelete(query(account) as CFDictionary)
    }
}

/// Secrets lus ou écrits pendant ce lancement, pour tous les fils.
final class SecretCache: @unchecked Sendable {
    private let lock = NSLock()
    private var values: [String: String] = [:]

    func get(_ key: String) -> String? {
        lock.lock(); defer { lock.unlock() }
        return values[key]
    }

    func set(_ value: String?, for key: String) {
        lock.lock(); defer { lock.unlock() }
        values[key] = value
    }
}

/// Écriture dans le Trousseau sans effacer d'abord (MAC-14) : l'élément est
/// mis à jour s'il existe, ajouté sinon. Un échec laisse l'ancien secret.
enum KeychainWrite {
    static func upsert(_ query: [String: Any], data: Data, label: String, extra: [String: Any] = [:]) -> OSStatus {
        let status = SecItemUpdate(query as CFDictionary, [kSecValueData as String: data] as CFDictionary)
        guard status == errSecItemNotFound else { return status }
        var item = query
        item[kSecValueData as String] = data
        item[kSecAttrLabel as String] = label
        for (key, value) in extra { item[key] = value }
        return SecItemAdd(item as CFDictionary, nil)
    }
}

// MARK: - Ordinateur d'un visiteur

/// L'ordinateur d'une session de visiteur (audit IOS-22 : construit une seule
/// fois, pour les trois apps) : invité d'un partage, qui regarde un ordinateur
/// du compte, ami qui emprunte. Profil Jeu, sans presse-papiers ; rien n'en
/// est gardé ensuite (ni dernière image, ni statistiques).
extension Host {
    /// Le port d'Admin par défaut (9443, `ADMIN_PORT` du cœur).
    static var adminPort: UInt16 { UInt16(clamping: CoreValues.current.adminPort) }

    /// Invité d'un partage : pas d'écran virtuel, la souris du bureau, rien
    /// de partagé ; l'image est celle de l'hôte, seul le repli du transport
    /// vient de l'app.
    static func visitor(guest found: ShareFound) -> Host {
        visitor(name: found.computer, address: found.target.host, port: found.target.port, display: .physical, mouse: .desktop)
    }

    /// « Regarder » un ordinateur du compte : comme un invité.
    static func visitor(watch computer: Host) -> Host {
        visitor(name: computer.name, address: computer.address, port: computer.consolePort, display: .physical, mouse: .desktop)
    }

    /// Ami qui emprunte : l'écran virtuel que la Station fait à la taille de
    /// l'appareil, la souris Auto comme un hôte (un jeu en plein écran prend
    /// la souris des jeux).
    /// Une console, pour garder sa dernière image comme celle d'un ordinateur.
    static func console(_ id: UUID) -> Host {
        var h = Host(name: "", address: "", consolePort: 0, username: "")
        h.id = id
        return h
    }

    static func visitor(borrow source: BorrowSource) -> Host {
        let name = LendText.computerOf(source.hostHint.isEmpty ? source.target.host : source.hostHint)
        return visitor(name: name, address: source.target.host, port: source.target.port, display: .match, mouse: .auto)
    }

    private static func visitor(name: String, address: String, port: UInt16, display: DisplayChoice, mouse: MouseChoice) -> Host {
        var host = Host(name: name, address: address, consolePort: port, username: "")
        host.settings.apply(.jeu)
        host.settings.display = display
        host.settings.mouse = mouse
        host.settings.clipboard = false
        host.settings.keepLastImage = false
        return host
    }
}
