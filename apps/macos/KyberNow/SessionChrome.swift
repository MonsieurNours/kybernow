// Ce qui se dessine par-dessus le passage et l'image (maquettes « App · Le
// passage » et « App · En session » ; docs/link-ui.md) : la capsule de la
// connexion (ses trois étapes, l'échec, la reconnexion, la fin), les rappels
// d'événements, la barre au survol (avec le menu « Ordinateurs » et « Garder
// le son », plusieurs ordinateurs). Dès la première image, rien ne s'affiche
// de lui-même : la barre et les statistiques viennent à la demande.

import AppKit
import KyberKit
import SwiftUI

/// Couche SwiftUI posée sur l'image : elle laisse passer clics et mouvements
/// vers l'ordinateur, sauf pendant l'attente, la fin, ou sur la barre ouverte.
final class ChromeHostingView: NSHostingView<SessionChrome> {
    weak var session: SessionController?

    override func hitTest(_ point: NSPoint) -> NSView? {
        guard let session else { return nil }
        if session.chromeCapturesAll { return super.hitTest(point) }
        let local = convert(point, from: superview)
        let fromTop = isFlipped ? local.y : bounds.height - local.y
        // L'avis d'une demande (« Léa demande à rejoindre. », « Léa veut
        // emprunter l'ordinateur ») prend les clics : il ouvre le panneau du
        // partage ou du prêt (MAC-11).
        if session.hint?.takesClick == true, !session.barVisible,
           session.hintRect.insetBy(dx: -4, dy: -4).contains(CGPoint(x: local.x, y: fromTop)) {
            return super.hitTest(point)
        }
        // La proposition « adapter à cet écran » prend les clics, le reste passe.
        if session.screenOfferShown, !session.barVisible,
           session.screenOfferRect.insetBy(dx: -4, dy: -4).contains(CGPoint(x: local.x, y: fromTop)) {
            return super.hitTest(point)
        }
        // Le bandeau de PyroWave (« Passer en HEVC », croix) prend les clics.
        if session.pyrowaveBanner, !session.barVisible,
           session.pyrowaveBannerRect.insetBy(dx: -4, dy: -4).contains(CGPoint(x: local.x, y: fromTop)) {
            return super.hitTest(point)
        }
        // Le panneau des mesures laisse tout passer, sauf son bouton de fermeture.
        if session.statsPanel, session.statsCloseRect.insetBy(dx: -4, dy: -4).contains(CGPoint(x: local.x, y: fromTop)) {
            return super.hitTest(point)
        }
        guard session.barVisible else { return nil }
        // Barre ouverte par le bouton flottant : son rectangle seul.
        if let rect = session.barHitRect {
            return rect.contains(CGPoint(x: local.x, y: fromTop)) ? super.hitTest(point) : nil
        }
        return fromTop < session.barHeight ? super.hitTest(point) : nil
    }
}

struct SessionChrome: View {
    @ObservedObject var session: SessionController
    /// Repère de tous les rectangles mesurés (barre, fermeture des
    /// statistiques, capsule « adapter ») : la vue de session, origine en haut
    /// à gauche, comme le test de `ChromeHostingView.hitTest` et la position du
    /// pointeur. L'espace global de SwiftUI, pas un espace nommé sur la
    /// composition : celui-ci commence sous les zones de sécurité (barre de
    /// titre masquée en fenêtre, encoche en plein écran) et décalerait tout.
    static let space = CoordinateSpace.global

    private var streaming: Bool { session.phase == .streaming }

    /// Bandeau de PyroWave en Wi-Fi ou par le relais (docs/link-ui.md).
    @ViewBuilder private var pyrowaveBanner: some View {
        if streaming, session.pyrowaveBanner {
            Group {
                if session.autoNetworkBanner {
                    // Profil Auto, autre réseau que celui du test : « Refaire le test ».
                    PyroWaveBanner(title: AutoText.otherNetwork, message: AutoText.otherNetworkText, warn: false,
                                   actionLabel: AutoText.again, action: { session.runAutoTest() }, close: { session.closePyroWaveBanner() })
                } else {
                    let hevc: (() -> Void)? = session.isVisitor ? nil : { session.switchToHEVC() }
                    PyroWaveBanner(title: session.pyrowaveBannerTitle, message: PyroWaveText.bannerBody, warn: true,
                                   actionLabel: PyroWaveText.switchToHEVC, action: hevc, close: { session.closePyroWaveBanner() })
                }
            }
                .background(GeometryReader { g in
                    Color.clear.preference(key: PyroWaveBannerRectKey.self, value: g.frame(in: Self.space))
                })
                .transition(.move(edge: .top).combined(with: .opacity))
        }
    }

    var body: some View {
        ZStack(alignment: .top) {
            // Le voyant de la caméra (docs/link-ui.md) : barre fermée, tant
            // qu'elle part, une petite capsule en haut à gauche, sans rien d'autre.
            if !session.barVisible, session.cameraState == .sending {
                HStack {
                    Text(CameraText.indicator)
                        .font(Theme.sans(11, .semibold))
                        .foregroundStyle(Theme.dangerText)
                        .padding(.horizontal, 8)
                        .frame(height: 20)
                        .background(Color.black.opacity(0.55), in: Capsule())
                        .allowsHitTesting(false)
                    Spacer()
                }
                .padding(.top, 10)
                .padding(.leading, 10)
            }
            // Le trait de repère du bord haut n'est pas ici : il est tracé dans
            // l'image même (VideoRenderer), pour se voir sans couche SwiftUI.
            if !session.barVisible {
                VStack(spacing: 10) {
                    if streaming, let hint = session.hint {
                        if case let .lendRequest(text) = hint {
                            // Se choisit : il ouvre le panneau du prêt (la barre, puis « Prêter l'ordinateur… »).
                            Button { session.openLendPanel() } label: { HintToast(hint: .lendRequest(text)) }
                                .buttonStyle(.plain)
                                .background(GeometryReader { g in
                                    Color.clear.preference(key: HintRectKey.self, value: g.frame(in: Self.space))
                                })
                                .transition(.move(edge: .top).combined(with: .opacity))
                        } else if case let .request(text) = hint {
                            // Se choisit : il ouvre le panneau du partage (la barre, puis « Partager »).
                            Button { session.openSharePanel() } label: { HintToast(hint: .request(text)) }
                                .buttonStyle(.plain)
                                .background(GeometryReader { g in
                                    Color.clear.preference(key: HintRectKey.self, value: g.frame(in: Self.space))
                                })
                                .transition(.move(edge: .top).combined(with: .opacity))
                        } else {
                            HintToast(hint: hint)
                                .transition(.move(edge: .top).combined(with: .opacity))
                                .allowsHitTesting(false)
                        }
                    }
                    pyrowaveBanner
                    if streaming, session.screenOfferShown, let offer = session.screenOffer {
                        ScreenOfferToast(offer: offer, adapt: session.adaptToScreen, later: session.dismissScreenOffer)
                            .background(GeometryReader { g in
                                Color.clear.preference(key: ScreenOfferRectKey.self, value: g.frame(in: Self.space))
                            })
                            .transition(.move(edge: .top).combined(with: .opacity))
                    }
                }
                .padding(.top, 14)
            }
            // La barre de la 0.90 : montée pendant sa fermeture, absente ensuite.
            if session.cristalBar {
                KNSurface(shown: session.barVisible, space: "kn.session", chamfer: KN.Chamfer.session) {
                    SessionBar(session: session, sessions: AppModel.shared.sessions).cristal
                }
                .frame(maxWidth: .infinity)
                .ignoresSafeArea()
            } else if session.barVisible {
                if let anchor = session.barAnchor {
                    // Bouton flottant : la barre en colonne, à côté de lui, du
                    // côté où il y a de la place, sans sortir de l'image.
                    // Placée par la mise en page (repères d'alignement, à sa
                    // taille même) : la mesure de la barre (`barRect`) dit sa
                    // vraie place.
                    GeometryReader { g in
                        let column = FloatingBarPlacement.column(anchor: anchor, area: g.size)
                        ZStack(alignment: .topLeading) {
                            Color.clear
                            SessionBar(session: session, sessions: AppModel.shared.sessions)
                                .environment(\.barColumn, column)
                                .alignmentGuide(.leading) { d in -FloatingBarPlacement.x(width: d.width, anchor: anchor, area: g.size, edge: column.edge) }
                                .alignmentGuide(.top) { d in -FloatingBarPlacement.y(height: d.height, anchor: anchor, area: g.size) }
                        }
                        .frame(width: g.size.width, height: g.size.height, alignment: .topLeading)
                    }
                    // Le repère de la vue de session entier, comme la place du bouton.
                    .ignoresSafeArea()
                    .transition(.opacity)
                } else {
                    SessionBar(session: session, sessions: AppModel.shared.sessions)
                        .padding(.top, 14)
                        .transition(.move(edge: .top).combined(with: .opacity))
                }
            }
            // La connexion, l'échec et la fin, à côté du bloc de cristal (0.90).
            ConnectionStage(session: session)
            PassageCapsule(session: session, sessions: AppModel.shared.sessions)
                .frame(maxHeight: .infinity, alignment: .bottom)
                .padding(.bottom, 92)
            // « ⌃⌥⌘/ : tous les raccourcis », en bas de l'image (docs/link-ui.md, « Avis à chaque session »).
            if streaming, let reminder = session.shortcutsReminder, session.shortcuts == nil {
                ShortcutsReminderToast(reminder: reminder)
                    .allowsHitTesting(false)
                    .frame(maxHeight: .infinity, alignment: .bottom)
                    .padding(.bottom, 16)
                    .transition(.move(edge: .bottom).combined(with: .opacity))
            }
            if streaming, session.statsPanel {
                StatsPanelFrame {
                    StatsPanel(stats: session.stats, history: session.statsHistory, audio: session.audioStats,
                               sessionLosses: session.sessionLosses, close: session.toggleStatsPanel, screens: session.screenCount,
                               route: session.path, hdr: session.hdrStreaming,
                               pyrowave: session.receivedCodec == .pyrowave, lowered: session.lowered,
                               camera: session.cameraStatsLine)
                }
                .transition(.opacity.combined(with: .offset(x: 24)))
            }
            // La liste des raccourcis, centrée sur l'image ; elle prend tous les clics.
            if streaming, let sheet = session.shortcuts {
                ShortcutsOverlay(sheet: sheet, close: session.closeShortcuts)
            }
        }
        // Toute la fenêtre : la barre en haut (dans la bande où la vue de
        // session laisse passer les clics), la capsule en bas, les mesures
        // en bas à droite.
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .onPreferenceChange(StatsCloseRectKey.self) { rect in session.statsCloseRect = rect }
        .onPreferenceChange(SessionBarRectKey.self) { rect in
            // Sans barre, la valeur retombe à zéro : la dernière mesure reste.
            if rect != .zero { session.barRect = rect }
        }
        .onPreferenceChange(GlassMenuOpenKey.self) { open in session.barMenuOpen = open }
        .onPreferenceChange(ScreenOfferRectKey.self) { rect in session.screenOfferRect = rect }
        .onPreferenceChange(HintRectKey.self) { rect in session.hintRect = rect }
        .onPreferenceChange(PyroWaveBannerRectKey.self) { rect in session.pyrowaveBannerRect = rect }
        .animation(Theme.easeOut, value: session.screenOfferShown)
        .animation(Theme.easeOut, value: session.pyrowaveBanner)
        .animation(Theme.easeOut, value: session.barVisible)
        .animation(Theme.easeOut, value: session.statsPanel)
        .animation(Theme.easeOut, value: session.shortcuts != nil)
        .animation(Theme.easeOut, value: session.shortcutsReminder)
        .coordinateSpace(.named("kn.session"))
        .environment(\.kn, KNPalette(dark: true, tint: session.host.crystal))
        .preferredColorScheme(.dark)
    }
}

extension SessionController {
    /// La barre de la 0.90 : l'hôte, barre en haut. Le bouton flottant, un
    /// invité, un ami et la conduite à la manette gardent la leur (étape 3).
    var cristalBar: Bool { !isGuest && !isBorrower && !padMode && barAnchor == nil }
}

/// La place de la colonne ouverte par le bouton flottant (docs/link-ui.md,
/// « Bouton flottant », « Clic »), dans le repère de la vue de session
/// (origine en haut à gauche).
enum FloatingBarPlacement {
    /// Entre le bouton et la colonne.
    static let gap: CGFloat = 8
    /// Au moins ceci entre la colonne et le haut ou le bas de l'image.
    static let edge: CGFloat = 8

    /// À droite du bouton quand il est dans la moitié gauche de l'image, à
    /// gauche sinon ; elle défile au-delà de la hauteur de l'image.
    static func column(anchor: CGRect, area: CGSize) -> BarColumn {
        BarColumn(edge: anchor.midX < area.width / 2 ? .trailing : .leading, maxHeight: max(80, area.height - 2 * edge))
    }

    /// À 8 points du bouton, de son côté ; ramenée dans la largeur de l'image.
    static func x(width: CGFloat, anchor: CGRect, area: CGSize, edge side: Edge) -> CGFloat {
        let x = side == .trailing ? anchor.maxX + gap : anchor.minX - gap - width
        return min(max(x, 0), max(0, area.width - width))
    }

    /// Alignée sur le haut du bouton, remontée autant qu'il faut pour rester
    /// dans l'image.
    static func y(height: CGFloat, anchor: CGRect, area: CGSize) -> CGFloat {
        min(max(anchor.minY, edge), max(edge, area.height - height - edge))
    }
}

