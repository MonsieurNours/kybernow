// Ce que les apps KyberNow Link d'Apple (Mac, Apple TV, iPhone et iPad)
// disent et font de la même façon (docs/link-ui.md) : les textes de l'accueil,
// des Statistiques et de la Station, leurs chiffres, et le redémarrage ou la
// mise à jour de la Station suivis jusqu'à son retour. Chaque app les dessine
// à sa manière ; un même texte a ainsi la même clé dans les trois catalogues.

import Foundation
import KyberKit

// MARK: - Chiffres

enum LinkFormat {
    private static var french: Bool { LanguageChoice.effective == "fr" }

    /// Une décimale (virgule en français, point en anglais), sans décimale à partir de 100.
    static func decimal(_ value: Double) -> String {
        let text = value >= 100 ? String(Int(value.rounded())) : String(format: "%.1f", value)
        return french ? text.replacingOccurrences(of: ".", with: ",") : text
    }

    /// « 8,9 ms » ; sans l'unité, « 8,9 » (une courbe, un repère).
    static func ms(_ value: Double, unit: Bool = true) -> String {
        unit ? "\(decimal(value)) ms" : decimal(value)
    }

    /// « 42,5 Mbit/s », « 312 Mbit/s ».
    static func mbps(_ value: Double) -> String {
        "\(decimal(value)) Mbit/s"
    }

    /// Un pourcentage : « 0,8 % », deux décimales sous 0,1 % (« 0,04 % »).
    static func percent(_ value: Double) -> String {
        if value <= 0 { return "0 %" }
        let text = String(format: "%.\(value < 0.1 ? 2 : 1)f", value)
        return (french ? text.replacingOccurrences(of: ".", with: ",") : text) + " %"
    }

    /// « 42 min », « 1 h 05 ».
    static func duration(_ seconds: TimeInterval) -> String {
        let minutes = Int(seconds / 60)
        if minutes < 60 { return "\(max(1, minutes)) min" }
        return "\(minutes / 60) h \(String(format: "%02d", minutes % 60))"
    }

    /// Le jour d'une session : « aujourd'hui », « hier », « il y a 3 jours », « le 3 octobre ».
    static func day(_ date: Date, now: Date = Date()) -> String {
        let cal = Calendar.current
        if cal.isDateInToday(date) { return String(localized: "aujourd'hui") }
        if cal.isDateInYesterday(date) { return String(localized: "hier") }
        let days = cal.dateComponents([.day], from: cal.startOfDay(for: date), to: cal.startOfDay(for: now)).day ?? 0
        if days < 7 { return String(localized: "il y a \(days) jours") }
        let day = date.formatted(.dateTime.day().month(.wide).locale(Locale(identifier: french ? "fr_FR" : "en_GB")))
        return String(localized: "le \(day)")
    }

    /// Une heure de la journée : « 18 h », « 18 h 30 » ; en anglais « 6 PM », « 6:30 PM ».
    static func clock(_ date: Date) -> String {
        let cal = Calendar.current
        let hour = cal.component(.hour, from: date), minute = cal.component(.minute, from: date)
        if french { return minute == 0 ? "\(hour) h" : "\(hour) h \(String(format: "%02d", minute))" }
        let h12 = hour % 12 == 0 ? 12 : hour % 12
        let suffix = hour < 12 ? "AM" : "PM"
        return minute == 0 ? "\(h12) \(suffix)" : "\(h12):\(String(format: "%02d", minute)) \(suffix)"
    }

    /// Le jour de la semaine : « mercredi », “Wednesday”.
    static func weekday(_ date: Date) -> String {
        date.formatted(.dateTime.weekday(.wide).locale(Locale(identifier: french ? "fr_FR" : "en_US")))
    }

    /// Un compte à rebours : « 1:42 ».
    static func countdown(_ seconds: TimeInterval) -> String {
        let s = Int(seconds.rounded(.up))
        return "\(s / 60):\(String(format: "%02d", s % 60))"
    }

    /// « 2560 × 1440 », sans séparateur de milliers.
    static func dims(_ width: Int, _ height: Int) -> String {
        "\(String(width)) × \(String(height))"
    }

    /// Nom d'un format vidéo.
    static func codec(_ codec: VideoCodec) -> String {
        switch codec {
        case .h264: return "H.264"
        case .hevc: return "HEVC"
        case .av1: return "AV1"
        case .pyrowave: return "PyroWave"
        }
    }
}

// MARK: - Accueil

enum LinkText {
    /// État d'un ordinateur : « Recherche… » tant qu'il n'a pas répondu une fois ;
    /// « Hors de chez vous » quand il n'est joignable que par le relais
    /// (`away`, docs/relais.md), à la place de « En ligne ».
    static func status(_ online: Bool?, away: Bool = false) -> String {
        switch online {
        case nil: return String(localized: "Recherche…")
        case true?: return away ? String(localized: "Hors de chez vous") : String(localized: "En ligne")
        case false?: return String(localized: "Hors ligne")
        }
    }

    /// Puce de la barre de session quand la session passe par le relais.
    static var viaRelay: String { String(localized: "Par le relais") }

    /// Ligne des statistiques : « Direct », « Par le relais » ou « Par le relais (TCP) »
    /// (la valeur vient du cœur, `RouteInfo.label`).
    static var path: String { String(localized: "Chemin") }

    /// L'écran que la session demandera : virtuel (à la taille de cet écran
    /// ou sur mesure), ou ceux de l'ordinateur, tels quels.
    /// HDR allumé (et possible) : « …, en HDR » (docs/link-ui.md, section HDR).
    static func screen(width: Int, height: Int, refresh: Int, virtual: Bool, sizedForThisScreen: Bool, hdr: Bool = false) -> String {
        guard virtual else { return String(localized: "Les écrans de l'ordinateur, tels quels") }
        let dims = LinkFormat.dims(width, height)
        switch (sizedForThisScreen, hdr) {
        case (true, false): return String(localized: "Écran de \(dims) à \(refresh) Hz, à la taille de cet écran")
        case (true, true): return String(localized: "Écran de \(dims) à \(refresh) Hz, à la taille de cet écran, en HDR")
        case (false, false): return String(localized: "Écran de \(dims) à \(refresh) Hz")
        case (false, true): return String(localized: "Écran de \(dims) à \(refresh) Hz, en HDR")
        }
    }

    /// Plusieurs écrans (Mac, Windows, Linux) : « 3 écrans, à la taille de
    /// ceux de cet appareil » ; le nombre vient du plan du cœur. HDR : dès
    /// qu'un écran l'est, « …, en HDR ».
    static func screens(_ count: Int, hdr: Bool = false) -> String {
        hdr ? String(localized: "\(count) écrans, à la taille de ceux de cet appareil, en HDR")
            : String(localized: "\(count) écrans, à la taille de ceux de cet appareil")
    }

    /// Plusieurs écrans : la fenêtre d'un écran que l'ordinateur n'a pas pu
    /// créer, ou resté sans image.
    /// L'écran n'affiche plus l'image : elle s'arrête là, le reste de la session continue.
    static var screenStuck: String { String(localized: "Cet écran n'affichait plus l'image. Elle est arrêtée ici : repassez cette fenêtre en plein écran pour réessayer.") }
    static var screenNotCreated: String { String(localized: "L'ordinateur n'a pas pu créer cet écran.") }

    /// Erreur sous le nom de l'ordinateur. Les refus du relais (accès coupé dans
    /// Admin, éteint ou en veille) n'y sont pas : ils se disent à l'ouverture de
    /// l'ordinateur, avec son nom, à la place de la connexion (`RelayFailure.text`).
    static func problem(_ p: HostProblem) -> String {
        switch p {
        case .passwordRefused: return String(localized: "Mot de passe refusé : mettez-le à jour dans les réglages.")
        case .certificateChanged: return String(localized: "La Station a été réinstallée : vérifiez son empreinte dans les réglages.")
        }
    }

    /// Statistiques, « Dernière session » : la ligne « Chemin : Par le relais »
    /// (`label` : « Direct », « Par le relais », « Par le relais (TCP) », du cœur).
    static func pathLine(_ label: String) -> String { String(localized: "Chemin : \(label)") }

    /// Bouton principal d'un ordinateur hors ligne dont l'app connaît une carte réseau.
    static var wake: String { String(localized: "Réveiller l'ordinateur") }
    static var waking: String { String(localized: "Réveil de l'ordinateur…") }

    /// Plusieurs ordinateurs : bouton principal d'un ordinateur déjà en
    /// session (sa fenêtre passe devant).
    static var showSession: String { String(localized: "Afficher la session") }

    /// Le bouton de l'accueil, le menu et le titre de la fenêtre d'ajout
    /// (l'app a les consoles PlayStation).
    static var addTitle: String { String(localized: "Ajouter un ordinateur ou une console") }
    /// Plusieurs ordinateurs : l'aide de « Se connecter », inactif quand
    /// quatre ordinateurs sont déjà en session.
    static var computersLimit: String { String(localized: "Quatre ordinateurs au plus en même temps.") }

    /// Apps de salon : « 2 manettes », « 1 manette », « Aucune manette ».
    static func controllers(_ n: Int) -> String {
        switch n {
        case 0: return String(localized: "Aucune manette")
        case 1: return String(localized: "1 manette")
        default: return String(localized: "\(n) manettes")
        }
    }

    /// Apps de salon : l'ordinateur ne crée pas les manettes de l'appareil
    /// (Station Mac sans le droit d'Apple ; docs/link-ui.md, « Manettes indisponibles »).
    static var controllersUnavailable: String { String(localized: "Manettes indisponibles sur cet ordinateur") }
    /// Le même, en avis bref de la session : une fois, à l'arrivée de l'image
    /// si une manette est branchée, sinon quand la première se branche.
    static var controllersUnavailableNotice: String { String(localized: "Manettes indisponibles sur cet ordinateur.") }

    /// Libellé accessible du bouton des réglages d'un ordinateur, et titre de ses réglages.
    static func settingsTitle(_ name: String) -> String {
        French.elides(name) ? String(localized: "Réglages d'\(name)") : String(localized: "Réglages de \(name)")
    }
}

/// Élision du français devant un nom d'ordinateur : « Réglages d'Atelier »,
/// « d'Hugo-PC », mais « Réglages de Bureau-Salon ». Un texte où le nom suit
/// « de » existe sous deux clés (« … de %@ », « … d'%@ »), de même traduction
/// anglaise ; `elides` choisit la bonne.
enum French {
    /// Le nom commence par une voyelle (a, e, i, o, u, y, accentuées comprises) ou un h.
    static func elides(_ name: String) -> Bool {
        guard let first = name.trimmingCharacters(in: .whitespacesAndNewlines).first else { return false }
        let base = String(first).folding(options: [.diacriticInsensitive, .caseInsensitive], locale: Locale(identifier: "fr_FR"))
        return ["a", "e", "i", "o", "u", "y", "h"].contains(base)
    }
}

// MARK: - Partage

