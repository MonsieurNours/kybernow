// La session à l'écran, sur iPhone (toujours en paysage) et sur iPad
// (maquettes iOS, planches 3, 4, 5 et 8) : l'écran de connexion et ses trois
// étapes (docs/link-ui.md), le passage qui s'ouvre sur l'image, la languette
// et la barre, le bouton du clavier et sa rangée de touches, le menu Touches,
// les statistiques, les capsules des événements.
//
// Dès la première image, l'image seule : ni capsule d'arrivée, ni chiffre,
// ni barre qui s'ouvre d'elle-même ; les statistiques sont dans la barre, à
// la demande. Les capsules des événements (reconnexion, mode changé, manette
// branchée) sont toujours en haut de l'image, jamais une alerte modale.
//
// La manette à l'écran (ScreenPad.swift) se pose sur l'image, sous les
// capsules et la barre ; tant qu'elle est là, le bouton du clavier au pouce
// droit laisse sa place à A B X Y (le clavier reste dans la barre) et les
// capsules se resserrent entre ses gâchettes.

import GameController
import KyberKit
import SwiftUI
import UIKit

struct SessionView: View {
    @ObservedObject var session: SessionController
    @EnvironmentObject private var pads: GamepadBridge
    @State private var keyboardRow: KeyboardRow?
    /// Le passage a fini de s'ouvrir : retiré de l'arbre (ses fonds animés sans
    /// fin tournaient sous l'image, à opacité 0, toute la session).
    @State private var passageGone = false

    private var revealed: Bool { session.revealedAt != nil }
    private var isReconnecting: Bool { if case .reconnecting = session.phase { return true } else { return false } }
    private var streaming: Bool { session.phase == .streaming }

    var body: some View {
        GeometryReader { g in
            ZStack {
                Color.black
                // L'ordinateur, en direct. Aucun effet SwiftUI (flou,
                // luminosité) sur la vue Metal : il la figerait sur une image.
                StreamStage(view: session.streamView)
                    .ignoresSafeArea()

                if session.phase != .ended, !passageGone {
                    Passage(host: session.host, open: revealed, title: session.title,
                            button: session.isBorrower ? LendText.borrow : session.isWatching ? Share.watchWord(.action) : session.isGuest ? ShareText.joinButton : String(localized: "Se connecter"))
                        .allowsHitTesting(false)
                        .ignoresSafeArea()
                }

                if !revealed, session.phase != .ending, !isFailed {
                    ConnectingCard(session: session)
                        .frame(maxWidth: 420)
                        .frame(maxHeight: .infinity, alignment: .bottom)
                        .padding(.horizontal, 16)
                        .padding(.bottom, 24)
                        .transition(.opacity)
                }

                if streaming || isReconnecting {
                    chrome(size: g.size)
                }

                if case let .failed(message) = session.phase {
                    // La fin d'un emprunt : sa raison seule et « Fermer » ; réseau perdu :
                    // « Vous pouvez revenir pendant 15 min. » et « Revenir ».
                    SessionFailure(host: session.host, title: session.title, message: message, connecting: !revealed,
                                   shareEnd: session.shareEndText != nil || session.lendEndText != nil,
                                   eyebrow: session.isBorrower ? LendText.endEyebrow : nil,
                                   doneTitle: session.isBorrower ? LendText.close : nil,
                                   comeBack: session.canComeBack ? { session.comeBack() } : nil) { session.dismissFailure() }
                        .transition(.opacity)
                }
            }
        }
        .ignoresSafeArea()
        .statusBarHidden()
        .persistentSystemOverlays(.hidden)
        .defersSystemGestures(on: .all)
        .sheet(isPresented: $session.keysMenu) {
            KeysMenu(session: session)
                .presentationDetents([.medium])
                .presentationBackground(.ultraThinMaterial)
        }
        // Prêter l'ordinateur, hôte : le panneau (durée, compte Steam, code, demandes).
        .sheet(isPresented: $session.lendSheet) {
            LendPanelView(computer: session.host.name, os: session.host.os, lend: session.lend)
                .presentationDetents([.medium, .large])
                .presentationBackground(Theme.bar)
        }
        // Un ami : « Rendre l'ordinateur à {hôte} ? ».
        .confirmationDialog(LendText.giveBackQuestion(session.lendHost), isPresented: $session.giveBackAsked, titleVisibility: .visible) {
            Button(LendText.giveBack, role: .destructive) { session.giveBack() }
            Button(StationText.cancel, role: .cancel) {}
        }
        // KyberNow Share, hôte : le panneau (code, QR code, invités).
        .sheet(isPresented: $session.shareSheet) {
            SharePanelView(session: session, share: session.share)
                .presentationDetents([.medium, .large])
                .presentationBackground(Theme.bar)
        }
        // La liste des raccourcis, iPhone : une feuille (l'iPad : un panneau sur l'image).
        .sheet(isPresented: Binding(get: { session.shortcuts != nil && !DeviceDisplay.isPad },
                                    set: { if !$0 { session.closeShortcuts() } })) {
            if let sheet = session.shortcuts {
                ShortcutsPhoneSheet(sheet: sheet, close: session.closeShortcuts)
            }
        }
        .sheet(isPresented: Binding(get: { session.statsSheet && !DeviceDisplay.isPad }, set: { session.statsSheet = $0 })) {
            SessionStatsView(session: session)
                .presentationDetents([.medium, .large])
                .presentationBackgroundInteraction(.enabled(upThrough: .medium))
                .presentationBackground(Theme.bar)
        }
        .onAppear {
            let row = KeyboardRow(session: session)
            keyboardRow = row
            session.streamView.keyboardAccessory = row.view
        }
        .onChange(of: revealed) { _, now in
            guard now else { return }
            // Après l'ouverture (1,5 s) : comme sur l'Apple TV.
            DispatchQueue.main.asyncAfter(deadline: .now() + 1.7) { passageGone = true }
        }
        .onDisappear {
            if session.streamView.keyboardAccessory === keyboardRow?.view { session.streamView.keyboardAccessory = nil }
            keyboardRow = nil
        }
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillHideNotification)) { _ in
            session.keyboardHiding()
        }
    }

    private var isFailed: Bool { if case .failed = session.phase { return true } else { return false } }

    private var padShown: Bool { streaming && session.screenPad }

    /// Languette, barre, capsules, clavier, statistiques.
    @ViewBuilder
    private func chrome(size: CGSize) -> some View {
        ZStack {
            // Le voyant de la caméra (docs/link-ui.md) : barre fermée, tant
            // qu'elle part, une petite capsule en haut à gauche.
            if streaming, !session.barOpen, session.cameraState == .sending {
                VStack {
                    HStack {
                        Text(CameraText.indicator)
                            .font(Theme.sans(11, .semibold)).foregroundStyle(Theme.dangerText)
                            .padding(.horizontal, 8).frame(height: 20)
                            .background(Color.black.opacity(0.55), in: Capsule())
                        Spacer()
                    }
                    Spacer()
                }
                .padding(.top, size.width >= 600 ? 8 : 34).padding(.leading, 12)
                .allowsHitTesting(false)
            }
            // Pupitre : l'image est sur l'écran externe, l'appareil est le pavé.
            if session.external {
                ConsoleSurface(deviceIsPad: DeviceDisplay.isPad)
                    .allowsHitTesting(false)
                    .transition(.opacity)
            }
            if streaming, session.screenPad {
                let s = session.host.settings
                ScreenPadOverlay(layout: s.screenPadLayout, size: s.screenPadSize, opacity: s.screenPadOpacity,
                                 haptics: PadHaptics.available ? s.screenPadHaptics : .off,
                                 topReserved: session.external ? 76 : 0) { session.toggleScreenPadLayout() }
                    .ignoresSafeArea()
                    .transition(.opacity)
            }
            // Capsules en haut de l'image.
            VStack(spacing: 10) {
                if isReconnecting {
                    StateCapsule(icon: nil, neon: true, title: String(localized: "Connexion perdue · reconnexion à \(session.host.name)…"),
                                 detail: String(localized: "L'image reste figée ; la session reprend où elle était.")) {
                        Button("Se déconnecter") { session.end() }.buttonStyle(GlassButton(height: 44, fontSize: 14))
                    }
                } else if session.pyrowaveBanner {
                    // PyroWave choisi, en Wi-Fi ou par le relais, ou réseau qui sature (docs/link-ui.md) : 8 s ou la croix.
                    StateCapsule(icon: "warning", tint: Theme.warn, title: session.pyrowaveBannerTitle,
                                 detail: [PyroWaveText.bannerBody, session.loweredText].compactMap { $0 }.joined(separator: " ")) {
                        if !session.isVisitor {
                            Button(PyroWaveText.switchToHEVC) { session.switchToHEVC() }.buttonStyle(GlassButton(height: 44, fontSize: 14))
                        }
                        Button { session.closePyroWaveBanner() } label: {
                            Icon("x", size: 16).foregroundStyle(Theme.warnText).frame(width: 44, height: 44)
                        }
                        .accessibilityLabel(Text("Fermer"))
                    }
                } else if session.autoNetworkBanner {
                    // Profil Auto, autre réseau que celui du test (docs/link-ui.md) : 8 s ou la croix.
                    StateCapsule(icon: "info", tint: Theme.accentLight, title: AutoText.otherNetwork, detail: AutoText.otherNetworkText) {
                        if !session.isVisitor {
                            Button(AutoText.again) { session.runAutoTest() }.buttonStyle(GlassButton(height: 44, fontSize: 14))
                        }
                        Button { session.closeAutoNetworkBanner() } label: {
                            Icon("x", size: 16).foregroundStyle(Theme.muted).frame(width: 44, height: 44)
                        }
                        .accessibilityLabel(Text("Fermer"))
                    }
                } else if let note = session.fallbackNote {
                    StateCapsule(icon: "warning", tint: Theme.warn, title: note, detail: nil) { EmptyView() }
                } else if let note = session.notice {
                    let capsule = StateCapsule(icon: session.noticeIcon, title: note, detail: nil) {
                        if session.noticeOpensSettings {
                            Button("Ouvrir les Réglages") {
                                if let url = URL(string: UIApplication.openSettingsURLString) { UIApplication.shared.open(url) }
                            }
                            .buttonStyle(GlassButton(height: 44, fontSize: 14))
                        } else if let offer = session.modeRestoreOffer {
                            Button(offer) { session.restoreMode() }.buttonStyle(GlassButton(height: 44, fontSize: 14))
                        }
                    }
                    if session.noticeOpensShare {
                        // La demande d'un invité se choisit : elle ouvre le panneau du partage.
                        Button { session.shareSheet = true } label: { capsule }
                            .buttonStyle(.plain)
                    } else if session.noticeOpensLend {
                        // Une demande d'emprunt se choisit : elle ouvre le panneau du prêt.
                        Button { session.lendSheet = true } label: { capsule }
                            .buttonStyle(.plain)
                    } else {
                        capsule
                    }
                } else if let pad = pads.notice {
                    StateCapsule(icon: "game-controller", title: pad, detail: nil) { EmptyView() }
                }
            }
            // Manette à l'écran : entre ses gâchettes, sous sa rangée du haut.
            .frame(maxWidth: padShown ? min(520, size.width * 0.6) : 620)
            .frame(maxHeight: .infinity, alignment: .top)
            .padding(.top, session.barOpen ? 80 : padShown && size.height < 600 ? 64 : 44)
            .padding(.horizontal, 16)
            .animation(Theme.easeOut, value: session.notice)

            if session.barOpen {
                SessionBar(session: session)
                    .frame(maxHeight: .infinity, alignment: .top)
                    .padding(.top, 10)
                    .padding(.horizontal, 16)
                    .transition(.move(edge: .top).combined(with: .opacity))
            } else if streaming {
                Tab(session: session, share: session.share, lend: session.lend)
                    // Le voyant de la caméra garde sa place à gauche (fenêtre étroite : il est dessous).
                    .padding(.horizontal, session.cameraState == .sending && size.width >= 600 ? 92 : 8)
                    .frame(maxHeight: .infinity, alignment: .top)
                    .transition(.opacity)
            }

            // Le bouton du clavier : pas pour un invité à qui l'hôte n'a pas donné le clavier et la souris.
            if streaming, !session.barOpen, !padShown, !session.isGuest || session.shareRole.keyboardAndMouse {
                HStack(alignment: .bottom) {
                    Spacer()
                    Button {
                        session.toggleKeyboard()
                    } label: {
                        Icon("keyboard", size: 22)
                            .foregroundStyle(Theme.text)
                            .frame(width: 52, height: 52)
                            .glass(26)
                    }
                    .accessibilityLabel(Text(session.keyboardShown ? "Fermer le clavier" : "Ouvrir le clavier"))
                }
                .frame(maxHeight: .infinity, alignment: .bottom)
                .padding(.horizontal, size.width > size.height ? 48 : 20)
                .padding(.bottom, 28)
            }

            // « ⌃⌥⌘/ : tous les raccourcis » (ou la combinaison de la manette), en bas
            // de l'image, à l'arrivée de la première image ; il laisse la place au bouton du clavier.
            if streaming, let reminder = session.shortcutsReminder, session.shortcuts == nil {
                ShortcutsReminderCapsule(reminder: reminder)
                    .frame(maxWidth: min(560, max(220, size.width - 2 * (size.width > size.height ? 120 : 84))))
                    .frame(maxHeight: .infinity, alignment: .bottom)
                    .padding(.bottom, padShown ? 16 : 34)
                    .allowsHitTesting(false)
                    .transition(.opacity.combined(with: .offset(y: 10)))
            }

            // iPad : la liste des raccourcis, centrée sur l'image ; un toucher à côté la ferme.
            if DeviceDisplay.isPad, let sheet = session.shortcuts {
                ShortcutsPadOverlay(sheet: sheet, shortcut: GCKeyboard.coalesced != nil ? Shortcuts.texts(session.shortcutsContext).shortcut : "",
                                    close: session.closeShortcuts)
            }

            // iPad : le panneau des statistiques, en bas à droite.
            if DeviceDisplay.isPad, session.statsSheet {
                SessionStatsView(session: session)
                    .frame(width: min(600, size.width - 48))
                    .background(RoundedRectangle(cornerRadius: 18, style: .continuous).fill(Theme.bar))
                    .overlay(RoundedRectangle(cornerRadius: 18, style: .continuous).strokeBorder(Theme.line))
                    .overlay(alignment: .topTrailing) {
                        Button { session.statsSheet = false } label: {
                            Icon("x", size: 16).foregroundStyle(Theme.muted).frame(width: 44, height: 44)
                        }
                        .accessibilityLabel(Text("Fermer les statistiques"))
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomTrailing)
                    .padding(24)
                    .transition(.opacity)
            }
        }
    }
}

