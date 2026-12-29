// La session à l'écran, sur iPhone et sur iPad : la vidéo, et la planche qui se
// pose dessus quand il le faut (Cristal/TouchBoard.swift). La connexion,
// l'entrée dans l'image et les échecs sont sur la scène de l'app
// (Cristal/Stage.swift, Pages.swift). Ici aussi, la rangée de touches de
// l'ordinateur, au-dessus du clavier de l'appareil.
//
// Dès la première image, l'image seule : une poignée au bord droit, rien
// d'autre. Les avis sont toujours en haut de l'image, jamais une alerte modale.

import GameController
import KyberKit
import SwiftUI
import UIKit

struct SessionView: View {
    let session: SessionController
    let size: CGSize
    let insets: EdgeInsets

    var body: some View {
        ZStack(alignment: .topLeading) {
            Color.black
            // L'ordinateur, en direct. Aucun effet SwiftUI (flou, luminosité)
            // sur la vue Metal : il la figerait sur une image.
            StreamStage(view: session.streamView)
            SessionOver(session: session, size: size, insets: insets)
        }
        .frame(width: size.width, height: size.height)
        // Ce qui se pose sur l'image reste sombre, quel que soit le thème.
        .environment(\.colorScheme, .dark)
    }
}

/// Ce qui suit l'état de la session ; à part, pour que la vidéo ne soit jamais redessinée avec lui.
private struct SessionOver: View {
    @ObservedObject var session: SessionController
    @EnvironmentObject private var pads: GamepadBridge
    let size: CGSize
    let insets: EdgeInsets
    @State private var row: KeyboardRow?

    private var shown: Bool {
        if case .reconnecting = session.phase { return true }
        return session.phase == .streaming
    }

    var body: some View {
        ZStack {
            if shown { TouchBoard(session: session, share: session.share, lend: session.lend, size: size, insets: insets) } else { Color.clear.allowsHitTesting(false) }
        }
        .statusBarHidden(shown)
        .persistentSystemOverlays(shown ? .hidden : .automatic)
        .defersSystemGestures(on: shown ? .all : [])
        .onAppear {
            let row = KeyboardRow(session: session)
            self.row = row
            session.streamView.keyboardAccessory = row.view
        }
        .onDisappear {
            if session.streamView.keyboardAccessory === row?.view { session.streamView.keyboardAccessory = nil }
            row = nil
        }
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillHideNotification)) { _ in session.keyboardHiding() }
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

// MARK: - Les touches de l'ordinateur

/// Usages HID (page 7) des touches de la rangée et du menu Touches.
enum HID {
    static let escape: UInt16 = 0x29, tab: UInt16 = 0x2B, enter: UInt16 = 0x28, delete: UInt16 = 0x4C
    static let control: UInt16 = 0xE0, shift: UInt16 = 0xE1, alt: UInt16 = 0xE2, gui: UInt16 = 0xE3
    static let right: UInt16 = 0x4F, left: UInt16 = 0x50, down: UInt16 = 0x51, up: UInt16 = 0x52
    static let printScreen: UInt16 = 0x46, d: UInt16 = 0x07, l: UInt16 = 0x0F
    static let space: UInt16 = 0x2C, q: UInt16 = 0x14, five: UInt16 = 0x22
    static func f(_ n: Int) -> UInt16 { UInt16(0x3A + n - 1) }
}

/// La rangée au-dessus du clavier de l'écran (vue accessoire) : Échap, Tab,
/// Ctrl, Alt et ⊞ collants, Suppr, F1 à F12, Ctrl + Alt + Suppr, les flèches ;
/// face à une Station Mac, ⌃, ⌥, ⌘ (mêmes touches) et ⌥ ⌘ Échap.
@MainActor
final class KeyboardRow {
    let view: UIView

