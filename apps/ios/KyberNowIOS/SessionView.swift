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
    @State private var pin: PinPadHost?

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
            let pin = PinPadHost(session: session)
            self.pin = pin
            session.streamView.pinPad = pin.view
        }
        .onDisappear {
            if session.streamView.keyboardAccessory === row?.view { session.streamView.keyboardAccessory = nil }
            if session.streamView.pinPad === pin?.view { session.streamView.pinPad = nil }
            (row, pin) = (nil, nil)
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
    static let height: CGFloat = 56

    var body: some View {
        KeyRow(mac: session.macKeys, held: session.sticky) { [weak session] key in
            guard let session else { return }
            switch key {
            case let .tap(k): session.tap(k)
            case let .hold(k): session.toggleSticky(k)
            case let .chord(m, k): session.chord(m, k)
            case .hide: session.toggleKeyboard()
            }
        }
        .environment(\.kn, KNPalette(dark: true, tint: session.host.crystal))
        .environment(\.colorScheme, .dark)
    }
}

/// Les touches que le clavier d'iOS n'a pas. Assez de place, elles se la partagent ; sinon la rangée défile.
struct KeyRow: View {
    enum Key { case tap(UInt16), hold(UInt16), chord([UInt16], UInt16), hide }
    /// Face à une Station Mac : ses noms de touches.
    let mac: Bool
    /// Ctrl, Alt et ⊞ tenus.
    let held: Set<UInt16>
    let act: (Key) -> Void
    /// F1 à F12, dépliées.
    @State private var functions = false
    @State private var room: CGFloat = 0

    private func t(_ key: String) -> String { Ecran.session(key) }

    var body: some View {
        ScrollView(.horizontal) {
            KNShareRow(spacing: 4) {
                key(t("keys.esc")) { act(.tap(HID.escape)) }
                key("Tab") { act(.tap(HID.tab)) }
                ForEach(modifiers, id: \.0) { m in key(m.1, on: held.contains(m.0), sticks: true) { act(.hold(m.0)) } }
                key(LanguageChoice.effective == "fr" ? "Suppr" : "Del") { act(.tap(HID.delete)) }
                key("F1–F12", on: functions, sticks: true) { functions.toggle() }
                if functions { ForEach(1 ... 12, id: \.self) { n in key("F\(n)") { act(.tap(HID.f(n))) } } }
                key("←") { act(.tap(HID.left)) }
                key("↓") { act(.tap(HID.down)) }
                key("↑") { act(.tap(HID.up)) }
                key("→") { act(.tap(HID.right)) }
                if mac { key(t("keys.esc2")) { act(.chord([HID.alt, HID.gui], HID.escape)) } } else { key(t("keys.ctrlAltDel")) { act(.chord([HID.control, HID.alt], HID.delete)) } }
            }
            .frame(minWidth: max(0, room - 8 - 48))
            .padding(.vertical, 6).padding(.leading, 8).padding(.trailing, 48)
        }
        .scrollIndicators(.hidden)
        .knPlainEdges()
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { room = $0 }
        .overlay(alignment: .trailing) {
            // Ouvert par l'ordinateur, un toucher sur l'image ne le replie plus.
            Button { act(.hide) } label: {
                KNIcon(.bas, side: 19.7, color: KN.color(0xE3EDF0)).frame(width: 44, height: 56).background(KN.color(0x0B1016))
            }
            .buttonStyle(.plain)
            .accessibilityLabel(Text(verbatim: t("clavier.hideTheKeyboard")))
        }
        .frame(height: KeyboardRowView.height)
        .background(KN.color(0x0B1016))
    }

    /// Les touches collantes et leur nom : celui du Mac face à une Station Mac.
    private var modifiers: [(UInt16, String)] {
        mac ? [(HID.control, "⌃"), (HID.alt, "⌥"), (HID.gui, "⌘")] : [(HID.control, "Ctrl"), (HID.alt, "Alt"), (HID.gui, "⊞")]
    }

    private func key(_ label: String, on: Bool = false, sticks: Bool = false, action: @escaping () -> Void) -> some View {
        KeyCap(label: label, on: on, action: action)
            .accessibilityLabel(Text(verbatim: label))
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
                    .frame(minWidth: 44, maxWidth: .infinity, minHeight: 44)
                    .background(on ? kn.fill : s.pressed ? KN.color(0xE3EDF0, 0.28) : SessionInk.medium, in: RoundedRectangle(cornerRadius: 6))
            }
        }
    }
}

// MARK: - Le code PIN

/// Dix chiffres, effacer, valider : à la place du clavier, sur un champ de code
/// (celui de Windows au verrouillage). Trois colonnes debout, six couché ; sur
/// iPad, un pavé au bord droit.
struct PinPad: View {
    enum Key { case digit(String), delete, enter, letters, hide }
    let act: (Key) -> Void
    var width: CGFloat?
    @State private var room: CGFloat = 0
    @Environment(\.kn) private var kn

    private func t(_ key: String) -> String { Ecran.session(key) }

