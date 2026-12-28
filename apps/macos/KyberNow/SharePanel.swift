// KyberNow Share, côté hôte (docs/link-ui.md, « Partage ») : « Partager » dans
// la barre de session (présenté comme les autres menus de la barre) ouvre le
// partage de l'écran principal et son panneau : le code, « Copier le lien »,
// le QR code, les invités et ce qu'on peut faire de chacun, « Nouveau code »,
// « Arrêter le partage ». Un partage ouvert se voit dans la barre (pastille
// « 2 invités », qui rouvre le panneau). Le partage est propre à la session :
// il est dans `SessionController.share`, mis à jour par le signe de vie du cœur.

import AppKit
import KyberKit
import SwiftUI

/// Sous l'aide du partage ou du code de prêt, l'état du relais
/// (docs/link-ui.md) : « Préparation du lien hors de chez vous… » avec
/// l'indicateur d'attente (10 s au plus), ou, relais réglé mais pas joint,
/// « Pas encore joignable hors de chez vous. » ; rien sans relais ou relais joint.
struct RelayLinkNote: View {
    let relay: ShareState.Relay?

    var body: some View {
        if relay == .connecting {
            HStack(spacing: 8) {
                ProgressView().controlSize(.small)
                Text(ShareText.relayConnecting).font(Theme.sans(12.5)).foregroundStyle(Theme.faint)
                    .fixedSize(horizontal: false, vertical: true)
            }
        } else if relay == .unreachable {
            Text(ShareText.relayUnreachable).font(Theme.sans(12.5)).foregroundStyle(Theme.faint)
                .fixedSize(horizontal: false, vertical: true)
        }
    }
}

/// Le QR code du lien des apps (`kybernow://join…`) d'un partage ou d'un code
/// de prêt, net, sur fond blanc ; `waiting` : le lien du relais se prépare, le
/// QR code l'attend.
struct LinkQR: View {
    let link: String
    var waiting = false
    @State private var cache: (link: String, image: CGImage)?

    var body: some View {
        let image = waiting ? nil : cache?.link == link ? cache?.image : Share.qrImage(for: link)
        Group {
            if let image {
                Image(decorative: image, scale: 1)
                    .interpolation(.none)
                    .resizable()
                    .aspectRatio(1, contentMode: .fit)
                    .frame(width: 128, height: 128)
                    .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                    .accessibilityElement()
                    .accessibilityLabel(ShareText.qrLabel)
                    .onAppear { if cache?.link != link { cache = (link, image) } }
            } else {
                RoundedRectangle(cornerRadius: 8, style: .continuous).fill(Theme.well).frame(width: 128, height: 128)
                    .overlay { if waiting { ProgressView().controlSize(.small) } }
            }
        }
    }
}

#if DEBUG
/// Démonstration : le panneau de l'hôte et l'écran « Rejoindre » dessinés dans
/// un PNG, sans fenêtre à l'écran (comme `-demoSnapshot`).
@MainActor
enum SharePanelDemo {
    static func render(session: SessionController, to path: String) {
        let view = SharingPanel(facts: session.sharingFacts, close: {}) { _ in }.environment(\.kn, KNPalette(dark: true, tint: session.host.crystal)).environment(\.colorScheme, .dark)
        write(view, width: 420, to: path)
    }

    /// Les textes des deux droits en clair, pour les relire sans fenêtre : pour
    /// chacun des quatre rôles, le libellé de l'invité, ce que dit la barre,
    /// son icône et les boutons de l'hôte (avec le rôle que chacun demande) ;
    /// puis l'avis de chacun des douze changements de droits.
    static func texts() -> String {
        let roles: [ShareRole] = [.spectator, .player, .kbm, .playerKbm]
        var lines: [String] = []
        for role in roles {
            lines.append("\(ShareText.guest("Léa", role)) | barre : \(ShareText.role(role)) | icône : \(ShareText.icon(role))")
            for action in ShareHostModel.roleActions(for: role) { lines.append("    \(action.title) → \(role.with(action.right, on: action.on))") }
        }
        lines.append("")
        for from in roles {
            for to in roles where from != to {
                lines.append("\(from) → \(to) : \(ShareText.roleNotice(to, previous: from) ?? "(aucun avis)")")
            }
        }
        return lines.joined(separator: "\n")
    }