// MARK: - L'image

/// La vue de session UIKit dans SwiftUI, dans un contrôleur qui demande le
/// verrouillage du pointeur d'iPadOS quand la vue le veut (IOS-09).
struct StreamStage: UIViewControllerRepresentable {
    let view: StreamView
    func makeUIViewController(context: Context) -> PointerLockController { PointerLockController(stream: view) }
    func updateUIViewController(_ controller: PointerLockController, context: Context) {}
}

/// Hôte de la vue de session : `prefersPointerLocked` suit `StreamView.wantsPointerLock`.
/// iPadOS lit la préférence en descendant depuis le contrôleur racine de la
/// fenêtre ; elle est redemandée ici et chez chaque parent à chaque bascule.
final class PointerLockController: UIViewController {
    let stream: StreamView
    private var lockObserver: NSObjectProtocol?

    init(stream: StreamView) {
        self.stream = stream
        super.init(nibName: nil, bundle: nil)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    override func loadView() {
        let container = UIView()
        container.backgroundColor = .black
        stream.frame = container.bounds
        stream.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        container.addSubview(stream)
        view = container
    }

    override func viewDidLoad() {
        super.viewDidLoad()
        stream.onPointerLockChange = { [weak self] in self?.updateLock() }
        lockObserver = NotificationCenter.default.addObserver(forName: UIPointerLockState.didChangeNotification, object: nil, queue: .main) { [weak self] note in
            MainActor.assumeIsolated {
                guard let self, let scene = note.userInfo?[UIPointerLockState.sceneUserInfoKey] as? UIScene,
                      scene === self.view.window?.windowScene else { return }
                KyberLog.app.notice("pointeur de l'iPad \(scene.pointerLockState?.isLocked == true ? "verrouillé" : "libre", privacy: .public)")
            }
        }
    }

    deinit {
        if let lockObserver { NotificationCenter.default.removeObserver(lockObserver) }
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        updateLock()
    }

    override var prefersPointerLocked: Bool { stream.wantsPointerLock }

    private func updateLock() {
        var controller: UIViewController? = self
        while let c = controller {
            c.setNeedsUpdateOfPrefersPointerLocked()
            controller = c.parent
        }
        view.window?.rootViewController?.setNeedsUpdateOfPrefersPointerLocked()
    }
}

// MARK: - Le passage

/// Les deux moitiés de l'accueil (l'ordinateur, son nom, le bouton allumé),
/// le tube de néon de la couture à 45°, puis l'ouverture sur l'image. Même
/// passage que sur Mac et Apple TV.
struct Passage: View {
    /// L'ordinateur (sa dernière image) ; nil : une console, sur sa signature (`seed`).
    let host: Host?
    let open: Bool
    /// Le titre de la session (« Invité sur {nom} » pour un invité) et le bouton de l'accueil qu'il imite.
    var title: String?
    var button = String(localized: "Se connecter")
    /// Une console PlayStation : la signature de son accueil.
    var seed: String?
    @State private var tube = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        GeometryReader { g in
            let w = g.size.width, h = g.size.height
            let push = max(w, h) * 0.5
            ZStack {
                half(.topLeading, size: g.size)
                    .offset(x: open && !reduceMotion ? -push : 0, y: open && !reduceMotion ? -push : 0)
                half(.bottomTrailing, size: g.size)
                    .offset(x: open && !reduceMotion ? push : 0, y: open && !reduceMotion ? push : 0)
                // La couture : lumière et tube néon, le long de x + y = (w + h) / 2.
                ZStack {
                    Rectangle()
                        .fill(EllipticalGradient(colors: [Theme.accentFill.opacity(0.45), Theme.accentFill.opacity(0)], center: .center, startRadiusFraction: 0, endRadiusFraction: 0.5))
                        .frame(width: (w + h) * 1.1, height: min(w, h) * 0.6)
                        .blendMode(.screen)
                    ZStack {
                        Ellipse().fill(EllipticalGradient(colors: [Theme.accentFill.opacity(0.75), Theme.accentFill.opacity(0)], center: .center, startRadiusFraction: 0, endRadiusFraction: 0.5))
                            .frame(height: 84).blur(radius: 14)
                        Capsule().fill(Theme.accent).frame(height: 15).blur(radius: 5).opacity(0.95)
                        Capsule().fill(Theme.rgb(0xB9AFFF)).frame(height: 6)
                        Capsule().fill(Theme.neonCore).frame(height: 3).shadow(color: .white, radius: 4)
                    }
                    .frame(width: (w + h) * 0.72)
                    .mask(LinearGradient(stops: [.init(color: .clear, location: 0), .init(color: .black, location: 0.14),
                                                 .init(color: .black, location: 0.86), .init(color: .clear, location: 1)],
                                         startPoint: .leading, endPoint: .trailing))
                    .scaleEffect(x: tube ? 1 : 0.25, y: 1)
                }
                .rotationEffect(.degrees(-45))
                .position(x: w / 2, y: h / 2)
                .opacity(open ? 0 : (tube ? 1 : 0))
            }
            .opacity(open ? 0 : 1)
            .blur(radius: open && !reduceMotion ? 12 : 0)
            .animation(.timingCurve(0.2, 0.9, 0.1, 1, duration: reduceMotion ? 0.6 : 1.2), value: open)
        }
        .onAppear {
            // Allumage du tube : grésillement, puis lumière franche.
            if reduceMotion { tube = true; return }
            withAnimation(.easeOut(duration: 0.08)) { tube = true }
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.09) { withAnimation(.linear(duration: 0.05)) { tube = false } }
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.16) { withAnimation(.easeOut(duration: 0.25)) { tube = true } }
        }
    }

    private func half(_ corner: Alignment, size: CGSize) -> some View {
        let compact = size.height < 500
        return ZStack(alignment: .topLeading) {
            if let host { HostBackdrop(host: host) } else { Signature(seed: seed ?? "KyberNow").opacity(0.8) }
            VStack(alignment: .leading, spacing: 12) {
                Text(title ?? host?.name ?? "")
                    .font(Theme.display(compact ? 34 : 54, 680))
                    .tracking(-(compact ? 34 : 54) * 0.04)
                    .lineLimit(2)
                    .minimumScaleFactor(0.5)
                    .foregroundStyle(Theme.text)
                Text(button)
                    .font(Theme.sans(17, .semibold))
                    .padding(.horizontal, 20)
                    .frame(height: 56)
                    .background(SignalCorner(radius: 9, chamfer: 10).fill(Theme.accentFill))
                    .foregroundStyle(.white)
                    .neon(.lit)
            }
            .frame(maxWidth: 360, alignment: .leading)
            .padding(.leading, 24)
            .padding(.top, size.height * (compact ? 0.22 : 0.34))
        }
        .frame(width: size.width, height: size.height, alignment: .topLeading)
        .clipShape(HalfShape(corner: corner))
    }
}