/// KyberNow Share (docs/kybernow-share.md, docs/link-ui.md « Partage ») :
/// l'hôte partage depuis sa session, un invité rejoint avec un code. Les
/// textes de refus et de fin (« {hôte} a arrêté le partage. », code inconnu,
/// partage complet, format illisible) et ceux de « Partager » inactif viennent
/// du cœur, dans la langue de l'app.
enum ShareText {
    // L'hôte, dans sa session.
    static var share: String { String(localized: "Partager") }
    static func title(_ computer: String) -> String { String(localized: "Partager \(computer)") }
    static var copyLink: String { String(localized: "Copier le lien") }
    static var linkCopied: String { String(localized: "Lien copié.") }
    static var copyFailed: String { String(localized: "Copie impossible : sélectionnez le lien à la main.") }
    static var code: String { String(localized: "Code") }
    /// Le choix « Code » / « QR code » de « Rejoindre avec un code » (appareil photo).
    static var qrCode: String { String(localized: "QR code") }
    static var qrLabel: String { String(localized: "QR code du partage") }
    static var guests: String { String(localized: "Invités") }

    /// « moins d'une minute », « 3 min », « 1 h 12 » : jamais négative (l'horloge
    /// de la Station peut avancer sur celle de cet appareil).
    static func elapsed(_ seconds: TimeInterval) -> String {
        seconds < 60 ? String(localized: "moins d'une minute") : LinkFormat.duration(seconds)
    }

    /// « depuis 3 min » : depuis combien de temps l'invité est là (`since`, en
    /// secondes Unix de la Station).
    static func since(_ date: Date) -> String { since(date, now: Date()) }

    static func since(_ date: Date, now: Date) -> String {
        String(localized: "depuis \(elapsed(now.timeIntervalSince(date)))")
    }

    /// Une phrase : majuscule au début, point à la fin. Les refus de la Station
    /// et du cœur sont déjà des phrases ; les erreurs d'appel (Station
    /// injoignable, réponse illisible, certificat) commencent par une minuscule,
    /// sans point.
    static func sentence(_ text: String) -> String {
        guard !text.isEmpty else { return text }
        var s = text.prefix(1).uppercased() + text.dropFirst()
        if let last = s.last, !".!?…".contains(last) { s += "." }
        return s
    }

    /// L'app de l'invité (`app` de la Station : mac, windows, linux, ios, tvos, android, webos, web).
    static func app(_ app: String) -> String? {
        switch app {
        case "mac": return String(localized: "Mac")
        case "windows": return String(localized: "Windows")
        case "linux": return String(localized: "Linux")
        case "ios": return String(localized: "iPhone ou iPad")
        case "tvos": return String(localized: "Apple TV")
        case "android": return String(localized: "Android")
        case "webos": return String(localized: "Téléviseur LG")
        case "web": return String(localized: "Navigateur")
        default: return nil
        }
    }
    /// Sous le nom d'un invité : son app, sa qualité d'image si elle n'est pas
    /// celle de l'hôte (« 1080p · 60 Hz »), puis « depuis 3 min »
    /// (docs/link-ui.md, « Un invité »).
    static func guestDetail(_ guest: ShareGuest) -> String {
        [app(guest.app), guest.viaRelay ? awayFromHome : nil, guest.imageLabel, guest.since.map(since)].compactMap { $0 }.joined(separator: " · ")
    }

    static var help: String {
        String(localized: "Sur le même réseau : « Rejoindre avec un code » dans KyberNow Link, ou ce lien dans un navigateur.")
    }
    /// L'aide quand le relais tient le code : l'invité peut venir de n'importe où, l'hôte accepte chacun.
    static var helpRelay: String {
        String(localized: "Sur le même réseau ou ailleurs : « Rejoindre avec un code » dans KyberNow Link, ou ce lien dans un navigateur. Hors de chez vous, vous acceptez chaque invité.")
    }
    /// Sous l'aide du même réseau, quand le relais est réglé mais pas joint.
    static var relayUnreachable: String { String(localized: "Pas encore joignable hors de chez vous.") }
    /// Le relais se prépare (`relay.state` `connecting`, 10 s au plus).
    static var relayConnecting: String { String(localized: "Préparation du lien hors de chez vous…") }
    /// L'aide selon l'état du relais du partage (docs/link-ui.md, « Aide »).
    static func help(relay: ShareState.Relay?) -> String { relay == .joined ? helpRelay : help }

    // Demandes (invités venus par le relais, en attente de l'accord de l'hôte).
    static var requests: String { String(localized: "Demandes") }
    static func wantsToJoin(_ name: String) -> String { String(localized: "\(name) demande à rejoindre") }
    /// L'avis bref d'une demande qui arrive pendant la session (le choisir ouvre le panneau).
    static func requestNotice(_ name: String) -> String { String(localized: "\(name) demande à rejoindre.") }
    static var awayFromHome: String { String(localized: "hors de chez vous") }
    static var accept: String { String(localized: "Accepter") }
    static var decline: String { String(localized: "Refuser") }
    /// La pastille des demandes, à côté de celle des invités : « 1 demande », « 2 demandes ».
    static func requestCount(_ n: Int) -> String {
        n == 1 ? String(localized: "1 demande") : String(localized: "\(n) demandes")
    }
    /// Sous une demande : « iPhone ou iPad · hors de chez vous ».
    static func requestDetail(_ guest: ShareGuest) -> String {
        [app(guest.app), awayFromHome].compactMap { $0 }.joined(separator: " · ")
    }
    static var nobody: String { String(localized: "Personne pour l'instant.") }
    static var newCode: String { String(localized: "Nouveau code") }
    /// « Micro des invités » (docs/link-ui.md, « Partage » ; docs/micro.md).
    static var guestsSpeak: String { String(localized: "Laisser les invités parler") }
    static var guestsSpeakHelp: String { String(localized: "Leur micro arrive sur l'ordinateur, pour un jeu ou un appel.") }
    static var stop: String { String(localized: "Arrêter le partage") }
    static var fourGuests: String { String(localized: "Quatre invités au plus.") }
    static var givePads: String { String(localized: "Donner les manettes") }
    static var takeBackPads: String { String(localized: "Reprendre les manettes") }
    static var giveKeyboardMouse: String { String(localized: "Donner le clavier et la souris") }
    static var takeBackKeyboardMouse: String { String(localized: "Reprendre le clavier et la souris") }
    static var remove: String { String(localized: "Retirer") }

    /// « Léa · Spectateur », « Léa · Joueur », « Léa · Clavier et souris »,
    /// « Léa · Joueur, clavier et souris ».
    static func guest(_ name: String, _ role: ShareRole) -> String {
        switch role {
        case .spectator: return String(localized: "\(name) · Spectateur")
        case .player: return String(localized: "\(name) · Joueur")
        case .kbm: return String(localized: "\(name) · Clavier et souris")
        case .playerKbm: return String(localized: "\(name) · Joueur, clavier et souris")
        }
    }

    /// L'icône d'un rôle : la manette dès qu'il a les manettes, le clavier avec
    /// le clavier et la souris seuls, l'œil sans aucun droit.
    static func icon(_ role: ShareRole) -> String {
        role.pads ? "game-controller" : role.keyboardAndMouse ? "keyboard" : "eye"
    }

    /// Sous-titre de la tuile « Partager » des menus quand rien n'est ouvert.
    static var tileDetail: String { String(localized: "Code et QR code") }

    /// Sous-titre de la tuile « Partager » des menus à tuiles dès qu'une demande ou
    /// un invité est là : les demandes d'abord, « 1 demande · 2 invités » ; nil
    /// quand il n'y a ni l'une ni l'autre (le code, ou « Code et QR code »).
    static func tileDetail(requests: Int, guests: Int) -> String? {
        let parts = [requests > 0 ? requestCount(requests) : nil, guests > 0 ? guestCount(guests) : nil].compactMap { $0 }
        return parts.isEmpty ? nil : parts.joined(separator: " · ")
    }

    /// Un invité qui attend l'accord de l'hôte, quand l'hôte arrête le partage.

    /// La pastille de la barre : « 1 invité », « 2 invités ».
    static func guestCount(_ n: Int) -> String {
        n == 1 ? String(localized: "1 invité") : String(localized: "\(n) invités")
    }

    // L'invité.
    static var join: String { String(localized: "Rejoindre avec un code") }
    /// Le titre de l'écran : un partage, un prêt ou une invitation.
    static var joinTitle: String { join }
    static var joinHelp: String { String(localized: "Le code d'un partage, d'un prêt ou d'une invitation.") }
    static var yourName: String { String(localized: "Votre prénom") }
    static var joinButton: String { String(localized: "Rejoindre") }
    static var looking: String { String(localized: "Recherche du partage…") }
    /// Hors de chez l'hôte : sa réponse se fait attendre (« Annuler » quitte la demande).
    static var waiting: String { String(localized: "En attente de l'accord de l'hôte…") }
    static var noShare: String { String(localized: "Aucun partage avec ce code. Demandez-en un nouveau, ou ouvrez le lien ou le QR code de la personne qui vous invite.") }
    static func guestOn(_ computer: String) -> String { String(localized: "Invité sur \(computer)") }
    static var spectator: String { String(localized: "Spectateur") }
    static var player: String { String(localized: "Joueur") }
    static var leave: String { String(localized: "Quitter le partage") }
    /// « Qualité de l'image » : le choix à « Rejoindre » et dans la barre de l'invité.
    static var imageQuality: String { String(localized: "Qualité de l'image") }

    /// Le rôle, dans la barre réduite.
    static func role(_ role: ShareRole) -> String { role.plays ? player : spectator }

    /// L'avis bref quand l'hôte change les droits ; rien au départ. Un seul avis,
    /// même quand les deux droits changent d'un coup (docs/link-ui.md, « Droits
    /// changés ») : le droit donné avant le droit repris, les manettes avant le
    /// clavier et la souris ; quand il ne reste aucun droit, « Vous regardez de
    /// nouveau. » prend la place de l'avis de reprise.
    static func roleNotice(_ role: ShareRole, previous: ShareRole?) -> String? {
        guard let previous, previous != role else { return nil }
        if role.pads, !previous.pads { return String(localized: "Vous pouvez jouer à la manette.") }
        if role.keyboardAndMouse, !previous.keyboardAndMouse { return String(localized: "Vous avez le clavier et la souris.") }
        if role == .spectator { return String(localized: "Vous regardez de nouveau.") }
        if !role.pads, previous.pads { return String(localized: "Les manettes sont reprises.") }
        if !role.keyboardAndMouse, previous.keyboardAndMouse { return String(localized: "Le clavier et la souris sont repris.") }
        return nil
    }
}

// MARK: - Prêt de l'ordinateur

/// Les textes de la caméra de l'appareil (docs/link-ui.md, « Caméra de
/// l'appareil ») ; les refus viennent du cœur.
enum CameraText {
    static var camera: String { String(localized: "Caméra") }
    static var starting: String { String(localized: "Caméra…") }
    static var turnOn: String { String(localized: "Allumer la caméra") }
    static var turnOff: String { String(localized: "Éteindre la caméra") }
    /// Le voyant sur l'image, barre fermée.
    static var indicator: String { String(localized: "● Caméra") }
    static var resolution: String { String(localized: "Définition de la caméra") }
    /// Apple TV, sans iPhone choisi : le choix de tvOS (Caméra de continuité).
    static var chooseDevice: String { String(localized: "Choisir un iPhone ou un iPad…") }
    static var resolutionHelp: String {
        String(localized: "30 images par seconde. En 1080p, la caméra demande environ 4 Mbit/s vers l'ordinateur.")
    }
}