    init(session: SessionController) {
        let host = UIHostingController(rootView: KeyboardRowView(session: session))
        host.view.backgroundColor = .clear
        host.view.frame = CGRect(x: 0, y: 0, width: 400, height: KeyboardRowView.height)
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

struct KeyboardRowView: View {
    @ObservedObject var session: SessionController
    /// F1 à F12, dépliées.
    @State private var functions = false
    static let height: CGFloat = 56

    private func t(_ key: String) -> String { Ecran.session(key) }

    var body: some View {
        HStack(spacing: 0) {
            ScrollView(.horizontal) {
                HStack(spacing: 4) {
                    if session.keyboardPin {
                        key("ABC", says: t("pinPad.fullKeyboard")) { session.keyboardLetters() }
                        // Le pavé de chiffres d'iOS n'a pas de touche Entrée.
                        key("⏎", says: t("pinPad.enter")) { session.tap(HID.enter) }
                    }
                    key(t("keys.esc")) { session.tap(HID.escape) }
                    key("Tab") { session.tap(HID.tab) }
                    ForEach(modifiers, id: \.0) { m in
                        key(m.1, on: session.sticky.contains(m.0), sticks: true) { session.toggleSticky(m.0) }
                    }
                    key(LanguageChoice.effective == "fr" ? "Suppr" : "Del") { session.tap(HID.delete) }
                    key("F1–F12", on: functions, sticks: true) { functions.toggle() }
                    if functions { ForEach(1 ... 12, id: \.self) { n in key("F\(n)") { session.tap(HID.f(n)) } } }
                    if session.macKeys {
                        key(t("keys.esc2")) { session.chord([HID.alt, HID.gui], HID.escape) }
                    } else {
                        key(t("keys.ctrlAltDel")) { session.chord([HID.control, HID.alt], HID.delete) }
                    }
                    key("←") { session.tap(HID.left) }
                    key("↓") { session.tap(HID.down) }
                    key("↑") { session.tap(HID.up) }
                    key("→") { session.tap(HID.right) }
                }
                .padding(.vertical, 6).padding(.leading, 8).padding(.trailing, 4)
            }
            .scrollIndicators(.hidden)
            // Ouvert par l'ordinateur, un toucher sur l'image ne le replie plus.
            Button { session.toggleKeyboard() } label: {
                KNIcon(.bas, side: 19.7, color: KN.color(0xE3EDF0)).frame(width: 44, height: 44)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(Text(verbatim: t("clavier.hideTheKeyboard")))
        }
        .frame(height: Self.height)
        .background(KN.color(0x0B1016))
        .environment(\.kn, KNPalette(dark: true, tint: session.host.crystal))
        .environment(\.colorScheme, .dark)
    }

    /// Les touches collantes et leur nom : celui du Mac face à une Station Mac.
    private var modifiers: [(UInt16, String)] {
        session.macKeys ? [(HID.control, "⌃"), (HID.alt, "⌥"), (HID.gui, "⌘")] : [(HID.control, "Ctrl"), (HID.alt, "Alt"), (HID.gui, "⊞")]
    }

    private func key(_ label: String, on: Bool = false, sticks: Bool = false, says: String? = nil, action: @escaping () -> Void) -> some View {
        KeyCap(label: label, on: on, action: action)
            .accessibilityLabel(Text(verbatim: says ?? label))
            .accessibilityAddTraits(on ? [.isToggle, .isSelected] : sticks ? .isToggle : [])
    }

    private struct KeyCap: View {
        let label: String
        let on: Bool
        let action: () -> Void
        @Environment(\.kn) private var kn
        var body: some View {
            KNPressable(action: action, radius: 6, focusGap: -3) { s in
                KNText(label, .custom(14.72, weight: 560, leading: 1.35), color: on ? kn.onFill : kn.text, maxLines: 1).fixedSize()
                    .padding(.horizontal, 10.3)
                    .frame(minWidth: 44, minHeight: 44)
                    .background(on ? kn.fill : s.pressed ? KN.color(0xE3EDF0, 0.28) : SessionInk.medium, in: RoundedRectangle(cornerRadius: 6))
            }
        }
    }
}