/// Le panneau des statistiques en bas à droite ; plus haut que la fenêtre, il
/// est réduit pour y tenir (il laisse passer la souris : il ne peut pas
/// défiler), et sa croix reste à l'écran.
private struct StatsPanelFrame<Content: View>: View {
    @ViewBuilder let content: () -> Content
    @State private var height: CGFloat = 0

    var body: some View {
        GeometryReader { g in
            content()
                .fixedSize(horizontal: false, vertical: true)
                .background(GeometryReader { p in
                    Color.clear
                        .onAppear { height = p.size.height }
                        .onChange(of: p.size.height) { _, new in height = new }
                })
                .scaleEffect(height > 0 ? min(1, max(0.1, (g.size.height - 40) / height)) : 1, anchor: .bottomTrailing)
                .padding(20)
                .frame(width: g.size.width, height: g.size.height, alignment: .bottomTrailing)
        }
    }
}

// MARK: - Capsule du passage

/// Les pièces de la capsule du passage, partagées par les sessions
/// d'ordinateur et les parties sur console (docs/link-ui.md, « Connexion ») :
/// le verre, les étapes, les lignes, le séparateur.
enum PassageParts {
    /// Le verre de la capsule, en bas de la fenêtre.
    static func capsule<Content: View>(@ViewBuilder _ content: () -> Content) -> some View {
        content()
            .padding(.leading, 16).padding(.trailing, 20).padding(.vertical, 14)
            .glass(16, tint: 0.55)
            .shadow(color: .black.opacity(0.4), radius: 30, y: 16)
    }

    static var divider: some View { Rectangle().fill(Color.white.opacity(0.12)).frame(width: 1, height: 38) }

    static func lines(title: String, sub: String, warn: Bool = false) -> some View {
        VStack(alignment: .leading, spacing: 3) {
            Text(title).font(Theme.sans(16, .semibold)).foregroundStyle(Theme.text)
                .contentTransition(.opacity)
            Text(sub).font(Theme.sans(13)).foregroundStyle(warn ? Theme.warnText : Theme.muted)
                .frame(maxWidth: 440, alignment: .leading)
                .fixedSize(horizontal: false, vertical: true)
        }
    }

    /// Une étape : faite (coche), en cours (points de suspension), à venir.
    static func step(_ index: Int, _ title: String, current: Int) -> some View {
        let done = index < current
        let now = index == current
        return HStack(spacing: 9) {
            Group {
                if done {
                    Icon("check", size: 12, bold: true).foregroundStyle(Theme.ok)
                } else if now {
                    ProgressView().controlSize(.mini)
                } else {
                    Circle().strokeBorder(Theme.ghost, lineWidth: 1.2).frame(width: 8, height: 8)
                }
            }
            .frame(width: 14, height: 14)
            Text(now ? title + "…" : title)
                .font(Theme.sans(14, now ? .semibold : .regular))
                .foregroundStyle(done || now ? Theme.text : Theme.faint)
        }
        .accessibilityElement(children: .combine)
    }
}

/// Ce qui se passe, en une ligne : les étapes de la connexion, l'échec, la
/// reconnexion, la fin.
private struct PassageCapsule: View {
    @ObservedObject var session: SessionController
    /// Les autres sessions : le bouton de l'échec (« Fermer » ou « Revenir à l'accueil »).
    @ObservedObject var sessions: SessionManager

    private enum Mode: Equatable { case waiting, asking, reconnecting, failed, closing, hidden }
    /// L'emprunt, avant la session (« En attente de {hôte}… »).
    private var borrowState: BorrowFlow.State? { session.borrowFlow?.state }

    private var mode: Mode {
        switch session.phase {
        // La connexion reprise en session (écrans ou profil changés) montre ses étapes.
        // Le reste se lit à côté du bloc (ConnectionStage.swift).
        case .preparing, .connecting, .starting: return session.revealedAt != nil && session.replanning ? .waiting : .hidden
        case .reconnecting: return .reconnecting
        case .streaming, .failed, .ending, .ended: return .hidden
        }
    }

    var body: some View {
        Group {
            if mode != .hidden {
                PassageParts.capsule { content }
                    .transition(.opacity.combined(with: .offset(y: 14)))
            }
        }
        .animation(Theme.easeOut, value: mode)
        .animation(Theme.easeOut, value: session.closing)
    }

    private var name: String { session.host.name }

    @ViewBuilder private var content: some View {
        HStack(spacing: 18) {
            Mark(size: 34, level: mode == .failed || (mode == .closing && session.closing.done) ? .off : .lit)
            switch mode {
            case .asking:
                // Ordinateur utilisé : l'hôte doit accepter (« Annuler » retire la demande).
                if case let .waiting(host)? = borrowState {
                    HStack(spacing: 10) {
                        ProgressView().controlSize(.small)
                        Text(LendText.waiting(host)).font(Theme.sans(16, .semibold)).foregroundStyle(Theme.text)
                    }
                    .accessibilityElement(children: .combine)
                }
                divider
                Button("Annuler") { session.end() }
                    .buttonStyle(GhostButton(height: 34))
                    .keyboardShortcut(.cancelAction)
            case .waiting:
                if session.stationRestarting {
                    // Dernier recours : la Station redémarre, puis les étapes reprennent.
                    HStack(spacing: 10) {
                        ProgressView().controlSize(.small)
                        Text(StationText.restarting).font(Theme.sans(15, .semibold)).foregroundStyle(Theme.text)
                    }
                    .accessibilityElement(children: .combine)
                } else {
                    VStack(alignment: .leading, spacing: 7) {
                        // Un invité : les mêmes étapes, titrées « Invité sur {nom} » ; un ami : « Ordinateur de {hôte} ».
                        if session.isVisitor {
                            Text(session.title).font(Theme.sans(16, .semibold)).foregroundStyle(Theme.text).lineLimit(1)
                                .padding(.bottom, 3)
                        }
                        // Un emprunt : le mode console se met en place d'abord (« Préparation de l'ordinateur »).
                        step(0, session.isBorrower ? LendText.preparing
                            : session.expectedScreens > 1 ? String(localized: "Préparation des écrans") : String(localized: "Préparation de l'écran"))
                        step(1, String(localized: "Connexion"))
                        step(2, String(localized: "Premières images"))
                    }
                }
                divider
                Button("Annuler") { session.end() }
                    .buttonStyle(GhostButton(height: 34))
                    .keyboardShortcut(.cancelAction)
            case .reconnecting:
                if case let .reconnecting(n) = session.phase {
                    lines(title: String(localized: "Reconnexion à \(name)…"), sub: String(localized: "Essai \(n). L'image revient d'elle-même."))
                }
            case .failed:
                if case let .failed(message) = session.phase {
                    VStack(alignment: .leading, spacing: 6) {
                        // La carte de fin d'un emprunt : surtitre « KyberNow Share ».
                        if session.isBorrower { Theme.eyebrow(LendText.endEyebrow) }
                        if session.shareEndText != nil || session.lendEndText != nil {
                            // Fin par le partage ou le prêt (« {hôte} a repris l'ordinateur. »), seule, sans « Reprendre la main ».
                            lines(title: message, sub: "")
                        } else if session.canComeBack {
                            // Réseau perdu pendant un emprunt : l'ami peut revenir pendant 15 min.
                            VStack(alignment: .leading, spacing: 3) {
                                lines(title: String(localized: "La connexion a échoué"), sub: message.prefix(1).uppercased() + message.dropFirst(), warn: true)
                                Text(LendText.comeBackHint).font(Theme.sans(13)).foregroundStyle(Theme.text2)
                            }
                        } else {
                            lines(title: String(localized: "La connexion a échoué"), sub: message.prefix(1).uppercased() + message.dropFirst(), warn: true)
                        }
                    }
                }
                if session.canComeBack {
                    Button(LendText.comeBack) { session.comeBack() }
                        .buttonStyle(PrimaryButton(height: 40))
                }
                // Une session suivante (ou une autre encore ouverte) : « Fermer »
                // ferme sa fenêtre, les autres sessions continuent (docs/link-ui.md).
                // La fin d'un emprunt : « Fermer » (carte de fin).
                if session.isBorrower, session.canComeBack {
                    Button(LendText.close) { session.dismissFailure() }
                        .buttonStyle(GhostButton(height: 40))
                } else if session.isBorrower {
                    Button(LendText.close) { session.dismissFailure() }
                        .buttonStyle(PrimaryButton(height: 40))
                } else if session.isFirst, sessions.all.allSatisfy({ $0 === session }) {
                    Button("Revenir à l'accueil") { session.dismissFailure() }
                        .buttonStyle(PrimaryButton(height: 40))
                } else {
                    Button("Fermer") { session.dismissFailure() }
                        .buttonStyle(PrimaryButton(height: 40))
                }
            case .closing:
                // Un invité ou un ami n'a rien changé chez l'hôte : rien à rendre à l'ordinateur.
                if session.isVisitor {
                    lines(title: String(localized: "À bientôt"), sub: "")
                } else {
                    lines(title: String(localized: "À bientôt"), sub: String(localized: "\(name) retrouve ses écrans et son son."))
                }
            case .hidden:
                EmptyView()
            }
        }
        .fixedSize()
    }

    /// Étape en cours : 0 (préparation de l'écran), 1 (connexion), 2 (premières images).
    private var current: Int {
        switch session.phase {
        case .preparing: return 0
        case .connecting: return 1
        default: return 2
        }
    }

    private var divider: some View { PassageParts.divider }

    private func lines(title: String, sub: String, warn: Bool = false) -> some View {
        PassageParts.lines(title: title, sub: sub, warn: warn)
    }

    private func step(_ index: Int, _ title: String) -> some View {
        PassageParts.step(index, title, current: current)
    }
}

/// Mesure en direct : chiffres allumés.
struct LitNumber: View {
    let text: String
    var size: CGFloat = 15

    var body: some View {
        Text(text)
            .font(Theme.mono(size, .medium))
            .foregroundStyle(Theme.accentLight)
            .shadow(color: Theme.neonCore.opacity(0.9), radius: 0.5)
            .shadow(color: Theme.accent.opacity(0.9), radius: 5)
            .shadow(color: Theme.accentFill.opacity(0.7), radius: 12)
            .contentTransition(.numericText())
    }
}

// MARK: - Écran de ce Mac changé

/// Capsule « L'écran a changé », dans le repère de la vue de session.
private struct ScreenOfferRectKey: PreferenceKey {
    static let defaultValue: CGRect = .zero
    static func reduce(value: inout CGRect, nextValue: () -> CGRect) {
        let next = nextValue()
        if next != .zero { value = next }
    }
}

/// L'avis d'une demande (« Léa demande à rejoindre. »), dans le repère de la vue de session.
private struct HintRectKey: PreferenceKey {
    static let defaultValue: CGRect = .zero
    static func reduce(value: inout CGRect, nextValue: () -> CGRect) {
        let next = nextValue()
        if next != .zero { value = next }
    }
}

/// « L'écran a changé : adapter l'image à 2560 × 1440 ? » [Adapter] [×]
private struct ScreenOfferToast: View {
    let offer: SessionController.ScreenMode
    let adapt: () -> Void
    let later: () -> Void