    static func renderJoin(to path: String, app: AppModel, waiting: Bool = false) {
        write(JoinSheet(initialLink: nil, demoWaiting: waiting).environmentObject(app), width: 640, to: path)
    }

    /// Le panneau « Partager » d'une session d'hôte sans fenêtre (le premier
    /// ordinateur de l'accueil), avec ou sans invités.
    static func renderPanel(app: AppModel, guests: Bool, relay: ShareState.Relay? = nil, requests: Int = 0, to path: String) async {
        guard let host = app.store.ordered.first else { return }
        let session = SessionController(host: host, store: app.store, opening: .first(home: nil)) { _ in }
        session.share.demo = true
        await session.share.openIfNeeded()
        session.share.demoSetRelay(relay)
        if requests > 0 {
            // Hors de chez soi : des demandes venues par le relais, sans place d'invité.
            session.share.demoAddGuest(name: "Léa", app: "ios", pending: true, viaRelay: true)
            if requests > 1 { session.share.demoAddGuest(name: "Hugo", app: "tvos", pending: true, viaRelay: true) }
            // Un invité accepté venu par le relais, et un autre du réseau.
            session.share.demoAddGuest(name: "Sam", app: "android", role: .player, viaRelay: true)
            session.share.demoAddGuest(name: "Zoé", app: "mac", role: .kbm)
        }
        if guests {
            // Léa et Sam reçoivent une image à part (leur qualité se voit), Hugo suit
            // l'hôte, Zoé n'a rien de su encore : seules les images à part se montrent.
            session.share.demoAddGuest(name: "Léa", app: "ios", role: .player, image: ShareImage.demo("1080p60", 1920, 1080, 60, follows: false))
            session.share.demoAddGuest(name: "Hugo", app: "tvos", image: ShareImage.demo("host", 2560, 1440, 120, follows: true))
            session.share.demoAddGuest(name: "Sam", app: "web", role: .playerKbm, image: ShareImage.demo("720p30", 1280, 720, 30, follows: false))
            session.share.demoAddGuest(name: "Zoé", app: "mac", role: .kbm, image: ShareImage.demo("auto"))
        }
        render(session: session, to: path)
    }

    /// La session d'un invité sans fenêtre à un moment donné : `end` (retiré du
    /// partage : la raison reste dans la capsule), `lag` ou `limit` (l'avis de
    /// la Station sur l'image : plus légère, ou plus d'image à part possible),
    /// puis l'avis bref d'un changement de droits : `play` (spectateur à qui
    /// l'hôte donne les
    /// manettes), `kbm` (joueur à qui il donne le clavier et la souris),
    /// `watch` (joueur ramené en spectateur), `unpads` (joueur avec clavier et
    /// souris, manettes reprises), `unkbm` (le clavier et la souris repris).
    static func renderGuestMoment(_ moment: String, app: AppModel, to path: String) async {
        let (start, next): (ShareRole, ShareRole) = switch moment {
        case "lag", "limit": (.player, .player)
        case "play": (.spectator, .player)
        case "kbm": (.player, .playerKbm)
        case "watch": (.player, .spectator)
        case "unpads": (.playerKbm, .kbm)
        case "unkbm": (.playerKbm, .player)
        default: (.player, .player)
        }
        let session = SessionController(guest: ShareFound(demoComputer: "PC-DE-MATTHIEU", host: "Matthieu", role: start), store: app.store,
                                        opening: .first(home: nil)) { _ in }
        session.demoHeadless()
        if moment == "end" {
            session.demoShareEnded(removed: true)
        } else if moment == "lag" || moment == "limit" {
            // L'avis de la Station sur l'image : en retard (plus légère), ou plus d'image à part possible.
            session.setBar(false)
            let shown = moment == "lag" ? ShareImage.demo("1080p60", 1920, 1080, 30, follows: false) : ShareImage.demo("host", 1920, 1080, 60, follows: false)
            let notice = moment == "lag" ? "Image allégée pour suivre." : "L'ordinateur ne peut pas faire une image de plus : vous recevez 1080p · 60 Hz."
            session.demoShareImage(shown, notice: notice)
        } else {
            session.setBar(false)
            session.demoRoleChanged(next)
        }
        // L'avis s'affiche au tour suivant de la boucle.
        try? await Task.sleep(for: .milliseconds(700))
        let view = ZStack(alignment: .top) {
            Color(white: 0.12)
            SessionChrome(session: session)
        }
        .frame(width: 1200, height: 420)
        write(view, width: 1200, to: path)
    }

