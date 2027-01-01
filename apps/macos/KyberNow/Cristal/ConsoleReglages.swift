// Les réglages d'une console : l'image, le clavier et la souris, la manette,
// la console elle-même. Chaque changement est gardé tout de suite ; l'image
// vaut pour la partie suivante, le reste aussi pendant une partie.

#if os(macOS)
import AppKit
#endif
import KyberKit
import SwiftUI

/// Les rubriques, dans cet ordre.
enum ConsoleSection: String, CaseIterable, Identifiable {
    case picture, controls, pad, console
    var id: String { rawValue }
    var title: String {
        switch self { case .picture: gm("settings.picture"); case .controls: gm("settings.keyboardAndMouse"); case .pad: gm("settings.controller"); case .console: gm("settings.console") }
    }
    var icon: KN.Icon { switch self { case .picture: .ecran; case .controls: .clavier2; case .pad: .pad; case .console: .reglages } }
}

extension PSLayout {
    /// La disposition par défaut du cœur.
    static let standard: PSLayout = (try? JSONDecoder().decode(PSLayout.self, from: Data(PlayStation.defaultLayout.utf8))) ?? PSLayout()
}

#if os(macOS)
struct ConsoleSettingsView: View {
    @EnvironmentObject var app: AppModel
    @ObservedObject private var store = AppModel.shared.playstation
    let consoleID: UUID

    var body: some View {
        if let console = store.console(consoleID) {
            ConsoleSettingsPage(app: app, console: console, store: store).preferredColorScheme(app.appearance.scheme)
        } else {
            Color.clear.onAppear { app.route = .home }
        }
    }
}
#endif

struct ConsoleSettingsPage: View {
    @ObservedObject var app: AppModel
    let console: PlayStationConsole
    @ObservedObject var store: PlayStationStore
    @StateObject private var catcher = KeyCatcher()
    @State private var last = 0
    @State private var aimed: String?
    @State private var note: String?
    @State private var asks = false
    @State private var held: (id: String, value: Double)?
    /// Vitrine : la liste des touches déjà défilée.
    var scrolled = 0
    #if os(iOS)
    let size: CGSize
    let insets: EdgeInsets
    /// Une colonne : le téléphone, l'iPad debout.
    private var narrow: Bool { size.width < 1000 }
    #else
    private let narrow = false
    #endif
    @Environment(\.colorScheme) private var scheme

    private var s: PSSettings { store.settings(console) }
    private var l: PSLayout { store.layout(console) }
    private var ps4: Bool { !console.hasHDR }
    private var page: ConsoleSection { app.consoleSection }