/// Moitié de l'écran le long de la couture (45°, par le centre).
struct HalfShape: Shape {
    let corner: Alignment

    func path(in r: CGRect) -> Path {
        let w = r.width, h = r.height
        let s = (w + h) / 2 // x + y = s
        var p = Path()
        // Points où la couture coupe les bords.
        let top = CGPoint(x: min(w, s), y: max(0, s - w))
        let bottom = CGPoint(x: max(0, s - h), y: min(h, s))
        if corner == .topLeading {
            p.move(to: .zero)
            p.addLine(to: CGPoint(x: top.x, y: 0))
            if top.y > 0 { p.addLine(to: top) }
            if bottom.x > 0 { p.addLine(to: bottom) }
            p.addLine(to: CGPoint(x: 0, y: bottom.y))
        } else {
            p.move(to: top.y > 0 ? top : CGPoint(x: top.x, y: 0))
            p.addLine(to: CGPoint(x: w, y: top.y))
            p.addLine(to: CGPoint(x: w, y: h))
            p.addLine(to: CGPoint(x: bottom.x, y: h))
            if bottom.x > 0 { p.addLine(to: bottom) } else { p.addLine(to: CGPoint(x: 0, y: bottom.y)) }
        }
        p.closeSubpath()
        return p
    }
}

// MARK: - Connexion

/// L'écran de connexion : ses trois étapes (préparation de l'écran par la
/// Station, connexion, premières images), rien d'autre, et « Annuler ».
/// Pendant le dernier recours du cœur (la Station redémarre, puis la
/// connexion repart), « La Station redémarre… » remplace les étapes.
struct ConnectingCard: View {
    @ObservedObject var session: SessionController

    /// L'emprunt qui attend l'accord de l'hôte (« En attente de {hôte}… »).
    private var waitingFor: BorrowFlow.State? {
        guard let state = session.borrowFlow?.state, state.isWaiting else { return nil }
        return state
    }

    /// Étape en cours : 0, 1 ou 2.
    private var current: Int {
        switch session.phase {
        case .preparing: return 0
        case .connecting: return 1
        default: return 2
        }
    }

    var body: some View {
        ConnectingCardLayout(cancel: { session.end() }) {
                if session.stationRestarting {
                    HStack(spacing: 10) {
                        HomeSpinner(size: 13).foregroundStyle(Theme.accentLight).frame(width: 16, height: 16)
                        Text(StationText.restarting)
                            .font(Theme.sans(15, .semibold))
                            .foregroundStyle(Theme.text)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    .accessibilityElement(children: .combine)
                    .transition(.opacity)
                } else if case let .waiting(host)? = waitingFor {
                    // Ordinateur utilisé : l'hôte doit accepter (« Annuler » retire la demande).
                    HStack(spacing: 10) {
                        HomeSpinner(size: 13).foregroundStyle(Theme.accentLight).frame(width: 16, height: 16)
                        Text(LendText.waiting(host))
                            .font(Theme.sans(15, .semibold))
                            .foregroundStyle(Theme.text)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    .accessibilityElement(children: .combine)
                    .transition(.opacity)
                } else {
                    VStack(alignment: .leading, spacing: 9) {
                        // Un invité : les mêmes étapes, titrées « Invité sur {nom} » ; un ami : « Ordinateur de {hôte} ».
                        if session.isVisitor {
                            Text(session.title).font(Theme.sans(16, .semibold)).foregroundStyle(Theme.text).lineLimit(1)
                        }
                        // Un emprunt : le mode console se met en place d'abord.
                        ConnectingStep(index: 0, title: session.isBorrower ? LendText.preparing : String(localized: "Préparation de l'écran"), current: current)
                        ConnectingStep(index: 1, title: String(localized: "Connexion"), current: current)
                        ConnectingStep(index: 2, title: String(localized: "Premières images"), current: current)
                    }
                    .transition(.opacity)
                }
        }
        .animation(Theme.easeOut, value: current)
        .animation(Theme.easeOut, value: session.stationRestarting)
    }
}

/// La carte de connexion, commune aux ordinateurs et aux consoles
/// (docs/link-ui.md, « Connexion ») : le symbole allumé, l'état (les étapes),
/// « Annuler ».
struct ConnectingCardLayout<Status: View>: View {
    let cancel: () -> Void
    @ViewBuilder let status: () -> Status

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            HStack(spacing: 14) {
                Mark(size: 30, level: .lit)
                status()
                Spacer(minLength: 0)
            }
            Button("Annuler", action: cancel)
                .buttonStyle(GlassButton(height: 48, fontSize: 16))
                .frame(maxWidth: .infinity)
        }
        .padding(18)
        .glass(22, tint: 0.5)
    }
}

/// Une étape de la connexion : faite (coche), en cours (roue, « … »), à venir.
struct ConnectingStep: View {
    let index: Int
    let title: String
    let current: Int

    var body: some View {
        let done = index < current
        let now = index == current
        HStack(spacing: 10) {
            ZStack {
                if done {
                    Icon("check", size: 12, bold: true).foregroundStyle(Theme.ok)
                } else if now {
                    HomeSpinner(size: 13).foregroundStyle(Theme.accentLight)
                } else {
                    Circle().strokeBorder(Theme.ghost, lineWidth: 1.4).frame(width: 9, height: 9)
                }
            }
            .frame(width: 16, height: 16)
            Text(now ? title + "…" : title)
                .font(Theme.sans(15, now ? .semibold : .regular))
                .foregroundStyle(done || now ? Theme.text : Theme.faint)
        }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(now ? .updatesFrequently : [])
    }
}

// MARK: - Languette et barre

/// La languette : la toucher ouvre la barre (et ses statistiques). Aucun
/// chiffre sur l'image tant qu'on ne les demande pas, sauf un partage ouvert :
/// sa pastille « 2 invités » reste là, avec la languette (la partie toujours
/// visible de la barre), et rouvre le panneau du partage ; les demandes venues
/// par le relais ont la leur (« 1 demande »), et « Par le relais » dit que la
/// session passe par lui.
private struct Tab: View {
    @ObservedObject var session: SessionController
    @ObservedObject var share: ShareHostModel
    @ObservedObject var lend: LendHostModel

    /// Ce que la languette écrit, du plus long au plus court.
    private enum Length: Int, CaseIterable {
        /// Tout (« Enregistrement · 02:14 », « Par le relais », « 2 invités »).
        case full
        /// Le temps seul, le relais et les pastilles en icônes et en nombres.
        case short

        var isFull: Bool { self == .full }
    }

    var body: some View {
        // Petit iPhone, fenêtre étroite : des icônes et des nombres, rien ne sort de l'écran.
        ViewThatFits(in: .horizontal) {
            ForEach(Length.allCases, id: \.self) { content($0) }
        }
    }