/// Les textes du prêt de l'ordinateur (docs/link-ui.md, « Prêt de
/// l'ordinateur ») ; les refus et les fins viennent du cœur. Ceux qu'il
/// partage avec le partage (« Accepter », « Copier le lien », le code…) sont
/// dans `ShareText`.
enum LendText {
    // L'hôte.
    static var lend: String { String(localized: "Prêter l'ordinateur…") }
    static func title(_ computer: String) -> String { String(localized: "Prêter \(computer)") }
    static var duration: String { String(localized: "Durée") }
    static var steamAccount: String { String(localized: "Compte Steam") }
    static var createCode: String { String(localized: "Créer un code") }
    static var oneSession: String { String(localized: "Pour une séance, valable 24 h.") }
    static var help: String {
        String(localized: "Votre ami entre ce code avec « Rejoindre avec un code » dans KyberNow Link, ou ouvre ce lien dans un navigateur.")
    }
    static var sessionCloses: String { String(localized: "Votre session se fermera quand votre ami arrivera.") }
    static var cancelCode: String { String(localized: "Annuler le code") }
    /// L'avertissement, selon le système de la Station (`os` de son info) :
    /// Windows, Mac, sinon (Linux, système inconnu) la session sans plus de
    /// précision. Texte et règle du cœur (`kn_lend_warning`).
    static func warning(os: String?) -> String {
        LendWarning.text(os: os)
    }
    static var offInAdmin: String { String(localized: "Le prêt est coupé dans Admin (page « Prêt »).") }
    static var tooOld: String { String(localized: "Le prêt demande KyberNow Station 0.9.0 ou plus récente.") }
    /// `info.lend.available` faux : la Station connaît le prêt, mais il ne marche pas sur cet ordinateur.
    static var notPossible: String { String(localized: "Le prêt n'est pas possible sur cet ordinateur.") }
    /// Une demande, ordinateur utilisé (avis et ligne du panneau).
    static func wantsToBorrow(_ name: String) -> String { String(localized: "\(name) veut emprunter l'ordinateur.") }
    /// Sous une demande : son app, et « hors de chez vous » si elle vient par le relais.
    static func requestDetail(_ request: LendRequest) -> String? {
        guard request.viaRelay else { return ShareText.app(request.app) }
        return [ShareText.app(request.app), ShareText.awayFromHome].compactMap { $0 }.joined(separator: " · ")
    }
    /// Accepter depuis sa session la ferme.
    static var acceptCloses: String { String(localized: "Votre session va se fermer.") }
    /// Le créneau d'un ami commence : « Créneau de {prénom} : l'ordinateur lui est prêté dans 2 min. » (texte du cœur).
    static func slotStarts(_ name: String) -> String { LendNotice(reason: .slotStart, at: Date()).text(name: name) }

    // L'hôte, pendant un prêt.
    static func lentTo(_ name: String) -> String { String(localized: "Prêté à \(name)") }
    static func lentTo(_ name: String, until: Date) -> String {
        String(localized: "Prêté à \(name) jusqu'à \(LinkFormat.clock(until))")
    }
    static var takeBack: String { String(localized: "Reprendre l'ordinateur") }
    /// « Reprise dans 1:42 ».
    static func takingBackIn(_ seconds: TimeInterval) -> String {
        String(localized: "Reprise dans \(LinkFormat.countdown(seconds))")
    }
    static var takeBackNow: String { String(localized: "Reprendre tout de suite") }

    // L'ami.
    /// « Ordinateur de Matthieu », « Ordinateur d'Hugo ».
    static func computerOf(_ host: String) -> String {
        French.elides(host) ? String(localized: "Ordinateur d'\(host)") : String(localized: "Ordinateur de \(host)")
    }
    static var borrow: String { String(localized: "Emprunter") }
    static func ask(_ host: String) -> String { String(localized: "Demander à \(host)") }
    /// « Votre créneau : mercredi, 14 h – 18 h » (le prochain), « Votre créneau, jusqu'à 18 h » (en cours).
    static func slot(_ slot: LendSlot) -> String? {
        guard let next = slot.next else { return nil }
        if slot.now { return String(localized: "Votre créneau, jusqu'à \(LinkFormat.clock(next.end))") }
        return String(localized: "Votre créneau : \(LinkFormat.weekday(next.start)), \(LinkFormat.clock(next.start)) – \(LinkFormat.clock(next.end))")
    }
    static var withFriendAccount: String { String(localized: "Avec un compte d'ami") }
    static var username: String { String(localized: "Identifiant") }
    static var password: String { String(localized: "Mot de passe") }
    static var rememberPassword: String { String(localized: "Retenir le mot de passe") }
    static func invitation(_ host: String) -> String { String(localized: "\(host) vous prête son ordinateur.") }
    /// Le titre de l'ajout par un lien d'invitation : « {hôte} vous prête son
    /// ordinateur. » quand on sait qui (le prénom du lien, `name`, ou celui
    /// d'un ordinateur déjà ajouté) ; sinon (lien d'avant) « Avec un compte d'ami ».
    static func invitationTitle(_ host: String?) -> String {
        guard let host = host?.trimmingCharacters(in: .whitespacesAndNewlines), !host.isEmpty else { return withFriendAccount }
        return invitation(host)
    }
    /// Un lien d'invitation que le cœur ne lit pas.
    static var badInvite: String { String(localized: "Ce lien d'invitation est illisible.") }
    /// Le mot de passe pas retenu, demandé à « Emprunter ».
    static var enterPassword: String { String(localized: "Entrez votre mot de passe pour emprunter.") }
    static var add: String { String(localized: "Ajouter") }
    /// Retirer l'ordinateur d'un ami de cet appareil : le bouton, puis la confirmation.
    static var removeComputer: String { StationText.remove }
    /// « Retirer l'ordinateur de Matthieu de cet appareil ? », « … d'Hugo … ».
    static func removeQuestion(_ host: String) -> String {
        French.elides(host) ? String(localized: "Retirer l'ordinateur d'\(host) de cet appareil ?")
            : String(localized: "Retirer l'ordinateur de \(host) de cet appareil ?")
    }
    /// Barre de l'ami : ferme la session sans rendre l'ordinateur (on peut revenir pendant 15 min).
    static var disconnect: String { String(localized: "Se déconnecter") }
    /// Le surtitre de la carte de fin d'un emprunt (nom de marque, pas traduit).
    static var endEyebrow: String { "KyberNow Share" }
    static func waiting(_ host: String) -> String { String(localized: "En attente de \(host)…") }
    /// La première étape de la connexion d'un emprunt.
    static var preparing: String { String(localized: "Préparation de l'ordinateur") }
    static func lentBy(_ host: String) -> String { String(localized: "Prêté par \(host)") }
    /// « Encore 1 h 20 ».
    static func timeLeft(_ seconds: TimeInterval) -> String { String(localized: "Encore \(LinkFormat.duration(seconds))") }
    static func untilTakesBack(_ host: String) -> String { String(localized: "Jusqu'à ce que \(host) reprenne") }
    static var giveBack: String { String(localized: "Rendre l'ordinateur") }
    static func giveBackQuestion(_ host: String) -> String { String(localized: "Rendre l'ordinateur à \(host) ?") }
    /// Fenêtre fermée ou réseau perdu : sur la carte de fin, avec « Revenir ».
    static var comeBackHint: String { String(localized: "Vous pouvez revenir pendant 15 min.") }
    static var comeBack: String { String(localized: "Revenir") }
    static var close: String { String(localized: "Fermer") }
}

// MARK: - Invitations

/// Les textes des invitations (docs/link-ui.md, « Invitations ») : « Rejoindre
/// avec un code » est tombé sur un code d'invitation, l'app demande son mot de
/// passe et ajoute l'ordinateur. Les refus viennent du cœur ; « Mot de passe »
/// et « Annuler » sont ceux du prêt et de la Station.
enum InviteText {
    /// « Ajouter PC du salon » ; sans nom, « Ajouter l'ordinateur ».
    static func title(_ computer: String) -> String {
        computer.isEmpty ? String(localized: "Ajouter l'ordinateur") : String(localized: "Ajouter \(computer)")
    }
    static var help: String {
        String(localized: "Cette invitation ajoute l'ordinateur à vos appareils. Entrez le mot de passe donné avec le code.")
    }
    static var password: String { LendText.password }
    /// L'exemple grisé du champ (pas traduit).
    static var placeholder: String { "xxxx-xxxx-xxxx" }
    /// Le bouton à droite du champ, masqué par défaut : « Afficher », puis « Masquer ».
    static var show: String { String(localized: "Afficher") }
    static var hide: String { String(localized: "Masquer") }
    static var add: String { String(localized: "Ajouter l'ordinateur") }
    /// Pendant l'appel : « Ajout de PC du salon… », « Ajout d'Atelier… ».
    static func adding(_ computer: String) -> String {
        if computer.isEmpty { return String(localized: "Ajout de l'ordinateur…") }
        return French.elides(computer) ? String(localized: "Ajout d'\(computer)…") : String(localized: "Ajout de \(computer)…")
    }
    /// L'avis bref, l'ordinateur sélectionné sur l'accueil.
    static func added(_ computer: String) -> String { String(localized: "\(computer) est ajouté.") }
}

// MARK: - Réglages de l'ordinateur

/// Les six rubriques des réglages d'un ordinateur, dans cet ordre.
enum ComputerSection: String, CaseIterable, Identifiable {
    case picture, sound, controls, network, statistics, station

    var id: String { rawValue }

    var title: String {
        switch self {
        case .picture: return String(localized: "Image")
        case .sound: return String(localized: "Son")
        case .controls: return String(localized: "Commandes")
        case .network: return String(localized: "Réseau")
        case .statistics: return String(localized: "Statistiques")
        case .station: return String(localized: "Station")
        }
    }

    /// Icône Phosphor de la rubrique.
    var icon: String {
        switch self {
        case .picture: return "image"
        case .sound: return "speaker-high"
        case .controls: return "game-controller"
        case .network: return "wifi-high"
        case .statistics: return "chart-line"
        case .station: return "desktop-tower"
        }
    }
}

enum SettingsText {
    static var virtualDisplayHelp: String {
        String(localized: "L'ordinateur crée un écran à la taille de cet appareil pendant la session ; les siens s'éteignent, puis reviennent à la fin.")
    }

    /// « Écran virtuel » coupé : pourquoi la définition et la fréquence ne se règlent pas.
    static var ownDefinition: String { String(localized: "Sans écran virtuel, l'ordinateur garde ses écrans tels quels.") }
    /// « Affichage des images » : en plein écran sur un écran variable, « Immédiat » ne change rien.
    static var syncHelp: String { String(localized: "Synchronisé évite les déchirures. Immédiat gagne une fraction de milliseconde, dans une fenêtre ou sur un écran à fréquence fixe. En plein écran sur un écran à fréquence variable (VRR), chaque image reste synchronisée et part dès qu'elle est prête.") }
    static var ownRefresh: String { String(localized: "Sans écran virtuel, l'ordinateur garde la fréquence de ses écrans.") }