    #if os(macOS)
    var body: some View {
        GeometryReader { geo in
            let u = min(1.6, max(0.8, min(geo.size.width / 1280, geo.size.height / 800)))
            HStack(spacing: 0) {
                rail(u).frame(width: 268 * u, alignment: .topLeading).frame(maxHeight: .infinity, alignment: .top)
                    .overlay(alignment: .trailing) { palette.line.frame(width: 1) }
                ScrollViewReader { proxy in
                    ScrollView {
                        KNPage(id: page, back: rank(page) < last) { content($0, u) }
                            .frame(maxWidth: 900 * u, alignment: .leading)
                            .padding(EdgeInsets(top: 26 * u, leading: 44 * u, bottom: 50 * u, trailing: 44 * u))
                            .frame(maxWidth: .infinity, alignment: .topLeading).id("haut")
                    }
                    .onChange(of: page) { _, _ in proxy.scrollTo("haut", anchor: .top) }
                }
            }
            .padding(.top, 40 * u)
            .overlay(alignment: .top) { TitleText().frame(maxWidth: .infinity).accessibilityHidden(true).allowsHitTesting(false) }
            .overlay(alignment: .bottom) { if let t = note ?? app.toast { KNNotice(text: t, icon: note == nil ? .ok : .clavier2, warning: note == nil && app.toastWarning).padding(.bottom, 28 * u).transition(.opacity) } }
            .environment(\.knUnit, u)
            .coordinateSpace(.named(KNStage.space))
        }
        .background(KN.Colors.background.color)
        .ignoresSafeArea()
        .knTheme(.rubis, overPicture: true)
        .frame(minWidth: HomeLayout.minimum.width, minHeight: HomeLayout.minimum.height)
        .onDisappear { catcher.stop() }
        .onAppear { last = rank(page) }
    }
    private func leave() { app.route = .home }
    private static let sections = ConsoleSection.allCases
    #else
    /// Par-dessus l'accueil ou la partie : le menu à gauche quand il y a la place, sinon en haut.
    var body: some View {
        let u = narrow ? min(1.2, max(0.82, min(size.width, 640) / 390)) : min(1.4, max(0.8, min(size.width / 1180, size.height / 820)))
        Group {
            if narrow {
                ScrollView {
                    VStack(alignment: .leading, spacing: 0) {
                        head(u)
                        KNPage(id: page, back: rank(page) < last) { content($0, u) }.padding(.top, 26 * u)
                    }
                    .frame(maxWidth: 640, alignment: .leading)
                    .padding(EdgeInsets(top: insets.top + 6 * u, leading: 22 * u, bottom: insets.bottom + 30 * u, trailing: 22 * u))
                    .frame(maxWidth: .infinity)
                }
                .environment(\.rgPhone, true)
            } else {
                HStack(spacing: 0) {
                    rail(u).frame(width: 268 * u, alignment: .topLeading).frame(maxHeight: .infinity, alignment: .top)
                        .overlay(alignment: .trailing) { palette.line.frame(width: 1) }
                    ScrollView {
                        KNPage(id: page, back: rank(page) < last) { content($0, u) }
                            .frame(maxWidth: 900 * u, alignment: .leading)
                            .padding(EdgeInsets(top: 26 * u, leading: 44 * u, bottom: 50 * u, trailing: 44 * u))
                            .frame(maxWidth: .infinity, alignment: .topLeading)
                    }
                }
                .padding(.top, insets.top).padding(.leading, insets.leading)
            }
        }
        .overlay(alignment: .bottom) { if let t = note { KNNotice(text: t, icon: .clavier2, warning: false).padding(.bottom, insets.bottom + 16 * u).transition(.opacity) } }
        .environment(\.knUnit, u)
        .frame(width: size.width, height: size.height)
        .background(KN.Colors.background.color)
        .knTheme(.rubis, overPicture: true)
        .onDisappear { catcher.stop() }
        .onAppear { last = rank(page) }
        .accessibilityAction(.escape) { leave() }
    }

    private func leave() { app.settingsPage = nil }
    /// Le clavier et la souris d'une partie : sur iPad seulement.
    private static let sections = ConsoleSection.allCases.filter { $0 != .controls || DeviceDisplay.isPad }