    private func content(_ length: Length) -> some View {
        let count = session.isVisitor ? 0 : share.guests.count
        let requests = session.isVisitor ? 0 : share.requests.count
        // Les demandes d'emprunt (ordinateur utilisé) : leur pastille rouvre le panneau du prêt.
        let lendRequests = session.isVisitor ? 0 : lend.requests.filter { !$0.slot }.count
        let relay = session.path.viaRelay
        let recording = session.recordingActive
        let mic = session.micSending
        return HStack(spacing: 0) {
            // L'enregistrement en cours : la pastille rouge, toujours visible
            // (« Enregistrement · 02:14 » ; un invité : « Enregistrement »).
            if recording, let state = session.recording {
                RecordingTabPill(state: state, guest: session.isGuest, length: length.isFull ? .full : session.isGuest ? .dot : .clock)
                    .padding(.horizontal, 4)
                    .frame(minHeight: 26)
            }
            // Le micro envoyé à l'ordinateur : une petite icône tant qu'il part (docs/link-ui.md, « Micro »).
            if mic {
                Icon("microphone", size: 12, bold: true).foregroundStyle(Theme.accentLight)
                    .padding(.horizontal, 6)
                    .frame(minHeight: 26)
                    .accessibilityLabel(Text(verbatim: "\(MicText.label), \(session.micSubtitle)"))
            }
            if relay {
                HStack(spacing: 5) {
                    Icon("globe-hemisphere-west", size: 12, bold: true).foregroundStyle(Theme.accentLight)
                    if length.isFull {
                        Text(LinkText.viaRelay).font(Theme.sans(11.5, .semibold)).foregroundStyle(Theme.text).lineLimit(1).fixedSize()
                    }
                }
                .padding(.horizontal, 8)
                .frame(minHeight: 26)
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(Text(LinkText.viaRelay))
            }
            if requests > 0 {
                Button { session.shareSheet = true } label: {
                    badge(length.isFull ? nil : "share-network", length.isFull ? ShareText.requestCount(requests) : "\(requests)", strong: true)
                }
                .accessibilityLabel(Text(verbatim: ShareText.share + ", " + ShareText.requestCount(requests)))
            }
            if lendRequests > 0 {
                Button { session.lendSheet = true } label: {
                    badge("key", length.isFull ? ShareText.requestCount(lendRequests) : "\(lendRequests)", strong: true)
                }
                .accessibilityLabel(Text(verbatim: LendText.lend + ", " + ShareText.requestCount(lendRequests)))
            }
            if count > 0 {
                Button { session.shareSheet = true } label: {
                    badge(length.isFull ? nil : "user", length.isFull ? ShareText.guestCount(count) : "\(count)", strong: false)
                }
                .accessibilityLabel(Text(verbatim: ShareText.share + ", " + ShareText.guestCount(count)))
            }
            Button { session.setBar(true) } label: {
                Image(systemName: "chevron.down").font(.system(size: 11, weight: .bold)).foregroundStyle(Theme.muted)
                    .frame(width: length.isFull ? 88 : 52, height: 26)
                    .contentShape(Rectangle())
            }
            .accessibilityLabel(Text("Afficher la barre de session"))
        }
        .padding(.horizontal, count > 0 || requests > 0 || lendRequests > 0 || relay || recording || mic ? 6 : 0)
        .background(UnevenRoundedRectangle(bottomLeadingRadius: 14, bottomTrailingRadius: 14).fill(.ultraThinMaterial))
        .background(UnevenRoundedRectangle(bottomLeadingRadius: 14, bottomTrailingRadius: 14).fill(Theme.background.opacity(0.5)))
        .environment(\.colorScheme, .dark)
    }

    /// Une pastille : « 2 demandes » (pleine), « 2 invités » (claire).
    private func badge(_ icon: String?, _ text: String, strong: Bool) -> some View {
        HStack(spacing: 4) {
            if let icon { Icon(icon, size: 11, bold: true) }
            Text(verbatim: text)
        }
        .font(Theme.sans(11.5, .semibold))
        .foregroundStyle(Theme.text)
        .lineLimit(1)
        .fixedSize()
        .padding(.horizontal, 8)
        .frame(height: 20)
        .background(Capsule().fill(Theme.accentFill.opacity(strong ? 1 : 0.28)))
        .overlay { if !strong { Capsule().strokeBorder(Theme.accent.opacity(0.6)) } }
        .frame(minWidth: 44, minHeight: 26)
        .contentShape(Rectangle())
    }
}

/// La barre : une ligne, tout au pouce, 44 pt par cible. Ce qui défile à
/// gauche, ce qui ne défile pas à droite, à sa taille : jamais tronqué ni l'un
/// sur l'autre. Quand la place manque (petit iPhone, iPad en portrait, fenêtre
/// étroite), la partie fixe rend de la place à celle qui défile (`Tightness`).
struct SessionBar: View {
    @ObservedObject var session: SessionController

    /// Ce que la partie fixe de la barre garde, du plus large au plus étroit.
    private enum Tightness: Int, CaseIterable, Comparable {
        /// Tout, avec ses libellés ; sur iPad, le nom de l'ordinateur en tête.
        case none
        /// « Par le relais », « Prêter l'ordinateur… » et « Enregistrer »
        /// défilent ; « Se déconnecter » d'un ami : l'icône seule.
        case some
        /// L'enregistrement en cours : sa pastille seule (« Arrêter
        /// l'enregistrement » défile) ; un invité : le rond rouge.
        case more
        /// « Partager » et ses pastilles défilent ; partir : l'icône seule.
        case most

        static func < (a: Self, b: Self) -> Bool { a.rawValue < b.rawValue }

        /// La largeur que ce cran laisse au moins à ce qui défile.
        var scrollWidth: CGFloat {
            switch self {
            case .none: DeviceDisplay.isPad ? 440 : 280
            case .some: 240
            case .more: 180
            case .most: 100
            }
        }
    }

    var body: some View {
        ViewThatFits(in: .horizontal) {
            ForEach(Tightness.allCases, id: \.self) { row($0) }
        }
        .frame(height: 56)
        .glass(16, tint: 0.55)
        .overlay(alignment: .bottom) {
            if session.padMode { PadModeNote() }
        }
    }

