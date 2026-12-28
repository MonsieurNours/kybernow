#if DEBUG
// La vitrine des sessions : les vues de l'app, avec les valeurs des maquettes
// (docs/refonte-0.90/cristal/session.js). Debug seulement, jamais livrée.

import KyberKit
import SwiftUI

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.session(key, values) }
private func r(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.settings(key, values) }

@MainActor
enum VitrineSessions {
    private static var french: Bool { LanguageChoice.effective == "fr" }

    static func scene(_ id: String, _ d: VitrineData) -> VitrineScene? {
        var s = VitrineSession(picture: d.picture("main"))
        let name = d.name("main")
        if id == "link.session" {
            s.notice = AnyView(SessionNotice(text: t("arrival.theMenuIsAtThe")))
            return VitrineScene(view: AnyView(s))
        }
        let work = id.hasSuffix(".travail")
        if work { s.picture = d.picture("montage"); s.tint = .glacier }
        s.facts = bar(work ? d.name("montage") : name, desktop: work)
        func panel(_ part: SessionBarPart, _ view: some View) { s.open = part; s.panel = AnyView(view) }
        let end = id.hasSuffix(".bas")
        if let state = moment(id, name, d) { return VitrineScene(view: AnyView(state)) }
        switch id.replacingOccurrences(of: ".bas", with: "") {
        case "session.bureau.ouvert", "session.bureau.ouvert.travail": break
        case "session.bureau.pan.ordi": panel(.computer, ComputerPanel(facts: computer(d), close: {}) { _ in })
        case "session.bureau.pan.stats": panel(.state, FiguresPanel(facts: figures(), close: {}) { _ in })
        case "session.bureau.pan.image": panel(.picture, PicturePanel(facts: picture(), close: {}) { _ in })
        case "session.bureau.pan.son": panel(.sound, SoundPanel(facts: sound(), close: {}) { _ in })
        case "session.bureau.pan.commandes": panel(.controls, ControlsPanel(facts: controls(), close: {}) { _ in })
        case "session.bureau.pan.partage": panel(.share, SharingPanel(facts: SharingFacts(name: name), close: {}) { _ in })
        case "session.bureau.pan.partage.code", "session.bureau.pan.partage.invite":
            var f = SharingFacts(name: name)
            f.code = "305 718"; f.link = "https://share.kybernow.app/rejoindre#305718"; f.speak = false
            if id.hasSuffix("invite") {
                f.guests = [.init(id: "1", name: "Nadia", role: t("role.spectator"), detail: t("share.iphoneOrIpadAwayFromHome"), pads: false, keyboard: false)]
                s.facts?.share = t("count.n1Guest")
            } else { s.facts?.share = "305 718" }
            panel(.share, SharingPanel(facts: f, close: {}) { _ in })
        case "session.bureau.pan.preter": panel(.share, SharingPanel(facts: SharingFacts(name: name, tab: .lend), close: {}) { _ in })
        case "session.bureau.pan.enreg": panel(.share, SharingPanel(facts: SharingFacts(name: name, tab: .record), close: {}) { _ in })
        case "session.bureau.pan.enreg.lance":
            s.foot = AnyView(SessionNotice(icon: .rec, text: t("recording.recordingStartedOnTheComputer")))
            var f = SharingFacts(name: name, tab: .record); f.recording = "00:00"; s.facts?.recording = "00:00"
            panel(.share, SharingPanel(facts: f, close: {}) { _ in })
        default: return nil
        }
        s.atEnd = end
        return VitrineScene(view: AnyView(s))
    }