    private func head(_ u: CGFloat) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            KNButton(gm("common.back"), icon: .retour, kind: .bare, size: .small) { leave() }.fixedSize().keyboardShortcut(.cancelAction).padding(.leading, -12 * u)
            HStack(spacing: 16 * u) {
                CrystalBlockImage(shape: .stele, tint: .rubis, alive: store.status(console) != .offline, side: 72 * u)
                VStack(alignment: .leading, spacing: 3 * u) {
                    KNText(console.name, .title(25, leading: 1.06, tracking: -0.018), maxLines: 2).accessibilityAddTraits(.isHeader)
                    KNText("\(console.model) · \(store.status(console).text)", .body(), color: palette.muted, maxLines: 1)
                }
            }
            .padding(.top, 10 * u).padding(.bottom, 20 * u)
            ScrollView(.horizontal) {
                KNChoice(label: gm("common.consoleSettings"), options: Self.sections.map { .init(id: $0, title: $0.title) }, selection: page, padding: 13) { go($0) }.fixedSize()
            }
            .scrollIndicators(.hidden).scrollBounceBehavior(.basedOnSize, axes: .horizontal)
        }
    }
    #endif

    private var palette: KNPalette { KNPalette(dark: scheme == .dark, tint: .rubis, overPicture: true) }
    private func rank(_ p: ConsoleSection) -> Int { ConsoleSection.allCases.firstIndex(of: p) ?? 0 }
    private func go(_ p: ConsoleSection) { last = rank(page); catcher.stop(); asks = false; app.consoleSection = p }

    private func update(_ change: (inout PSSettings) -> Void) { var v = store.settings(console); change(&v); store.setSettings(v, for: console) }
    private func updateLayout(_ change: (inout PSLayout) -> Void) { var v = store.layout(console); change(&v); store.setLayout(v, for: console) }

    // MARK: Le menu

    private func rail(_ u: CGFloat) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            KNButton(gm("common.back"), icon: .retour, kind: .bare, size: .small) { leave() }.fixedSize().keyboardShortcut(.cancelAction).padding(.leading, -8 * u)
            VStack(alignment: .leading, spacing: 0) {
                CrystalBlockImage(shape: .stele, tint: .rubis, alive: store.status(console) != .offline, side: 104 * u).padding(.bottom, 22 * u)
                KNText(console.name, .title(25, leading: 1.06, tracking: -0.018), maxLines: 2).accessibilityAddTraits(.isHeader)
                KNText("\(console.model) · \(store.status(console).text)", .body(), color: palette.muted, maxLines: 1).padding(.top, 4 * u)
            }
            .padding(EdgeInsets(top: 14 * u, leading: 8 * u, bottom: 24 * u, trailing: 0))
            ForEach(Self.sections) { p in
                KNPressable(action: { go(p) }, radius: 9 * u, focusGap: -2) { st in
                    HStack(spacing: 12 * u) {
                        KNIcon(p.icon, side: KNIcon.side(for: 16) * u, color: palette.muted)
                        KNText(p.title, .body(16, weight: 550), color: p == page || st.hover ? palette.text : palette.textSecond, maxLines: 1)
                    }
                    .padding(.horizontal, 14 * u).frame(maxWidth: .infinity, minHeight: 46 * u, alignment: .leading)
                    .background {
                        let r = RoundedRectangle(cornerRadius: 9 * u, style: .circular)
                        if p == page { r.fill(palette.surface).overlay { r.strokeBorder(palette.line, lineWidth: 1) }.overlay(alignment: .leading) { palette.accent.frame(width: 3 * u) }.clipShape(r) } else if st.hover { r.fill(palette.text.opacity(0.06)) }
                    }
                }
                .accessibilityAddTraits(p == page ? .isSelected : [])
            }
        }
        .padding(EdgeInsets(top: 16 * u, leading: 26 * u, bottom: 0, trailing: 14 * u))
    }

    // MARK: Les pages

    @ViewBuilder private func content(_ p: ConsoleSection, _ u: CGFloat) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            KNText(p.title, .title(30, leading: 1.06, tracking: -0.018)).accessibilityAddTraits(.isHeader).knItem()
            switch p {
            case .picture: help(gm("settings.theConsoleSends1080pAt"), u); picture(u)
            case .controls: help(gm("settings.theKeyboardAndMouseStand"), u); controls(u)
            case .pad:
                padHelp(u)
                ConsolePad().frame(maxWidth: 430 * u).frame(maxWidth: .infinity).frame(height: 300 * u)
                percent("vib", gm("settings.rumble"), s.rumble, step: 10) { v in update { $0.rumble = v } }
                percent("gach", gm("settings.adaptiveTriggers"), s.triggers, step: 10) { v in update { $0.triggers = v } }
                // L'essai de la manette vient avec sa fonction : dessiné, pas encore dans l'app.
                if Available.padTest { KNButton(gm("settings.tryTheController"), icon: .pad) {}.fixedSize().padding(.top, 26 * u) }
            case .console: mine(u)
            }
        }
    }

    private func padHelp(_ u: CGFloat) -> some View {
        #if os(iOS)
        // iOS ne donne pas la carte son de la DualSense : pas de vibrations HD.
        help(String(localized: "Pour la DualSense."), u)
        #else
        help(gm("settings.forTheDualsenseHdHaptics"), u)
        #endif
    }

    private func help(_ t: String, _ u: CGFloat) -> some View { KNText(t, .body(), color: palette.muted).padding(.top, 8 * u).padding(.bottom, 18 * u).knItem() }
    private func head(_ t: String, _ u: CGFloat, top: CGFloat = 26) -> some View { KNText(t, .body(16, weight: 620, leading: 1.06)).padding(.top, top * u).padding(.bottom, 4 * u).accessibilityAddTraits(.isHeader) }

    private func percent(_ id: String, _ title: String, _ value: Int, step: Double, inset: Bool = false, _ change: @escaping (Int) -> Void) -> some View {
        ConsoleRow(title: title, inset: inset) { slider(id, title, Double(value), 0...100, step, { PSText.percent(Int($0)) }) { change(Int($0)) } }
    }

    private func slider(_ id: String, _ title: String, _ value: Double, _ range: ClosedRange<Double>, _ step: Double, wide: Bool = false, _ say: @escaping (Double) -> String, _ change: @escaping (Double) -> Void) -> some View {
        let v = held?.id == id ? held!.value : value
        return ConsoleSlider(label: title, spoken: say(v), value: v, range: range, step: step, wide: wide) { n, done in
            held = done ? nil : (id, n)
            if done, n != value { change(n) }
        }
    }

    @ViewBuilder private func picture(_ u: CGFloat) -> some View {
        let auto = s.bitrateKbps == nil, mbps = (s.bitrateKbps ?? PSSettings.autoBitrate(s.resolution)) / 1000, range = PSSettings.bitrateRange
        ConsoleRow(title: gm("settings.resolution"), help: gm(s.resolution == "auto" ? "settings.theHighestTheConsoleAccepts" : "settings.lessDetailButLessBitrate")) {
            choice(gm("settings.resolution"), PSSettings.resolutions.map { ($0, PSSettings.resolutionLabel($0)) }, s.resolution) { r in update { $0.resolution = r } }
        }
        ConsoleRow(title: gm("settings.framesPerSecond")) { choice(gm("settings.framesPerSecond"), [60, 30].map { ($0, gm("settings.fps", ["x": "\($0)"])) }, s.fps == 30 ? 30 : 60) { f in update { $0.fps = f } } }
        ConsoleRow(title: gm("settings.bitrate"), help: gm(auto ? "settings.followsTheResolution" : "settings.setByHand")) {
            HStack(spacing: 16 * u) {
                ConsoleAuto(on: auto) { update { $0.bitrateKbps = nil } }
                slider("debit", gm("settings.bitrate"), Double(mbps), Double(range.lowerBound)...Double(range.upperBound), 1, { gm("settings.mbitS", ["x": "\(Int($0))"]) }) { v in update { $0.bitrateKbps = Int(v) * 1000 } }
            }
        }
        ConsoleRow(title: gm("settings.videoFormat"), help: gm(ps4 ? "settings.thePs4OnlySendsH" : s.codec == "h264" ? "settings.noHdr" : s.codec == "h265" ? "settings.sharperThanH264At" : "settings.h265IfThisDevice")) {
            if ps4 { KNText("H.264", .custom(16, mono: true), maxLines: 1) } else {
                choice(gm("settings.videoFormat"), PSSettings.codecs.map { ($0, $0 == "h264" ? "H.264" : $0 == "h265" ? "H.265" : gm("settings.auto")) }, s.codec) { c in update { $0.codec = c } }
            }
        }
        #if os(macOS)
        toggle(gm("settings.openTheGameInFull"), s.fullscreen) { v in update { $0.fullscreen = v } }
        #else
        if console.hasHDR, PlayStationSession.screenIsHDR { toggle(gm("common.hdr"), console.hdr) { v in store.setHDR(v, for: console) } }
        #endif
        head(gm("settings.appliesRightAway"), u)
        toggle(gm("settings.upscaleThePictureToThe"), help: s.upscaleHeld ?? gm("settings.from19201080ToThis", ["x": shownScreen]), s.upscales) { v in update { $0.upscale = v } }
        if s.upscales { percent("nette", gm("settings.sharpness"), s.sharpness, step: 5, inset: true) { v in update { $0.sharpness = v } } }
        // Le même réglage que pour un ordinateur ; coupé, l'image gardée s'efface.
        toggle(rg("setting.garder.label"), help: String(localized: "Elle sert de fond à cette console sur l’accueil, et reste sur cet appareil."), store.keepsPicture(console.id)) { v in store.setKeepsPicture(v, for: console) }
    }

    /// L'écran dit par le réglage ; la vitrine a le sien, en Debug seulement.
    private var shownScreen: String {
        #if DEBUG
        if let d = app.demoScreen { return d }
        #endif
        return Self.screen
    }

    /// « 2560 × 1440 » : l'écran de cette fenêtre.
    private static var screen: String {
        #if os(iOS)
        let size = DeviceDisplay.native()
        #else
        guard let screen = NSApp.keyWindow?.screen ?? NSScreen.main else { return "" }
        let size = screen.convertRectToBacking(screen.frame).size
        #endif
        return LinkFormat.dims(Int(size.width), Int(size.height)).replacingOccurrences(of: " ", with: "\u{A0}")
    }

    private func choice<T: Hashable>(_ label: String, _ options: [(T, String)], _ now: T, _ set: @escaping (T) -> Void) -> some View {
        KNChoice(label: label, options: options.map { .init(id: $0.0, title: $0.1) }, selection: now, padding: 13, choose: set)
    }

    private func toggle(_ title: String, help: String = "", inset: Bool = false, _ on: Bool, _ set: @escaping (Bool) -> Void) -> some View {
        ConsoleRow(title: title, help: help, inset: inset, short: true) { KNToggle(label: title, isOn: on, change: set) }
    }

    // MARK: Clavier et souris

    private static let groups: [[String]] = [["left_stick_up", "left_stick_down", "left_stick_left", "left_stick_right", "l3"], ["cross", "circle", "square", "triangle", "l1", "r1"], ["l2", "r2"],
                                             ["dpad_up", "dpad_down", "dpad_left", "dpad_right"], ["options", "create", "ps", "touchpad"]]
    private static let looks = ["right_stick_up", "right_stick_down", "right_stick_left", "right_stick_right", "r3"]

    static func name(_ a: String) -> String {
        let keys = ["left_stick_up": "leftStickUp", "left_stick_down": "leftStickDown", "left_stick_left": "leftStickLeft", "left_stick_right": "leftStickRight", "dpad_up": "up", "dpad_down": "down", "dpad_left": "left", "dpad_right": "right", "ps": "psButton"]
        return Ecran.known("games", "consoleButton." + (keys[a] ?? a)) ?? PSText.action(a)
    }

    /// Une touche par son nom ; le reste comme sur le clavier.
    static func key(_ i: PSInput) -> String {
        let names: [PSInput: String] = [.key(0x2C): "space", .key(0x28): "return", .key(0x2A): "backspace", .key(0xE1): "leftShift", .key(0x29): "esc", .key(0x2B): "tab", .mouse(0): "leftClick", .mouse(1): "rightClick", .mouse(2): "middleClick", .mouse(3): "button4", .mouse(4): "button5"]
        return names[i].map { gm("keyName." + $0) } ?? PSText.input(i)
    }

    @ViewBuilder private func controls(_ u: CGFloat) -> some View {
        if narrow {
            VStack(alignment: .leading, spacing: 0) {
                drawnPad(u).frame(maxWidth: 480 * u).frame(maxWidth: .infinity)
                keyList(u)
            }
        } else {
            HStack(alignment: .center, spacing: 34 * u) {
                drawnPad(u).frame(maxWidth: .infinity)
                ScrollViewReader { proxy in
                    ScrollView { keyList(u).padding(.trailing, 14 * u) }
                        .scrollIndicators(Available.everything ? .hidden : .automatic)
                        .onChange(of: aimed) { _, a in if let a { withAnimation { proxy.scrollTo(a, anchor: .center) } } }
                        .onAppear { if scrolled > 0 { proxy.scrollTo(scrolled == 1 ? "r1" : "souris", anchor: scrolled == 1 ? UnitPoint(x: 0, y: 26 / 508) : .bottom) } }
                }
                .frame(width: 392 * u)
            }
            .frame(height: 560 * u)
        }
    }

    private func drawnPad(_ u: CGFloat) -> some View {
        VStack(spacing: 0) {
            ConsolePad(aimed: catcher.waiting?.action ?? aimed) { aimed = $0 }
            Group {
                if catcher.waiting != nil {
                    VStack(spacing: 0) { KNText(gm("settings.pressAKeyOrClick"), .custom(15, weight: 650, leading: 1.5), color: palette.accent, align: .center); KNText(gm("settings.escCancelsBackspaceRemovesThe"), .custom(15, leading: 1.5), color: palette.muted, align: .center) }
                } else { KNText(gm("settings.clickAKeyToChange"), .custom(15, leading: 1.5), color: palette.muted, align: .center) }
            }
            .frame(minHeight: 46 * u, alignment: .top).padding(.top, 6 * u).padding(.bottom, 4 * u)
            KNButton(gm("settings.defaultLayout"), icon: .update, kind: .bare, size: .small) { catcher.stop(); store.resetLayout(for: console); say(gm("settings.defaultLayout")) }.fixedSize()
        }
    }

    private func keyList(_ u: CGFloat) -> some View {
        LazyVStack(alignment: .leading, spacing: 0, pinnedViews: .sectionHeaders) {
            ForEach(0..<Self.groups.count, id: \.self) { i in Section { ForEach(Self.groups[i], id: \.self) { action($0, u) } } header: { sticky(gm("keyGroup.\(i)"), u) } }
            Section { mouse(u); ForEach(Self.looks, id: \.self) { action($0, u) } } header: { sticky(gm("keyGroup.5"), u) }
        }
    }

    private func sticky(_ t: String, _ u: CGFloat) -> some View {
        KNText(t, .body(16, weight: 620, leading: 1.06)).padding(.top, 10 * u).padding(.bottom, 6 * u).frame(maxWidth: .infinity, alignment: .leading).background(palette.background).accessibilityAddTraits(.isHeader)
    }

    private func action(_ a: String, _ u: CGFloat) -> some View {
        let inputs = l.inputs(a), w = catcher.waiting
        return HStack(spacing: 10 * u) {
            KNText(Self.name(a), .custom(15.5)).frame(maxWidth: .infinity, alignment: .leading)
            HStack(spacing: 5 * u) {
                if inputs.isEmpty, w != KeyCatcher.Wait(action: a, replacing: nil) { KeyCap(text: gm("settings.none"), empty: true) { listen(a, nil) } }
                ForEach(inputs, id: \.self) { i in
                    let waits = w == KeyCatcher.Wait(action: a, replacing: i)
                    KeyCap(text: waits ? "…" : Self.key(i), waits: waits) { listen(a, i) }.accessibilityLabel(Text(verbatim: gm("settings.change", ["x": Self.name(a), "t": Self.key(i)])))
                }
                if w == KeyCatcher.Wait(action: a, replacing: nil) { KeyCap(text: "…", waits: true) {} } else {
                    KeyCap(text: "+", bare: true) { listen(a, nil) }.accessibilityLabel(Text(verbatim: gm("settings.addAKey", ["x": Self.name(a)])))
                }
            }
            .fixedSize()
        }
        .padding(.horizontal, 10 * u).padding(.vertical, 4 * u).frame(minHeight: 52 * u)
        .background { if aimed == a || w?.action == a { RoundedRectangle(cornerRadius: 9 * u, style: .circular).fill(palette.accent.opacity(0.11)) } }
        .padding(.horizontal, -10 * u)
        .id(a)
    }

    @ViewBuilder private func mouse(_ u: CGFloat) -> some View {
        toggle(gm("settings.theMouseHoldsTheRight"), help: gm("settings.toAimAndTurnThe"), l.mouseStick) { v in updateLayout { $0.mouseStick = v } }
        if l.mouseStick {
            let curve = PSLayout.curves.enumerated().min { abs($0.element - l.curve) < abs($1.element - l.curve) }?.offset ?? 2
            let one: (Double) -> String = { $0.formatted(.number.precision(.fractionLength(1)).locale(Locale(identifier: LanguageChoice.effective))) }
            ConsoleRow(title: gm("settings.sensitivity"), inset: true, stack: true) { slider("sens", gm("settings.sensitivity"), l.sensitivity, 0.2...5, 0.1, wide: true, one) { v in updateLayout { $0.sensitivity = v } } }
            ConsoleRow(title: gm("settings.startingResponse"), inset: true, stack: true) { choice(gm("settings.startingResponse"), (0..<3).map { ($0, gm("settings.react.\($0)")) }, curve) { i in updateLayout { $0.curve = PSLayout.curves[i] } } }
            ConsoleRow(title: gm("settings.minimumTilt"), help: gm("settings.toGetPastGamesDead"), inset: true, stack: true) { slider("incl", gm("settings.minimumTilt"), l.deadzone * 100, 0...50, 1, wide: true, { PSText.percent(Int($0.rounded())) }) { v in updateLayout { $0.deadzone = v.rounded() / 100 } } }
            toggle(gm("settings.invertVerticalAxis"), inset: true, l.invertY) { v in updateLayout { $0.invertY = v } }
        }
        Color.clear.frame(height: 1).id("souris")
    }

    private func say(_ t: String) { note = t; Task { try? await Task.sleep(for: .seconds(4)); if note == t { note = nil } } }

    /// Attend la touche ou le bouton de la souris de cette action.
    private func listen(_ action: String, _ replacing: PSInput?) {
        aimed = action
        let store = store, console = console
        catcher.start(KeyCatcher.Wait(action: action, replacing: replacing)) { wait, outcome in
            var v = store.layout(console)
            switch outcome {
            case let .input(input):
                if let from = PSLayout.actions.first(where: { $0 != wait.action && v.inputs($0).contains(input) }) { say(gm("settings.wasOnItHasMoved", ["t": Self.key(input), "x": Self.name(from)])) }
                v.bind(input, to: wait.action, replacing: wait.replacing)
            case .remove:
                guard let r = wait.replacing else { return }
                v.unbind(r, from: wait.action)
            case .cancel: return
            }
            store.setLayout(v, for: console)
        }
    }

    // MARK: La console

    @ViewBuilder private func mine(_ u: CGFloat) -> some View {
        let accounts = store.pairedAccounts(console)
        head(gm("settings.pairedAccounts"), u)
        ForEach(accounts) { a in
            HStack(spacing: 12 * u) {
                KNIcon(.accounts, side: KNIcon.side(for: 16) * u, color: palette.text)
                KNText(store.name(a), .body(16, weight: 650), maxLines: 1).frame(maxWidth: .infinity, alignment: .leading)
                KNButton(gm("accounts.remove"), kind: .bare, size: .small) { store.unpair(console, account: a.id) }.fixedSize()
            }
            .frame(minHeight: 52 * u).overlay(alignment: .top) { palette.line.frame(height: 1) }
        }
        KNButton(gm("settings.pairWithAnotherAccount"), icon: .plus, size: .small) { leave(); app.selectedID = console.id; app.consoles.start(PairTarget(console: console, live: store.live(console))) }.fixedSize().padding(.top, 8 * u)
        Group {
            if asks {
                VStack(alignment: .leading, spacing: 0) {
                    KNText(gm("settings.removeFromThisDevice", ["n": console.name]), .body(16, weight: 650))
                    KNText(gm("settings.youCanPairItAgain"), .body())
                    HStack(spacing: 10 * u) {
                        KNButton(gm("accounts.remove"), tint: palette.bad) { store.remove(console); leave() }
                        KNButton(gm("common.cancel")) { asks = false }.keyboardShortcut(.cancelAction)
                    }
                    .fixedSize().padding(.top, 14 * u)
                }
                .padding(EdgeInsets(top: 20 * u, leading: 22 * u, bottom: 20 * u, trailing: 22 * u)).frame(maxWidth: .infinity, alignment: .leading)
                .overlay { RoundedRectangle(cornerRadius: 14 * u, style: .circular).strokeBorder(palette.bad, lineWidth: 1) }
            } else {
                KNButton(gm("settings.removeThisConsole"), icon: .corbeille, kind: .bare, tint: palette.bad) { asks = true }.fixedSize().padding(.leading, -12 * u)
            }
        }
        .padding(.top, 26 * u)
    }
}