    private func row(_ tightness: Tightness) -> some View {
        HStack(spacing: 0) {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 4) {
                    Mark(size: 20, level: .lit).padding(.leading, 6)
                    if DeviceDisplay.isPad, tightness == .none {
                        Text(session.title).font(Theme.sans(14, .semibold)).foregroundStyle(Theme.text).padding(.horizontal, 6)
                        separator
                    }
                    if session.isBorrower {
                        borrowerLine
                        separator
                    }
                    statsButton
                    // PyroWave en Wi-Fi ou par le relais : la puce ambre, qui ouvre les statistiques.
                    if let chip = session.pyrowaveChip { pyrowaveChip(chip) }
                    separator
                    // Ce que la partie fixe, trop étroite, laisse défiler.
                    if tightness >= .some {
                        relayItem
                        if !session.isVisitor {
                            if tightness >= .most { ShareBarItem(session: session, share: session.share) }
                            LendBarItem(session: session, lend: session.lend)
                            if !session.recordingActive || tightness >= .more { recordingItem }
                        }
                    }
                    if session.isBorrower {
                        // Un ami : ni profil de la Station, ni presse-papiers ; le HDR, comme un hôte.
                    } else if session.isGuest {
                        guestRole
                        qualityMenu
                        // Regarder, plusieurs écrans : « Écran » et la liste ; en changer relance l'image.
                        if !session.watchScreens.isEmpty { watchScreenMenu }
                    } else {
                        profileMenu
                    }
                    // « HDR », cochable, près du profil : seulement sur un écran HDR, jamais pour un invité.
                    if session.hdrState.shown { hdrToggle }
                    item("speaker-high", session.host.settings.audio == .off ? String(localized: "Ordinateur") : session.route.name)
                    // « Micro » (docs/micro.md) : Envoyé, Envoi… ou Coupé ; estompé quand l'ordinateur ne le prend pas.
                    if session.micShown { micItem }
                    // La caméra de l'appareil (docs/link-ui.md) : seulement si l'ordinateur la propose.
                    if session.cameraOffered { cameraMenu }
                    // Le clavier et la souris : pas pour un invité à qui l'hôte ne les a pas donnés.
                    if keyboardAndMouse { touchAndMouse }
                    // « Stylet » (docs/link-ui.md) : l'Apple Pencil a servi et l'ordinateur reçoit le stylet.
                    if keyboardAndMouse, session.penShown { penItem }
                    screenAndOffer
                    if keyboardAndMouse { keysAndKeyboard }
                    // La manette à l'écran : pour un invité, seulement quand il joue.
                    if !session.isGuest || session.shareRole.pads { padButton }
                    // « Raccourcis » (docs/link-ui.md) : seulement avec un clavier ou une manette branché.
                    if session.shortcutsReachable {
                        Button { session.toggleShortcuts() } label: { item("question", Shortcuts.texts(session.shortcutsContext).entry) }
                    }
                }
                .padding(.horizontal, 6)
            }
            .frame(minWidth: tightness.scrollWidth, idealWidth: tightness.scrollWidth, maxWidth: .infinity)
            fixedPart(tightness)
                // À sa taille : jamais un libellé tronqué ni un bouton sur l'autre.
                .fixedSize(horizontal: true, vertical: false)
                .padding(.horizontal, 6)
        }
    }

    /// La partie qui ne défile pas, toujours visible : « Partager » et sa
    /// pastille « 2 invités » (hôte), masquer la barre, se déconnecter.
    private func fixedPart(_ tightness: Tightness) -> some View {
        HStack(spacing: 4) {
            separator
            // « Par le relais » : la session passe par lui, hors de chez soi.
            if tightness == .none { relayItem }
            // Un invité : « Enregistrement » pendant que l'hôte enregistre, sans action.
            if session.isGuest, session.recordingActive, let state = session.recording {
                RecordingTabPill(state: state, guest: true, length: tightness >= .more ? .dot : .full)
                    .frame(minHeight: 44).padding(.horizontal, 4)
            }
            if !session.isVisitor {
                if tightness == .none { LendBarItem(session: session, lend: session.lend) }
                // « Enregistrer », après « Prêter l'ordinateur… » ; seulement face à une Station qui enregistre.
                if tightness == .none || (session.recordingActive && tightness == .some) {
                    recordingItem
                } else if session.recordingActive, let state = session.recording {
                    RecordingTabPill(state: state, guest: false, length: .clock).frame(minHeight: 44).padding(.horizontal, 4)
                }
                if tightness < .most { ShareBarItem(session: session, share: session.share) }
            }
            hideAndExit(tightness)
        }
    }

    @ViewBuilder private var relayItem: some View {
        if session.path.viaRelay { item("globe-hemisphere-west", LinkText.viaRelay) }
    }

    @ViewBuilder private var recordingItem: some View {
        if session.recordingShown, let state = session.recording {
            RecordingBarItem(session: session, state: state)
        }
    }

    private var statsButton: some View {
        Button { session.statsSheet = true } label: {
            HStack(spacing: 8) {
                VStack(alignment: .trailing, spacing: 1) {
                    Text(session.stats?.latencyMs.map { Format.ms($0) } ?? "—")
                        .font(Theme.mono(14, .medium)).foregroundStyle(Theme.accentLight)
                    Text("Statistiques").font(Theme.sans(9.5)).foregroundStyle(Theme.text2).lineLimit(1)
                }
                .frame(minWidth: 58, alignment: .trailing)
                Sparkline(values: session.latencyHistory).frame(width: 52, height: 20)
            }
            .padding(.horizontal, 8)
            .frame(height: 44)
        }
        .accessibilityLabel(Text("Statistiques"))
    }

    /// Un ami qui emprunte : « Prêté par {hôte} » et le temps restant (« Encore
    /// 1 h 20 », « Jusqu'à ce que {hôte} reprenne » ; pendant le préavis, jusqu'à sa fin).
    private var borrowerLine: some View {
        TimelineView(.periodic(from: .now, by: 15)) { context in
            let left = BorrowClock.label(until: session.loan?.until, notice: session.lendNotice, host: session.lendHost, now: context.date)
            VStack(alignment: .leading, spacing: 1) {
                Text(LendText.lentBy(session.lendHost)).font(Theme.sans(13, .semibold)).foregroundStyle(Theme.text).lineLimit(1)
                Text(left).font(Theme.sans(10.5)).foregroundStyle(session.lendNotice != nil ? Theme.warnText : Theme.text2).lineLimit(1)
            }
            .padding(.horizontal, 8)
            .frame(minHeight: 44)
            .accessibilityElement(children: .combine)
        }
    }

    /// Barre réduite d'un invité : son rôle ; ni profil ni réglages.
    private var guestRole: some View {
        item(ShareText.icon(session.shareRole), ShareText.role(session.shareRole))
            .accessibilityElement(children: .combine)
    }

    /// « Caméra » : l'allumer ou l'éteindre, puis les caméras de l'appareil,
    /// celle choisie cochée ; estompée éteinte, rouge avec un point quand elle part.
    private var cameraMenu: some View {
        Menu {
            Button(session.cameraState == .off ? CameraText.turnOn : CameraText.turnOff) { session.toggleCamera() }
            Section {
                ForEach(session.cameras) { cam in
                    Button { session.pickCamera(cam.id) } label: {
                        if cam.id == session.currentCamera { Label(cam.name, systemImage: "checkmark") } else { Text(cam.name) }
                    }
                }
            }
        } label: {
            HStack(spacing: 4) {
                if session.cameraState == .sending { Circle().fill(Theme.danger).frame(width: 6, height: 6) }
                BarItemLabel(icon: session.cameraState == .off ? "video-camera-slash" : "video-camera",
                             text: session.cameraState == .starting ? CameraText.starting : CameraText.camera)
            }
            .opacity(session.cameraState == .off ? 0.55 : 1)
        }
        .accessibilityLabel(Text(session.cameraState == .off ? CameraText.turnOn : CameraText.turnOff))
    }

    /// « Qualité de l'image » d'un invité : la qualité reçue (« 1080p · 60 Hz »)
    /// et les cinq choix ; le cœur relance l'image de l'invité seulement.
    private var qualityMenu: some View {
        Menu {
            Section(ShareText.imageQuality) {
                ForEach(ShareQuality.allCases, id: \.self) { quality in
                    Button { session.setShareQuality(quality) } label: {
                        if session.shareQuality == quality { Label(quality.label, systemImage: "checkmark") } else { Text(quality.label) }
                    }
                }
            }
        } label: {
            item("monitor", session.shareImageLabel)
        }
        .accessibilityLabel(Text(verbatim: "\(ShareText.imageQuality), \(session.shareImageLabel)"))
    }

    private var watchScreenMenu: some View {
        let shown = session.watchDisplay
        return Menu {
            Section(Share.watchWord(.screen)) {
                ForEach(session.watchScreens) { screen in
                    Button { session.watchScreen(screen.id) } label: {
                        if screen.id == shown { Label(screen.label, systemImage: "checkmark") } else { Text(screen.label) }
                    }
                }
            }
        } label: {
            item("monitor", Share.watchWord(.screen))
        }
    }

    private var profileMenu: some View {
        Menu {
            ForEach(Profile.allCases) { profile in
                Button { session.select(profile) } label: {
                    if session.host.settings.profile == profile { Label(profile.label, systemImage: "checkmark") } else { Text(profile.label) }
                }
            }
        } label: {
            item("sliders-horizontal", session.host.settings.profileLabel)
        }
    }

    /// « Micro » : un toucher l'allume ou le coupe ; refusé par l'ordinateur,
    /// il reste touchable et dit sa raison en avis.
    private var micItem: some View {
        let on = session.micOn
        let refused = session.mic.reason != nil
        return Button { session.toggleMicrophone() } label: {
            VStack(spacing: 2) {
                Icon(on ? "microphone" : "microphone-slash", size: 18).foregroundStyle(on ? Theme.accentLight : Theme.text2)
                Text(session.micSubtitle).font(Theme.sans(9.5)).foregroundStyle(Theme.text2).lineLimit(1)
            }
            .frame(minWidth: 48, minHeight: 44)
            .padding(.horizontal, 4)
            .opacity(refused ? 0.45 : 1)
        }
        .accessibilityLabel(Text(verbatim: "\(MicText.label), \(session.micSubtitle)"))
        .accessibilityHint(Text(session.mic.reason ?? ""))
        .accessibilityAddTraits(.isToggle)
    }

    /// « Stylet » : sous-titre « Pression » ou « Souris » (textes du cœur) ;
    /// un toucher bascule, retenu pour l'ordinateur.
    private var penItem: some View {
        let pen = session.pen
        return Button { session.togglePenMode() } label: {
            VStack(spacing: 2) {
                Icon(pen.mode == .mouse ? "cursor" : "pen-nib", size: 18).foregroundStyle(Theme.accentLight)
                Text(pen.label).font(Theme.sans(9.5)).foregroundStyle(Theme.text2).lineLimit(1)
            }
            .frame(minWidth: 48, minHeight: 44)
            .padding(.horizontal, 4)
        }
        .accessibilityLabel(Text(verbatim: "\(pen.title), \(pen.label)"))
        .accessibilityHint(Text(pen.help))
    }

    /// « HDR » cochable : le changer relance l'image ; inactif, il dit sa raison.
    private var hdrToggle: some View {
        let state = session.hdrState
        let on = session.hdrOn
        return Button {
            if state.available { session.setHDR(!on) } else { session.explainHDR() }
        } label: {
            VStack(spacing: 2) {
                RoundedRectangle(cornerRadius: 4, style: .continuous)
                    .strokeBorder(on ? Theme.accentLight : Theme.text2, lineWidth: 1.5)
                    .background(RoundedRectangle(cornerRadius: 4, style: .continuous).fill(on ? Theme.accentLight.opacity(0.25) : .clear))
                    .overlay { if on { Icon("check", size: 12, bold: true).foregroundStyle(Theme.accentLight) } }
                    .frame(width: 18, height: 18)
                Text(HDRText.label).font(Theme.sans(9.5)).foregroundStyle(Theme.text2).lineLimit(1)
            }
            .frame(minWidth: 48, minHeight: 44)
            .padding(.horizontal, 4)
            .opacity(state.available ? 1 : 0.45)
        }
        .accessibilityLabel(Text(HDRText.accessibility(on)))
        .accessibilityHint(Text(HDRText.help(state)))
        .accessibilityAddTraits(.isToggle)
    }

    @ViewBuilder private var touchAndMouse: some View {
        Picker("Toucher", selection: Binding(get: { session.directTouch }, set: { session.setDirectTouch($0) })) {
            Text("Pavé").tag(false)
            Text("Direct").tag(true)
        }
        .pickerStyle(.segmented)
        .frame(width: 168)
        .accessibilityLabel(Text("Toucher"))
        Menu {
            ForEach(MouseChoice.allCases, id: \.self) { choice in
                Button { session.setMouse(choice) } label: {
                    if session.host.settings.mouse == choice { Label(choice.label, systemImage: "checkmark") } else { Text(choice.label) }
                }
            }
        } label: {
            item("cursor", mouseLabel)
        }
    }

    private var mouseLabel: String {
        let choice = session.host.settings.mouse
        return choice == .auto ? String(localized: "Souris · \(choice.label)") : choice.label
    }

    @ViewBuilder private var screenAndOffer: some View {
        if session.canPickScreen, !session.isVisitor {
            Menu {
                ForEach(session.screens, id: \.id) { d in
                    Button(LinkFormat.dims(d.width, d.height)) { session.showScreen(d.id) }
                }
            } label: {
                item("monitor", String(localized: "Écran"))
            }
        }
        // Un invité ne change jamais l'écran de l'ordinateur : rien à remettre.
        if let offer = session.modeRestoreOffer, !session.isVisitor {
            Button { session.restoreMode() } label: { item("arrows-clockwise", offer) }
        }
    }

    @ViewBuilder private var keysAndKeyboard: some View {
        Button { session.keysMenu = true } label: { item("keyboard", String(localized: "Touches")) }
        Button { session.toggleKeyboard() } label: { item("keyboard", String(localized: "Clavier")) }
            .accessibilityLabel(Text(session.keyboardShown ? "Fermer le clavier" : "Ouvrir le clavier"))
    }

    private var padButton: some View {
        Button { session.toggleScreenPad() } label: {
            item("game-controller", ScreenPadText.name)
                .background {
                    if session.screenPad {
                        RoundedRectangle(cornerRadius: 9, style: .continuous)
                            .fill(Color.white.opacity(0.12))
                            .overlay(alignment: .bottom) { Rectangle().fill(Theme.accent).frame(height: 2) }
                            .clipShape(RoundedRectangle(cornerRadius: 9, style: .continuous))
                    }
                }
        }
        .accessibilityLabel(Text(ScreenPadText.name))
        .accessibilityValue(session.screenPad ? Text("Activé") : Text("Désactivé"))
        .accessibilityAddTraits(session.screenPad ? .isSelected : [])
    }

    @ViewBuilder private func hideAndExit(_ tightness: Tightness) -> some View {
        Button { session.setBar(false) } label: {
            Image(systemName: "chevron.up").font(.system(size: 15, weight: .bold)).foregroundStyle(Theme.text2).frame(width: 40, height: 44)
        }
        .accessibilityLabel(Text("Masquer la barre"))
        if session.isBorrower {
            // « Se déconnecter » ferme la session sans rendre l'ordinateur (« Revenir »
            // pendant 15 min) ; « Rendre l'ordinateur » le rend (confirmation).
            Button { session.end() } label: {
                HStack(spacing: 8) {
                    Icon("power", size: 18)
                    // Sur iPhone, l'icône seule (comme pour sa propre session) : la barre reste étroite.
                    if DeviceDisplay.isPad, tightness == .none { Text(LendText.disconnect).font(Theme.sans(13, .semibold)).lineLimit(1).fixedSize() }
                }
                .foregroundStyle(Theme.text2)
                .padding(.horizontal, DeviceDisplay.isPad && tightness == .none ? 12 : 0)
                .frame(minWidth: 44, minHeight: 44)
                .background(RoundedRectangle(cornerRadius: 10).fill(Color.white.opacity(0.06)))
                .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(Color.white.opacity(0.14)))
            }
            .accessibilityLabel(Text(LendText.disconnect))
            Button { session.askGiveBack() } label: {
                HStack(spacing: 8) {
                    Icon("key", size: 18)
                    if tightness < .most { Text(LendText.giveBack).font(Theme.sans(13, .semibold)).lineLimit(1).fixedSize() }
                }
                .foregroundStyle(Theme.dangerText)
                .padding(.horizontal, tightness < .most ? 12 : 0)
                .frame(minWidth: 44, minHeight: 44)
                .background(RoundedRectangle(cornerRadius: 10).fill(Theme.danger.opacity(0.14)))
                .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(Theme.danger.opacity(0.4)))
            }
            .accessibilityLabel(Text(LendText.giveBack))
        } else {
            Button { session.end() } label: {
                HStack(spacing: 8) {
                    Icon("power", size: 18)
                    // Un invité quitte le partage ; il n'éteint rien chez l'hôte.
                    if session.isGuest, tightness < .most { Text(session.leaveLabel).font(Theme.sans(13, .semibold)).lineLimit(1).fixedSize() }
                }
                .foregroundStyle(Theme.dangerText)
                .padding(.horizontal, session.isGuest && tightness < .most ? 12 : 0)
                .frame(minWidth: 44, minHeight: 44)
                .background(RoundedRectangle(cornerRadius: 10).fill(Theme.danger.opacity(0.14)))
                .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(Theme.danger.opacity(0.4)))
            }
            .accessibilityLabel(Text(session.isGuest ? session.leaveLabel : String(localized: "Se déconnecter")))
        }
    }

    private var separator: some View {
        Rectangle().fill(Color.white.opacity(0.12)).frame(width: 1, height: 28)
    }

    /// Le clavier et la souris de l'appareil partent vers l'ordinateur : sa
    /// session, ou un invité à qui l'hôte les a donnés.
    private var keyboardAndMouse: Bool { !session.isGuest || session.shareRole.keyboardAndMouse }

    private func item(_ icon: String, _ text: String) -> some View {
        BarItemLabel(icon: icon, text: text)
    }

    /// Puce ambre « PyroWave en Wi-Fi » / « PyroWave hors de chez vous ».
    private func pyrowaveChip(_ text: String) -> some View {
        Button { session.statsSheet = true } label: {
            HStack(spacing: 6) {
                Icon(session.pyrowaveLink == .relay ? "globe-hemisphere-west" : "wifi-high", size: 13).foregroundStyle(Theme.warn)
                Text(text).font(Theme.sans(12, .semibold)).foregroundStyle(Theme.warnText).lineLimit(1)
            }
            .padding(.horizontal, 10)
            .frame(height: 28)
            .background(Capsule().fill(Theme.warnFill))
            .overlay(Capsule().stroke(Theme.warnLine, lineWidth: 1))
            .frame(minHeight: 44)
            .padding(.horizontal, 4)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(Text(verbatim: "\(text). \(PyroWaveText.bannerBody)"))
    }
}