    /// Rubrique Image, sous Définition : « Écrans » (Mac, Windows, Linux).
    static var screensTitle: String { String(localized: "Écrans") }
    static var screensHelp: String {
        String(localized: "Auto : tous les écrans de cet appareil en Bureau et Max, un seul en Jeu et en Personnalisé. Chaque écran reçoit un écran de l'ordinateur, placé de la même façon.")
    }
    /// Réglage inactif, sur « Cet écran », avec une définition sur mesure.
    static var screensCustomHelp: String {
        String(localized: "Avec une définition sur mesure, la session prend un seul écran.")
    }

    /// Rubrique Réseau : « Réveil par le réseau ».
    static var wakeTitle: String { String(localized: "Réveil par le réseau") }
    static var wakeReady: String { String(localized: "Prêt") }
    static var wakeNone: String { String(localized: "Pas encore d'adresse : connectez-vous une fois à cet ordinateur.") }
    static var wakeHelp: String {
        String(localized: "Allume l'ordinateur à distance quand il est en veille. Il faut aussi l'autoriser sur l'ordinateur (Admin › Système).")
    }

    /// Adresse MAC de la première carte apprise (Ethernet d'abord), ou nil.
    static func wakeAddress(_ host: Host) -> String? {
        host.wake?.first?.mac
    }

    static var sharpTextHelp: String {
        String(localized: "Couleurs complètes : le texte reste net, au prix d'un débit plus élevé.")
    }

    /// « Texte net (4:4:4) » inactif, le HDR allumé.
    static var sharpTextHDR: String { String(localized: "Le HDR n'existe pas en 4:4:4.") }
}

/// HDR (docs/hdr.md ; textes de docs/link-ui.md, section HDR) : les mêmes
/// partout. Les raisons d'une puce inactive viennent de `HDRState.reason`.
#if os(macOS) || os(iOS)
/// Le micro de l'appareil envoyé à l'ordinateur (docs/link-ui.md, « Micro » ;
/// docs/micro.md) : puce de la barre, tuile du menu, réglages, avis.
enum MicText {
    static var label: String { String(localized: "Micro") }
    // Puce, infobulles, sous-titre de la tuile et avis à l'allumage : le
    // cœur (`MicUI`, catalogue du cœur).
    /// L'autorisation du système refusée : « Micro » reste coupé.
    static var permission: String {
        #if os(macOS)
        String(localized: "KyberNow Link n'a pas accès au micro. Autorisez-le dans Réglages Système.")
        #else
        String(localized: "KyberNow Link n'a pas accès au micro. Autorisez-le dans les Réglages.")
        #endif
    }
    /// Réglages de l'ordinateur › Son : l'interrupteur « Micro » et son aide.
    static var settingHelp: String { String(localized: "Envoie le micro de cet appareil à l'ordinateur pendant la session, pour parler dans un jeu, un appel ou une visio.") }
    /// Réglages de l'app : le micro choisi, l'écho et le bruit.
    static var systemDefault: String { String(localized: "Celui du système") }
    static var echo: String { String(localized: "Réduire l'écho et le bruit") }
    static var echoHelp: String { String(localized: "Le traitement voix de l'appareil retire le son de l'ordinateur et le bruit autour de vous. Coupez-le pour un micro de studio.") }
}
#endif

/// Réglages de l'app › Clavier (docs/link-ui.md, « Réglages de l'app ») :
/// deux réglages qui décrivent le clavier branché, pas l'ordinateur.
enum KeyboardText {
    static var section: String { String(localized: "Clavier") }
    static var layout: String { String(localized: "Disposition du clavier") }
    static var layoutHelp: String { String(localized: "Pour les touches d'une partie sur console (ZQSD ou WASD). Auto suit le clavier physique branché quand iPadOS le dit, sinon la langue du premier clavier.") }
    static var appleISO: String { String(localized: "Clavier Apple ISO") }
    static var appleISOHelp: String { String(localized: "Clavier Apple européen (touche @# ou §± sous Échap) : la touche sous Échap et celle près de Maj retrouvent leur place sur l'ordinateur.") }

    #if os(iOS)
    static func label(_ l: KeyboardLayout) -> String {
        switch l {
        case .auto: return String(localized: "Auto")
        case .azerty: return "AZERTY"
        case .qwerty: return "QWERTY"
        case .qwertz: return "QWERTZ"
        }
    }
    #endif
}

/// « Envoyer le journal » (docs/link-ui.md, « Réglages de l'app » › À propos).
enum JournalText {
    static var about: String { String(localized: "À propos") }
    static var version: String { String(localized: "Version") }
    static var send: String { String(localized: "Envoyer le journal") }
    static var label: String { String(localized: "Journal") }
    /// Aide sous le bouton (Mac, iPhone, iPad : la feuille de partage).
    static var help: String { String(localized: "Si l'app se ferme ou qu'une session se coupe, ce fichier texte raconte ce qui s'est passé. Joignez-le à votre message : vous choisissez à qui l'envoyer.") }
    /// Aide sur l'Apple TV (par le téléphone).
    static var helpTV: String { String(localized: "Si l'app se ferme ou qu'une session se coupe, ce fichier texte raconte ce qui s'est passé. Il passe par votre téléphone : vous choisissez à qui l'envoyer.") }
    static var preparing: String { String(localized: "Préparation du journal…") }
    static var uploading: String { String(localized: "Envoi du journal…") }
    static var scan: String { String(localized: "Scannez ce QR code avec votre téléphone, puis enregistrez ou partagez le journal.") }
    static var encrypted: String { String(localized: "Chiffré sur cet appareil : seul ce QR code l'ouvre. Il sert une fois, pendant une heure.") }
    static var done: String { String(localized: "Terminé") }
    static var opened: String { String(localized: "Journal ouvert sur le téléphone.") }
    static var expired: String { String(localized: "Ce QR code a expiré.") }
    static var newCode: String { String(localized: "Nouveau QR code") }
    static var unreachable: String { String(localized: "Le relais ne répond pas : vérifiez la connexion à Internet, puis réessayez.") }
    static var retry: String { String(localized: "Réessayer") }
    static var oldRelay: String { String(localized: "Ce relais ne prend pas encore les journaux : il doit être mis à jour.") }
    static var tooMany: String { String(localized: "Trop d'envois : réessayez dans une heure.") }

    /// Le texte d'un dépôt refusé.
    static func failure(_ f: AppJournal.Failure) -> String {
        switch f {
        case .unreachable, .other: return unreachable
        case .oldRelay: return oldRelay
        case .tooMany: return tooMany
        }
    }
}

enum HDRText {
    /// La puce de l'accueil, l'interrupteur des réglages, la ligne de la barre, les statistiques.
    static var label: String { "HDR" }
    /// Libellé accessible de la puce.
    static func accessibility(_ on: Bool) -> String {
        on ? String(localized: "HDR, allumé") : String(localized: "HDR, éteint")
    }
    /// Aide de la puce active.
    static var help: String { String(localized: "Couleurs plus riches et lumières plus vives, sur cet écran HDR.") }
    /// Aide de l'interrupteur de Réglages › Image.
    static var settingsHelp: String {
        String(localized: "Couleurs plus riches et lumières plus vives, sur cet écran HDR. Le texte net (4:4:4) n'existe pas en HDR.")
    }
    /// Aide de la puce (ou de l'interrupteur) : la raison si elle est inactive.
    static func help(_ state: HDRState, settings: Bool = false) -> String {
        state.reason ?? (settings ? settingsHelp : help)
    }

    // MARK: Réglage du HDR (docs/hdr.md, « Réglage du HDR »)

    /// Réglages de l'app : la ligne, et son état en dessous.
    static var calibration: String { String(localized: "Réglage du HDR") }
    static func calibrationState(_ calibrated: Bool) -> String {
        calibrated ? String(localized: "Réglé à l'œil") : String(localized: "Automatique")
    }
    /// Réglages › Image, sous l'interrupteur « HDR ».
    static var calibrateLink: String { String(localized: "Régler le HDR de cet écran…") }
    static var calibrationIntro: String { String(localized: "Quatre étapes pour que les jeux connaissent les vraies lumières de cet écran.") }

    /// Titre et consigne de chaque étape.
    static func title(_ step: HDRCalibrationModel.Step) -> String {
        switch step {
        case .peak: return String(localized: "Luminosité maximale")
        case .fullFrame: return String(localized: "Luminosité sur tout l'écran")
        case .black: return String(localized: "Noir")
        case .desktopWhite: return String(localized: "Blanc du bureau")
        }
    }

    static func instruction(_ step: HDRCalibrationModel.Step) -> String {
        switch step {
        case .peak, .fullFrame: return String(localized: "Montez jusqu'à ce que le symbole du centre disparaisse à peine.")
        case .black: return String(localized: "Baissez jusqu'à ce que le symbole disparaisse à peine.")
        case .desktopWhite: return String(localized: "Choisissez la luminosité des fenêtres et du texte de l'ordinateur.")
        }
    }

    /// « 1 000 nits », « 0,05 nit » (étape du noir : deux décimales) ; “1,000 nits”, “0.05 nits”.
    static func nits(_ value: Double, black: Bool = false) -> String {
        let f = NumberFormatter()
        f.locale = Locale(identifier: LanguageChoice.effective == "fr" ? "fr_FR" : "en_GB")
        f.numberStyle = .decimal
        f.minimumFractionDigits = black ? 2 : 0
        f.maximumFractionDigits = black ? 3 : 0
        let number = f.string(from: NSNumber(value: black ? value : value.rounded())) ?? "\(value)"
        // Français : « nit » au singulier sous 2.
        return value < 2 ? String(localized: "\(number) nit") : String(localized: "\(number) nits")
    }

    static var next: String { String(localized: "Suivant") }
    static var back: String { String(localized: "Retour") }
    static var done: String { String(localized: "Terminer") }
    static var cancel: String { String(localized: "Annuler") }
    static var backToAutomatic: String { String(localized: "Revenir au réglage automatique") }
    /// Après « Terminer », une session en cours garde ses valeurs.
    static var nextSession: String { String(localized: "Le réglage vaudra à la prochaine session.") }
}

/// Sous-titres des rubriques (colonne des réglages d'un ordinateur) : un
/// résumé simple, dans la langue de l'app, sans chiffre technique.
enum SectionSummary {
    /// « Comme cet écran · 60 Hz » : la définition dite comme dans la rubrique, et la fréquence.
    static func picture(_ definition: String, refresh: Int?) -> String {
        refresh.map { "\(definition) · \($0) Hz" } ?? definition
    }

    /// « Hier », « Il y a 3 jours » ; sans session : « Pas encore de session ».
    static func statistics(_ host: Host) -> String {
        guard host.lastDuration != nil || host.lastLatencyMs != nil, let date = host.lastSession else {
            return String(localized: "Pas encore de session")
        }
        let day = LinkFormat.day(date)
        return day.prefix(1).uppercased() + day.dropFirst()
    }

    /// « À jour », « Version 0.5.1 disponible » ; Station ancienne : sa version.
    static func station(_ info: HostInfo?) -> String {
        guard let info else { return "—" }
        guard let station = info.station else { return info.stationVersion ?? "—" }
        if station.updateAvailable, let v = station.updateVersion { return StationText.available(v) }
        return StationText.upToDate
    }
}