// MARK: - Les pièces

private struct ConsoleRow<Control: View>: View {
    let title: String
    var help = ""
    var inset = false
    var stack = false
    /// Une commande qui tient toujours à droite de son nom.
    var short = false
    @ViewBuilder let control: () -> Control
    @Environment(\.rgPhone) private var phone
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        let words = VStack(alignment: .leading, spacing: 2 * u) {
            KNText(title, .body(16, weight: 600))
            if !help.isEmpty { KNText(help, .custom(15, leading: 1.35), color: kn.muted).frame(maxWidth: 520 * u, alignment: .leading) }
        }
        Group {
            if stack || phone && !short { VStack(alignment: .leading, spacing: 8 * u) { words; control().frame(maxWidth: .infinity, alignment: .leading) } } else {
                HStack(spacing: 30 * u) { words.frame(maxWidth: .infinity, alignment: .leading); control().fixedSize() }
            }
        }
        .padding(.vertical, 10 * u).padding(.top, 1).frame(minHeight: 66 * u)
        .padding(.leading, inset ? 20 * u : 0)
        .overlay(alignment: .top) { kn.line.frame(height: 1) }
        .accessibilityElement(children: .contain).knItem()
    }
}

private struct ConsoleAuto: View {
    let on: Bool
    let action: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        KNPressable(action: action, radius: 6 * u) { s in
            KNText(gm("settings.auto"), .custom(14.5, weight: 600), maxLines: 1).padding(.horizontal, 14 * u).frame(height: 44 * u)
                .background { let r = RoundedRectangle(cornerRadius: 6 * u, style: .circular); r.fill(on ? kn.surface : s.hover ? kn.text.opacity(0.08) : .clear).overlay { r.strokeBorder(on ? kn.accent : kn.lineStrong, lineWidth: on ? 1.5 : 1) } }
        }
        .fixedSize().accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// Un curseur fin, et sa valeur en chiffres fixes.
private struct ConsoleSlider: View {
    let label: String
    let spoken: String
    let value: Double
    let range: ClosedRange<Double>
    let step: Double
    var wide = false
    let change: (Double, Bool) -> Void
    @FocusState private var focused: Bool
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.rgPhone) private var phone