/// Sous la barre pilotée par la manette : le jeu ne reçoit rien.
struct PadModeNote: View {
    var body: some View {
        Text("Pendant la barre, la manette pilote KyberNow Link ; le jeu ne reçoit rien.")
            .font(Theme.sans(12)).foregroundStyle(Theme.muted)
            .multilineTextAlignment(.center)
            .fixedSize(horizontal: false, vertical: true)
            // Sous la barre, sur une ligne comme sur deux (fenêtre étroite).
            .alignmentGuide(.bottom) { $0[.top] - 12 }
    }
}

/// Une commande de la barre : son icône et son libellé.
private struct BarItemLabel: View {
    let icon: String
    let text: String

    var body: some View {
        VStack(spacing: 2) {
            Icon(icon, size: 18).foregroundStyle(Theme.accentLight)
            Text(text).font(Theme.sans(9.5)).foregroundStyle(Theme.text2).lineLimit(1)
        }
        .frame(minWidth: 48, minHeight: 44)
        .padding(.horizontal, 4)
    }
}

// MARK: - Enregistrement de la session

/// Le rond rouge de l'enregistrement : il bat doucement, une pulsation par
/// seconde ; fixe quand le système demande moins d'animations.
struct RecordingDot: View {
    var size: CGFloat = 8
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var dim = false

    var body: some View {
        Circle()
            .fill(Theme.danger)
            .frame(width: size, height: size)
            .opacity(dim && !reduceMotion ? 0.35 : 1)
            .onAppear {
                withAnimation(.easeInOut(duration: 0.5).repeatForever(autoreverses: true)) { dim = true }
            }
            .accessibilityHidden(true)
    }
}

/// La pastille rouge : le rond et son texte (« Enregistrement · 02:14 », « 02:14 », « Enregistrement »).
struct RecordingPill: View {
    let text: String

    var body: some View {
        HStack(spacing: 6) {
            RecordingDot()
            Text(verbatim: text)
                .font(Theme.sans(11.5, .semibold))
                .monospacedDigit()
                .foregroundStyle(Theme.dangerText)
                .lineLimit(1)
                .fixedSize()
        }
        .padding(.horizontal, 8)
        .frame(height: 22)
        .background(Capsule().fill(Theme.danger.opacity(0.18)))
        .overlay(Capsule().strokeBorder(Theme.danger.opacity(0.6)))
    }
}

/// La pastille en haut de l'image, sans action : le temps chaque seconde
/// (hôte), ou « Enregistrement » seul (invité, « {nom} enregistre la session. »).
private struct RecordingTabPill: View {
    /// Ce qu'elle dit : tout, le temps seul, ou le rond seul (peu de place).
    enum Length { case full, clock, dot }

    let state: RecordingState
    let guest: Bool
    var length = Length.full

    var body: some View {
        if guest {
            pill(state.texts.guestPill, short: nil)
                .accessibilityHint(Text(verbatim: state.texts.guestTooltip))
        } else {
            TimelineView(.periodic(from: .now, by: 1)) { context in
                pill(state.label(at: context.date), short: state.clock(at: context.date))
            }
        }
    }

    /// `short` : le temps seul (l'hôte).
    @ViewBuilder private func pill(_ text: String, short: String?) -> some View {
        Group {
            switch length {
            case .full: RecordingPill(text: text)
            case .clock: RecordingPill(text: short ?? text)
            case .dot: RecordingDot(size: 10)
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(verbatim: text))
    }
}

/// « Enregistrer » (hôte), dans la partie de la barre qui ne défile pas ;
/// pendant : la pastille rouge et le temps, « Arrêter l'enregistrement »
/// dessous, un toucher l'arrête. Coupé dans Admin : estompé, le toucher
/// donne la raison en avis bref.
private struct RecordingBarItem: View {
    @ObservedObject var session: SessionController
    let state: RecordingState

    var body: some View {
        Button { session.toggleRecording() } label: {
            if state.active {
                TimelineView(.periodic(from: .now, by: 1)) { context in
                    VStack(spacing: 2) {
                        RecordingPill(text: state.clock(at: context.date))
                        Text(verbatim: state.texts.stop).font(Theme.sans(9.5)).foregroundStyle(Theme.dangerText).lineLimit(1)
                    }
                    .frame(minWidth: 48, minHeight: 44)
                    .padding(.horizontal, 4)
                }
            } else {
                VStack(spacing: 2) {
                    Circle().fill(Theme.accentLight).frame(width: 13, height: 13).frame(width: 18, height: 18)
                    Text(verbatim: state.texts.record).font(Theme.sans(9.5)).foregroundStyle(Theme.text2).lineLimit(1)
                }
                .frame(minWidth: 48, minHeight: 44)
                .padding(.horizontal, 4)
            }
        }
        .opacity(state.allowed || state.active ? 1 : 0.45)
        .accessibilityLabel(Text(verbatim: state.active ? "\(state.texts.stop), \(state.clock())" : state.texts.record))
        .accessibilityHint(Text(verbatim: !state.allowed && !state.active ? state.texts.disabled : ""))
    }
}

/// « Prêter l'ordinateur… », dans la partie de la barre qui ne défile pas :
/// ouvre son panneau ; estompé quand l'ordinateur ne le permet pas (Station
/// trop ancienne, prêt coupé dans Admin), le panneau dit alors pourquoi.
private struct LendBarItem: View {
    @ObservedObject var session: SessionController
    @ObservedObject var lend: LendHostModel