// MARK: - Statistiques

/// La dernière session d'un ordinateur, telle que la montre la rubrique
/// Statistiques (carte « Dernière session », sur le modèle de l'app Mac).
struct LastSessionSummary {
    let median: Double?
    let p95: Double?
    let duration: TimeInterval?
    let date: Date?
    let width: Int?
    let height: Int?
    let refresh: Int?
    let codec: VideoCodec?
    let mbps: Int?
    /// Nombre d'écrans (nil : un).
    let screens: Int?
    /// Par où elle est passée (nil : une session d'avant le relais).
    let route: RouteInfo.Transport?
    /// Un écran au moins était en HDR.
    let hdr: Bool

    /// Nil : pas encore de session (ou d'avant les mesures).
    init?(_ host: Host) {
        guard host.lastLatencyMs != nil || host.lastDuration != nil else { return nil }
        median = host.lastLatencyMs
        p95 = host.lastLatencyP95Ms
        duration = host.lastDuration
        date = host.lastSession
        width = host.lastWidth
        height = host.lastHeight
        refresh = host.lastRefresh
        codec = host.lastCodec
        mbps = host.lastMbps
        screens = host.lastScreens
        route = host.lastRoute
        hdr = host.lastHDR == true
    }

    /// « Chemin : Direct », « Chemin : Par le relais », « Chemin : Par le relais
    /// (TCP) » ; nil pour une session d'avant le relais.
    var pathLine: String? { route.map { LinkText.pathLine(RouteInfo.label($0)) } }

    /// « 42 min · hier ».
    var when: String {
        [duration.map(LinkFormat.duration), date.map { LinkFormat.day($0) }].compactMap { $0 }.joined(separator: " · ")
    }

    /// « 2560 × 1440 · 120 Hz · HEVC · 80 Mbit/s » (ce qui est connu) ; avec
    /// plusieurs écrans, leur nombre d'abord, puis l'écran principal et le
    /// débit total : « 3 écrans · 3840 × 2160 · 160 Hz · HEVC · 120 Mbit/s » ;
    /// « HDR » après le format quand un écran au moins l'était.
    var transmitted: String {
        var parts: [String] = []
        if let screens, screens > 1 { parts.append(String(localized: "\(screens) écrans")) }
        if let width, let height { parts.append(LinkFormat.dims(width, height)) }
        if let refresh { parts.append("\(refresh) Hz") }
        if let codec { parts.append(LinkFormat.codec(codec)) }
        if hdr { parts.append(HDRText.label) }
        if let mbps { parts.append("\(mbps) Mbit/s") }
        return parts.joined(separator: " · ")
    }
}

enum StatsText {
    static var lastSession: String { String(localized: "Dernière session") }
    static var median: String { String(localized: "médiane") }
    static var thisComputer: String { String(localized: "Cet ordinateur") }
    static var none: String { String(localized: "Pas encore de session sur cet ordinateur.") }

    static func under(_ p95: Double) -> String {
        String(localized: "95 % des images sous \(LinkFormat.ms(p95))")
    }

    static var help: String {
        String(localized: "Le délai entre l'ordinateur et cet écran. Sous un repère, l'image arrive avant l'image suivante à cette fréquence.")
    }

    static var system: String { String(localized: "Système") }
    static var graphics: String { String(localized: "Carte graphique") }
    static var address: String { String(localized: "Adresse") }
    static var fingerprint: String { String(localized: "Empreinte") }
    /// Station réinstallée : l'empreinte présentée, à comparer avant de la retenir.
    static var presented: String { String(localized: "Empreinte présentée") }
    static var compare: String { String(localized: "Comparez ses quatre premiers groupes à ceux d'Admin (Appareils Link, Ajouter un appareil) avant de lui faire confiance.") }
    static var trust: String { String(localized: "Faire confiance à cette empreinte") }
}

// MARK: - Station

/// Redémarrage ou mise à jour de la Station, suivi jusqu'à son retour.
enum StationTask: Equatable {
    case restarting(since: Date)
    case updating(version: String?, since: Date)
    /// Fini : « La Station a redémarré. », « KyberNow Station 0.5.1 est en place. »
    case done(String)
    case failed(String)

    var working: Bool {
        switch self {
        case .restarting, .updating: return true
        case .done, .failed: return false
        }
    }
}

/// « {appareil} est connecté » : redémarrer ou mettre à jour quand même ?
struct StationConfirm: Identifiable, Equatable {
    enum Kind: Equatable { case restart, update }
    let hostID: UUID
    let kind: Kind
    let device: String
    /// Demandée par le bandeau de l'accueil (mise à jour des Stations) :
    /// l'accueil la pose, et « Mettre à jour quand même » y garde la suite.
    var home = false

    var id: String { "\(hostID)-\(kind)" }

    var title: String { String(localized: "\(device) est connecté") }

    var message: String {
        kind == .restart
            ? String(localized: "Redémarrer la Station coupera sa session.")
            : String(localized: "La mise à jour coupera sa session.")
    }

    var confirmLabel: String {
        kind == .restart ? String(localized: "Redémarrer quand même") : String(localized: "Mettre à jour quand même")
    }
}

enum StationText {
    static var restart: String { String(localized: "Redémarrer la Station") }
    static var restartHelp: String { String(localized: "Environ 30 secondes. Une session en cours sera coupée.") }
    /// Par le relais, la raison pour laquelle le redémarrage et la mise à jour manquent.
    static var viaRelay: String { String(localized: "Hors de chez vous, l'app ne peut ni redémarrer ni mettre à jour la Station.") }
    static var update: String { String(localized: "Mettre à jour la Station") }
    static func updateHelp(_ v: String) -> String { String(localized: "Version \(v). Environ une minute. Une session en cours sera coupée.") }
    static var openAdmin: String { String(localized: "Ouvrir Admin") }
    static var adminHelp: String {
        String(localized: "Admin s'ouvre dans votre navigateur et demande son mot de passe. Le navigateur peut signaler le certificat : la Station signe elle-même sa connexion, c'est normal.")
    }
    static var adminScan: String { String(localized: "Scannez ce code avec votre téléphone pour ouvrir Admin.") }
    static func version(_ v: String) -> String { "KyberNow Station \(v)" }
    static var upToDate: String { String(localized: "À jour") }
    static func available(_ v: String) -> String { String(localized: "Version \(v) disponible") }
    static func requiresSetup(_ v: String) -> String { String(localized: "La version \(v) s'installe sur l'ordinateur, avec KyberNow-Station-Setup.exe.") }
    /// Une version publiée que la Station ne peut pas installer d'elle-même.
    static var blocked: String { String(localized: "Elle ne s'installe pas d'ici. Ouvrez Admin pour en savoir plus.") }
    static var restarting: String { String(localized: "La Station redémarre…") }
    static var updating: String { String(localized: "Mise à jour de la Station…") }
    static var restarted: String { String(localized: "La Station a redémarré.") }
    static func installed(_ v: String) -> String { String(localized: "KyberNow Station \(v) est en place.") }
    static var tooSoon: String { String(localized: "La Station vient de redémarrer. Réessayez dans une minute.") }
    static var tooOld: String { String(localized: "Pour redémarrer ou mettre à jour la Station depuis cet appareil, mettez-la d'abord à jour depuis Admin.") }
    static var notBack: String { String(localized: "La Station tarde à revenir. Ouvrez Admin pour en savoir plus.") }
    static var updateFailed: String { String(localized: "La mise à jour n'a pas abouti. Ouvrez Admin pour en savoir plus.") }
    static var account: String { String(localized: "Compte") }
    static var ownAccess: String { String(localized: "Accès propre à cet appareil") }
    static var password: String { String(localized: "Mot de passe") }
    static var newPassword: String { String(localized: "Nouveau mot de passe") }
    static var passwordHelp: String { String(localized: "Le mot de passe de ce compte, dans Admin, page Utilisateurs.") }
    static var save: String { String(localized: "Enregistrer") }
    static var remove: String { String(localized: "Retirer cet ordinateur") }
    static func removeQuestion(_ name: String) -> String { String(localized: "Retirer \(name) de cet appareil ? Vous pourrez l'ajouter à nouveau.") }
    static var removeConfirm: String { String(localized: "Retirer") }
    static var cancel: String { String(localized: "Annuler") }
}

extension HostStore {
    /// « Accès propre à cet appareil » : Admin le dit (`account.own_device`),
    /// ou l'ordinateur a été ajouté ici par code.
    func ownDevice(_ host: Host) -> Bool {
        status[host.id]?.info?.ownDevice == true || host.pairedByCode == true
    }

    /// L'ordinateur n'est joignable que par le relais (« Hors de chez vous »), ou sa
    /// session y passe. Ce que cet appareil y peut faire : `rights`.
    func viaRelay(_ host: Host) -> Bool { viaRelay(host.id) }

    func viaRelay(_ id: UUID) -> Bool { status[id]?.away == true || relaySessions.contains(id) }

    /// Ce que la Station permet à cet appareil, par le chemin d'en ce moment
    /// (`access`, docs/droits.md) ; nil : pas encore lu.
    func rights(_ host: Host) -> ComputerRights? {
        #if DEBUG
        if demo, host.id != trialHost { return .demo }
        #endif
        return status[host.id]?.away == true ? awayRights[host.id] : status[host.id]?.info?.rights
    }

    /// Les réglages viennent de lire la Station : l'accueil et le menu en profitent.
    func seen(_ info: HostInfo, _ id: UUID) {
        if status[id]?.away == true {
            awayRights[id] = info.rights
            if let station = info.station { keepStationAway(station, canUpdate: info.rights.update, for: id) }
        } else if status[id]?.online == true { setStatus(HostStatus(online: true, info: info, problem: status[id]?.problem), for: id) }
    }

    func mayRestart(_ host: Host) -> Bool { rights(host)?.restart ?? false }

    /// De loin, l'annonce gardée le dit aussi (`stationAwayIfDue`).
    func mayUpdate(_ host: Host) -> Bool {
        rights(host)?.update ?? (status[host.id]?.away == true && stationAway[host.id]?.canUpdate == true)
    }

    /// La Station, telle qu'on la connaît par le chemin d'en ce moment.
    func stationInfo(_ host: Host) -> StationInfo? {
        status[host.id]?.away == true ? stationAway[host.id]?.station ?? status[host.id]?.info?.station : status[host.id]?.info?.station
    }

    /// La session de cet ordinateur passe par le relais (ou n'y passe plus, ou finit).
    func setSessionViaRelay(_ host: Host, _ on: Bool) {
        guard relaySessions.contains(host.id) != on else { return }
        if on { relaySessions.insert(host.id) } else { relaySessions.remove(host.id) }
    }

    /// « Redémarrer la Station » : `force` après « Redémarrer quand même ».
    func restartStation(_ host: Host, force: Bool = false) {
        guard stationTasks[host.id]?.working != true else { return }
        #if DEBUG
        if demo {
            demoStation(host, task: .restarting(since: Date()), force: force)
            return
        }
        #endif
        guard let console = console(for: host) else { return }
        // Jamais un clic sans suite : un droit qui manque se dit.
        guard mayRestart(host) else { return refuseStation(host) }
        stationTasks[host.id] = .restarting(since: Date())
        Task {
            do {
                try await console.stationRestart(force: force)
                await follow(host, restart: true, version: nil)
            } catch {
                stationRefused(error, host: host, kind: .restart)
            }
        }
    }