    var body: some View {
        HStack(spacing: 10) {
            Icon("monitor", size: 14, bold: true).foregroundStyle(Theme.accent)
            Text("L'écran a changé : adapter l'image à \(LinkFormat.dims(offer.width, offer.height)) ?")
            Button(action: adapt) {
                Text("Adapter")
                    .lineLimit(1).fixedSize()
                    .font(Theme.sans(12.5, .semibold))
                    .foregroundStyle(Theme.text)
                    .padding(.horizontal, 10)
                    .frame(height: 26)
                    .background(Theme.accentSoft, in: RoundedRectangle(cornerRadius: 7, style: .continuous))
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .help("Refaire l'écran de l'ordinateur à la définition et à la fréquence de cet écran (\(offer.refresh) Hz), puis relancer l'image")
            Button(action: later) {
                Icon("x", size: 12, bold: true)
                    .foregroundStyle(Theme.faint)
                    .frame(width: 24, height: 26)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .help("Plus tard : la proposition reste dans la barre")
            .accessibilityLabel("Plus tard")
        }
        .font(Theme.sans(12.5))
        .foregroundStyle(Theme.text2)
        .padding(.leading, 14)
        .padding(.trailing, 6)
        .toastFrame()
    }
}

extension View {
    /// Le cadre d'un avis en haut de l'image : une ligne ; dans une fenêtre
    /// étroite, le texte passe à la ligne et l'avis grandit, jamais coupé.
    func toastFrame() -> some View {
        fixedSize(horizontal: false, vertical: true)
            .padding(.vertical, 6)
            .frame(minHeight: 38)
            .glass(10, tint: 0.55)
            .padding(.horizontal, 8)
    }
}

// MARK: - PyroWave

/// Rectangle du bandeau de PyroWave, dans le repère de la vue de session.
struct PyroWaveBannerRectKey: PreferenceKey {
    static let defaultValue: CGRect = .zero
    static func reduce(value: inout CGRect, nextValue: () -> CGRect) {
        let next = nextValue()
        if next != .zero { value = next }
    }
}

/// Bandeau du début de session, PyroWave choisi en Wi-Fi ou par le relais,
/// et celui du réseau qui sature (« Le réseau sature », même forme)
/// (docs/link-ui.md, « PyroWave ») : 8 s ou la croix ; « Passer en HEVC »
/// relance l'image en HEVC pour la session seulement.
///
/// Même bandeau, discret (icône « i »), pour le profil Auto sur un autre réseau
/// que celui du test : « Refaire le test ».
private struct PyroWaveBanner: View {
    let title: String
    let message: String
    /// Ambre (PyroWave) ; sinon discret (Auto).
    let warn: Bool
    let actionLabel: String
    let action: (() -> Void)?
    let close: () -> Void

    var body: some View {
        HStack(spacing: 10) {
            Icon(warn ? "warning" : "info", size: 14, bold: true).foregroundStyle(warn ? Theme.warn : Theme.accent)
            Text(title).font(Theme.sans(12.5, .semibold)).foregroundStyle(warn ? Theme.warnText : Theme.text)
            Text(message).foregroundStyle(Theme.text2)
            if let action {
                Button(action: action) {
                    Text(actionLabel)
                        .lineLimit(1).fixedSize()
                        .font(Theme.sans(12.5, .semibold))
                        .foregroundStyle(Theme.text)
                        .padding(.horizontal, 10)
                        .frame(height: 26)
                        .background(Theme.accentSoft, in: RoundedRectangle(cornerRadius: 7, style: .continuous))
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }
            Button(action: close) {
                Icon("x", size: 12, bold: true)
                    .foregroundStyle(Theme.faint)
                    .frame(width: 24, height: 26)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(Text("Fermer"))
        }
        .font(Theme.sans(12.5))
        .padding(.leading, 14)
        .padding(.trailing, 6)
        .toastFrame()
    }
}

// MARK: - Rappel

private struct HintToast: View {
    let hint: SessionController.Hint
    @Environment(\.kn) private var kn

    var body: some View {
        switch hint {
        case .mouse:
            // « ⌃⌥⌘M » dans la phrase, comme les autres raccourcis des avis.
            SessionNotice(icon: .commandes, text: [String(localized: "Souris des jeux."), "⌃⌥⌘M", String(localized: "pour reprendre le pointeur")].joined(separator: " "))
        case let .fallback(text): SessionNotice(icon: .alerte, tint: kn.warn, text: text)
        case let .notice(text): SessionNotice(icon: .displays, text: text)
        case let .request(text): SessionNotice(icon: .sessionPartage, text: text)
        case let .lendRequest(text): SessionNotice(icon: .lend, text: text)
        case let .gamepads(text): SessionNotice(icon: .pad, text: text)
        case let .arrival(text): SessionNotice(text: text)
        }
    }
}

struct Keycap: View {
    let keys: String
    init(_ keys: String) { self.keys = keys }

    var body: some View {
        Text(keys)
            .font(Theme.mono(11))
            .foregroundStyle(Theme.text)
            .padding(.horizontal, 7).padding(.vertical, 2)
            .background(Color.white.opacity(0.08), in: RoundedRectangle(cornerRadius: 5))
    }
}

// MARK: - Barre de session

/// Rectangle de la barre, dans le repère de la vue de session : la zone
/// d'ouverture a sa largeur, et la barre se referme quand le pointeur quitte
/// ce rectangle. Aussi celui de la barre d'une partie sur console.
struct SessionBarRectKey: PreferenceKey {
    static let defaultValue: CGRect = .zero
    static func reduce(value: inout CGRect, nextValue: () -> CGRect) {
        let next = nextValue()
        if next != .zero { value = next }
    }
}

private struct SessionBar: View {
    @ObservedObject var session: SessionController
    /// Les sessions ouvertes : « Garder le son » à partir de deux.
    @ObservedObject var sessions: SessionManager

    /// Anneau de focus en mode manette.
    private func ring(_ index: Int) -> some View {
        BarRing(on: session.padMode && session.padFocus == index, focus: session.padFocus)
    }

    private var mouseLabel: String {
        let choice = session.host.settings.mouse
        guard choice == .auto else { return choice.label }
        return session.mouseCaptured ? MouseChoice.game.label : MouseChoice.desktop.label
    }

    private var audioLabel: String {
        guard session.host.settings.audio != .off else { return String(localized: "Son coupé") }
        switch session.audioStats?.channels {
        case 6?: return "5.1"
        case 8?: return "7.1"
        case 2?: return String(localized: "Stéréo")
        default: return session.host.settings.audio.label
        }
    }

    private var formatLabel: String {
        var parts = [session.modeLabel.replacingOccurrences(of: " · ", with: " · ")]
        if let s = session.stats, !s.format.isEmpty {
            // Un invité reçoit le format de son image (celui de l'hôte, ou un
            // format qu'il lit si le sien ne l'est pas), pas celui de ses réglages.
            parts.append("\(LinkFormat.codec(session.imageCodec)) \(s.format.contains("4:4:4") ? "4:4:4" : "4:2:0")")
        }
        return parts.joined(separator: " · ")
    }

    /// Ouverte par le bouton flottant : en colonne (hôte seulement ; un
    /// invité ou un ami n'a pas le bouton).
    @Environment(\.barColumn) private var column
    /// La taille mesurée de la colonne : elle défile au-delà de la hauteur de l'image.
    @State private var columnSize: CGSize = .zero

    var body: some View {
        if let column, !session.isGuest, !session.isBorrower {
            columnBody(column)
        } else {
            rowBody
        }
    }

    // MARK: Colonne (bouton flottant)

    /// La barre en colonne (docs/link-ui.md, « Bouton flottant », « Clic ») :
    /// ses lignes dans le verre de la barre, à la largeur de la plus longue ;
    /// plus haute que l'image, elle défile.
    private func columnBody(_ column: BarColumn) -> some View {
        VStack(alignment: column.edge == .trailing ? .leading : .trailing, spacing: 10) {
            ScrollView(.vertical) {
                hostColumn
                    .padding(BarColumn.inset)
                    .background(GeometryReader { g in
                        Color.clear
                            .onAppear { columnSize = g.size }
                            .onChange(of: g.size) { _, new in columnSize = new }
                    })
            }
            .scrollIndicators(columnSize.height > column.maxHeight ? .automatic : .never)
            .scrollBounceBehavior(.basedOnSize)
            .frame(width: columnSize.width, height: min(columnSize.height, column.maxHeight))
            .glass(14, tint: 0.62)
            .background(GeometryReader { g in
                Color.clear.preference(key: SessionBarRectKey.self, value: g.frame(in: SessionChrome.space))
            })
            .shadow(color: .black.opacity(0.55), radius: 25, y: 14)

            if session.padMode {
                PadBanner().transition(.opacity.combined(with: .offset(y: -6)))
            }
        }
    }

    /// Les lignes : l'ordinateur, les mesures (sur deux lignes), puis le reste
    /// dans l'ordre de la barre, ses traits en séparateurs, « Se déconnecter »
    /// en dernier.
    private var hostColumn: some View {
        BarColumnStack {
            HStack(spacing: 10) {
                Mark(size: 22, level: .lit)
                Text(session.title).font(Theme.sans(14, .semibold)).foregroundStyle(Theme.text).lineLimit(1).truncationMode(.tail)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 8)
            .frame(height: 40)
            .frame(maxWidth: .infinity, alignment: .leading)
            statsColumnButton
            pyrowaveChip(compact: false)
            divider
            ComputersMenu(session: session, store: AppModel.shared.store, sessions: AppModel.shared.sessions)
            ShareBarButton(session: session, share: session.share)
            LendBarButton(session: session, lend: session.lend)
            if let recording = session.recordingShown {
                RecordingBarButton(session: session, state: recording)
            }
            relayChip(compact: false)
            divider
            GlassMenu(items: profileItems) {
                chip(icon: profileIcon, text: session.host.settings.profileLabel, tint: Theme.accent, caret: true)
            }
            .help("Profil : Jeu, Bureau, Max ou Auto")
            .overlay(ring(0))
            hdrToggle(compact: false)
            keepSound(compact: false)
            micChip(compact: false)
            cameraMenu(compact: false)
            GlassMenu(items: mouseItems, onOpen: { session.refreshPen() }) {
                chip(icon: session.mouseCaptured ? "crosshair" : "cursor", text: mouseLabel, caret: true)
            }
            .help("Souris : Auto passe en souris des jeux quand un jeu est en plein écran sur l'ordinateur (⌃⌥⌘M bascule)")
            .overlay(ring(1))
            chip(icon: "clipboard-text", text: String(localized: "Presse-papiers"))
                .opacity(session.host.settings.clipboard ? 1 : 0.45)
                .help(session.host.settings.clipboard ? "Presse-papiers partagé avec l'ordinateur (texte)" : "Presse-papiers non partagé (Réglages)")
            if session.canPickScreen {
                GlassMenu(items: screenItems) {
                    chip(icon: "monitor", text: screenLabel, caret: true)
                }
            }
            screenOffers
            divider
            let texts = Shortcuts.texts(.settings(.mac))
            Button { session.toggleShortcuts() } label: {
                chip(icon: "question", text: texts.entry)
            }
            .buttonStyle(.plain)
            .help(texts.tooltip)
            if session.canToggleFullScreen {
                Button { session.toggleFullScreen() } label: {
                    chip(icon: "corners-out", text: String(localized: "Plein écran"))
                }
                .buttonStyle(.plain)
                .help("Plein écran (⌃⌥⌘F)")
                .overlay(ring(2))
            }
            BarEndButton(title: String(localized: "Se déconnecter")) { session.end() }
                .help("Se déconnecter (⌃⌥⌘D)")
                .overlay(ring(session.padItems - 1))
        }
    }

    /// Les mesures, sur deux lignes : la latence et sa courbe, puis le format ;
    /// elles ouvrent les statistiques.
    private var statsColumnButton: some View {
        Button { session.toggleStatsPanel() } label: {
            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 10) {
                    if let ms = session.stats?.latencyMs {
                        LitNumber(text: Moment.ms(ms)).fixedSize()
                        Sparkline(values: session.latencyHistory)
                            .frame(width: 64, height: 22)
                    } else if let fps = session.stats?.fps {
                        Text(String(localized: "\(Int(fps.rounded())) i/s")).font(Theme.mono(13)).foregroundStyle(Theme.text2)
                    } else {
                        Text(verbatim: "–").font(Theme.mono(13)).foregroundStyle(Theme.faint)
                    }
                }
                Text(formatLabel).font(Theme.mono(11)).foregroundStyle(Theme.muted).lineLimit(1).truncationMode(.tail)
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 6)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(session.statsPanel ? Theme.accentSoft : .clear, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous).strokeBorder(Theme.accentLine.opacity(session.statsPanel ? 1 : 0)))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .help(session.statsPanel ? "Fermer les statistiques (⌃⌥⌘S)" : "Statistiques (⌃⌥⌘S)")
        .accessibilityLabel("Statistiques")
    }

    // MARK: Barre en ligne

    private var rowBody: some View {
        VStack(spacing: 10) {
            // Une fenêtre étroite (une session de plus, aux deux tiers de
            // l'écran) : la barre compacte, sans le format ni le texte des
            // pastilles secondaires ; si elle ne tient toujours pas (8 points
            // de marge de chaque côté), ses commandes passent une à une dans
            // « Plus », dans l'ordre de link-ui (« Menu Plus ») ; enfin les
            // derniers textes se replient (`BarFold`) et, en dernier recours,
            // la barre défile : rien ne sort jamais de la fenêtre.
            ViewThatFits(in: .horizontal) {
                row(compact: false, overflow: 0)
                ForEach(0...moreSlots.count, id: \.self) { n in
                    row(compact: true, overflow: n)
                }
                ForEach(BarFold<EmptyView>.levels, id: \.self) { n in
                    row(compact: true, overflow: moreSlots.count).environment(\.barFold, n)
                }
                ScrollView(.horizontal, showsIndicators: false) {
                    row(compact: true, overflow: moreSlots.count).environment(\.barFold, BarFold<EmptyView>.last)
                }
            }
            .frame(height: 52)
            .glass(14, tint: 0.62)
            .background(GeometryReader { g in
                Color.clear.preference(key: SessionBarRectKey.self, value: g.frame(in: SessionChrome.space))
            })
            .shadow(color: .black.opacity(0.55), radius: 25, y: 14)
            .padding(.horizontal, 8)

            if session.padMode {
                PadBanner().transition(.opacity.combined(with: .offset(y: -6)))
            }
        }
    }

    /// Les mesures en direct, qui ouvrent le panneau des statistiques.
    private func statsButton(compact: Bool) -> some View {
        Button { session.toggleStatsPanel() } label: {
            HStack(spacing: 10) {
                if let ms = session.stats?.latencyMs {
                    LitNumber(text: Moment.ms(ms))
                        .fixedSize()
                        .frame(minWidth: 58, alignment: .trailing)
                    BarFold(from: 1) {
                        Sparkline(values: session.latencyHistory)
                            .frame(width: 64, height: 22)
                    }
                } else if let fps = session.stats?.fps {
                    Text(String(localized: "\(Int(fps.rounded())) i/s")).font(Theme.mono(13)).foregroundStyle(Theme.text2)
                }
                if !compact {
                    Text(formatLabel).font(Theme.mono(11)).foregroundStyle(Theme.muted)
                }
            }
            .padding(.horizontal, 10)
            .frame(height: 36)
            .background(session.statsPanel ? Theme.accentSoft : .clear, in: RoundedRectangle(cornerRadius: 9, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 9, style: .continuous).strokeBorder(Theme.accentLine.opacity(session.statsPanel ? 1 : 0)))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .help(session.statsPanel ? "Fermer les statistiques (⌃⌥⌘S)" : "Statistiques (⌃⌥⌘S)")
        .accessibilityLabel("Statistiques")
    }

    /// Barre réduite d'un invité (docs/link-ui.md, « Partage ») : son rôle,
    /// « Quitter le partage », les mesures et le son ; la souris seulement si
    /// l'hôte lui a donné le clavier et la souris ; ni profil ni réglages.
    private func guestRow(compact: Bool, moved: [MoreSlot]) -> some View {
        let role = session.shareRole
        return HStack(spacing: 6) {
            BarFold(from: 3) { Mark(size: 22, level: .lit) }
            BarFold(from: 2) {
                Text(session.title).font(Theme.sans(14, .semibold)).foregroundStyle(Theme.text).lineLimit(1)
                    .padding(.leading, 6).padding(.trailing, 8)
            }
            divider
            chip(icon: ShareText.icon(role), text: ShareText.role(role), tint: role.plays ? Theme.accent : Theme.text2, compact: compact)
            relayChip(compact: compact)
            // L'hôte enregistre : la pastille, sans action.
            if let recording = session.recordingShown, recording.active {
                RecordingGuestPill(state: recording, compact: compact)
            }
            statsButton(compact: compact)
            pyrowaveChip(compact: compact)
            divider
            if moved.contains(.keepSound) { more(.keepSound, moved) } else { keepSound(compact: compact) }
            if moved.contains(.mic) { more(.mic, moved) } else { micChip(compact: compact) }
            // « Qualité de l'image » : la qualité reçue, et les cinq choix.
            GlassMenu(items: ShareQuality.allCases.map { quality in
                .init(id: "\(quality.rawValue)", title: quality.label, checked: quality == session.shareQuality) { session.setShareQuality(quality) }
            }) {
                chip(icon: "monitor", text: session.shareImageLabel, caret: true, compact: compact)
            }
            .help(ShareText.imageQuality)
            .accessibilityLabel(Text(verbatim: "\(ShareText.imageQuality), \(session.shareImageLabel)"))
            .overlay(ring(0))
            // Regarder, plusieurs écrans : « Écran » et la liste ; en changer relance l'image.
            let screens = session.watchScreens
            if !screens.isEmpty {
                let shown = session.watchDisplay
                GlassMenu(items: screens.map { screen in
                    .init(id: "\(screen.id)", title: screen.label, checked: screen.id == shown) { session.watchScreen(screen.id) }
                }) {
                    chip(icon: "monitor", text: Share.watchWord(.screen), caret: true, compact: compact)
                }
                .help(Share.watchWord(.screen))
            }
            if role.keyboardAndMouse {
                if moved.contains(.mouse) {
                    more(.mouse, moved)
                } else {
                    GlassMenu(items: mouseItems, onOpen: { session.refreshPen() }) {
                        chip(icon: session.mouseCaptured ? "crosshair" : "cursor", text: mouseLabel, caret: true, compact: compact)
                    }
                    .help("Souris : Auto passe en souris des jeux quand un jeu est en plein écran sur l'ordinateur (⌃⌥⌘M bascule)")
                }
            }
            divider
            if moved.contains(.shortcuts) { more(.shortcuts, moved) } else { shortcutsButton }
            if moved.contains(.fullScreen) {
                more(.fullScreen, moved)
            } else if session.canToggleFullScreen {
                Button { session.toggleFullScreen() } label: {
                    Icon("corners-out", size: 16, bold: true)
                        .foregroundStyle(Theme.text2)
                        .frame(width: 38, height: 34)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .help("Plein écran (⌃⌥⌘F)")
                .accessibilityLabel("Plein écran")
                .overlay(ring(1))
            }
            Button { session.end() } label: {
                HStack(spacing: 8) {
                    Icon("power", size: 15, bold: true)
                    BarFold(from: 2) { Text(leaveLabel).lineLimit(1).fixedSize() }
                }
                .font(Theme.sans(13, .semibold))
                .foregroundStyle(Theme.dangerText)
                .padding(.horizontal, 14)
                .frame(height: 36)
                .background(Theme.danger.opacity(0.14), in: RoundedRectangle(cornerRadius: 9))
                .overlay(RoundedRectangle(cornerRadius: 9).strokeBorder(Theme.danger.opacity(0.4)))
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .help(leaveLabel + " (⌃⌥⌘D)")
            .accessibilityLabel(leaveLabel)
            .overlay(ring(session.padItems - 1))
        }
        .padding(.leading, 14)
        .padding(.trailing, 8)
        .fixedSize()
    }

    /// « Quitter le partage », ou « Arrêter de regarder » pour qui regarde.
    private var leaveLabel: String { session.isWatching ? Share.watchWord(.stop) : ShareText.leave }

    /// Barre d'un ami qui emprunte (docs/link-ui.md, « Prêt de l'ordinateur ») :
    /// « Prêté par {hôte} », le temps restant, les mesures, le son, la souris,
    /// le plein écran, « Se déconnecter » (sans rendre : il peut revenir
    /// pendant 15 min) et « Rendre l'ordinateur » ; ni profil de la Station ni
    /// presse-papiers.
    private func borrowerRow(compact: Bool, moved: [MoreSlot]) -> some View {
        HStack(spacing: 6) {
            BarFold(from: 3) { Mark(size: 22, level: .lit) }
            BarFold(from: 2) {
                Text(LendText.lentBy(session.lendHost)).font(Theme.sans(14, .semibold)).foregroundStyle(Theme.text).lineLimit(1)
                    .padding(.leading, 6).padding(.trailing, 4)
            }
            // « Encore 1 h 20 », ou « Jusqu'à ce que {hôte} reprenne » ; pendant un préavis, jusqu'à sa fin.
            TimelineView(.periodic(from: .now, by: 15)) { context in
                let left = BorrowClock.label(until: session.loan?.until, notice: session.lendNotice, host: session.lendHost, now: context.date)
                Text(left).font(Theme.sans(13)).foregroundStyle(session.lendNotice != nil ? Theme.warnText : Theme.text2).lineLimit(1).fixedSize()
                    .padding(.trailing, 8)
                    .accessibilityLabel(Text(left))
            }
            divider
            relayChip(compact: compact)
            statsButton(compact: compact)
            pyrowaveChip(compact: compact)
            divider
            hdrToggle(compact: compact)
            if moved.contains(.keepSound) { more(.keepSound, moved) } else { keepSound(compact: compact) }
            if moved.contains(.mic) { more(.mic, moved) } else { micChip(compact: compact) }
            if moved.contains(.camera) { more(.camera, moved) } else { cameraMenu(compact: compact) }
            if moved.contains(.mouse) {
                more(.mouse, moved)
            } else {
                GlassMenu(items: mouseItems, onOpen: { session.refreshPen() }) {
                    chip(icon: session.mouseCaptured ? "crosshair" : "cursor", text: mouseLabel, caret: true, compact: compact)
                }
                .help("Souris : Auto passe en souris des jeux quand un jeu est en plein écran sur l'ordinateur (⌃⌥⌘M bascule)")
                .overlay(ring(0))
            }
            divider
            if moved.contains(.shortcuts) { more(.shortcuts, moved) } else { shortcutsButton }
            if moved.contains(.fullScreen) {
                more(.fullScreen, moved)
            } else if session.canToggleFullScreen {
                Button { session.toggleFullScreen() } label: {
                    Icon("corners-out", size: 16, bold: true)
                        .foregroundStyle(Theme.text2)
                        .frame(width: 38, height: 34)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .help("Plein écran (⌃⌥⌘F)")
                .accessibilityLabel("Plein écran")
                .overlay(ring(1))
            }
            // Ferme la session sans rendre l'ordinateur : « Revenir » le reprend pendant 15 min.
            Button { session.end() } label: {
                HStack(spacing: 8) {
                    Icon("power", size: 15, bold: true)
                    BarFold(from: 2) { Text(LendText.disconnect).lineLimit(1).fixedSize() }
                }
                .font(Theme.sans(13, .semibold))
                .foregroundStyle(Theme.text2)
                .padding(.horizontal, 14)
                .frame(height: 36)
                .background(Color.white.opacity(0.06), in: RoundedRectangle(cornerRadius: 9))
                .overlay(RoundedRectangle(cornerRadius: 9).strokeBorder(Theme.line2))
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .help(LendText.disconnect + " (⌃⌥⌘D)")
            .accessibilityLabel(LendText.disconnect)
            .overlay(ring(session.padItems - 2))
            Button { session.askGiveBack() } label: {
                HStack(spacing: 8) {
                    Icon("key", size: 15, bold: true)
                    BarFold(from: 3) { Text(LendText.giveBack).lineLimit(1).fixedSize() }
                }
                .font(Theme.sans(13, .semibold))
                .foregroundStyle(Theme.dangerText)
                .padding(.horizontal, 14)
                .frame(height: 36)
                .background(Theme.danger.opacity(0.14), in: RoundedRectangle(cornerRadius: 9))
                .overlay(RoundedRectangle(cornerRadius: 9).strokeBorder(Theme.danger.opacity(0.4)))
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .help(LendText.giveBack)
            .accessibilityLabel(LendText.giveBack)
            .overlay(ring(session.padItems - 1))
        }
        .padding(.leading, 14)
        .padding(.trailing, 8)
        .fixedSize()
    }

    @ViewBuilder private func row(compact: Bool, overflow: Int) -> some View {
        let moved = Array(moreSlots.prefix(overflow))
        if session.isBorrower { borrowerRow(compact: compact, moved: moved) } else if session.isGuest { guestRow(compact: compact, moved: moved) } else { hostRow(compact: compact, moved: moved) }
    }

    // MARK: Menu « Plus »

    /// Les commandes qui peuvent passer dans « Plus », dans l'ordre où elles
    /// y passent (docs/link-ui.md) ; « Touches » n'existe pas sur Mac (le
    /// clavier du Mac envoie tout).
    enum MoreSlot { case computers, mouse, keepSound, mic, camera, clipboard, screen, shortcuts, fullScreen }

    /// Celles que la barre de cette session montre.
    private var moreSlots: [MoreSlot] {
        var slots: [MoreSlot] = []
        let host = !session.isGuest && !session.isBorrower
        if host, !ComputersMenu.items(for: session, store: AppModel.shared.store, sessions: AppModel.shared.sessions).isEmpty { slots.append(.computers) }
        if !session.isGuest || session.shareRole.keyboardAndMouse { slots.append(.mouse) }
        if session.host.settings.audio != .off, sessions.count >= 2 { slots.append(.keepSound) }
        if session.micShown { slots.append(.mic) }
        if session.cameraOffered, !session.isGuest { slots.append(.camera) }
        if host { slots.append(.clipboard) }
        if host, session.canPickScreen { slots.append(.screen) }
        slots.append(.shortcuts)
        if session.canToggleFullScreen { slots.append(.fullScreen) }
        return slots
    }

    /// Le menu « Plus », à la place de la première commande passée dedans.
    @ViewBuilder private func more(_ slot: MoreSlot, _ moved: [MoreSlot]) -> some View {
        if slot == moved.first { GlassMoreMenu(entries: moved.map(moreEntry)) }
    }

    private func moreEntry(_ slot: MoreSlot) -> GlassMoreEntry {
        switch slot {
        case .computers:
            return GlassMoreEntry(id: "computers", title: String(localized: "Ordinateurs"),
                                  submenu: ComputersMenu.items(for: session, store: AppModel.shared.store, sessions: AppModel.shared.sessions))
        case .mouse:
            return GlassMoreEntry(id: "mouse", title: mouseLabel, submenu: mouseItems)
        case .keepSound:
            let on = session.keepSound
            return GlassMoreEntry(id: "keepSound", title: String(localized: "Garder le son"), checked: on) {
                AppModel.shared.sessions.setKeepSound(!on, for: session)
            }
        case .mic:
            let mic = session.mic
            return GlassMoreEntry(id: "mic", title: mic.label, checked: mic.lit, enabled: mic.reason == nil, help: mic.tooltip) {
                session.toggleMicrophone()
            }
        case .camera:
            return GlassMoreEntry(id: "camera", title: CameraText.camera, checked: session.cameraState != .off, submenu: cameraItems)
        case .clipboard:
            return GlassMoreEntry(id: "clipboard", title: String(localized: "Presse-papiers"), checked: session.host.settings.clipboard,
                                  help: session.host.settings.clipboard ? String(localized: "Presse-papiers partagé avec l'ordinateur (texte)") : String(localized: "Presse-papiers non partagé (Réglages)"))
        case .screen:
            return GlassMoreEntry(id: "screen", title: screenLabel, submenu: screenItems)
        case .shortcuts:
            let texts = Shortcuts.texts(.settings(.mac))
            return GlassMoreEntry(id: "shortcuts", title: texts.entry, checked: session.shortcuts != nil, help: texts.tooltip) {
                session.toggleShortcuts()
            }
        case .fullScreen:
            return GlassMoreEntry(id: "fullScreen", title: String(localized: "Plein écran"), checked: session.isFullScreen) {
                session.toggleFullScreen()
            }
        }
    }

    /// « Raccourcis » : icône seule, juste avant « Plein écran » ; ouvre la
    /// liste sur l'image (docs/link-ui.md, « Raccourcis »).
    private var shortcutsButton: some View {
        let texts = Shortcuts.texts(.settings(.mac))
        return Button { session.toggleShortcuts() } label: {
            Icon("question", size: 16, bold: true)
                .foregroundStyle(Theme.text2)
                .frame(width: 38, height: 34)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .help(texts.tooltip)
        .accessibilityLabel(Text(verbatim: texts.entry))
    }

    /// Les choix de la souris, puis la ligne « Stylet » (Pression, Souris)
    /// séparée d'un trait, quand le cœur la montre (docs/link-ui.md, « Stylet »).
    fileprivate var mouseItems: [GlassMenuItem] {
        let mouse: [GlassMenuItem] = MouseChoice.allCases.map { choice in
            .init(id: "\(choice)", title: choice.label, checked: choice == session.host.settings.mouse) { session.setMouse(choice) }
        }
        guard session.penShown else { return mouse }
        let pen = session.pen
        return mouse + pen.choices.enumerated().map { i, choice in
            GlassMenuItem(id: "pen-\(choice.mode.rawValue)", title: choice.label, checked: choice.mode == pen.mode,
                          help: pen.help + " (⌃⌥⌘P)", section: i == 0 ? pen.title : nil) { session.setPenMode(choice.mode) }
        }
    }

    private var cameraItems: [GlassMenuItem] {
        let current = session.currentCamera
        return [GlassMenuItem(id: "toggle", title: session.cameraState == .off ? CameraText.turnOn : CameraText.turnOff) { session.toggleCamera() }]
            + session.cameras.map { cam in
                GlassMenuItem(id: cam.id, title: cam.name, checked: cam.id == current) { session.pickCamera(cam.id) }
            }
    }

    private var screenItems: [GlassMenuItem] {
        session.screens.enumerated().map { i, screen in
            .init(id: "\(screen.id)", title: String(localized: "Écran \(i + 1) · \(LinkFormat.dims(screen.width, screen.height))"), checked: screen.id == session.shownDisplay) { session.showScreen(screen.id) }
        }
    }

    private var screenLabel: String {
        String(localized: "Écran \((session.screens.firstIndex { $0.id == session.shownDisplay } ?? 0) + 1)")
    }

    fileprivate var profileItems: [GlassMenuItem] {
        Profile.allCases.map { profile in
            .init(id: profile.rawValue, title: profile.label, checked: profile == session.host.settings.profile) {
                AppModel.shared.apply(profile, to: session.host)
            }
        }
    }

    /// « Adapter à 2560 × 1440 » et « Remettre 2560 × 1440 », quand il y a lieu.
    @ViewBuilder private var screenOffers: some View {
        if let offer = session.screenOffer {
            Button { session.adaptToScreen() } label: {
                chip(icon: "monitor", text: String(localized: "Adapter à \(LinkFormat.dims(offer.width, offer.height))"), tint: Theme.accent, foldFrom: 1)
            }
            .buttonStyle(.plain)
            .help("L'écran de ce Mac a changé : refaire l'écran de l'ordinateur à sa définition et relancer l'image")
        }
        if let offer = session.modeRestoreOffer {
            Button { session.restoreMode() } label: {
                chip(icon: "arrow-counter-clockwise", text: offer, tint: Theme.accent, foldFrom: 1)
            }
            .buttonStyle(.plain)
            .help("L'ordinateur a changé de définition : remettre celle de ce Mac")
        }
    }

    private func hostRow(compact: Bool, moved: [MoreSlot]) -> some View {
        HStack(spacing: 6) {
            BarFold(from: 3) { Mark(size: 22, level: .lit) }
            BarFold(from: 2) {
                Text(session.title).font(Theme.sans(14, .semibold)).foregroundStyle(Theme.text).lineLimit(1)
                    .padding(.leading, 6).padding(.trailing, 8)
            }
            if moved.contains(.computers) {
                more(.computers, moved)
            } else {
                ComputersMenu(session: session, store: AppModel.shared.store, sessions: AppModel.shared.sessions, compact: compact)
            }
            ShareBarButton(session: session, share: session.share, compact: compact)
            LendBarButton(session: session, lend: session.lend, compact: compact)
            if let recording = session.recordingShown {
                RecordingBarButton(session: session, state: recording, compact: compact)
            }
            relayChip(compact: compact)
            divider
            statsButton(compact: compact)
            pyrowaveChip(compact: compact)
            divider
            GlassMenu(items: profileItems) {
                chip(icon: profileIcon, text: session.host.settings.profileLabel, tint: Theme.accent, caret: true, foldFrom: 2)
            }
            .help("Profil : Jeu, Bureau, Max ou Auto")
            .overlay(ring(0))
            hdrToggle(compact: compact)
            if moved.contains(.keepSound) { more(.keepSound, moved) } else { keepSound(compact: compact) }
            if moved.contains(.mic) { more(.mic, moved) } else { micChip(compact: compact) }
            if moved.contains(.camera) { more(.camera, moved) } else { cameraMenu(compact: compact) }
            if moved.contains(.mouse) {
                more(.mouse, moved)
            } else {
                GlassMenu(items: mouseItems, onOpen: { session.refreshPen() }) {
                    chip(icon: session.mouseCaptured ? "crosshair" : "cursor", text: mouseLabel, caret: true, compact: compact)
                }
                .help("Souris : Auto passe en souris des jeux quand un jeu est en plein écran sur l'ordinateur (⌃⌥⌘M bascule)")
                .overlay(ring(1))
            }
            if moved.contains(.clipboard) {
                more(.clipboard, moved)
            } else {
                chip(icon: "clipboard-text", text: String(localized: "Presse-papiers"), compact: compact)
                    .opacity(session.host.settings.clipboard ? 1 : 0.45)
                    .help(session.host.settings.clipboard ? "Presse-papiers partagé avec l'ordinateur (texte)" : "Presse-papiers non partagé (Réglages)")
            }
            if moved.contains(.screen) {
                more(.screen, moved)
            } else if session.canPickScreen {
                GlassMenu(items: screenItems) {
                    chip(icon: "monitor", text: screenLabel, caret: true)
                }
            }
            screenOffers
            divider
            if moved.contains(.shortcuts) { more(.shortcuts, moved) } else { shortcutsButton }
            // Plusieurs écrans : les fenêtres restent en plein écran, pas de « Plein écran ».
            if moved.contains(.fullScreen) {
                more(.fullScreen, moved)
            } else if session.canToggleFullScreen {
                Button { session.toggleFullScreen() } label: {
                    Icon("corners-out", size: 16, bold: true)
                        .foregroundStyle(Theme.text2)
                        .frame(width: 38, height: 34)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .help("Plein écran (⌃⌥⌘F)")
                .accessibilityLabel("Plein écran")
                .overlay(ring(2))
            }
            BarEndButton(title: String(localized: "Se déconnecter")) { session.end() }
            .help("Se déconnecter (⌃⌥⌘D)")
            .overlay(ring(session.padItems - 1))
        }
        .padding(.leading, 14)
        .padding(.trailing, 8)
        // À sa taille, jamais tassée : la barre compacte prend le relais.
        .fixedSize()
    }

    /// Le haut-parleur : à partir de deux sessions ouvertes, « Garder le
    /// son » (plusieurs ordinateurs), allumé quand la session reste audible
    /// sans être active ; avec une seule session ou le son coupé dans les
    /// réglages, la pastille comme avant.
    @ViewBuilder private func keepSound(compact: Bool) -> some View {
        if session.host.settings.audio == .off || sessions.count < 2 {
            BarFold(from: 3) {
                chip(icon: session.host.settings.audio == .off ? "speaker-slash" : "speaker-high", text: audioLabel, compact: compact)
            }
        } else {
            let on = session.keepSound
            Button { AppModel.shared.sessions.setKeepSound(!on, for: session) } label: {
                chip(icon: "speaker-high", text: audioLabel, tint: on ? Theme.accent : Theme.text2, compact: compact)
                    .background(on ? Theme.accentSoft : .clear, in: RoundedRectangle(cornerRadius: 9, style: .continuous))
                    .overlay(RoundedRectangle(cornerRadius: 9, style: .continuous).strokeBorder(Theme.accentLine.opacity(on ? 1 : 0)))
            }
            .buttonStyle(.plain)
            .help("Garder le son")
            .accessibilityLabel("Garder le son")
            .accessibilityAddTraits(on ? .isSelected : [])
        }
    }

    /// « Micro » (docs/link-ui.md, « Micro ») : allumé quand il est envoyé,
    /// « Micro coupé » sinon ; un clic l'allume ou le coupe (⌃⌥⌘V) ; estompé
    /// et inactif quand l'ordinateur ne le prend pas, la raison en infobulle.
    /// Un invité que l'hôte ne laisse pas parler ne l'a pas.
    @ViewBuilder private func micChip(compact: Bool) -> some View {
        if session.micShown {
            let mic = session.mic
            let on = mic.lit
            let refusal = mic.reason
            Button { session.toggleMicrophone() } label: {
                chip(icon: on ? "microphone" : "microphone-slash", text: mic.label,
                     tint: on ? Theme.accent : Theme.text2, compact: compact)
                    .background(on ? Theme.accentSoft : .clear, in: RoundedRectangle(cornerRadius: 9, style: .continuous))
                    .overlay(RoundedRectangle(cornerRadius: 9, style: .continuous).strokeBorder(Theme.accentLine.opacity(on ? 1 : 0)))
            }
            .buttonStyle(.plain)
            .disabled(refusal != nil)
            .opacity(refusal != nil ? 0.45 : 1)
            .help(mic.tooltip)
            .accessibilityLabel(mic.label)
            .accessibilityAddTraits(on ? .isSelected : [])
        }
    }

    /// « Caméra » (docs/link-ui.md, « Caméra de l'appareil ») : seulement si
    /// l'ordinateur la propose ; estompée éteinte, rouge avec un point quand
    /// elle part ; le menu l'allume ou l'éteint, puis liste les caméras.
    @ViewBuilder private func cameraMenu(compact: Bool) -> some View {
        if session.cameraOffered {
            let state = session.cameraState
            let current = session.currentCamera
            let items = [GlassMenuItem(id: "toggle", title: state == .off ? CameraText.turnOn : CameraText.turnOff) { session.toggleCamera() }]
                + session.cameras.map { cam in
                    GlassMenuItem(id: cam.id, title: cam.name, checked: cam.id == current) { session.pickCamera(cam.id) }
                }
            GlassMenu(items: items) {
                HStack(spacing: 0) {
                    if state == .sending {
                        Circle().fill(Theme.danger).frame(width: 7, height: 7).padding(.leading, 9).padding(.trailing, -3)
                    }
                    chip(icon: state == .off ? "video-camera-slash" : "video-camera",
                         text: state == .starting ? CameraText.starting : CameraText.camera,
                         tint: state == .sending || state == .paused ? Theme.danger : Theme.text2, caret: true, compact: compact)
                }
                .opacity(state == .off ? 0.55 : 1)
            }
            .help(state == .off ? CameraText.turnOn + " (⌃⌥⌘C)" : CameraText.turnOff + " (⌃⌥⌘C)")
        }
    }

    /// « HDR », cochable, près du profil (docs/link-ui.md, section HDR) :
    /// seulement sur un écran HDR, jamais pour un invité ; inactif avec la
    /// raison. Le changer relance l'image (étape « Premières images »).
    @ViewBuilder private func hdrToggle(compact: Bool) -> some View {
        let state = session.hdrState
        if state.shown {
            let on = state.on(session.host.settings.hdr)
            Button { session.setHDR(!session.host.settings.hdr) } label: {
                // « HDR » reste écrit, même dans la barre compacte : l'icône seule ne se lit pas.
                chip(icon: "sparkle", text: HDRText.label, tint: on ? Theme.accent : Theme.text2, foldFrom: 3)
                    .background(on ? Theme.accentSoft : .clear, in: RoundedRectangle(cornerRadius: 9, style: .continuous))
                    .overlay(RoundedRectangle(cornerRadius: 9, style: .continuous).strokeBorder(Theme.accentLine.opacity(on ? 1 : 0)))
            }
            .buttonStyle(.plain)
            .disabled(!state.available)
            .opacity(state.available ? 1 : 0.45)
            .help(HDRText.help(state))
            .accessibilityLabel(HDRText.accessibility(on))
            .accessibilityAddTraits(on ? .isSelected : [])
        }
    }

    private var profileIcon: String {
        switch session.host.settings.profile {
        case .jeu?: return "game-controller"
        case .bureau?: return "article"
        case .max?: return "lightning"
        case .auto?: return "sparkle"
        case nil: return "sliders-horizontal"
        }
    }

    private var divider: some View { BarDivider() }

    /// « Par le relais » (docs/relais.md) : la session passe par le relais, hors
    /// de chez soi ; rien quand elle est directe.
    @ViewBuilder private func relayChip(compact: Bool) -> some View {
        if session.path.viaRelay {
            chip(icon: "globe-hemisphere-west", text: LinkText.viaRelay, tint: Theme.accent, compact: compact)
        }
    }

    /// Puce ambre « PyroWave en Wi-Fi » / « PyroWave hors de chez vous »
    /// (docs/link-ui.md) : elle ouvre les statistiques.
    @ViewBuilder private func pyrowaveChip(compact: Bool) -> some View {
        if let text = session.pyrowaveChip {
            Button { if !session.statsPanel { session.toggleStatsPanel() } } label: {
                HStack(spacing: 7) {
                    Icon(session.pyrowaveLink == .relay ? "globe-hemisphere-west" : "wifi-high", size: 15, bold: true).foregroundStyle(Theme.warn)
                    if !compact {
                        Text(text).font(Theme.sans(12.5, .semibold)).foregroundStyle(Theme.warnText).lineLimit(1).fixedSize()
                    }
                }
                .padding(.horizontal, compact ? 8 : 10)
                .frame(height: 28)
                .background(Capsule().fill(Theme.warnBg))
                .overlay(Capsule().strokeBorder(Theme.warnLine))
                .padding(.horizontal, 2)
                .frame(height: 34)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .help(PyroWaveText.bannerBody)
            .accessibilityLabel(Text(verbatim: "\(text). \(PyroWaveText.bannerBody)"))
        }
    }

    private func chip(icon: String, text: String, tint: Color = Theme.text2, caret: Bool = false, compact: Bool = false, foldFrom: Int = .max) -> some View {
        BarChip(icon: icon, text: text, tint: tint, caret: caret, compact: compact, foldFrom: foldFrom)
    }
}

// MARK: - Barre de la 0.90

extension SessionBar {
    /// Ce que dit la barre, lu de la session.
    fileprivate var facts: SessionBarFacts {
        let codec = LinkFormat.codec(session.imageCodec)
        let requests = session.share.requests.count + session.lend.requests.filter { !$0.slot }.count
        let guests = session.share.guests.count
        let share: String = requests > 0 ? ShareText.requestCount(requests)
            : guests > 0 ? ShareText.guestCount(guests)
            : Ecran.session("sharePages.withACode")
        let mouse: String = switch session.host.settings.mouse {
        case .auto: Ecran.session("mouse.auto")
        case .desktop: Ecran.session("mouse.desktopMouse")
        case .game: Ecran.session("mouse.gameMouse")
        }
        let lost = if case .reconnecting = session.phase { true } else { false }
        let latency = session.stats?.latencyMs.map { Moment.ms($0) } ?? session.stats.map { Ecran.session("common.fps", ["n": "\(Int($0.fps.rounded()))"]) } ?? "–"
        let mic = session.mic
        return SessionBarFacts(
            name: session.title,
            place: Ecran.session(session.path.viaRelay ? "common.viaTheRelay" : "common.directConnection"),
            link: lost ? .lost : session.pyrowaveChip != nil ? .weak : .ok,
            state: lost ? Ecran.session("state.reconnecting") : Ecran.session("state.smooth"),
            latency: latency,
            picture: "\(session.host.settings.profileLabel) · \(codec)",
            sound: audioLabel,
            muted: session.host.settings.audio == .off,
            controls: mouse,
            share: share,
            shareCalls: requests > 0,
            recording: nil,
            microphone: session.micShown ? .init(on: mic.lit, enabled: mic.reason == nil, help: mic.tooltip) : nil,
            camera: session.cameraOffered ? .init(on: session.cameraState != .off, help: Ecran.session(session.cameraState == .off ? "camera.turnOnCamera" : "camera.turnOffCamera")) : nil,
            fullScreen: session.canToggleFullScreen ? Ecran.session(session.isFullScreen ? "plein.exitFullScreen" : "common.fullScreen") : nil,
            end: Ecran.session("common.disconnect"))
    }

    /// La barre, ses mesures relues à chaque seconde pendant un enregistrement.
    var cristal: some View {
        TimelineView(.animation(minimumInterval: 1, paused: session.recordingShown?.active != true)) { time in
            SessionBarView(facts: {
                var f = facts
                if let r = session.recordingShown, r.active { f.recording = r.clock(at: time.date) }
                return f
            }(), slot: slot)
        }
        .background(GeometryReader { g in
            Color.clear.preference(key: SessionBarRectKey.self, value: g.frame(in: SessionChrome.space))
        })
        .padding(.horizontal, 8)
    }

    @ViewBuilder private func slot(_ part: SessionBarPart, _ label: AnyView) -> some View {
        switch part {
        case .computer:
            let others = ComputersMenu.items(for: session, store: AppModel.shared.store, sessions: AppModel.shared.sessions)
            if others.isEmpty { label } else {
                GlassMenu(items: others, onOpen: { Task { await AppModel.shared.store.refreshAll() } }, bare: true) { label }
            }
        case .state:
            plain(label, help: session.statsPanel ? "Fermer les statistiques (⌃⌥⌘S)" : "Statistiques (⌃⌥⌘S)") { session.toggleStatsPanel() }
                .environment(\.sessionBarOpen, session.statsPanel)
        case .picture: GlassMenu(items: pictureItems, bare: true) { label }
        case .sound: GlassMenu(items: soundItems, bare: true) { label }
        case .controls: GlassMenu(items: controlItems, onOpen: { session.refreshPen() }, bare: true) { label }
        case .share: BarSharing(session: session, share: session.share, lend: session.lend) { label }
        case .recording: plain(label, help: LocalizedStringKey(session.recordingShown?.texts.stop ?? "")) { session.toggleRecording() }
        case .microphone: plain(label, help: LocalizedStringKey(session.mic.tooltip)) { session.toggleMicrophone() }.disabled(session.mic.reason != nil)
        case .camera: plain(label, help: LocalizedStringKey((session.cameraState == .off ? CameraText.turnOn : CameraText.turnOff) + " (⌃⌥⌘C)")) { session.toggleCamera() }
        case .fullScreen: plain(label, help: "Plein écran (⌃⌥⌘F)") { session.toggleFullScreen() }
        case .end: plain(label, help: "Se déconnecter (⌃⌥⌘D)") { session.end() }
        }
    }

    private func plain(_ label: AnyView, help: LocalizedStringKey, action: @escaping () -> Void) -> some View {
        Button(action: action) { label }.buttonStyle(.plain).help(help)
    }

    /// Profil, HDR, écran montré, et ce que la session propose pour l'image.
    private var pictureItems: [GlassMenuItem] {
        var items = profileItems
        let hdr = session.hdrState
        if hdr.shown {
            items.append(GlassMenuItem(id: "hdr", title: HDRText.label, checked: hdr.on(session.host.settings.hdr), enabled: hdr.available,
                                       help: HDRText.help(hdr), section: Ecran.session("common.pictureQuality")) { session.setHDR(!session.host.settings.hdr) })
        }
        if let offer = session.screenOffer {
            items.append(GlassMenuItem(id: "adapt", title: String(localized: "Adapter à \(LinkFormat.dims(offer.width, offer.height))"),
                                       section: Ecran.session("common.resolution")) { session.adaptToScreen() })
        }
        if let offer = session.modeRestoreOffer {
            items.append(GlassMenuItem(id: "restore", title: offer, section: session.screenOffer == nil ? Ecran.session("common.resolution") : nil) { session.restoreMode() })
        }
        if session.canPickScreen {
            items += screenItems.enumerated().map { i, item in
                GlassMenuItem(id: "screen-" + item.id, title: item.title, checked: item.checked, section: i == 0 ? Ecran.session("common.displays") : nil, action: item.action)
            }
        }
        return items
    }

    /// Le son reçu, « Garder le son », le micro et les caméras.
    private var soundItems: [GlassMenuItem] {
        var items = [GlassMenuItem(id: "sound", title: audioLabel, checked: session.host.settings.audio != .off, enabled: false) {}]
        if session.host.settings.audio != .off, sessions.count >= 2 {
            let on = session.keepSound
            items.append(GlassMenuItem(id: "keep", title: Ecran.session("common.keepSound"), checked: on) { AppModel.shared.sessions.setKeepSound(!on, for: session) })
        }
        if session.micShown {
            let mic = session.mic
            items.append(GlassMenuItem(id: "mic", title: mic.label, checked: mic.lit, enabled: mic.reason == nil, help: mic.tooltip,
                                       section: Ecran.session("common.microphone")) { session.toggleMicrophone() })
        }
        if session.cameraOffered {
            items += cameraItems.enumerated().map { i, item in
                GlassMenuItem(id: "camera-" + item.id, title: item.title, checked: item.checked, section: i == 0 ? Ecran.session("common.camera") : nil, action: item.action)
            }
        }
        return items
    }

    /// La souris et le stylet, le presse-papiers, la liste des raccourcis.
    private var controlItems: [GlassMenuItem] {
        let texts = Shortcuts.texts(.settings(.mac)), clipboard = session.host.settings.clipboard
        return mouseItems + [
            GlassMenuItem(id: "clipboard", title: Ecran.session("common.sharedClipboard"), checked: clipboard, enabled: false,
                          help: clipboard ? nil : String(localized: "Presse-papiers non partagé (Réglages)"), section: Ecran.session("common.shortcuts")) {},
            GlassMenuItem(id: "shortcuts", title: texts.entry, detail: "⌃⌥⌘/", help: texts.tooltip) { session.toggleShortcuts() }
        ]
    }
}

/// « Partager » : le partage, le prêt et l'enregistrement derrière une seule
/// commande ; les deux premiers ouvrent leur panneau à la même place.
private struct BarSharing<Label: View>: View {
    @ObservedObject var session: SessionController
    @ObservedObject var share: ShareHostModel
    @ObservedObject var lend: LendHostModel
    @ViewBuilder let label: Label
    private enum Page { case menu, share, lend }
    @State private var page: Page?

    var body: some View {
        Button { page = page == nil ? .menu : nil } label: { label.environment(\.sessionBarOpen, page != nil) }
            .buttonStyle(.plain)
            .preference(key: GlassMenuOpenKey.self, value: page != nil)
            .popover(isPresented: Binding(get: { page != nil }, set: { if !$0 { page = nil } }), arrowEdge: .bottom) {
                Group {
                    switch page {
                    case .share: SharePanel(session: session, share: share)
                    case .lend: LendPanel(computer: session.host.name, os: session.host.os, lend: lend)
                    default: menu
                    }
                }
                .preferredColorScheme(.dark)
            }
            .onAppear { openForRequest() }
            .onChange(of: session.sharePanelRequests) { _, _ in openForRequest() }
            .onChange(of: session.lendPanelRequests) { _, _ in openForRequest() }
    }

    private var menu: some View {
        VStack(alignment: .leading, spacing: 2) {
            let shares = session.shareAvailability, lends = lend.availability
            KNMenuRow(ShareText.share, icon: .sessionPartage, detail: share.requests.isEmpty ? nil : ShareText.requestCount(share.requests.count)) { openShare() }
                .disabled(!shares.isAvailable).help(shares.reason ?? "")
            KNMenuRow(LendText.lend, icon: .lend) { page = .lend }
                .disabled(!lends.isAvailable).help(lends.reason ?? "")
            if let recording = session.recordingShown {
                KNMenuRow(recording.active ? recording.texts.stop : Ecran.session("recording.recordTheSession"), icon: .rec, detail: "⌃⌥⌘R") {
                    page = nil
                    session.toggleRecording()
                }
                .disabled(!recording.allowed && !recording.active)
                .help(recording.tooltip(shortcut: RecordingBarButton.shortcut))
            }
        }
        .padding(6)
        .frame(minWidth: 280)
    }

    private func openShare() {
        page = .share
        Task { await share.openIfNeeded() }
    }

    /// L'avis d'une demande choisi : la barre s'est ouverte, le panneau avec elle.
    private func openForRequest() {
        if session.takeSharePanelRequest(), session.shareAvailability.isAvailable { openShare() }
        else if session.takeLendPanelRequest(), lend.availability.isAvailable { page = .lend }
    }
}

// MARK: - Pièces de la barre (sessions d'ordinateur et parties sur console)

/// Une pastille de la barre : icône et texte. `compact` : l'icône seule
/// (barre étroite), le texte reste pour VoiceOver.
struct BarChip: View {
    let icon: String
    let text: String
    var tint: Color = Theme.text2
    var caret = false
    var compact = false
    /// Le cran de repli (`BarFold`) où le texte disparaît à son tour.
    var foldFrom = Int.max
    @Environment(\.barFold) private var fold
    @Environment(\.barColumn) private var column

    var body: some View {
        if column != nil {
            BarColumnLine(icon: icon, text: text, tint: tint, caret: caret)
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(Text(text))
        } else {
            row
        }
    }

    private var row: some View {
        let compact = compact || fold >= foldFrom
        return HStack(spacing: 7) {
            Icon(icon, size: 16, bold: true).foregroundStyle(tint)
            if !compact {
                Text(text).font(Theme.sans(13)).foregroundStyle(Theme.text2).lineLimit(1).fixedSize()
            }
            if caret { Icon("caret-down", size: 10, bold: true).foregroundStyle(Theme.faint) }
        }
        .padding(.horizontal, compact ? 8 : 10)
        .frame(height: 34)
        .contentShape(Rectangle())
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(text))
    }
}

/// Enregistrement de la session (docs/link-ui.md, « Enregistrement de la
/// session »), hôte : « Enregistrer » (un rond plein) après « Prêter
/// l'ordinateur… » ; pendant, la pastille rouge « Enregistrement · 02:14 »
/// à la même place, qu'un clic arrête ; barre étroite : « 02:14 » seul.
/// Coupé dans Admin : estompé et inactif, la raison en infobulle. Textes du cœur.
struct RecordingBarButton: View {
    @ObservedObject var session: SessionController
    let state: RecordingState
    var compact = false
    @State private var hovering = false
    @Environment(\.barColumn) private var column

    static let shortcut = "⌃⌥⌘R"

    private var enabled: Bool { state.allowed || state.active }

    var body: some View {
        Button { session.toggleRecording() } label: {
            Group {
                if state.active {
                    // Le temps, chaque seconde, depuis `elapsed` du dernier signe de vie.
                    TimelineView(.periodic(from: .now, by: 1)) { context in
                        RecordingPillLabel(text: compact ? state.clock(at: context.date) : state.label(at: context.date))
                            .accessibilityLabel(Text(state.label(at: context.date)))
                    }
                } else if column != nil {
                    BarColumnLine(icon: "record", text: state.texts.record)
                        .background(Color.white.opacity(hovering && enabled ? 0.07 : 0), in: RoundedRectangle(cornerRadius: 8, style: .continuous))
                        .opacity(enabled ? 1 : 0.45)
                        .accessibilityElement(children: .ignore)
                        .accessibilityLabel(Text(state.texts.record))
                } else {
                    HStack(spacing: 7) {
                        Circle().fill(Theme.text2).frame(width: 11, height: 11).frame(width: 16, height: 16)
                        if !compact {
                            Text(state.texts.record).font(Theme.sans(13)).foregroundStyle(Theme.text2).lineLimit(1).fixedSize()
                        }
                    }
                    .padding(.horizontal, compact ? 8 : 10)
                    .frame(height: 34)
                    .background(Color.white.opacity(hovering && enabled ? 0.07 : 0), in: RoundedRectangle(cornerRadius: 9, style: .continuous))
                    .opacity(enabled ? 1 : 0.45)
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel(Text(state.texts.record))
                }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(!enabled)
        .onHover { hovering = $0 }
        .help(state.tooltip(shortcut: Self.shortcut))
    }
}

/// Invité d'un partage : la pastille rouge « Enregistrement », le même
/// rond, sans action ; infobulle « {nom} enregistre la session. ».
struct RecordingGuestPill: View {
    let state: RecordingState
    var compact = false

    var body: some View {
        RecordingPillLabel(text: compact ? nil : state.texts.guestPill)
            .help(state.texts.guestTooltip)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(Text(state.texts.guestTooltip))
    }
}

/// La pastille rouge (`--kn-bad`) : le rond qui bat doucement (une
/// pulsation par seconde, fixe avec « Réduire les animations »), et son texte.
struct RecordingPillLabel: View {
    /// nil : le rond seul.
    let text: String?

    var body: some View {
        HStack(spacing: 7) {
            RecordingDot()
            if let text {
                Text(text).font(Theme.sans(12.5, .semibold)).monospacedDigit().foregroundStyle(Theme.dangerText).lineLimit(1).fixedSize()
            }
        }
        .padding(.horizontal, text == nil ? 9 : 10)
        .frame(height: 28)
        .background(Capsule().fill(Theme.danger.opacity(0.16)))
        .overlay(Capsule().strokeBorder(Theme.danger.opacity(0.45)))
        .padding(.horizontal, 2)
        .frame(height: 34)
    }
}

/// Le rond rouge de l'enregistrement.
struct RecordingDot: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        let dot = Circle().fill(Theme.danger).frame(width: 9, height: 9)
        if reduceMotion {
            dot
        } else {
            dot.phaseAnimator([1.0, 0.35]) { view, opacity in
                view.opacity(opacity)
            } animation: { _ in .easeInOut(duration: 0.5) }
        }
    }
}

/// Séparateur vertical de la barre ; un trait horizontal dans la colonne.
struct BarDivider: View {
    @Environment(\.barColumn) private var column

    var body: some View {
        if column != nil {
            Rectangle().fill(Color.white.opacity(0.12)).frame(height: 1)
                .padding(.horizontal, 6).padding(.vertical, 4)
                .frame(maxWidth: .infinity)
        } else {
            BarFold(from: 3) { Rectangle().fill(Color.white.opacity(0.12)).frame(width: 1, height: 26) }
        }
    }
}

/// Barre trop large une fois ses commandes dans « Plus » : ses derniers textes
/// se replient, cran par cran (1 : la courbe et les propositions ; 2 : le
/// titre, le profil, « Se déconnecter » ; 3 : « HDR », « Rendre l'ordinateur »,
/// le son et les séparateurs). Les icônes et les infobulles restent.
struct BarFold<Content: View>: View {
    /// Le cran où le contenu disparaît.
    let from: Int
    @ViewBuilder let content: () -> Content
    @Environment(\.barFold) private var fold

    var body: some View {
        if fold < from { content() }
    }
}

extension BarFold where Content == EmptyView {
    static var last: Int { 3 }
    static var levels: ClosedRange<Int> { 1...last }
}

extension EnvironmentValues {
    /// Le cran de repli de la barre (0 : rien de replié).
    @Entry var barFold = 0
    /// La barre ouverte par le bouton flottant, en colonne (docs/link-ui.md,
    /// « Bouton flottant », « Clic ») ; nil : la barre en ligne.
    @Entry var barColumn: BarColumn?
}

/// La colonne du bouton flottant : de quel côté du bouton elle s'ouvre (ses
/// menus s'ouvrent du même côté) et la hauteur de l'image, au-delà de
/// laquelle elle défile.
struct BarColumn: Equatable {
    /// `.trailing` : à droite du bouton (bouton dans la moitié gauche de l'image).
    let edge: Edge
    /// La hauteur où elle tient sans défiler.
    let maxHeight: CGFloat

    /// Largeur de la colonne : celle de la plus longue ligne, bornée.
    static let minWidth: CGFloat = 220
    static let maxWidth: CGFloat = 320
    /// Marge intérieure du verre.
    static let inset: CGFloat = 6
    /// Hauteur d'une ligne.
    static let row: CGFloat = 32

    /// Le bord où s'ouvrent les menus des lignes (la flèche de la bulle).
    var menuEdge: Edge { edge }
}

/// Les lignes de la colonne, empilées, toutes à la largeur de la plus longue
/// (220 à 320 points, verre compris) : un libellé trop long est coupé par « … ».
struct BarColumnStack: Layout {
    private var bounds: ClosedRange<CGFloat> {
        (BarColumn.minWidth - 2 * BarColumn.inset)...(BarColumn.maxWidth - 2 * BarColumn.inset)
    }

    private func width(_ subviews: Subviews) -> CGFloat {
        let widest = subviews.map { $0.sizeThatFits(.unspecified).width }.max() ?? 0
        return min(max(widest, bounds.lowerBound), bounds.upperBound)
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let w = width(subviews)
        let h = subviews.reduce(0) { $0 + $1.sizeThatFits(ProposedViewSize(width: w, height: nil)).height }
        return CGSize(width: w, height: h)
    }

    func placeSubviews(in rect: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let w = width(subviews)
        var y = rect.minY
        for view in subviews {
            let size = view.sizeThatFits(ProposedViewSize(width: w, height: nil))
            view.place(at: CGPoint(x: rect.minX, y: y), anchor: .topLeading, proposal: ProposedViewSize(width: w, height: size.height))
            y += size.height
        }
    }
}

/// Une ligne de la colonne : icône puis libellé (coupé par « … »), ce qui
/// l'accompagne (pastilles), ▸ quand elle ouvre un menu. Toute la largeur.
struct BarColumnLine<Trailing: View>: View {
    let icon: String
    let text: String
    var tint: Color = Theme.text2
    var textColor: Color = Theme.text
    var caret = false
    @ViewBuilder var trailing: Trailing

    var body: some View {
        HStack(spacing: 10) {
            Icon(icon, size: 16, bold: true).foregroundStyle(tint).frame(width: 18)
            Text(text).font(Theme.sans(13)).foregroundStyle(textColor).lineLimit(1).truncationMode(.tail)
            trailing
            Spacer(minLength: 8)
            if caret { Icon("caret-right", size: 10, bold: true).foregroundStyle(Theme.faint) }
        }
        .padding(.horizontal, 10)
        .frame(height: BarColumn.row)
        .frame(maxWidth: .infinity, alignment: .leading)
        .contentShape(Rectangle())
    }
}

extension BarColumnLine where Trailing == EmptyView {
    init(icon: String, text: String, tint: Color = Theme.text2, textColor: Color = Theme.text, caret: Bool = false) {
        self.init(icon: icon, text: text, tint: tint, textColor: textColor, caret: caret) { EmptyView() }
    }
}

/// Anneau de focus quand la manette pilote la barre.
struct BarRing: View {
    let on: Bool
    let focus: Int

    var body: some View {
        RoundedRectangle(cornerRadius: 9)
            .stroke(Theme.accent, lineWidth: 2)
            .neon(.lit)
            .opacity(on ? 1 : 0)
            .animation(.easeOut(duration: 0.15), value: focus)
    }
}

/// « Se déconnecter » : le bouton rouge au bout de la barre.
struct BarEndButton: View {
    let title: String
    var icon = "power"
    let action: () -> Void
    @Environment(\.barColumn) private var column

    var body: some View {
        if column != nil {
            // Dans la colonne : la dernière ligne, en rouge.
            Button(action: action) {
                HStack(spacing: 10) {
                    Icon(icon, size: 16, bold: true).frame(width: 18)
                    Text(title).lineLimit(1).truncationMode(.tail)
                    Spacer(minLength: 8)
                }
                .font(Theme.sans(13, .semibold))
                .foregroundStyle(Theme.dangerText)
                .padding(.horizontal, 10)
                .frame(height: BarColumn.row + 2)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(Theme.danger.opacity(0.14), in: RoundedRectangle(cornerRadius: 8))
                .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(Theme.danger.opacity(0.4)))
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .padding(.top, 4)
            .accessibilityLabel(title)
        } else {
            row
        }
    }

    private var row: some View {
        Button(action: action) {
            HStack(spacing: 8) {
                Icon(icon, size: 15, bold: true)
                BarFold(from: 2) { Text(title).lineLimit(1).fixedSize() }
            }
            .font(Theme.sans(13, .semibold))
            .foregroundStyle(Theme.dangerText)
            .padding(.horizontal, 14)
            .frame(height: 36)
            .background(Theme.danger.opacity(0.14), in: RoundedRectangle(cornerRadius: 9))
            .overlay(RoundedRectangle(cornerRadius: 9).strokeBorder(Theme.danger.opacity(0.4)))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(title)
    }
}

/// Plusieurs ordinateurs (docs/link-ui.md) : vos autres ordinateurs, dans
/// l'ordre de l'accueil, avec leur point et leur état comme dans le menu de
/// l'icône. Un ordinateur en ligne ouvre sa session (une fenêtre de plus), un
/// ordinateur hors ligne se réveille comme depuis l'accueil ; ceux déjà en
/// session sont cochés et passent devant (« Afficher »). Sans autre
/// ordinateur, pas de menu.
struct ComputersMenu: View {
    @ObservedObject var session: SessionController
    @ObservedObject var store: HostStore
    @ObservedObject var sessions: SessionManager
    /// Barre étroite : l'icône seule.
    var compact = false
    @Environment(\.barColumn) private var column

    var body: some View {
        let items = Self.items(for: session, store: store, sessions: sessions)
        if !items.isEmpty {
            GlassMenu(items: items, onOpen: { Task { await store.refreshAll() } }) {
                if column != nil {
                    BarColumnLine(icon: "desktop-tower", text: String(localized: "Ordinateurs"), caret: true)
                        .accessibilityElement(children: .ignore)
                        .accessibilityLabel("Ordinateurs")
                } else {
                HStack(spacing: 7) {
                    Icon("desktop-tower", size: 16, bold: true).foregroundStyle(Theme.text2)
                    if !compact {
                        Text("Ordinateurs").font(Theme.sans(13)).foregroundStyle(Theme.text2).lineLimit(1).fixedSize()
                    }
                    Icon("caret-down", size: 10, bold: true).foregroundStyle(Theme.faint)
                }
                .padding(.horizontal, compact ? 8 : 10)
                .frame(height: 34)
                .contentShape(Rectangle())
                .accessibilityElement(children: .ignore)
                .accessibilityLabel("Ordinateurs")
                }
            }
        }
    }

    /// Les lignes du menu : les autres ordinateurs, dans l'ordre de l'accueil
    /// (aussi lues par la démonstration, `bar-dump`).
    static func items(for session: SessionController, store: HostStore, sessions: SessionManager) -> [GlassMenuItem] {
        store.ordered.filter { $0.id != session.host.id }.map { item($0, store: store, sessions: sessions) }
    }

    private static func item(_ host: Host, store: HostStore, sessions: SessionManager) -> GlassMenuItem {
        let state = ComputerState(host, store: store)
        let id = host.id.uuidString
        if let other = sessions.session(for: host.id) {
            return .init(id: id, title: state.title, checked: true, dot: state.dot, detail: String(localized: "Afficher")) { other.bringToFront() }
        }
        if state.online == false {
            // La Station revient d'elle-même : rien à faire.
            if state.restarting || state.updating {
                return .init(id: id, title: state.title, dot: state.dot, enabled: false) {}
            }
            if state.waking {
                return .init(id: id, title: state.title, dot: state.dot, detail: LinkText.waking, enabled: false) {}
            }
            if store.canWake(host) {
                return .init(id: id, title: state.title, dot: state.dot, detail: LinkText.wake) { store.wake(host) }
            }
            return .init(id: id, title: state.title, dot: state.dot, detail: String(localized: "Réessayer")) {
                Task { await store.retry(host) }
            }
        }
        // En ligne (et « Recherche… », comme l'accueil) : une session de plus, quatre au plus.
        return .init(id: id, title: state.title, dot: state.dot, enabled: !sessions.isFull,
                     help: sessions.isFull ? LinkText.computersLimit : nil) { AppModel.shared.connect(host) }
    }
}

/// Courbe des latences des dernières secondes, avec le repère d'une image à 120 Hz.
private struct Sparkline: View {
    let values: [Double]

    var body: some View {
        Canvas { ctx, size in
            let budget = 1000.0 / 120
            let top = max(budget * 1.6, values.max() ?? budget)
            let y = { (v: Double) in size.height - CGFloat(v / top) * (size.height - 2) - 1 }
            var guide = Path()
            guide.move(to: CGPoint(x: 0, y: y(budget)))
            guide.addLine(to: CGPoint(x: size.width, y: y(budget)))
            ctx.stroke(guide, with: .color(Color.white.opacity(0.18)), style: StrokeStyle(lineWidth: 1, dash: [2, 3]))
            guard values.count > 1 else { return }
            var p = Path()
            for (i, v) in values.enumerated() {
                let pt = CGPoint(x: size.width * CGFloat(i) / CGFloat(max(1, values.count - 1)), y: y(v))
                if i == 0 { p.move(to: pt) } else { p.addLine(to: pt) }
            }
            ctx.stroke(p, with: .color(Theme.accent), style: StrokeStyle(lineWidth: 1.5, lineJoin: .round))
        }
        .accessibilityHidden(true)
    }
}

/// Rappel des touches quand la manette pilote la barre (une partie sur
/// console : ses textes et ses touches).
struct PadBanner: View {
    var away = String(localized: "L'ordinateur ne la reçoit plus")
    var accept = "A / ✕"
    var back = "B / ○"
    var combo = "L1 R1 START SELECT"
    var comboLabel = String(localized: "revenir à l'ordinateur")

    private func key(_ k: String, _ label: String) -> some View {
        HStack(spacing: 5) {
            Text(k).font(Theme.mono(11, .medium)).foregroundStyle(Theme.text)
            Text(label).font(Theme.sans(12)).foregroundStyle(Theme.text2)
        }
    }

    var body: some View {
        // Fenêtre étroite : les phrases laissent la place aux touches, qui défilent au besoin.
        ViewThatFits(in: .horizontal) {
            row(title: true, away: true)
            row(title: true, away: false)
            row(title: false, away: false)
            ScrollView(.horizontal, showsIndicators: false) { row(title: false, away: false) }
        }
        .frame(height: 40)
        .glass(12, tint: 0.6)
        .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(Theme.accent.opacity(0.4)))
        .padding(.horizontal, 8)
    }

    private func row(title: Bool, away showsAway: Bool) -> some View {
        HStack(spacing: 16) {
            if title {
                HStack(spacing: 7) {
                    Icon("game-controller", size: 16, bold: true)
                    Text("La manette pilote KyberNow Link")
                }
                .font(Theme.sans(12, .semibold))
                .foregroundStyle(Theme.accentLight)
                if showsAway { Text(away).font(Theme.sans(12)).foregroundStyle(Theme.faint) }
                Rectangle().fill(Color.white.opacity(0.18)).frame(width: 1, height: 18)
            }
            key("◀ ▶", String(localized: "naviguer"))
            key(accept, String(localized: "choisir"))
            key(back, String(localized: "fermer"))
            key(combo, comboLabel)
        }
        .padding(.horizontal, 16)
        .fixedSize()
    }
}

// MARK: - Bouton flottant (docs/link-ui.md, « Bouton flottant »)

/// La pastille du « Menu de session » en bouton flottant : 36 points, le
/// symbole de KyberNow Link sur le fond sombre de la barre, à 60 % (pleine
/// au survol), sur l'image de l'écran principal. Un clic (appui et
/// relâchement sans déplacement) ouvre la barre ; barre ouverte, la pastille
/// reste à sa place, inversée (`active` : fond clair, symbole du fond de la
/// barre, pleine), et un clic la referme, comme Échap. Un appui suivi d'un
/// déplacement de plus de 4 points la déplace. Ni l'un ni l'autre ne part à
/// l'ordinateur : la pastille prend les événements de souris à la place de
/// l'image. Une vue AppKit à part, hors de la couche SwiftUI de la session
/// (qui sort de la composition quand elle n'a rien à montrer). Sa place est
/// gardée pour cet ordinateur sur ce Mac, en fractions de l'image (pas
/// synchronisée : les écrans diffèrent), et ramenée dans l'image quand la
/// fenêtre rétrécit.
final class FloatingMenuButton: NSView {
    /// Diamètre de la pastille.
    static let size: CGFloat = 36
    /// En haut à gauche au départ, à 16 points des bords (comme Parsec).
    static let margin: CGFloat = 16
    /// Au-delà de ce déplacement (points), un appui déplace la pastille.
    static let dragThreshold: CGFloat = 4

    /// Le clic : la session ouvre sa barre, ou la referme quand elle est ouverte.
    var onClick: (() -> Void)?

    /// La barre est ouverte : la pastille est inversée (fond clair, symbole
    /// du fond de la barre), pleine même sans survol, et le lecteur d'écran
    /// dit « Fermer la barre de session ».
    var active = false {
        didSet {
            guard active != oldValue else { return }
            refresh()
            setAccessibilityLabel(active ? String(localized: "Fermer la barre de session") : tip)
        }
    }
    /// L'infobulle, aussi le libellé du lecteur d'écran barre fermée.
    private let tip = String(localized: "Menu de la session (glisser pour déplacer)")

    /// La place gardée, par ordinateur, dans les préférences de l'app.
    private let defaultsKey: String
    private let face: NSHostingView<FloatingMenuFace>
    private var tracking: NSTrackingArea?
    /// L'appui en cours : où il a commencé (fenêtre) et l'origine de la pastille.
    private var press: (start: NSPoint, origin: NSPoint)?
    private var dragging = false
    /// Plein écran, sortie, taille : la place est refaite une fois la fenêtre posée.
    private var windowObservers: [NSObjectProtocol] = []
    private var hovered = false {
        didSet {
            if hovered != oldValue { refresh() }
        }
    }

    /// Le dessin et l'opacité suivent le survol et la barre ouverte.
    private func refresh() {
        face.rootView = FloatingMenuFace(hovered: hovered, active: active)
        alphaValue = hovered || active ? 1 : 0.6
    }

    init(hostID: UUID) {
        defaultsKey = "menuButtonSpot." + hostID.uuidString
        face = NSHostingView(rootView: FloatingMenuFace(hovered: false, active: false))
        super.init(frame: NSRect(x: 0, y: 0, width: Self.size, height: Self.size))
        wantsLayer = true
        alphaValue = 0.6
        face.frame = bounds
        face.autoresizingMask = [.width, .height]
        addSubview(face)
        toolTip = tip
        setAccessibilityElement(true)
        setAccessibilityRole(.button)
        setAccessibilityLabel(tip)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) n'est pas pris en charge") }

    override var isHidden: Bool {
        didSet {
            if isHidden {
                hovered = false
                press = nil
                dragging = false
            }
        }
    }

    /// Sa place dans la vue de session, origine en haut à gauche (le repère de la barre).
    var rectFromTop: CGRect {
        let height = superview?.bounds.height ?? 0
        return CGRect(x: frame.minX, y: height - frame.maxY, width: frame.width, height: frame.height)
    }

    // MARK: Place

    override func viewDidMoveToSuperview() {
        super.viewDidMoveToSuperview()
        place()
    }

    /// La fenêtre connue : la place par défaut tient compte de sa barre de titre.
    /// Elle est refaite quand la fenêtre a fini d'entrer en plein écran, d'en
    /// sortir ou de changer de taille : placée pendant le passage en plein
    /// écran (barre de titre encore comptée, taille de la fenêtre d'avant), la
    /// pastille restait au bord gauche, à mi-hauteur (vu le 02/12/2026).
    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        windowObservers.forEach(NotificationCenter.default.removeObserver)
        windowObservers = []
        if let window {
            let names: [Notification.Name] = [NSWindow.didEnterFullScreenNotification, NSWindow.didExitFullScreenNotification,
                                              NSWindow.didResizeNotification, NSWindow.didChangeScreenNotification]
            windowObservers = names.map { name in
                NotificationCenter.default.addObserver(forName: name, object: window, queue: .main) { [weak self] _ in
                    MainActor.assumeIsolated { self?.place() }
                }
            }
        }
        place()
    }

    /// La fenêtre change de taille : la place gardée, ramenée dans l'image.
    override func resize(withOldSuperviewSize oldSize: NSSize) {
        place()
    }

    /// Le centre gardé, en fractions de l'image depuis le coin haut gauche.
    private var stored: CGPoint? {
        get {
            guard let f = UserDefaults.standard.array(forKey: defaultsKey) as? [Double], f.count == 2,
                  f.allSatisfy({ $0.isFinite }) else { return nil }
            return CGPoint(x: f[0], y: f[1])
        }
        set {
            if let newValue {
                UserDefaults.standard.set([Double(newValue.x), Double(newValue.y)], forKey: defaultsKey)
            } else {
                UserDefaults.standard.removeObject(forKey: defaultsKey)
            }
        }
    }

    /// La pastille à sa place : la place gardée, sinon en haut à gauche (sous
    /// la barre de titre transparente d'une fenêtre, pas sous ses boutons).
    func place() {
        guard let area = superview?.bounds, area.width > 0, area.height > 0, !dragging else { return }
        let s = Self.size
        let center: CGPoint
        if let f = stored {
            center = CGPoint(x: f.x * area.width, y: f.y * area.height)
        } else {
            var top: CGFloat = 0
            if let window, !window.styleMask.contains(.fullScreen) {
                // La barre de titre seule (une trentaine de points), jamais plus :
                // pendant un passage en plein écran, contentLayoutRect n'est pas à jour.
                top = min(max(0, area.height - window.contentLayoutRect.maxY), 60)
            }
            center = CGPoint(x: Self.margin + s / 2, y: top + Self.margin + s / 2)
        }
        let x = min(max(center.x - s / 2, 0), max(0, area.width - s))
        let yFromTop = min(max(center.y - s / 2, 0), max(0, area.height - s))
        setFrameOrigin(NSPoint(x: x, y: area.height - yFromTop - s))
    }

    /// Le centre gardé, en fractions de l'image.
    private func save() {
        guard let area = superview?.bounds, area.width > 0, area.height > 0 else { return }
        stored = CGPoint(x: frame.midX / area.width, y: (area.height - frame.midY) / area.height)
    }

    // MARK: Souris

    /// La pastille est ronde : à côté d'elle, le clic va à l'image.
    override func hitTest(_ point: NSPoint) -> NSView? {
        guard !isHidden, frame.contains(point) else { return nil }
        let local = convert(point, from: superview)
        let r = bounds.width / 2
        return hypot(local.x - r, local.y - r) <= r ? self : nil
    }

    /// Le premier clic dans une fenêtre de session qui n'a pas le clavier compte.
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        if let tracking { removeTrackingArea(tracking) }
        let area = NSTrackingArea(rect: bounds, options: [.mouseEnteredAndExited, .activeInActiveApp, .inVisibleRect, .cursorUpdate],
                                  owner: self)
        addTrackingArea(area)
        tracking = area
    }

    override func mouseEntered(with event: NSEvent) { hovered = true }
    override func mouseExited(with event: NSEvent) { if press == nil { hovered = false } }

    /// Le pointeur du Mac sur la pastille, pas la forme de celui de l'ordinateur.
    override func cursorUpdate(with event: NSEvent) { NSCursor.arrow.set() }
    override func resetCursorRects() { addCursorRect(bounds, cursor: .arrow) }

    override func mouseDown(with event: NSEvent) {
        press = (event.locationInWindow, frame.origin)
        dragging = false
        hovered = true
    }

    override func mouseDragged(with event: NSEvent) {
        guard let press, let area = superview?.bounds else { return }
        let dx = event.locationInWindow.x - press.start.x, dy = event.locationInWindow.y - press.start.y
        if !dragging, hypot(dx, dy) <= Self.dragThreshold { return }
        dragging = true
        let s = Self.size
        setFrameOrigin(NSPoint(x: min(max(press.origin.x + dx, 0), max(0, area.width - s)),
                               y: min(max(press.origin.y + dy, 0), max(0, area.height - s))))
    }

    override func mouseUp(with event: NSEvent) {
        guard press != nil else { return }
        let moved = dragging
        press = nil
        dragging = false
        if moved {
            save()
        } else if bounds.contains(convert(event.locationInWindow, from: nil)) {
            onClick?()
        }
        if !bounds.contains(convert(event.locationInWindow, from: nil)) { hovered = false }
    }

    // Les autres boutons et la molette sur la pastille ne vont pas à l'ordinateur.
    override func rightMouseDown(with event: NSEvent) {}
    override func rightMouseUp(with event: NSEvent) {}
    override func otherMouseDown(with event: NSEvent) {}
    override func otherMouseUp(with event: NSEvent) {}
    override func scrollWheel(with event: NSEvent) {}

    override func accessibilityPerformPress() -> Bool {
        onClick?()
        return true
    }
}

/// Le dessin de la pastille : le fond sombre de la barre (`glass`), le symbole
/// au repos, à demi allumé au survol. Barre ouverte (`active`), inversée :
/// fond clair rgb(245 247 250), symbole entier du fond de la barre
/// rgb(9 13 18), sans néon (comme `ACTIVE_BACKGROUND` et `ACTIVE_MARK` de
/// l'app Windows).
private struct FloatingMenuFace: View {
    var hovered: Bool
    var active: Bool

    var body: some View {
        if active {
            Mark(size: 20, level: .off, ice: Theme.bar, signal: Theme.bar)
                .frame(width: FloatingMenuButton.size, height: FloatingMenuButton.size)
                .background(Circle().fill(Theme.rgb(0xF5F7FA)))
                .clipShape(Circle())
                .allowsHitTesting(false)
        } else {
            Mark(size: 20, level: hovered ? .hover : .off)
                .frame(width: FloatingMenuButton.size, height: FloatingMenuButton.size)
                .glass(FloatingMenuButton.size / 2, tint: 0.62)
                .clipShape(Circle())
                .allowsHitTesting(false)
        }
    }
}