    var body: some View {
        let available = lend.availability.isAvailable
        let requests = lend.requests.filter { !$0.slot }.count
        Button { session.lendSheet = true } label: {
            HStack(spacing: 2) {
                BarItemLabel(icon: "key", text: LendText.lend)
                if requests > 0 {
                    Text(ShareText.requestCount(requests))
                        .font(Theme.sans(11.5, .semibold))
                        .foregroundStyle(Theme.text)
                        .lineLimit(1)
                        .fixedSize()
                        .padding(.horizontal, 8)
                        .frame(height: 22)
                        .background(Capsule().fill(Theme.accentFill))
                }
            }
            .background {
                if lend.code != nil {
                    RoundedRectangle(cornerRadius: 9, style: .continuous)
                        .fill(Color.white.opacity(0.12))
                        .overlay(alignment: .bottom) { Rectangle().fill(Theme.accent).frame(height: 2) }
                        .clipShape(RoundedRectangle(cornerRadius: 9, style: .continuous))
                }
            }
        }
        .opacity(available ? 1 : 0.45)
        .accessibilityLabel(Text(verbatim: [LendText.lend, requests > 0 ? ShareText.requestCount(requests) : nil].compactMap { $0 }.joined(separator: ", ")))
        .accessibilityHint(Text(verbatim: lend.availability.reason ?? ""))
    }
}

/// « Partager » (KyberNow Share, hôte), dans la partie de la barre qui ne
/// défile pas : ouvre le partage et son panneau ; inactif (estompé) quand
/// l'ordinateur ne le permet pas, le panneau dit alors pourquoi (pas
/// d'infobulle au toucher). La pastille « 2 invités » rouvre le panneau.
private struct ShareBarItem: View {
    @ObservedObject var session: SessionController
    /// Observé à part : la liste des invités change avec le signe de vie, pas avec la session.
    @ObservedObject var share: ShareHostModel

    var body: some View {
        let availability = session.shareAvailability
        let count = share.guests.count
        let requests = share.requests.count
        let label = [ShareText.share, count > 0 ? ShareText.guestCount(count) : nil, requests > 0 ? ShareText.requestCount(requests) : nil]
            .compactMap { $0 }.joined(separator: ", ")
        Button {
            session.shareSheet = true
            if availability.isAvailable { Task { await share.openIfNeeded() } }
        } label: {
            HStack(spacing: 2) {
                BarItemLabel(icon: "share-network", text: ShareText.share)
                if count > 0 { badge(count) }
                if requests > 0 { requestBadge(requests) }
            }
            .background { highlight }
        }
        .opacity(availability.isAvailable ? 1 : 0.45)
        .accessibilityLabel(Text(verbatim: label))
        .accessibilityHint(Text(verbatim: availability.reason ?? ""))
    }

    /// La pastille « 2 invités ».
    private func badge(_ count: Int) -> some View {
        Text(ShareText.guestCount(count))
            .font(Theme.sans(11.5, .semibold))
            .foregroundStyle(Theme.text)
            .lineLimit(1)
            .fixedSize()
            .padding(.horizontal, 8)
            .frame(height: 22)
            .background(Capsule().fill(Theme.accentFill.opacity(0.28)))
            .overlay(Capsule().strokeBorder(Theme.accent.opacity(0.6)))
    }

    /// La pastille « 1 demande » (venue par le relais, en attente de l'accord de l'hôte).
    private func requestBadge(_ count: Int) -> some View {
        Text(ShareText.requestCount(count))
            .font(Theme.sans(11.5, .semibold))
            .foregroundStyle(Theme.text)
            .lineLimit(1)
            .fixedSize()
            .padding(.horizontal, 8)
            .frame(height: 22)
            .background(Capsule().fill(Theme.accentFill))
    }

    /// « Partager » allumé tant que le partage est ouvert.
    @ViewBuilder private var highlight: some View {
        if share.isOpen {
            RoundedRectangle(cornerRadius: 9, style: .continuous)
                .fill(Color.white.opacity(0.12))
                .overlay(alignment: .bottom) { Rectangle().fill(Theme.accent).frame(height: 2) }
                .clipShape(RoundedRectangle(cornerRadius: 9, style: .continuous))
        }
    }
}

/// Courbe de latence des dernières secondes.
struct Sparkline: View {
    let values: [Double]

    var body: some View {
        Canvas { ctx, size in
            guard values.count > 1 else { return }
            let lo = (values.min() ?? 0) * 0.9, hi = max((values.max() ?? 1) * 1.1, lo + 1)
            var p = Path()
            for (i, v) in values.enumerated() {
                let x = size.width * CGFloat(i) / CGFloat(values.count - 1)
                let y = size.height * (1 - CGFloat((v - lo) / (hi - lo)))
                if i == 0 { p.move(to: CGPoint(x: x, y: y)) } else { p.addLine(to: CGPoint(x: x, y: y)) }
            }
            ctx.stroke(p, with: .color(Theme.accent), style: StrokeStyle(lineWidth: 1.5, lineJoin: .round))
        }
        .accessibilityHidden(true)
    }
}

// MARK: - Pupitre

/// L'appareil quand l'image est sur l'écran externe : toute la surface est le
/// pavé tactile ; une trame discrète et ce qu'on peut y faire.
private struct ConsoleSurface: View {
    let deviceIsPad: Bool

    var body: some View {
        ZStack {
            Theme.background
            // Trame du pavé : des points très discrets.
            Canvas { ctx, size in
                let step: CGFloat = 28
                var y: CGFloat = step / 2
                while y < size.height {
                    var x: CGFloat = step / 2
                    while x < size.width {
                        ctx.fill(Path(ellipseIn: CGRect(x: x - 1, y: y - 1, width: 2, height: 2)), with: .color(Color.white.opacity(0.06)))
                        x += step
                    }
                    y += step
                }
            }
            VStack(spacing: 14) {
                Icon("television-simple", size: 34).foregroundStyle(Theme.accentLight)
                Text("L'image est sur l'écran externe").font(Theme.sans(19, .semibold)).foregroundStyle(Theme.text)
                Text(deviceIsPad
                    ? "Tout l'iPad est le pavé tactile : un doigt déplace le pointeur, toucher clique, deux doigts pour le clic droit et la molette. Le trackpad et le clavier vont aussi à l'ordinateur."
                    : "Tout l'iPhone est le pavé tactile : un doigt déplace le pointeur, toucher clique, deux doigts pour le clic droit et la molette.")
                    .font(Theme.sans(14))
                    .foregroundStyle(Theme.muted)
                    .multilineTextAlignment(.center)
                    .frame(maxWidth: 460)
            }
            .padding(24)
        }
        .ignoresSafeArea()
        .accessibilityElement(children: .combine)
    }
}

// MARK: - Capsules

struct StateCapsule<Actions: View>: View {
    var icon: String?
    var tint: Color = Theme.muted
    var neon = false
    let title: String
    let detail: String?
    @ViewBuilder var actions: () -> Actions

    var body: some View {
        // Fenêtre étroite (iPad en vue partagée) : les boutons passent sous le texte.
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 12) {
                message
                actions()
            }
            VStack(alignment: .trailing, spacing: 8) {
                HStack(spacing: 12) { message }
                HStack(spacing: 12) { actions() }
            }
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 10)
        .glass(16, tint: 0.55)
        .transition(.opacity.combined(with: .offset(y: -10)))
    }

    @ViewBuilder private var message: some View {
        if neon {
            Mark(size: 24, level: .lit)
        } else if let icon {
            Icon(icon, size: 20).foregroundStyle(tint)
        }
        VStack(alignment: .leading, spacing: 3) {
            Text(title).font(Theme.sans(14, .semibold)).foregroundStyle(Theme.text)
            if let detail { Text(detail).font(Theme.sans(12.5)).foregroundStyle(Theme.muted) }
        }
        .frame(minWidth: 110, idealWidth: 110, maxWidth: .infinity, alignment: .leading)
    }
}

// MARK: - Touches

/// Usages HID (page 7) des touches de la rangée et du menu Touches.
enum HID {
    static let escape: UInt16 = 0x29, tab: UInt16 = 0x2B, enter: UInt16 = 0x28, delete: UInt16 = 0x4C
    static let control: UInt16 = 0xE0, shift: UInt16 = 0xE1, alt: UInt16 = 0xE2, gui: UInt16 = 0xE3
    static let right: UInt16 = 0x4F, left: UInt16 = 0x50, down: UInt16 = 0x51, up: UInt16 = 0x52
    static let printScreen: UInt16 = 0x46, d: UInt16 = 0x07, l: UInt16 = 0x0F
    static let space: UInt16 = 0x2C, q: UInt16 = 0x14, five: UInt16 = 0x22
    static func f(_ n: Int) -> UInt16 { UInt16(0x3A + n - 1) }
}

/// Le menu Touches : les raccourcis que le clavier de l'appareil ne fait pas.
struct KeysMenu: View {
    @ObservedObject var session: SessionController
    @Environment(\.dismiss) private var dismiss

