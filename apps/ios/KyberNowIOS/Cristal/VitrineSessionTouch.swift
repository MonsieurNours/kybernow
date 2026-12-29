#if DEBUG
// La vitrine des sessions au doigt : la poignée, le tiroir et ses panneaux, les
// avis, avec les valeurs des maquettes (docs/refonte-0.90/cristal/session.js).
// Debug seulement, jamais livrée.

import KyberKit
import SwiftUI

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.session(key, values) }

/// Un écran de session, sans session : ce que `TouchBoard` montrerait.
struct TouchVitrineSession {
    enum Over { case root, panel(AnyView) }
    var picture: CGImage?
    var tint = KN.Tint.spectre
    var facts: DrawerFacts?
    var over: Over?
    var atEnd = false
    var handle = true
    var keyboard = false
    var pad: ScreenPadLayout?
    var notice: AnyView?
    var foot: AnyView?
    var signals: SignalFacts?
    var cut: Bool?
    var dialog: AnyView?

    typealias V = VitrineSessions

    @MainActor static func scene(_ full: String, _ d: VitrineData) -> TouchVitrineSession? {
        guard let dot = full.dropFirst("session.".count).firstIndex(of: ".") else { return nil }
        let size = full.hasPrefix("session.tablette") ? "2360 × 1640" : "2622 × 1206", tablet = full.hasPrefix("session.tablette")
        var id = String(full[full.index(after: dot)...])
        let name = d.name("main"), fr = LanguageChoice.effective == "fr"
        var s = TouchVitrineSession(picture: d.picture("main"))
        if id.hasSuffix(".travail") { s.picture = d.picture("montage"); s.tint = .glacier }
        if id.hasSuffix(".bas") { s.atEnd = true; id.removeLast(4) }
        func ms(_ a: String) -> String { t("common.ms", ["n": a.replacingOccurrences(of: ",", with: String(Ecran.comma))]) }
        func bar(_ of: SessionBarFacts) -> DrawerFacts {
            var f = of
            f.latency = ms("10,5")
            f.controls = f.controls == nil ? nil : t("touch.touchpad")
            return DrawerFacts(bar: f, keyboard: f.controls == nil ? nil : false, pad: f.controls == nil ? nil : false)
        }
        func open(_ f: DrawerFacts? = nil) { s.facts = f ?? bar(V.bar(name)); s.over = .root }
        func panel(_ v: some View) { s.facts = s.facts ?? bar(V.bar(name)); s.over = .panel(AnyView(v)) }
        func notice(_ icon: KN.Icon?, _ text: String, title: String? = nil, warns: Bool = false, _ actions: [NoticeAction] = []) {
            s.notice = AnyView(SessionNotice(icon: icon, tint: warns ? KNPalette(dark: true, tint: .spectre).warn : nil, title: title, text: text, actions: actions, room: tablet ? 1180 : full.contains(".debout.") ? 390 : 844, wraps: full.contains(".debout.")))
        }
        func picture() -> PictureFacts {
            var f = V.picture()
            let rate = t("common.mbitS", ["n": tablet ? "57" : "49"])
            f.received[0] = size; f.received[4] = rate; f.bitrate.spoken = rate; f.bitrate.value = tablet ? 0.528 : 0.496
            f.definition.options.removeAll { $0.id == 3 }
            f.displays = nil
            return f
        }
        func controls() -> ControlsFacts {
            var f = V.controls()
            f.touch = .init(options: [.init(id: 0, title: t("touch.touchpad")), .init(id: 1, title: t("touch.directTouch"))], selection: 0)
            f.autoKeyboard = .init(on: true, help: t("kbAuto.itOpensWhenYouTap"))
            f.screenPad = .init(options: [.init(id: 0, title: t("onScreenPad.full")), .init(id: 1, title: t("onScreenPad.simple"))], selection: 0)
            f.haptics = true
            (f.mouse, f.immersive, f.menu, f.shortcuts) = (nil, nil, nil, false)
            return f
        }
        func sharing(_ tab: SharingFacts.Tab = .share, _ change: (inout SharingFacts) -> Void = { _ in }) -> some View {
            var f = SharingFacts(name: name, tab: tab)
            change(&f)
            return SharingPanel(facts: f, close: {}) { _ in }
        }
        switch id {
        case "image", "image.clair": break
        case "arrivee": notice(nil, t("arrival.pullTheMenuInFrom"))
        case "ouvert", "ouvert.clair": open()
        case "ouvert.travail": open(bar(V.bar(d.name("montage"), desktop: true)))
        case "clavier", "champ": s.keyboard = true
        case "manette": s.pad = .full
        case "manette.complete": s.pad = .simple
        case "micro":
            var f = bar(V.bar(name)); f.bar.microphone?.on = true
            open(f)
            notice(.micro, t("micro.microphoneSentTo", ["n": name]))
        case "pan.image": panel(PicturePanel(facts: picture(), close: {}) { _ in })
        case "pan.son": panel(SoundPanel(facts: V.sound(), close: {}) { _ in })
        case "pan.commandes": panel(ControlsPanel(facts: controls(), close: {}) { _ in })
        case "pan.ordi": panel(ComputerPanel(facts: V.computer(d), close: {}) { _ in })
        case "pan.stats": panel(FiguresPanel(facts: V.figures(), close: {}) { _ in })
        case "pan.partage": panel(sharing())
        case "pan.partage.code": panel(sharing { $0.code = "305 718"; $0.link = "https://share.kybernow.app/rejoindre#305718"; $0.speak = false })
        case "pan.preter": panel(sharing(.lend))
        case "pan.preter.code": panel(sharing(.lend) { $0.lendCode = "864 207"; $0.lendLink = "https://share.kybernow.app/pret#864207" })
        case "pan.enreg": panel(sharing(.record))
        case "etat.faible.ouvert": var f = bar(V.weakBar(name)); f.bar.latency = ms("28,0"); open(f)
        case "etat.relais.ouvert": var f = bar(V.bar(name)); f.bar.place = t("common.viaTheRelay"); f.bar.latency = ms("18,2"); open(f)
        case "etat.enregistrement.ouvert": var f = bar(V.bar(name)); f.bar.recording = "02:14"; f.bar.latency = ms("10,2"); open(f)
        case "etat.invite.ouvert": open(bar(V.guest(name)))
        case "etat.ami.ouvert": var f = bar(V.friend(name)); f.giveBack = t("leave.giveBackTheComputer"); open(f)
        case "etat.enregistrement": s.signals = SignalFacts(recording: "02:14")
        case "etat.invite": s.signals = SignalFacts(recording: "02:14"); notice(.oeil, t("recording.isRecordingTheSession", ["n": "Camille"]))
        case "etat.faible":
            notice(.sessionStats, t("weakNetwork.theBitrateWentFromTo", ["n": tablet ? "57" : "49", "m": "24"]), title: t("weakNetwork.theNetworkIsSlowingDown"), warns: true,
                   [NoticeAction("why", t("weakNetwork.seeWhy")) {}, NoticeAction("light", t("weakNetwork.lightenThePicture"), primary: true) {}])
        case "etat.reprise", "etat.reprise.cours":
            s.cut = true
            s.dialog = AnyView(SessionDialog(title: t("connectionLost.theConnectionDropped"), text: t("connectionLost.yourComputerKeepsRunningThe"),
                                             status: id.hasSuffix("cours") ? t("connectionLost.reconnecting") : t("connectionLost.nextTryInS", ["n": "3"]),
                                             actions: [NoticeAction("end", t("common.disconnect")) {}, NoticeAction("again", t("connectionLost.tryAgain"), primary: true) {}]))
        case "etat.absent", "etat.absentInv", "etat.absentRec":
            let rec = id.hasSuffix("Rec"), inv = id.hasSuffix("Inv"), d = ["duree": "30 min"]
            if rec { s.signals = SignalFacts(recording: "45:10") }
            s.dialog = AnyView(SessionDialog(title: t("stillThere.areYouStillThere"), text: t(rec ? "stillThere.nothingHasMovedForThe" : inv ? "stillThere.nothingHasMovedForWithNo" : "stillThere.nothingHasMovedForWith", d),
                                             extra: AnyView(IdleCount(ends: rec ? nil : Date().addingTimeInterval(73.6), recording: { _ in "45:10" })), keys: false,
                                             actions: [NoticeAction("end", t(rec ? "stillThere.stopRecording" : inv ? "leave.leave" : "common.disconnect")) {}, NoticeAction("stay", t("stillThere.stay"), primary: true) {}]))
        case "etat.autre":
            s.cut = true
            s.dialog = AnyView(SessionDialog(title: t("openElsewhere.theSessionOnHasEnded", ["n": name]), text: t("openElsewhere.anotherDeviceTookOverOr"),
                                             actions: [NoticeAction("home", t("openElsewhere.backToHome")) {}, NoticeAction("back", t("openElsewhere.takeBackControl"), primary: true) {}]))
        default: return nil
        }
        _ = fr
        return s
    }
}