    private func snap(_ v: Double) -> Double { min(range.upperBound, max(range.lowerBound, range.lowerBound + ((v - range.lowerBound) / step).rounded() * step)) }

    var body: some View {
        HStack(spacing: 16 * u) {
            GeometryReader { g in
                let w = g.size.width, thumb = 18 * u, part = (value - range.lowerBound) / (range.upperBound - range.lowerBound)
                ZStack(alignment: .leading) {
                    ZStack(alignment: .leading) { kn.lineStrong; kn.accent.frame(width: w * part) }.frame(height: 4 * u).clipShape(RoundedRectangle(cornerRadius: 2 * u))
                    RoundedRectangle(cornerRadius: 4 * u, style: .circular).fill(kn.text).frame(width: thumb, height: 22 * u).knFocusRing(focused, radius: 4 * u).offset(x: (w - thumb) * part)
                }
                .frame(maxHeight: .infinity).contentShape(Rectangle())
                .gesture(DragGesture(minimumDistance: 0)
                    .onChanged { d in change(snap(range.lowerBound + min(1, max(0, (d.location.x - thumb / 2) / (w - thumb))) * (range.upperBound - range.lowerBound)), false) }
                    .onEnded { d in change(snap(range.lowerBound + min(1, max(0, (d.location.x - thumb / 2) / (w - thumb))) * (range.upperBound - range.lowerBound)), true) })
            }
            .frame(width: wide || phone ? nil : 230 * u, height: 44 * u)
            KNText(spoken, .custom(13.76, mono: true), maxLines: 1, align: .trailing).frame(minWidth: 92 * u, alignment: .trailing).accessibilityHidden(true)
        }
        .focusable().focused($focused).focusEffectDisabled()
        #if os(macOS)
        .onMoveCommand { d in change(snap(value + (d == .right || d == .up ? step : -step)), true) }
        #else
        .onKeyPress(keys: [.leftArrow, .rightArrow, .upArrow, .downArrow]) { k in change(snap(value + (k.key == .rightArrow || k.key == .upArrow ? step : -step)), true); return .handled }
        #endif
        .accessibilityElement().accessibilityLabel(Text(verbatim: label)).accessibilityValue(Text(verbatim: spoken))
        .accessibilityAdjustableAction { d in change(snap(value + (d == .increment ? step : -step)), true) }
    }
}