    /// La barre de session, ouverte, d'une session sans fenêtre : l'hôte
    /// (`host`, deux invités), ou un invité (`spectator`, `player`, `kbm`, `player_kbm`).
    static func renderBar(kind: String, app: AppModel, to path: String) async {
        let session: SessionController
        // `host-relay` et `player-relay` : la session passe par le relais (puce « Par le relais »),
        // et l'hôte a deux demandes en attente (pastille « 2 demandes »).
        let relay = kind.hasSuffix("-relay")
        let kind = relay ? String(kind.dropLast("-relay".count)) : kind
        if kind == "host" {
            guard let host = app.store.ordered.first else { return }
            session = SessionController(host: host, store: app.store, opening: .first(home: nil)) { _ in }
            session.share.demo = true
            await session.share.openIfNeeded()
            session.share.demoAddGuest(name: "Léa", app: "ios", role: .player, viaRelay: relay)
            session.share.demoAddGuest(name: "Hugo", app: "tvos")
            if relay {
                session.share.demoAddGuest(name: "Sam", app: "android", pending: true, viaRelay: true)
                session.share.demoAddGuest(name: "Zoé", app: "mac", pending: true, viaRelay: true)
            }
        } else {
            let role: ShareRole = switch kind {
            case "player": .player
            case "kbm": .kbm
            case "player_kbm": .playerKbm
            default: .spectator
            }
            session = SessionController(guest: ShareFound(demoComputer: "PC-DE-MATTHIEU", host: "Matthieu", role: role, viaRelay: relay), store: app.store,
                                        opening: .first(home: nil)) { _ in }
        }
        session.demoHeadless()
        if relay { session.demoPath(RouteInfo(transport: .relay, relay: Relay.defaultServer, rttClient: 24, rttStation: 11)) }
        // Un invité : la qualité reçue dans la barre (« 1080p · 60 Hz »).
        if kind != "host" { session.demoShareImage(ShareImage.demo("1080p60", 1920, 1080, 60, follows: false)) }
        let view = ZStack(alignment: .top) {
            Color(white: 0.12)
            SessionChrome(session: session)
        }
        .frame(width: 1500, height: 170)
        write(view, width: 1500, to: path)
    }

    private static func write<V: View>(_ view: V, width: CGFloat, to path: String) {
        let host = NSHostingView(rootView: view)
        let height = host.fittingSize.height
        host.frame = NSRect(x: 0, y: 0, width: width, height: max(height, 100))
        let window = NSWindow(contentRect: host.frame, styleMask: [.borderless], backing: .buffered, defer: false)
        window.appearance = NSAppearance(named: .darkAqua)
        window.contentView = host
        host.layoutSubtreeIfNeeded()
        guard let rep = host.bitmapImageRepForCachingDisplay(in: host.bounds) else { return }
        host.cacheDisplay(in: host.bounds, to: rep)
        try? rep.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: path))
    }
}
#endif