    /// « Mettre à jour la Station » vers la version annoncée par Admin.
    func updateStation(_ host: Host, force: Bool = false) {
        guard stationTasks[host.id]?.working != true else { return }
        let target = stationInfo(host)?.updateVersion
        #if DEBUG
        if demo {
            demoStation(host, task: .updating(version: target, since: Date()), force: force)
            return
        }
        #endif
        guard let console = console(for: host) else { return }
        guard mayUpdate(host) else { return refuseStation(host) }
        stationTasks[host.id] = .updating(version: target, since: Date())
        Task {
            do {
                let version = try await console.stationUpdate(force: force)
                stationTasks[host.id] = .updating(version: version.isEmpty ? target : version, since: Date())
                await follow(host, restart: false, version: version.isEmpty ? target : version)
            } catch {
                stationRefused(error, host: host, kind: .update)
            }
        }
    }

    private func refuseStation(_ host: Host) {
        stationTasks[host.id] = .failed(viaRelay(host) ? StationText.viaRelay : rights(host)?.text.isEmpty == false ? rights(host)!.text : StationText.tooOld)
    }

    /// Où en est la Station, relue par le chemin d'en ce moment : de loin, l'accueil
    /// ne demande au relais que la présence.
    private func stationNow(_ host: Host) async -> (online: Bool, info: HostInfo?) {
        await refresh(host)
        guard let s = status[host.id] else { return (false, nil) }
        guard s.away else { return (s.online, s.info) }
        guard let console = console(for: host, route: .relay), let info = try? await console.info() else { return (false, nil) }
        awayRights[host.id] = info.rights
        if let station = info.station { keepStationAway(station, canUpdate: info.rights.update, for: host.id) }
        return (true, info)
    }

    /// « {appareil} est connecté » : dans la ligne de l'avis après une mise à
    /// jour de l'app quand l'ordinateur y est ; sinon la confirmation des
    /// réglages (posée par l'accueil quand le bandeau a lancé la mise à jour).
    private func askStationConfirm(_ confirm: StationConfirm) {
        if confirm.kind == .update, stationNotice?.contains(confirm.hostID) == true {
            setNoticeLine(confirm.hostID, .inSession(confirm.device))
            return
        }
        var confirm = confirm
        confirm.home = confirm.kind == .update && stationBannerFollow.contains(confirm.hostID)
        stationConfirm = confirm
    }

    /// Refus d'Admin : confirmation, message, ou suivi d'une action déjà en cours.
    private func stationRefused(_ error: Error, host: Host, kind: StationConfirm.Kind) {
        guard let e = error as? StationError else {
            stationTasks[host.id] = .failed(error.localizedDescription)
            return
        }
        switch e {
        case let .inSession(device):
            stationTasks[host.id] = nil
            askStationConfirm(StationConfirm(hostID: host.id, kind: kind, device: device ?? String(localized: "Un appareil")))
        case .tooSoon:
            stationTasks[host.id] = .failed(StationText.tooSoon)
        case .unsupported:
            stationTasks[host.id] = .failed(StationText.tooOld)
        case let .requiresSetup(message):
            let v = status[host.id]?.info?.station?.updateVersion
            stationTasks[host.id] = .failed(v.map(StationText.requiresSetup) ?? message)
        case .busy:
            // Déjà en cours (depuis Admin ou un autre appareil) : on suit.
            let info = status[host.id]?.info?.station
            let restart = info?.restarting == true || kind == .restart && info?.installing != true
            stationTasks[host.id] = restart ? .restarting(since: Date()) : .updating(version: info?.updateVersion, since: Date())
            Task { await follow(host, restart: restart, version: info?.updateVersion) }
        case let .nothingToInstall(message), let .failed(message):
            stationTasks[host.id] = .failed(message)
        }
    }

    /// Interroge Admin toutes les 2 s jusqu'au retour de la Station (et à
    /// sa nouvelle version pour une mise à jour) : 3 min au plus pour un
    /// redémarrage, 10 min pour une mise à jour.
    private func follow(_ host: Host, restart: Bool, version: String?) async {
        let start = Date()
        let limit: TimeInterval = restart ? 180 : 600
        var wentAway = false
        var installing = false
        while Date().timeIntervalSince(start) < limit {
            try? await Task.sleep(for: .seconds(2))
            guard self.host(host.id) != nil, stationTasks[host.id]?.working == true else { return }
            let s = await stationNow(host)
            if !s.online { wentAway = true; continue }
            let station = s.info?.station
            if restart {
                // Admin répond encore un instant avant de s'arrêter.
                if station?.restarting == false, wentAway || Date().timeIntervalSince(start) > 20 {
                    stationTasks[host.id] = .done(StationText.restarted)
                    return
                }
            } else if let v = s.info?.stationVersion, let version, v == version, station?.updateAvailable != true || station?.updateVersion != version {
                stationTasks[host.id] = .done(StationText.installed(v))
                return
            } else if station?.installing == true {
                installing = true
            } else if wentAway || installing, station?.restarting != true {
                // Revenue, mais pas dans la nouvelle version : l'installation a échoué
                // (Admin revient à la précédente).
                stationTasks[host.id] = .failed(StationText.updateFailed)
                return
            }
        }
        stationTasks[host.id] = .failed(StationText.notBack)
    }

    #if DEBUG
    /// Démonstration : une session sur l'ordinateur au premier essai
    /// (`-stationInSession YES`), puis quelques secondes de travail.
    private func demoStation(_ host: Host, task: StationTask, force: Bool) {
        if !force, UserDefaults.standard.bool(forKey: "stationInSession") {
            var kind = StationConfirm.Kind.update
            if case .restarting = task { kind = .restart }
            askStationConfirm(StationConfirm(hostID: host.id, kind: kind, device: "iPhone de Camille"))
            return
        }
        stationTasks[host.id] = task
        Task {
            try? await Task.sleep(for: .seconds(6))
            switch task {
            case .restarting:
                stationTasks[host.id] = .done(StationText.restarted)
            case let .updating(version, _):
                let v = version ?? "0.5.1"
                if let info = status[host.id]?.info {
                    setDemoStatus(HostStatus(online: true, info: HostInfo(hostname: info.hostname, gpu: info.gpu, av1: info.av1, virtualDisplay: info.virtualDisplay,
                                                                           speakers: info.speakers, os: info.os, adminVersion: v,
                                                                           station: StationInfo(version: v), maxScreens: info.maxScreens, hdr: info.hdr)), for: host.id)
                }
                stationTasks[host.id] = .done(StationText.installed(v))
            default: break
            }
        }
    }
    #endif
}

// MARK: - Mise à jour des Stations proposée par l'app

/// Les textes du bandeau de l'accueil, de la puce et de l'avis après une
/// mise à jour de l'app (docs/link-ui.md, « Mise à jour des Stations ») ; la
/// suite reprend ceux de la rubrique Station (`StationText`).
enum StationOfferText {
    static var update: String { String(localized: "Mettre à jour") }
    static var later: String { String(localized: "Plus tard") }
    static var retry: String { String(localized: "Réessayer") }
    /// La puce des autres ordinateurs : « En ligne · Mise à jour ».
    static var chip: String { String(localized: "Mise à jour") }
    static func chipped(_ state: String) -> String { "\(state) · \(chip)" }
    static func noticeTitle(_ name: String) -> String { String(localized: "\(name) a aussi une mise à jour") }
    static func noticeText(_ app: String) -> String {
        String(localized: "KyberNow Link est passée en \(app). Mettez aussi la Station à jour : environ une minute, une session en cours sera coupée.")
    }
    static var noticeTitleMany: String { String(localized: "Vos Stations aussi ont une mise à jour") }
    static func noticeTextMany(_ app: String) -> String {
        String(localized: "KyberNow Link est passée en \(app). Mettez aussi vos ordinateurs à jour : environ une minute chacun, une session en cours sera coupée.")
    }
    static func version(_ v: String) -> String { String(localized: "Version \(v)") }
    static var updateAll: String { String(localized: "Tout mettre à jour") }
    static var lineUpdating: String { String(localized: "Mise à jour…") }
    static var close: String { String(localized: "Fermer") }
}

/// Le bandeau de l'accueil, pour l'ordinateur choisi : ce que le cœur en dit
/// (`StationOffer.Banner`), puis la suite d'une mise à jour lancée par lui.
enum StationBanner: Equatable {
    /// « Mettre à jour » (le principal) et « Plus tard ».
    case update(String, String)
    /// Elle s'installe avec l'installateur : « Plus tard » seul.
    case setup(String, String)
    /// Hors de chez vous : « Plus tard » seul.
    case away(String, String)
    /// « Mise à jour de la Station… », indicateur, sans bouton.
    case updating
    /// L'avis bref « KyberNow Station {v} est en place. », puis le bandeau s'en va.
    case done(String)
    /// Le texte des réglages, « Réessayer » et « Plus tard ».
    case failed(String, version: String?)

    var text: String {
        switch self {
        case let .update(_, text), let .setup(_, text), let .away(_, text): return text
        case .updating: return StationText.updating
        case let .done(text), let .failed(text, _): return text
        }
    }

    /// La version que « Plus tard » remet à plus tard.
    var version: String? {
        switch self {
        case let .update(v, _), let .setup(v, _), let .away(v, _): return v
        case let .failed(_, v): return v
        case .updating, .done: return nil
        }
    }

    /// « Mettre à jour » ou « Réessayer » : la mise à jour depuis l'app.
    var canUpdate: Bool {
        switch self {
        case .update, .failed: return true
        default: return false
        }
    }

    var canLater: Bool {
        switch self {
        case .update, .setup, .away, .failed: return true
        case .updating, .done: return false
        }
    }

    var updateLabel: String {
        if case .failed = self { return StationOfferText.retry }
        return StationOfferText.update
    }
}

/// L'avis après une mise à jour de l'app : les Stations que l'app peut mettre
/// à jour, une ligne chacune.
struct StationNotice: Equatable {
    struct Line: Equatable, Identifiable {
        enum State: Equatable {
            case pending
            case updating
            case done
            /// Le texte des réglages (échec, « Trop tôt… »).
            case failed(String)
            /// « {appareil} est connecté », avec « Mettre à jour quand même ».
            case inSession(String)
        }
        let hostID: UUID
        let name: String
        let version: String
        var state: State = .pending

        var id: UUID { hostID }

        /// Ce que la ligne dit sous le nom (ou dans l'avis d'une seule Station).
        var status: String? {
            switch state {
            case .pending: return nil
            case .updating: return StationOfferText.lineUpdating
            case .done: return StationText.upToDate
            case let .failed(text): return text
            case let .inSession(device): return StationConfirm(hostID: hostID, kind: .update, device: device).title
            }
        }
    }

    var lines: [Line]
    /// La version de l'app.
    let app: String
    /// « Tout mettre à jour » en cours.
    var updatingAll = false

    var single: Bool { lines.count == 1 }
    var allDone: Bool { lines.allSatisfy { $0.state == .done } }
    var busy: Bool { updatingAll || lines.contains { $0.state == .updating } }
    func contains(_ id: UUID) -> Bool { lines.contains { $0.hostID == id } }