/// Une touche liée, avec son épaisseur.
private struct KeyCap: View {
    let text: String
    var empty = false
    var waits = false
    var bare = false
    let action: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        KNPressable(action: action, radius: 8 * u) { s in
            KNText(text, .custom(bare ? 19 : 14.5, weight: empty ? 450 : 600), color: waits ? kn.onFill : bare ? (s.hover ? kn.text : kn.muted) : empty ? kn.muted : kn.text, maxLines: 1)
                .padding(.horizontal, (bare ? 0 : 12) * u).frame(minWidth: 44 * u, minHeight: 44 * u)
                .background {
                    if !bare {
                        let r = RoundedRectangle(cornerRadius: 8 * u, style: .circular)
                        if waits { r.fill(kn.fill) } else {
                            r.fill(kn.line).overlay { UnevenRoundedRectangle(cornerRadii: .init(topLeading: 8 * u, bottomLeading: 8 * u, bottomTrailing: 8 * u, topTrailing: 8 * u), style: .circular).fill(kn.surface).padding(.bottom, 3 * u) }
                                .overlay { r.strokeBorder(s.hover ? kn.accent : kn.lineStrong, lineWidth: s.hover ? 1.5 : 1) }
                        }
                    }
                }
        }
        .fixedSize()
    }
}