    /// Les états qui ne tiennent pas à un panneau : avis, témoins, coupure, raccourcis.
    private static func moment(_ id: String, _ name: String, _ d: VitrineData) -> VitrineSession? {
        var s = VitrineSession(picture: d.picture("main"))
        let kn = KNPalette(dark: true, tint: .spectre)
        func notice(_ icon: KN.Icon?, _ text: String, title: String? = nil, warns: Bool = false, _ actions: [NoticeAction] = []) {
            s.notice = AnyView(SessionNotice(icon: icon, tint: warns ? kn.warn : nil, title: title, text: text, actions: actions))
        }
        let open = { s.facts = bar(name); s.noticeTop = 72 }
        let camille = "Camille"
        switch id {
        case "session.bureau.image": break
        case "session.bureau.arrivee": notice(nil, t("arrival.theMenuIsAtThe"))
        case "session.bureau.raccourcis.manette": s.notice = AnyView(SessionNotice(icon: .pad, combo: "L1 + R1 + Start + Select", text: french ? "\u{A0}: barre et raccourcis" : ": bar and shortcuts"))
        case "session.bureau.micro": open(); s.facts?.microphone?.on = true; notice(.micro, t("micro.microphoneSentTo", ["n": name]))
        case "session.bureau.etat.enregistrement": s.signals = SignalFacts(recording: "02:14")
        case "session.bureau.etat.invite": s.signals = SignalFacts(recording: "02:14"); notice(.oeil, t("recording.isRecordingTheSession", ["n": camille]))
        case "session.bureau.etat.faible":
            notice(.sessionStats, t("weakNetwork.theBitrateWentFromTo", ["n": "55", "m": "24"]), title: t("weakNetwork.theNetworkIsSlowingDown"), warns: true,
                   [NoticeAction("why", t("weakNetwork.seeWhy")) {}, NoticeAction("light", t("weakNetwork.lightenThePicture"), primary: true) {}])
        case "session.bureau.etat.reprise.ok": notice(.ok, t("connectionLost.youreBackAfterAS", ["n": "6"]))
        case "session.bureau.etat.faible.allege": s.cut = false; notice(.ok, t("weakNetwork.pictureAt19201080And"))
        case "session.bureau.etat.demande":
            notice(.sessionPartage, t("share.iphoneOrIpadAwayFrom"), title: t("share.wantsToJoin", ["n": "Nadia"]), [NoticeAction("no", t("common.decline")) {}, NoticeAction("yes", t("common.accept"), primary: true) {}])
        case "session.bureau.etat.reprise", "session.bureau.etat.reprise.cours":
            s.cut = true
            s.dialog = AnyView(SessionDialog(title: t("connectionLost.theConnectionDropped"), text: t("connectionLost.yourComputerKeepsRunningThe"),
                                             status: id.hasSuffix("cours") ? t("connectionLost.reconnecting") : t("connectionLost.nextTryInS", ["n": "3"]),
                                             actions: [NoticeAction("end", t("common.disconnect")) {}, NoticeAction("again", t("connectionLost.tryAgain"), primary: true) {}]))
        case "session.bureau.etat.autre":
            s.cut = true
            s.dialog = AnyView(SessionDialog(title: t("openElsewhere.theSessionOnHasEnded", ["n": name]), text: t("openElsewhere.anotherDeviceTookOverOr"),
                                             actions: [NoticeAction("home", t("openElsewhere.backToHome")) {}, NoticeAction("back", t("openElsewhere.takeBackControl"), primary: true) {}]))
        case "session.bureau.raccourcis":
            let p = t("shortcuts.ctrlAltShift"), k = { (l: String, w: String) in ShortcutBoardFacts.Row(keys: p + l, action: t("shortcuts." + w)) }
            s.dialog = AnyView(ShortcutBoard(facts: ShortcutBoardFacts(title: t("common.shortcuts"), close: t("raccourcis.closeShortcuts"), groups: [
                .init(title: t("shortcuts.keyboard"), note: t("shortcuts.theseKeysStayWithThe"), rows: [
                    k("/", "allShortcuts"), k("B", "openOrCloseTheBar"), k("C", "cameraOnOrOff"), k("D", "disconnect"), k("F", "fullScreen"), k("M", "gameOrDesktopMouse"),
                    k("O", "displaysAndOtherComputers"), k("P", "penPressureOrMouse"), k("R", "recordOrStop"), k("S", "statistics"), k("V", "microphoneOnOrOff")]),
                .init(title: t("shortcuts.immersiveMode"), note: t("shortcuts.inFullScreenTheWhole"), rows: [
                    .init(keys: t("shortcuts.altTabCtrlEsc"), action: t("shortcuts.goToTheComputer")), .init(keys: t("shortcuts.ctrlAltDel"), action: t("shortcuts.staysOnThisPcFor"))]),
                .init(title: t("shortcuts.controller"), rows: [.init(keys: t("shortcuts.l1R1StartSelect"), action: t("shortcuts.openOrCloseTheBar")), .init(keys: t("shortcuts.dPadAB"), action: t("shortcuts.inTheBarOrMenu"))]),
            ])) {})
        default: return nil
        }
        return s
    }