    var title: String { single ? StationOfferText.noticeTitle(lines[0].name) : StationOfferText.noticeTitleMany }
    var text: String { single ? StationOfferText.noticeText(app) : StationOfferText.noticeTextMany(app) }
    /// « Plus tard », « Fermer » quand tout est à jour.
    var dismissLabel: String { allDone ? StationOfferText.close : StationOfferText.later }
}

extension HostStore {
    private static let stationMemoryKey = "stationOffers"
    private static let lastLaunchedKey = "stationOfferLastLaunched"

    static func loadStationMemory(_ defaults: UserDefaults) -> [UUID: StationOffer.Memory] {
        guard let data = defaults.data(forKey: stationMemoryKey),
              let saved = try? JSONDecoder().decode([String: StationOffer.Memory].self, from: data) else { return [:] }
        return Dictionary(saved.compactMap { k, v in UUID(uuidString: k).map { ($0, v) } }, uniquingKeysWith: { a, _ in a })
    }

    /// Ce qu'une Station a annoncé « Hors de chez vous », et si cet appareil peut l'installer d'ici.
    struct StationAway: Codable, Equatable { var station: StationInfo, canUpdate: Bool }
    private static let stationAwayKey = "stationAway"

    static func loadStationAway(_ defaults: UserDefaults) -> [UUID: StationAway] {
        guard let data = defaults.data(forKey: stationAwayKey), let saved = try? JSONDecoder().decode([String: StationAway].self, from: data) else { return [:] }
        return Dictionary(saved.compactMap { k, v in UUID(uuidString: k).map { ($0, v) } }, uniquingKeysWith: { a, _ in a })
    }

    func keepStationAway(_ station: StationInfo, canUpdate: Bool, for id: UUID) {
        let now = StationAway(station: station, canUpdate: canUpdate)
        guard stationAway[id] != now else { return }
        stationAway[id] = now
        saveStationAway()
    }

    private func saveStationAway() {
        let saved = Dictionary(stationAway.compactMap { k, v in host(k) != nil ? (k.uuidString, v) : nil }, uniquingKeysWith: { a, _ in a })
        if let data = try? JSONEncoder().encode(saved) { defaults.set(data, forKey: Self.stationAwayKey) }
    }

    /// « Plus tard » et la dernière vérification, gardés sur l'appareil.
    func setStationMemory(_ memory: StationOffer.Memory, for id: UUID) {
        guard stationMemory[id] != memory else { return }
        stationMemory[id] = memory
        let saved = Dictionary(stationMemory.compactMap { k, v in host(k) != nil ? (k.uuidString, v) : nil }, uniquingKeysWith: { a, _ in a })
        if let data = try? JSONEncoder().encode(saved) { defaults.set(data, forKey: Self.stationMemoryKey) }
    }

    /// Cet appareil peut mettre la Station à jour : ordinateur appairé, ou
    /// ordinateur d'un compte KyberNow avec le droit « Administrer ».
    func mayUpdateStation(_ host: Host) -> Bool {
        // La Station le dit elle-même quand elle connaît les droits.
        if status[host.id]?.info != nil, status[host.id]?.away != true { return rights(host)?.update == true }
        let current = self.host(host.id) ?? host
        guard current.account != nil else { return true }
        return accounts?.computer(for: current)?.rights.contains("admin") == true
    }

    /// Le calcul du cœur pour cet ordinateur ; `inSession` à part pour l'avis,
    /// qui attend la fin d'une session ouverte au lancement.
    func stationOffer(_ host: Host, inSession: Bool? = nil) -> StationOffer.Result {
        let s = status[host.id], away = s?.away == true, kept = away ? stationAway[host.id] : nil
        return StationOffer.evaluate(station: kept?.station ?? s?.info?.station, mayUpdate: mayUpdateStation(host), online: s?.online == true,
                                     away: away, awayUpdate: kept?.canUpdate == true, inSession: inSession ?? sessionOpen, memory: stationMemory[host.id] ?? .init())
    }

    /// « · Mise à jour » après l'état, dans la rangée des autres ordinateurs.
    func stationChip(_ host: Host) -> Bool { stationOffer(host).chip }

    /// Le bandeau de l'accueil pour l'ordinateur choisi (nil : aucun).
    func stationBanner(_ host: Host) -> StationBanner? {
        guard !sessionOpen else { return nil }
        let task = stationTasks[host.id]
        if case .updating = task { return .updating }
        if stationBannerFollow.contains(host.id) {
            switch task {
            case let .done(text)?: return .done(text)
            case let .failed(text)?: return .failed(text, version: status[host.id]?.info?.station?.updateVersion)
            default: break
            }
        }
        let offer = stationOffer(host)
        switch offer.banner {
        case .none: return nil
        case .installing: return .updating
        case let .update(v): return .update(v, offer.text)
        case let .setup(v): return .setup(v, offer.text)
        case let .away(v): return .away(v, offer.text)
        }
    }

    /// « Mettre à jour » (ou « Réessayer ») du bandeau : le flux de « Mettre à
    /// jour la Station » des réglages ; le bandeau en montre la suite, puis
    /// s'en va quelques secondes après « … est en place. ».
    func updateStationFromBanner(_ host: Host, force: Bool = false) {
        if stationTasks[host.id]?.working == false { stationTasks[host.id] = nil }
        stationBannerFollow.insert(host.id)
        updateStation(host, force: force)
        Task {
            while stationTasks[host.id]?.working == true { try? await Task.sleep(for: .seconds(1)) }
            switch stationTasks[host.id] {
            case .done?:
                try? await Task.sleep(for: .seconds(5))
                if case .done? = stationTasks[host.id] { stationTasks[host.id] = nil }
                stationBannerFollow.remove(host.id)
            case nil where stationConfirm?.hostID != host.id:
                stationBannerFollow.remove(host.id)
            default:
                break
            }
        }
    }

    /// « Annuler » de la confirmation posée par le bandeau.
    func cancelStationFromBanner(_ id: UUID) {
        stationBannerFollow.remove(id)
    }

    /// « Plus tard » : le bandeau se cache pour cette version, 7 jours au plus
    /// (une version plus récente le ramène) ; la puce reste.
    func stationLater(_ host: Host, version: String?) {
        if let version {
            var m = stationMemory[host.id] ?? .init()
            m.snooze(version)
            setStationMemory(m, for: host.id)
        }
        stationBannerFollow.remove(host.id)
        if stationTasks[host.id]?.working == false { stationTasks[host.id] = nil }
    }

    // MARK: Vérification

    /// Après un sondage réussi : demander à la Station de vérifier, quand le
    /// cœur dit que c'est le moment (une nouvelle version de l'app, ou une
    /// Station plus ancienne qu'elle ; une fois par jour au plus).
    func stationCheckIfDue(_ host: Host) {
        guard !demo, stationOffer(host).shouldCheck else { return }
        startStationCheck(host)
    }

    /// `stationCheck` en arrière-plan (jamais sur le fil de l'interface : le
    /// cœur l'appelle sur la file de la console) ; la Station annonce ensuite
    /// sa nouvelle version, qui remplace la précédente.
    private func startStationCheck(_ host: Host) {
        guard !stationChecking.contains(host.id), let console = console(for: host, route: .direct) else { return }
        stationChecking.insert(host.id)
        Task {
            let station = try? await console.stationCheck()
            var m = stationMemory[host.id] ?? .init()
            m.checked(StationOffer.appVersion)
            setStationMemory(m, for: host.id)
            if let station { setStation(station, for: host.id) }
            stationChecking.remove(host.id)
        }
    }

    /// « Hors de chez vous » : l'annonce de la Station, lue par le relais. Le
    /// cœur ne la lit qu'une fois par jour ; elle est gardée avec le reste.
    func stationAwayIfDue(_ host: Host) {
        guard !demo, !sessionOpen, status[host.id]?.away == true, !stationChecking.contains(host.id), let console = console(for: host, route: .relay) else { return }
        stationChecking.insert(host.id)
        Task {
            let r = await console.stationAway(memory: stationMemory[host.id] ?? .init(), appVersion: StationOffer.appVersion)
            stationChecking.remove(host.id)
            guard self.host(host.id) != nil else { return }
            setStationMemory(r.memory, for: host.id)
            if let station = r.station { keepStationAway(station, canUpdate: r.canUpdate, for: host.id) }
        }
    }

    // MARK: Avis après une mise à jour de l'app

    /// À chaque lancement : garde la version lancée ; au premier lancement
    /// après une mise à jour de l'app (jamais au tout premier), demande aux
    /// ordinateurs en ligne sur le réseau de vérifier (10 s au plus), puis
    /// pose l'avis s'il reste une Station à mettre à jour.
    func stationNoticeAtLaunch() {
        let current = StationOffer.appVersion
        // Rien de gardé mais des ordinateurs déjà là : l'app vient d'une version
        // d'avant cet avis (`CoreValues.stationNoticeBefore`), pas d'un premier lancement.
        let last = defaults.string(forKey: Self.lastLaunchedKey) ?? (hosts.isEmpty ? nil : CoreValues.current.stationNoticeBefore)
        defaults.set(current, forKey: Self.lastLaunchedKey)
        #if DEBUG
        // Démonstration : `-demoStationNotice YES`, l'avis d'après l'état posé (`-demoStation update`).
        if demo, UserDefaults.standard.bool(forKey: "demoStationNotice") {
            Task {
                try? await Task.sleep(for: .seconds(1))
                await prepareStationNotice()
            }
            return
        }
        #endif
        guard !demo, StationOffer.appUpdated(lastLaunched: last, current: current) else { return }
        Task { await prepareStationNotice() }
    }

    private func prepareStationNotice() async {
        let deadline = Date().addingTimeInterval(CoreValues.current.stationNoticeWait)
        // Le premier tour du sondage dit qui est en ligne sur le réseau.
        while !demo, lastPoll == .distantPast, Date() < deadline { try? await Task.sleep(for: .milliseconds(250)) }
        let targets = hosts.filter { h in
            let s = status[h.id]
            return s?.online == true && s?.away != true && mayUpdateStation(h)
        }
        if !demo { for h in targets { startStationCheck(h) } }
        while targets.contains(where: { stationChecking.contains($0.id) }), Date() < deadline { try? await Task.sleep(for: .milliseconds(250)) }
        guard let notice = makeStationNotice() else { return }
        if sessionOpen { pendingStationNotice = notice } else { stationNotice = notice }
    }

    private func makeStationNotice() -> StationNotice? {
        let lines = ordered.compactMap { h -> StationNotice.Line? in
            stationOffer(h, inSession: false).noticeVersion.map { StationNotice.Line(hostID: h.id, name: h.name, version: $0) }
        }
        return lines.isEmpty ? nil : StationNotice(lines: lines, app: StationOffer.appVersion)
    }

    /// Retour à l'accueil après une session : l'avis qui l'attendait, s'il a
    /// encore une Station à mettre à jour.
    func showPendingStationNotice() {
        guard pendingStationNotice != nil else { return }
        pendingStationNotice = nil
        stationNotice = makeStationNotice()
    }