    private var shortcuts: [(String, String, [UInt16], UInt16)] {
        // Face à une Station Mac, les touches du Mac, envoyées telles quelles
        // (⌘ : la touche ⊞, que le Mac reçoit en ⌘) ; docs/link-ui.md.
        if session.macKeys {
            return [
                ("⌘ ⇥", String(localized: "Changer d'app"), [HID.gui], HID.tab),
                (String(localized: "⌘ Espace"), String(localized: "Spotlight"), [HID.gui], HID.space),
                ("⌃ ⌘ Q", String(localized: "Verrouiller"), [HID.control, HID.gui], HID.q),
                ("⇧ ⌘ 5", String(localized: "Capture (touches du Mac)"), [HID.shift, HID.gui], HID.five),
                (String(localized: "⌥ ⌘ Échap"), String(localized: "Forcer à quitter"), [HID.alt, HID.gui], HID.escape),
            ]
        }
        // Les dix entrées de link-ui (« Touches »), dans cet ordre, chacune avec son indication.
        return [
            (String(localized: "Ctrl + Alt + Suppr"), String(localized: "verrouiller, changer"), [HID.control, HID.alt], HID.delete),
            (String(localized: "Touche ⊞ seule"), String(localized: "menu Démarrer"), [], HID.gui),
            ("Alt + Tab", String(localized: "changer d'app"), [HID.alt], HID.tab),
            (String(localized: "Impr. écran"), String(localized: "capture"), [], HID.printScreen),
            ("⊞ + D", String(localized: "bureau"), [HID.gui], HID.d),
            ("⊞ + L", String(localized: "verrouiller"), [HID.gui], HID.l),
            ("Alt + F4", String(localized: "fermer la fenêtre"), [HID.alt], HID.f(4)),
            (String(localized: "Échap"), "", [], HID.escape),
            (String(localized: "Gestionnaire des tâches"), String(localized: "Ctrl + Maj + Échap"), [HID.control, HID.shift], HID.escape),
            ("F11", String(localized: "plein écran"), [], HID.f(11)),
        ]
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            VStack(alignment: .leading, spacing: 4) {
                Text("Touches").font(Theme.sans(20, .semibold)).foregroundStyle(Theme.text)
                Text("Ce que le clavier de l'appareil ne sait pas faire").font(Theme.sans(13)).foregroundStyle(Theme.muted)
            }
            ScrollView {
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 180), spacing: 10)], spacing: 10) {
                    ForEach(shortcuts, id: \.0) { s in
                        Button {
                            session.chord(s.2, s.3)
                            dismiss()
                        } label: {
                            VStack(alignment: .leading, spacing: 3) {
                                Text(s.0).font(Theme.mono(13, .medium)).foregroundStyle(Theme.text)
                                if !s.1.isEmpty { Text(s.1).font(Theme.sans(12)).foregroundStyle(Theme.muted) }
                            }
                            .frame(maxWidth: .infinity, minHeight: 56, alignment: .leading)
                            .padding(.horizontal, 14)
                            .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(Theme.surface))
                            .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(Theme.line))
                        }
                    }
                }
            }
        }
        .padding(20)
        .environment(\.colorScheme, .dark)
    }
}

/// La rangée au-dessus du clavier de l'écran (vue accessoire) : Échap, Tab,
/// Ctrl, Alt et ⊞ collants, flèches, F1 à F12, Ctrl + Alt + Suppr ; face à une
/// Station Mac, ⌃, ⌥, ⌘ (mêmes touches) et ⌥ ⌘ Échap.
@MainActor
final class KeyboardRow {
    let view: UIView

    init(session: SessionController) {
        let host = UIHostingController(rootView: KeyboardRowView(session: session))
        host.view.backgroundColor = .clear
        host.view.frame = CGRect(x: 0, y: 0, width: 400, height: 52)
        host.view.autoresizingMask = [.flexibleWidth]
        host.sizingOptions = []
        // Le contrôleur vit avec la rangée (gardée en @State par la vue de
        // session), pas avec sa vue : la vue de la rangée tient la session
        // (sa rangée observe les touches tenues), et la vue de la session la
        // tient comme accessoire du clavier ; la session la lâche à sa fin
        // (`SessionController.tearDown`), sinon chaque session restait en mémoire.
        self.host = host
        view = host.view
    }

    private let host: UIHostingController<KeyboardRowView>
}

private struct KeyboardRowView: View {
    @ObservedObject var session: SessionController

    var body: some View {
        VStack(spacing: 2) {
            if !session.sticky.isEmpty {
                Text("\(stickyNames) tenue · la prochaine touche part avec elle")
                    .font(Theme.sans(11)).foregroundStyle(Theme.accentLight)
            }
            HStack(spacing: 0) {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 6) {
                    if session.keyboardPin {
                        key("ABC") { session.keyboardLetters() }.accessibilityLabel(Text("Clavier complet"))
                        // Le pavé de chiffres d'iOS n'a pas de touche Entrée.
                        key("⏎") { session.tap(HID.enter) }.accessibilityLabel(Text("Entrée"))
                    }
                    key(String(localized: "Échap")) { session.tap(HID.escape) }
                    key("Tab") { session.tap(HID.tab) }
                    ForEach(modifiers, id: \.0) { m in sticky(m.1, m.0) }
                    key("←") { session.tap(HID.left) }
                    key("↑") { session.tap(HID.up) }
                    key("↓") { session.tap(HID.down) }
                    key("→") { session.tap(HID.right) }
                    ForEach(1...12, id: \.self) { n in
                        key("F\(n)") { session.tap(HID.f(n)) }
                    }
                    if session.macKeys {
                        key(String(localized: "⌥ ⌘ Échap")) { session.chord([HID.alt, HID.gui], HID.escape) }
                    } else {
                        key("Ctrl+Alt+Suppr") { session.chord([HID.control, HID.alt], HID.delete) }
                    }
                    key(String(localized: "Touches")) { session.keysMenu = true }
                }
                .padding(.horizontal, 8)
            }
                // Ouvert par l'ordinateur, un toucher sur l'image ne le replie plus.
                Button { session.toggleKeyboard() } label: {
                    Image(systemName: "keyboard.chevron.compact.down")
                        .font(.system(size: 16, weight: .medium))
                        .foregroundStyle(Theme.text)
                        .frame(width: 44, height: 34)
                }
                .accessibilityLabel(Text("Fermer le clavier"))
            }
        }
        .frame(height: session.sticky.isEmpty ? 44 : 60)
        .background(Theme.bar.opacity(0.92))
    }

    /// Les touches collantes et leur nom : celui du Mac face à une Station Mac.
    private var modifiers: [(UInt16, String)] {
        session.macKeys ? [(HID.control, "⌃"), (HID.alt, "⌥"), (HID.gui, "⌘")] : [(HID.control, "Ctrl"), (HID.alt, "Alt"), (HID.gui, "⊞")]
    }

    private var stickyNames: String {
        modifiers.filter { session.sticky.contains($0.0) }.map(\.1).joined(separator: " + ")
    }

    private func key(_ label: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(label)
                .font(Theme.sans(13, .medium))
                .foregroundStyle(Theme.text)
                .padding(.horizontal, 10)
                .frame(minWidth: 40, minHeight: 34)
                .background(RoundedRectangle(cornerRadius: 7).fill(Theme.surface2))
        }
    }

    private func sticky(_ label: String, _ usage: UInt16) -> some View {
        let on = session.sticky.contains(usage)
        return Button { session.toggleSticky(usage) } label: {
            Text(label)
                .font(Theme.sans(13, .semibold))
                .foregroundStyle(on ? Color.white : Theme.text)
                .padding(.horizontal, 10)
                .frame(minWidth: 40, minHeight: 34)
                .background(RoundedRectangle(cornerRadius: 7).fill(on ? Theme.accentFill : Theme.surface2))
        }
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

// MARK: - Échec

/// « La connexion a échoué » (avant l'image) ou « La session s'est arrêtée »,
/// puis la raison en une phrase.
struct SessionFailure: View {
    /// L'ordinateur ; nil : une console, sur sa signature (`seed`).
    let host: Host?
    var seed: String?
    /// Le titre : le nom de l'ordinateur, ou « Invité sur {nom} ».
    var title: String?
    let message: String
    /// Avant la première image.
    var connecting = true
    /// Fin d'une session d'invité par le partage : la raison seule, sans titre d'échec.
    var shareEnd = false
    /// Le surtitre de la carte (« KyberNow Share » pour la fin d'un emprunt).
    var eyebrow: String?
    /// Le bouton de fin (« Fermer » pour un emprunt), sinon « Retour ».
    var doneTitle: String?
    /// Un emprunt coupé (réseau perdu) : « Vous pouvez revenir pendant 15 min. » et « Revenir ».
    var comeBack: (() -> Void)?
    let done: () -> Void

    private var reason: String {
        let text = message.prefix(1).uppercased() + message.dropFirst()
        return text.hasSuffix(".") ? text : text + "."
    }

    var body: some View {
        ZStack(alignment: .topLeading) {
            if let host { HostBackdrop(host: host, online: false) } else { Signature(seed: seed ?? "KyberNow").opacity(0.5) }
            VStack(alignment: .leading, spacing: 16) {
                if let eyebrow { Theme.eyebrow(eyebrow, color: Theme.faint) }
                if !shareEnd {
                    HStack(spacing: 10) {
                        Icon("warning", size: 20).foregroundStyle(Theme.warn)
                        Theme.eyebrow(connecting ? String(localized: "La connexion a échoué") : String(localized: "La session s'est arrêtée"), color: Theme.warnText)
                    }
                }
                Text(title ?? host?.name ?? "").font(Theme.display(40, 680)).tracking(-40 * 0.04).foregroundStyle(Theme.text)
                Text(reason)
                    .font(Theme.sans(16)).foregroundStyle(Theme.text2)
                if let comeBack {
                    Text(LendText.comeBackHint).font(Theme.sans(15)).foregroundStyle(Theme.text)
                    Button(LendText.comeBack, action: comeBack)
                        .buttonStyle(PrimaryButton())
                        .frame(maxWidth: 320)
                        .padding(.top, 8)
                    Button(doneTitle ?? String(localized: "Retour"), action: done)
                        .buttonStyle(GlassButton(height: 48, fontSize: 16))
                        .frame(maxWidth: 320)
                } else if let doneTitle {
                    Button(doneTitle, action: done)
                        .buttonStyle(PrimaryButton())
                        .frame(maxWidth: 320)
                        .padding(.top, 8)
                } else {
                    Button("Retour", action: done)
                        .buttonStyle(PrimaryButton())
                        .frame(maxWidth: 320)
                        .padding(.top, 8)
                }
            }
            .frame(maxWidth: 520, alignment: .leading)
            .padding(32)
        }
        .ignoresSafeArea()
    }
}

// MARK: - Nombres

enum Format {
    private static var french: Bool { LanguageChoice.effective == "fr" }

    /// « 9,8 ms » (une décimale sous 100 ms).
    static func ms(_ v: Double) -> String {
        let s = v >= 100 ? String(Int(v.rounded())) : String(format: "%.1f", v)
        return (french ? s.replacingOccurrences(of: ".", with: ",") : s) + " ms"
    }
}