    static func bar(_ name: String, desktop: Bool = false) -> SessionBarFacts {
        .init(name: name, place: t("common.directConnection"), state: t("state.smooth"), latency: t("common.ms", ["n": "9\(Ecran.comma)0"]),
              picture: t(desktop ? "profile.desktop" : "profile.game") + " · HEVC", sound: t("channels.stereo"), controls: t("mouse.auto"), share: t("sharePages.withACode"),
              microphone: .init(on: false, help: t("micro.microphoneOff")), camera: .init(on: false, help: t("camera.turnOnCamera")),
              fullScreen: t("common.fullScreen"), end: t("common.disconnect"))
    }

    static func picture() -> PictureFacts {
        PictureFacts(profile: 0, name: "", received: ["2560 × 1440", t("common.fps", ["n": "120"]), "HEVC", "HDR", t("common.mbitS", ["n": "55"])],
                     bitrate: .init(auto: true, help: r("debit.choisi", ["p": t("profile.game")]), value: 0.521, spoken: t("common.mbitS", ["n": "55"])),
                     adaptive: .init(on: true, help: r("setting.adaptatif.help")), upscale: .init(on: true, help: t("upscaling.thePictureAlreadyMatchesThis")),
                     sharpness: (0.4, t("common.pct", ["n": "40"])),
                     format: .init(options: [.init(id: "auto", title: t("format.auto")), .init(id: "hevc", title: "HEVC"), .init(id: "h264", title: "H.264"),
                                             .init(id: "av1", title: "AV1", refused: r("formats.av1Non")), .init(id: "pyrowave", title: "PyroWave")], selection: "auto", help: r("formats.autoT.0")),
                     colours: .init(options: (0..<3).map { .init(id: $0, title: r("value.couleurs.\($0)")) }, selection: 2, help: r("couleursT.2")),
                     definition: .init(options: [0, 3, 1, 2].map { .init(id: $0, title: r("value.def.\($0)")) }, selection: 0),
                     refresh: .init(options: (0..<3).map { .init(id: $0, title: r("value.hz.\($0)")) }, selection: 0),
                     displays: .init(options: (0..<3).map { .init(id: $0, title: r("value.vus.\($0)")) }, selection: 0))
    }

    static func sound() -> SoundFacts {
        SoundFacts(channels: .init(options: ["auto", "stereo", "51", "71", "onTheComputer"].enumerated().map { .init(id: $0, title: t("channels.\($1)")) }, selection: 0),
                   muted: false, microphone: .init(on: false, help: t("micro.sendsThisDevicesMicrophoneTo")), camera: .init(on: false, help: t("camera.offAtTheStartOf")))
    }

    static let keys = [("ctrlAltDel", "lockSwitchUser"), ("alone", "startMenu"), ("altTab", "switchApps"), ("printScreen", "screenshot"), ("d", "desktop"),
                       ("l", "lock"), ("altF4", "closeTheWindow"), ("esc", "cancel"), ("ctrlShiftEsc", "taskManager"), ("f11", "fullScreen")]

    static func controls() -> ControlsFacts {
        ControlsFacts(keys: keys.map { .init(id: $0.0, name: t("keys.\($0.0)"), does: t("keys.\($0.1)")) },
                      mouse: .init(options: ["auto", "desktop", "game"].enumerated().map { .init(id: $0, title: t("mouseChoice.\($1)")) }, selection: 0),
                      pen: .init(options: [.init(id: 0, title: t("statistics.pressure")), .init(id: 1, title: t("common.mouse"))], selection: 0),
                      immersive: .init(options: ["inFullScreen", "always", "never"].enumerated().map { .init(id: $0, title: t("immersive.\($1)")) }, selection: 0, help: t("immersif.altTabTheKeyAnd")),
                      menu: 0, clipboard: true,
                      pads: [.init(id: "1", name: french ? "DualSense de Camille" : "Camille’s DualSense",
                                   detail: "\(t("common.player", ["n": "1"])) · \(t("gamepadView.seenByGames"))\(french ? "\u{A0}: " : ": ")\(t("gamepadView.auto"))")])
    }

    static func computer(_ d: VitrineData) -> ComputerFacts {
        ComputerFacts(name: d.name("main"), displays: [.init(id: 1, name: t("displays.display", ["n": "1"]), size: "2560 × 1440"), .init(id: 2, name: t("displays.display", ["n": "2"]), size: "1920 × 1080")], shown: 1,
                      others: [.init(id: UUID(), name: d.name("studio"), state: t("displays.online"), tint: .spectre, alive: true, action: t("displays.open")),
                               .init(id: UUID(), name: d.name("montage"), state: t("displays.online"), tint: .glacier, alive: true, action: t("displays.open")),
                               .init(id: UUID(), name: d.name("attic"), state: t("displays.offline"), tint: .spectre, alive: false, action: t("displays.wake"))])
    }