    func setNoticeLine(_ id: UUID, _ state: StationNotice.Line.State) {
        guard var n = stationNotice, let i = n.lines.firstIndex(where: { $0.hostID == id }) else { return }
        n.lines[i].state = state
        stationNotice = n
    }

    /// « Mettre à jour » d'une ligne (ou « Mettre à jour la Station », ou
    /// « Mettre à jour quand même » avec `force`) : le flux des réglages,
    /// suivi jusqu'à la fin dans la ligne.
    func noticeUpdate(_ id: UUID, force: Bool = false) async {
        guard let host = host(id), stationNotice?.contains(id) == true else { return }
        if stationTasks[id]?.working == false { stationTasks[id] = nil }
        setNoticeLine(id, .updating)
        updateStation(host, force: force)
        while stationTasks[id]?.working == true { try? await Task.sleep(for: .seconds(1)) }
        guard let line = stationNotice?.lines.first(where: { $0.hostID == id }) else { return }
        switch stationTasks[id] {
        case .done?: setNoticeLine(id, .done)
        case let .failed(text)?: setNoticeLine(id, .failed(text))
        default:
            // Refus « en session » : la ligne le dit déjà (`askStationConfirm`).
            if line.state == .updating { setNoticeLine(id, viaRelay(id) ? .failed(StationText.viaRelay) : .pending) }
        }
    }

    /// « Tout mettre à jour » : l'une après l'autre ; un refus laisse sa ligne
    /// (« Mettre à jour quand même ») et passe à la suivante.
    func noticeUpdateAll() {
        guard var n = stationNotice, !n.busy else { return }
        n.updatingAll = true
        stationNotice = n
        Task {
            for line in n.lines where line.state != .done {
                if case .inSession = line.state { continue }
                await noticeUpdate(line.hostID)
            }
            if var n = stationNotice {
                n.updatingAll = false
                stationNotice = n
            }
        }
    }

    /// « Plus tard » : « Plus tard » pour chaque Station de la liste ;
    /// « Fermer » quand tout est à jour.
    func noticeDismiss() {
        guard let n = stationNotice else { return }
        for line in n.lines where line.state != .done {
            var m = stationMemory[line.hostID] ?? .init()
            m.snooze(line.version)
            setStationMemory(m, for: line.hostID)
        }
        stationNotice = nil
    }
}

#if DEBUG
// MARK: - Démonstration

/// Ordinateurs de démonstration, pour vérifier les écrans sans Station
/// (`-demo YES`, en Debug ; préférences à part, rien sur le réseau) :
///
/// - « Tour du bureau », en ligne, avec une dernière session complète ;
/// - « Atelier », hors ligne ;
/// - « Mac mini du studio », en ligne, jamais ouvert, sans dernière session.
///
/// Arguments : `-demoEmpty YES` (aucun ordinateur), `-demoState online|offline|searching`
/// (état de tous), `-demoStation current|update|setup|old|installing` (Station de la Tour),
/// `-demoProblem password|certificate`, `-stationInSession YES` (confirmation au premier essai).
extension HostStore {
    func loadDemo() {
        for h in hosts { remove(h) }
        let args = UserDefaults.standard
        guard !args.bool(forKey: "demoEmpty") else { return }
        var tour = Host(name: "Tour du bureau", address: "192.168.1.42", consolePort: 9443, username: "camille")
        tour.consoleFingerprint = "sha256:7f3a9c21b04e5d88a1c2e3f405162738495a6b7c8d9e0f1a2b3c4d5e6f708192"
        let yesterday = Calendar.current.date(byAdding: .day, value: -1, to: Date())!.addingTimeInterval(-3600)
        tour.lastSession = yesterday
        tour.lastLatencyMs = 8.9
        tour.lastLatencyP95Ms = 14.2
        tour.lastDuration = 42 * 60
        (tour.lastWidth, tour.lastHeight, tour.lastRefresh, tour.lastCodec, tour.lastMbps) = (2560, 1440, 120, .hevc, 80)
        tour.wake = [WakeTarget(mac: "3C:7C:3F:12:AB:CD", ipv4: "192.168.1.42", broadcast: "192.168.1.255", kind: "ethernet", armed: true)]
        // `-demoCodec pyrowave` : PyroWave choisi à la main pour la Tour (réglages « Format vidéo »).
        if let codec = args.string(forKey: "demoCodec").flatMap(VideoCodec.init(rawValue:)) {
            tour.settings.codec = codec
            tour.settings.profile = nil
        }
        var atelier = Host(name: "Atelier", address: "10.8.0.12", consolePort: 9443, username: "camille")
        atelier.wake = [WakeTarget(mac: "D8:BB:C1:04:5E:72", ipv4: "10.8.0.12", broadcast: "10.8.0.255", kind: "ethernet")]
        atelier.lastSession = Date().addingTimeInterval(-3 * 86400)
        atelier.lastLatencyMs = 11.4
        atelier.lastLatencyP95Ms = 19.8
        atelier.lastDuration = 75 * 60
        (atelier.lastWidth, atelier.lastHeight, atelier.lastRefresh, atelier.lastCodec, atelier.lastMbps) = (1920, 1080, 60, .h264, 45)
        var studio = Host(name: "Mac mini du studio", address: "192.168.1.20", consolePort: 9443, username: "Apple-TV-1234")
        studio.pairedByCode = true
        studio.settings.apply(.bureau)
        for h in [tour, atelier, studio] { add(h, password: "demo") }

        let station: StationInfo? = switch args.string(forKey: "demoStation") ?? "current" {
        case "update", "updating": StationInfo(version: "0.5.0", updateAvailable: true, updateVersion: "0.5.1", installable: true)
        case "setup": StationInfo(version: "0.5.0", updateAvailable: true, updateVersion: "0.6.0", requiresSetup: true)
        case "installing": StationInfo(version: "0.5.0", updateAvailable: true, updateVersion: "0.5.1", installable: true, installing: true)
        case "old": nil
        default: StationInfo(version: "0.5.0")
        }
        let state = args.string(forKey: "demoState") ?? "online"
        let problem: HostProblem? = switch args.string(forKey: "demoProblem") {
        case "password": .passwordRefused
        case "certificate": .certificateChanged
        default: nil
        }
        func put(_ h: Host, online: Bool, _ info: HostInfo, problem: HostProblem? = nil) {
            switch state {
            case "searching": setDemoStatus(nil, for: h.id)
            case "offline": setDemoStatus(HostStatus(online: false, info: info), for: h.id)
            // `-demoState away` : joignables seulement par le relais, « Hors de chez vous ».
            case "away": setDemoStatus(HostStatus(online: online, info: info, away: online), for: h.id)
            default: setDemoStatus(HostStatus(online: online, info: info, problem: problem), for: h.id)
            }
        }
        // HDR : la Tour le propose (`-demoHDROffer off|windows|encoder` : la raison
        // de la puce inactive), l'Atelier est sous Windows 10, le Studio n'en a pas.
        let tourHDR = args.string(forKey: "demoHDROffer").map { HDROffer(available: false, reason: HDROffer.Reason(rawValue: $0)) } ?? HDROffer(available: true)
        // PyroWave : `-demoPyroWaveOffer on|off` (ou `-demoPyroWave wifi|relay`) : la Tour le connaît, le propose ou non.
        let tourPyroWave: PyroWaveOffer? = (args.string(forKey: "demoPyroWaveOffer") ?? args.string(forKey: "demoPyroWave").map { _ in "on" })
            .map { PyroWaveOffer(available: $0 == "on", reason: $0 == "on" ? nil : "off") }
        put(tour, online: true, HostInfo(hostname: tour.name, gpu: "NVIDIA GeForce RTX 4080", av1: true, os: "Windows 11 Pro 24H2",
                                          adminVersion: station?.version ?? "0.4.9", station: station, hdr: tourHDR, pyrowave: tourPyroWave), problem: problem)
        put(atelier, online: false, HostInfo(hostname: atelier.name, gpu: "AMD Radeon RX 7800 XT", os: "Windows 10 Pro 22H2",
                                              adminVersion: "0.5.0", station: StationInfo(version: "0.5.0"), hdr: HDROffer(available: false, reason: .windows)))
        put(studio, online: true, HostInfo(hostname: studio.name, gpu: "Apple M4", virtualDisplay: false, os: "macOS 26.1",
                                            adminVersion: "0.5.0", station: StationInfo(version: "0.5.0")))
        if args.string(forKey: "demoStation") == "restarting" { stationTasks[tour.id] = .restarting(since: Date()) }
        if args.string(forKey: "demoStation") == "updating" { stationTasks[tour.id] = .updating(version: "0.5.1", since: Date()) }
    }
}
#endif

// MARK: - PyroWave

/// Les textes de PyroWave (docs/link-ui.md, « PyroWave ») : « Format vidéo »,
/// avertissements, bandeau et puce de session, statistiques. La raison
/// « {cet appareil} ne sait pas décoder PyroWave. » est dans chaque app.
enum PyroWaveText {
    static var name: String { "PyroWave" }
    /// Aide de « Format vidéo », PyroWave choisi.
    static var helpChosen: String {
        String(localized: "Presque aucun délai de compression, mais 5 à 10 fois plus de débit que HEVC. Fait pour un câble Ethernet.")
    }
    /// Aide de « Format vidéo », Auto, par câble.
    static var helpAutoWired: String { String(localized: "Auto : PyroWave, car cet appareil est relié par câble. Sinon HEVC.") }
    /// Aide de « Format vidéo », Auto, sans câble (ordinateur qui le propose).
    static var helpAutoWireless: String { String(localized: "Auto : HEVC. PyroWave est pris seulement quand cet appareil est relié par câble.") }
    /// Avertissement sous le choix : en Wi-Fi, ou par le relais.
    static func warning(_ link: PyroWaveLink) -> String? {
        switch link {
        case .cable: return nil
        case .wifi: return String(localized: "En Wi-Fi, PyroWave peut saccader : il lui faut environ 300 Mbit/s en 1080p. Gardez « Auto » si vous n'êtes pas sûr.")
        case .relay: return String(localized: "Hors de chez vous, PyroWave passe par le relais et par votre connexion Internet : l'image risque de saccader. Gardez « Auto » si vous n'êtes pas sûr.")
        }
    }
    /// Titre du bandeau du début de session et puce ambre de la barre.
    static func chip(_ link: PyroWaveLink) -> String {
        link == .relay ? String(localized: "PyroWave hors de chez vous") : String(localized: "PyroWave en Wi-Fi")
    }
    /// Titre du bandeau quand le réseau sature en PyroWave (avis du cœur,
    /// docs/debit-automatique.md) ; même forme que celui du début.
    static var strained: String { String(localized: "Le réseau sature") }
    static var bannerBody: String { String(localized: "L'image peut saccader.") }
    static var switchToHEVC: String { String(localized: "Passer en HEVC") }
    /// Statistiques, ligne en plus.
    static var lostFrames: String { String(localized: "Images perdues") }
    /// Aide de « Texte net (4:4:4) » avec PyroWave.
    static var sharpText: String { String(localized: "Avec PyroWave, presque sans coût : seul le débit monte.") }
    /// Valeur inactive : la Station ne le propose pas.
    static func notOffered(_ name: String) -> String { String(localized: "\(name) ne propose pas PyroWave.") }
}
