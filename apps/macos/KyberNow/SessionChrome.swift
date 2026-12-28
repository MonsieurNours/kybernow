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
        let spot = CGPoint(x: local.x, y: fromTop)
        // Un avis à boutons, la proposition d'adapter l'image, le bandeau de PyroWave ou d'Auto
        // prennent leurs clics (MAC-11) ; le reste passe.
        let notices = [(session.hint?.takesClick == true, session.hintRect), (session.screenOfferShown, session.screenOfferRect), (session.pyrowaveBanner, session.pyrowaveBannerRect)]
        if notices.contains(where: { $0.0 && $0.1.contains(spot) }) { return super.hitTest(point) }
        if session.panel != nil, session.panelRect.contains(CGPoint(x: local.x, y: fromTop)) { return super.hitTest(point) }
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

    var body: some View {
        ZStack(alignment: .top) {
            // Les témoins sont tracés dans l'image ; ici seulement sans moteur (démonstration).
            if session.engineless, session.signals.any {
                SessionSignals(facts: session.signals).padding(14).frame(maxWidth: .infinity, alignment: .leading)
            }
            // La barre de la 0.90 : montée pendant sa fermeture, absente ensuite.
            SessionDeskView(session: session, share: session.share, lend: session.lend, sessions: AppModel.shared.sessions)
            SessionDialogs(session: session)
            // La connexion, l'échec et la fin, à côté du bloc de cristal (0.90).
            ConnectionStage(session: session)
            PassageCapsule(session: session, sessions: AppModel.shared.sessions)
                .frame(maxHeight: .infinity, alignment: .bottom)
                .padding(.bottom, 92)
            SessionNotices(session: session)
            // « ⌃⌥⌘/ : tous les raccourcis », en bas de l'image (docs/link-ui.md, « Avis à chaque session »).
            if streaming, let reminder = session.shortcutsReminder, session.shortcuts == nil {
                ShortcutsReminderToast(reminder: reminder)
                    .allowsHitTesting(false)
                    .frame(maxHeight: .infinity, alignment: .bottom)
                    .padding(.bottom, 16)
                    .transition(.move(edge: .bottom).combined(with: .opacity))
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
        .onPreferenceChange(SessionBarRectKey.self) { rect in
            // Sans barre, la valeur retombe à zéro : la dernière mesure reste.
            if rect != .zero { session.barRect = rect }
        }
        .animation(Theme.easeOut, value: session.barVisible)
        .animation(Theme.easeOut, value: session.shortcuts != nil)
        .animation(Theme.easeOut, value: session.shortcutsReminder)
        .coordinateSpace(.named("kn.session"))
        .environment(\.kn, KNPalette(dark: true, tint: session.host.crystal))
        .environment(\.knDeck, session.padMode ? session.deck : nil)
        .preferredColorScheme(.dark)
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
        case .reconnecting, .streaming, .failed, .ending, .ended: return .hidden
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