    /// Les mesures des maquettes : le même hasard (`al`), tiré dans le même ordre.
    private struct Dice {
        var g = 7
        mutating func roll() -> Double { g = g * 16807 % 2147483647; return Double(g) / 2147483647 }
        mutating func chain() -> [Double] { [0.9, 2.4, 0.5, 1.2, 1.5, 2.3].map { $0 * (0.92 + roll() * 0.16) } }
    }

    static func figures() -> FigureFacts {
        var dice = Dice(); _ = dice.chain()
        var latency = (0..<31).map { _ in dice.chain().reduce(0, +) }
        let rate = (0..<31).map { _ in 55 * (0.82 + dice.roll() * 0.15) }
        let now = dice.chain()
        latency[30] = now.reduce(0, +)
        let n = { (v: Double) in FiguresPanel.number(v) }
        let places: [FigureFacts.Place] = [.computer, .computer, .computer, .network, .here, .here]
        return FigureFacts(latency: latency[30], frame: 1000 / 120,
                           steps: ["capture", "encoding", "sending", "network", "decoding", "display"].enumerated().map { .init(place: places[$0], name: t("step.\($1)"), ms: now[$0]) },
                           curves: [.init(name: t("statistics.latency"), values: latency, guide: 1000 / 120, guideName: t("statistics.n1Frame")) { t("common.ms", ["n": n($0)]) },
                                    .init(name: t("statistics.bitrate"), values: rate, guide: 55, guideName: t("statistics.targetBitrate")) { t("common.mbitS", ["n": "\(Int($0.rounded()))"]) }],
                           rows: [(t("statistics.targetBitrate"), t("statistics.mbitSAuto", ["n": "55"])), (t("statistics.connection"), t("common.direct")),
                                  (t("statistics.network"), t("statistics.roundTripMs", ["n": "2\(Ecran.comma)1"])),
                                  (t("group.picture"), ["2560 × 1440", t("common.fps", ["n": "120"]), "HEVC", "HDR"].joined(separator: " · ")),
                                  (t("group.sound"), french ? "tampon 20 ms · sortie 12 ms" : "buffer 20 ms · output 12 ms"),
                                  (t("statistics.lostFrames"), "0"), (t("statistics.lostPackets"), "0"), (t("statistics.keyframes"), "0")], pinned: false)
    }
}

/// Une session ouverte : l'image de l'ordinateur, la barre, un panneau, un avis.
struct VitrineSession: View {
    var picture: CGImage?
    var tint: KN.Tint = .spectre
    var facts: SessionBarFacts?
    var open: SessionBarPart?
    var panel: AnyView?
    var notice: AnyView?
    var foot: AnyView?
    var noticeTop: CGFloat = 14
    var signals: SignalFacts?
    /// L'image assombrie ; vrai : fendue.
    var cut: Bool?
    var dialog: AnyView?
    var atEnd = false
    @State private var frames: [SessionBarPart: CGRect] = [:]

    var body: some View {
        ZStack(alignment: .top) {
            if let picture { Image(decorative: picture, scale: 2).resizable().aspectRatio(contentMode: .fill).frame(width: 1280, height: 800).clipped() }
            if let signals { SessionSignals(facts: signals).padding(14).frame(maxWidth: .infinity, alignment: .leading) }
            if let cut { SessionCut(split: cut, still: true) }
            if let dialog { dialog.frame(maxHeight: .infinity) }
            if let facts { SessionBarView(facts: facts, slot: { _, label in label }, open: open) }
            if let panel, let open, let from = frames[open] { SessionPanelPlace(from: from, bar: (frames[.end]?.maxX ?? 0) + 3 - (frames[.computer]?.minX ?? 0)) { panel } }
            if let notice { notice.padding(.top, noticeTop) }
            if let foot { foot.padding(.bottom, 16).frame(maxHeight: .infinity, alignment: .bottom) }
        }
        .coordinateSpace(.named(SessionBoardSpace.name))
        .onPreferenceChange(SessionPartFrames.self) { frames = $0 }
        .environment(\.panelAtEnd, atEnd)
        .environment(\.kn, KNPalette(dark: true, tint: tint))
        .environment(\.colorScheme, .dark)
    }
}
#endif