    var body: some View {
        let w = width ?? room, card = w >= 1000, narrow = card || w <= 600
        VStack(spacing: 0) {
            Grid(horizontalSpacing: 6, verticalSpacing: 6) {
                let keys = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "<", "0", ">"], n = narrow ? 3 : 6
                ForEach(Array(stride(from: 0, to: 12, by: n)), id: \.self) { i in
                    GridRow { ForEach(keys[i ..< i + n], id: \.self) { cap($0, high: narrow ? 58 : 50) } }
                }
            }
            .padding(EdgeInsets(top: 8, leading: 10, bottom: 4, trailing: 10))
            HStack {
                foot(t("pinPad.fullKeyboard"), icon: .sessionClavier, shown: true) { act(.letters) }
                Spacer()
                foot(t("clavier.hideTheKeyboard"), icon: .bas, shown: false) { act(.hide) }
            }
            .padding(EdgeInsets(top: 0, leading: 10, bottom: 4, trailing: 10))
        }
        .background(KN.color(0x0B1016))
        .clipShape(RoundedRectangle(cornerRadius: card ? 14 : 0))
        .frame(maxWidth: card ? 340 : .infinity)
        .padding(card ? 24 : 0)
        .frame(maxWidth: .infinity, alignment: .trailing)
        .background { if !card { KN.color(0x0B1016).ignoresSafeArea() } }
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { room = $0 }
        .environment(\.colorScheme, .dark)
    }

    private func cap(_ k: String, high: CGFloat) -> some View {
        let ok = k == ">"
        return KNPressable(action: { act(ok ? .enter : k == "<" ? .delete : .digit(k)) }, radius: 8, focusGap: -3) { s in
            let ink = s.pressed ? KN.color(0x05070A) : ok ? kn.onFill : kn.text
            Group {
                if ok { KNIcon(.ok, side: 27.5, color: ink) }
                else if k == "<" { Erase().stroke(ink, style: StrokeStyle(lineWidth: 27.5 / 24 * 1.6, lineCap: .butt, lineJoin: .miter)).frame(width: 27.5, height: 27.5) }
                else { KNText(k, .custom(21.6, weight: 560, leading: 1.35), color: ink, maxLines: 1).fixedSize() }
            }
            .frame(maxWidth: .infinity, minHeight: high)
            .background(s.pressed ? KN.color(0xE3EDF0) : ok ? kn.fill : SessionInk.medium, in: RoundedRectangle(cornerRadius: 8))
        }
        .accessibilityLabel(Text(verbatim: ok ? t("pinPad.enter") : k == "<" ? t("pinPad.delete") : k))
        .accessibilityAddTraits(.isKeyboardKey)
    }

    private func foot(_ name: String, icon: KN.Icon, shown: Bool, _ run: @escaping () -> Void) -> some View {
        KNPressable(action: run, radius: 8, focusGap: -3) { _ in
            HStack(spacing: 7.36) {
                KNIcon(icon, side: 19.7, color: kn.textSecond)
                if shown { KNText(name, .custom(14.72, weight: 560, leading: 1.35), color: kn.textSecond, maxLines: 1).fixedSize() }
            }
            .padding(.horizontal, 8.83).frame(minWidth: 44, minHeight: 44)
        }
        .accessibilityLabel(Text(verbatim: name))
    }
}

/// La touche qui efface, sur la grille de 24 des icônes de la session.
private struct Erase: Shape {
    func path(in r: CGRect) -> Path {
        let k = r.width / 24, p = { (x: CGFloat, y: CGFloat) in CGPoint(x: r.minX + x * k, y: r.minY + y * k) }
        var path = Path()
        path.addLines([p(9, 6), p(21, 6), p(21, 18), p(9, 18), p(3, 12)])
        path.closeSubpath()
        path.move(to: p(12.5, 9.5)); path.addLine(to: p(17.5, 14.5))
        path.move(to: p(17.5, 9.5)); path.addLine(to: p(12.5, 14.5))
        return path
    }
}

/// Le pavé, posé à la place du clavier d'iOS.
@MainActor
final class PinPadHost {
    let view: UIView
    private let host: UIHostingController<AnyView>

    init(session: SessionController) {
        let pad = PinPad { [weak session] key in
            guard let session else { return }
            switch key {
            case let .digit(d): session.streamView.insertText(d)
            case .delete: session.streamView.deleteBackward()
            case .enter: session.tap(HID.enter)
            case .letters: session.keyboardLetters()
            case .hide: session.toggleKeyboard()
            }
        }
        host = UIHostingController(rootView: AnyView(pad.environment(\.kn, KNPalette(dark: true, tint: session.host.crystal)).environment(\.knUnit, 1)))
        host.view.backgroundColor = .clear
        host.sizingOptions = .intrinsicContentSize
        // Sa hauteur vient de son contenu, comme celle d'un clavier.
        let box = UIInputView(frame: .zero, inputViewStyle: .default)
        box.allowsSelfSizing = true
        box.backgroundColor = .clear
        box.translatesAutoresizingMaskIntoConstraints = false
        host.view.translatesAutoresizingMaskIntoConstraints = false
        box.addSubview(host.view)
        NSLayoutConstraint.activate([
            host.view.topAnchor.constraint(equalTo: box.topAnchor), host.view.bottomAnchor.constraint(equalTo: box.bottomAnchor),
            host.view.leadingAnchor.constraint(equalTo: box.leadingAnchor), host.view.trailingAnchor.constraint(equalTo: box.trailingAnchor),
        ])
        view = box
    }
}