/// La même mise en place que `TouchBoard`.
struct TouchVitrineBoard: View {
    let s: TouchVitrineSession
    let size: CGSize
    let insets: EdgeInsets
    private var form: DrawerForm { DrawerForm(size) }

    var body: some View {
        ZStack(alignment: .topLeading) {
            Color.black
            if let p = s.picture {
                // L'image de l'ordinateur : pleine largeur, à ses proportions.
                Image(decorative: p, scale: 1).resizable().interpolation(.high).aspectRatio(contentMode: form == .sheet ? .fit : .fill)
                    .frame(width: size.width, height: size.height).clipped()
            }
            if let pad = s.pad { ScreenPadOverlay(layout: pad, size: .medium, opacity: 0.6, haptics: .off) {} }
            if let signals = s.signals { SessionSignals(facts: signals).padding(.leading, 14).padding(.top, form == .sheet ? 54 : 14) }
            if s.handle, s.over == nil, s.dialog == nil {
                let high = s.keyboard || s.pad != nil
                SessionHandle(keyboard: s.keyboard, pad: s.pad != nil, open: {}, toggle: {})
                    .position(x: size.width - 22, y: high ? 62 : (form == .sheet ? 0.58 : 0.5) * size.height)
            }
            if let f = s.facts, let over = s.over { drawer(f, over) }
            if let cut = s.cut { SessionCut(split: cut, still: true) }
            if let dialog = s.dialog { dialog.padding(12).frame(width: size.width, height: size.height) }
            if let n = s.notice { n.padding(.top, form == .sheet ? 54 : 14).frame(width: size.width, alignment: .top) }
        }
        .frame(width: size.width, height: size.height)
        .environment(\.panelAtEnd, s.atEnd)
        .environment(\.kn, KNPalette(dark: true, tint: s.tint))
        .environment(\.knUnit, 16 / 15)
        .environment(\.sessionTouch, SessionTouch())
        .environment(\.colorScheme, .dark)
    }

    private func drawer(_ f: DrawerFacts, _ over: TouchVitrineSession.Over) -> some View {
        let high = form == .sheet ? 0.76 * size.height : form == .card ? size.height - 40 : size.height
        return Group {
            switch over {
            case .root: SessionDrawer(facts: f, form: form, fills: form == .side) { _ in }.frame(maxHeight: form == .side ? .infinity : nil, alignment: .top)
            case let .panel(v): v.environment(\.panelHeight, high - (form == .sheet ? 16 : 0))
            }
        }
        .environment(\.sessionTouch, SessionTouch(short: form == .side && size.height < 480))
        .padding(.bottom, form == .sheet ? 16 : 0)
        .frame(width: form == .sheet ? size.width : (form == .card ? 390 : 360) * 16 / 15)
        .frame(maxHeight: form == .side ? .infinity : high, alignment: .top)
        .fixedSize(horizontal: false, vertical: form != .side)
        .modifier(DrawerGlass())
        .frame(width: size.width, height: size.height, alignment: form == .sheet ? .bottom : form == .card ? .trailing : .topTrailing)
    }
}
#endif
