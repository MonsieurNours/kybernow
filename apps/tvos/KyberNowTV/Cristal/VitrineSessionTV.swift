#if DEBUG
// La vitrine de la session sur l'Apple TV : la barre du bas et ses panneaux,
// les avis, les questions, avec les valeurs des maquettes
// (docs/refonte-0.90/cristal/session.js). Debug seulement, jamais livrée.

import KyberKit
import SwiftUI

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.session(key, values) }

/// Un écran de session, sans session : ce que `TVSessionBoard` montrerait.
struct TVVitrineSession {
    var picture: CGImage?
    var tint = KN.Tint.spectre
    var facts: SessionBarFacts?
    var giveBack: String?
    /// « Mettre en veille » d'une console.
    var sleep: String?
    var part: TVBarPart?
    var panel: AnyView?
    /// La commande de la barre qui a le focus ; dans un panneau, `wanted` le prend vraiment.
    var focus = TVBarPart.resume.focusID
    var wanted: String?
    var atEnd = false
    var notice: NoticeFacts?
    var signals: SignalFacts?
    var cut: Bool?
    var dialog: AnyView?

    typealias V = VitrineSessions

    @MainActor static func scene(_ full: String, _ d: VitrineData) -> TVVitrineSession? {
        guard full.hasPrefix("session.tele.") else { return nil }
        var id = String(full.dropFirst("session.tele.".count))
        let name = d.name("main"), size = "3840 × 2160", high: CGFloat = 1080 - 292
        var s = TVVitrineSession(picture: d.picture("main"))
        if id.hasSuffix(".travail") { s.picture = d.picture("montage"); s.tint = .glacier }
        if id.hasSuffix(".bas") { s.atEnd = true; id.removeLast(4) }
        func ms(_ a: String) -> String { t("common.ms", ["n": a.replacingOccurrences(of: ",", with: String(Ecran.comma))]) }
        let slow = ["pan.partage.invite": "10,9", "pan.partage.demande": "11,0", "pan.partage.arrete": "10,9", "etat.invites.fin": "10,9", "pan.image.perso": "10,7", "pan.image.pyrowave": "8,6", "etat.directe.ouvert": "13,0", "etat.relais.ouvert": "18,8", "etat.faible.ouvert": "29,9"]
        let latency = slow[id] ?? (id.hasPrefix("etat.") ? "10,7" : "10,8")
        let rate = t("common.mbitS", ["n": "60"]), fps = t("common.fps", ["n": "60"])
        func bar(_ of: SessionBarFacts) -> SessionBarFacts {
            var f = of
            f.latency = ms(latency)
            f.sound = t("channels.51")
            f.controls = f.controls == nil ? nil : t("manettes.controllers", ["n": "2"])
            return f
        }
        func open(_ f: SessionBarFacts? = nil) { s.facts = f ?? s.facts ?? bar(V.bar(name)) }
        func panel(_ part: TVBarPart, _ wanted: String?, _ v: some View) { open(); (s.part, s.panel, s.focus, s.wanted) = (part, AnyView(v), "", wanted) }
        func notice(_ icon: KN.Icon?, _ text: String, title: String? = nil, warns: Bool = false, _ actions: [NoticeAction] = []) {
            s.notice = NoticeFacts(id: "v", icon: icon, warns: warns, title: title, text: text, actions: actions)
        }
        func leave(_ f: LeaveFacts) { panel(.end, nil, LeavePanel(facts: f, close: {}) { _ in }) }
        func picture() -> PictureFacts { tuned(V.picture()) }
        func tuned(_ of: PictureFacts) -> PictureFacts {
            var f = of
            (f.received[0], f.received[1], f.received[f.received.count - 1]) = (size, fps, rate)
            f.bitrate.spoken = rate
            f.definition.options.removeAll { $0.id == 3 || $0.id == 1 }
            f.displays = nil
            return f
        }
        func visitor(_ guest: Bool) -> VisitorPictureFacts {
            var f = V.visitorPicture(guest: guest)
            (f.received[0], f.received[1], f.received[f.received.count - 1]) = (size, fps, rate)
            return f
        }
        func controls() -> ControlsFacts {
            var f = V.controls()
            (f.mouse, f.pen, f.immersive, f.menu, f.clipboard) = (nil, nil, nil, nil, nil)
            f.pads.append(.init(id: "2", name: LanguageChoice.effective == "fr" ? "Manette Xbox" : "Xbox controller", detail: "\(t("common.player", ["n": "2"])) · \(t("gamepadView.seenByGames")) : \(t("gamepadView.xbox"))"))
            f.switches = [.init(id: "remote", name: t("tvMouse.remoteAsMouse"), on: false), .init(id: "pad", name: t("tvMouse.controllerAsMouse"), help: t("tvMouse.leftStickPointerAClick"), on: false),
                          .init(id: "rumble", name: t("common.rumble"), on: true)]
            f.typing = true
            return f
        }
        func sharing(_ tab: SharingFacts.Tab = .share, _ change: (inout SharingFacts) -> Void = { _ in }) -> some View {
            var f = SharingFacts(name: name, tab: tab)
            change(&f)
            return SharingPanel(facts: f, maxHeight: high, close: {}) { _ in }
        }
        let tab = "\(t("group.share"))/\(t("sharePages.share"))"
        let rec = SignalFacts(recording: "02:14")
        switch id {
        case "image": break
        case "arrivee": s.notice = .arrival(t("arrival.backOrMenuAndShortcuts"))
        // « ouvert.clair » : un document blanc dessiné dans la maquette, sans image à reprendre.
        case "ouvert": open()
        case "ouvert.travail": open(bar(V.bar(d.name("montage"), desktop: true)))
        case "pan.ordi":
            var f = V.computer(d)
            f.displays = [.init(id: 1, name: f.displays[0].name, size: size), f.displays[1]]
            panel(.computer, "écran/1", ComputerPanel(facts: f, maxHeight: high, close: {}) { _ in })
        case "etat.ecran", "etat.ecran.attente":
            var f = AddDisplayFacts(computer: name, devices: [.init(id: "1", name: d.device("tablet"), icon: .tablet), .init(id: "2", name: d.device("phone"), icon: .phone), .init(id: "3", name: d.device("laptop"), icon: .laptop)])
            if id.hasSuffix("attente") { f.waiting = f.devices[0] }
            panel(.computer, TVAddDisplay.first(f), TVAddDisplay(facts: f, maxHeight: high, close: {}) { _ in })
        case "pan.stats": panel(.state, t("statistics.keepOnScreen"), FiguresPanel(facts: V.figures(rate: 60, size: size, display: 4.1, hz: 60), maxHeight: high, close: {}) { _ in })
        case "pan.image": panel(.picture, "profil/0", PicturePanel(facts: picture(), maxHeight: high, close: {}) { _ in })
        case "pan.image.perso", "pan.image.relance", "pan.image.pyrowave":
            var f = tuned(V.custom(id.hasSuffix("pyrowave") ? "pyrowave" : "h264"))
            if id.hasSuffix("relance") { f.restarting = true }
            panel(.picture, "profil/0", PicturePanel(facts: f, maxHeight: high, close: {}) { _ in })
            s.facts?.picture = t("profile.custom") + (id.hasSuffix("pyrowave") ? " · PyroWave" : " · H.264")
        case "pan.son":
            var f = V.sound()
            f.microphone = nil
            f.cameraPicker = t("camera.chooseAnIphoneOrIpad")
            panel(.sound, "\(t("common.sound"))/\(t("channels.auto"))", SoundPanel(facts: f, maxHeight: high, close: {}) { _ in })
        case "pan.commandes": panel(.controls, "touche/ctrlAltDel", ControlsPanel(facts: controls(), maxHeight: high, close: {}) { _ in })
        case "pan.partage": panel(.share, tab, sharing())
        case "pan.partage.code": panel(.share, tab, sharing { $0.code = "305 718"; $0.link = "https://share.kybernow.app/rejoindre#305718"; $0.speak = false }); s.facts?.share = "305 718"
        case "pan.partage.demande", "pan.partage.invite":
            let asks = id.hasSuffix("demande")
            panel(.share, tab, sharing {
                $0.code = "305 718"; $0.link = "https://share.kybernow.app/rejoindre#305718"; $0.speak = false
                if asks { $0.asks = [.init(id: "1", title: t("share.wantsToJoin", ["n": "Nadia"]), detail: t("share.iphoneOrIpadAwayFrom"))] }
                else { $0.guests = [.init(id: "1", name: "Nadia", role: t("role.spectator"), detail: t("share.iphoneOrIpadAwayFromHome"), pads: false, keyboard: false)] }
            })
            s.facts?.share = t(asks ? "count.n1Request" : "count.n1Guest")
            s.facts?.shareCalls = asks
        case "pan.partage.arrete": panel(.share, tab, sharing()); notice(.sessionPartage, t("share.sharingStopped"))
        case "pan.preter": panel(.share, tab, sharing(.lend))
        case "pan.preter.code": panel(.share, tab, sharing(.lend) { $0.lendCode = "864 207"; $0.lendLink = "https://share.kybernow.app/pret#864207" })
        case "pan.enreg": panel(.share, tab, sharing(.record))
        case "pan.enreg.lance": panel(.share, tab, sharing(.record) { $0.recording = "00:00" }); s.facts?.recording = "00:00"; notice(.rec, t("recording.recordingStartedOnTheComputer"))
        case "pan.enreg.fini": panel(.share, tab, sharing(.record)); notice(.ok, t("recording.recordingSavedFindItIn"))
        case "pan.enreg.non": panel(.share, tab, sharing(.record)); s.facts?.picture = t("profile.custom") + " · PyroWave"; notice(.rec, t("recording.pyrowaveAndAv1CantBe"), warns: true)
        case "etat.faible.ouvert": var f = bar(V.weakBar(name)); open(f)
        case "etat.relais.ouvert": var f = bar(V.bar(name)); f.place = t("common.viaTheRelay"); open(f)
        case "etat.directe.ouvert": open()
        case "etat.enregistrement.ouvert": var f = bar(V.bar(name)); f.recording = "02:14"; open(f)
        case "etat.invite.ouvert", "etat.invite.image":
            open(bar(V.guest(name)))
            if id.hasSuffix("image") { panel(.picture, "qualité/0", VisitorPicturePanel(facts: visitor(true), maxHeight: high, close: {}) { _ in }) }
        case "etat.ami.ouvert", "etat.ami.image", "etat.ami.fin":
            open(bar(V.friend(name)))
            s.giveBack = t("leave.giveBackTheComputer")
            if id.hasSuffix("image") { panel(.picture, t("common.hdr"), VisitorPicturePanel(facts: visitor(false), maxHeight: high, close: {}) { _ in }) }
            if id.hasSuffix("fin") {
                leave(LeaveFacts(title: t("leave.giveTheComputerBackTo", ["n": "Sam"]), lines: [t("leave.disconnectingClosesTheSessionYou") + " " + t("leave.givingItBackEndsThe")], first: (t("leave.giveBackTheComputer"), .lend), leave: t("common.disconnect")))
            }
        case "etat.enregistrement.fin":
            var f = bar(V.bar(name)); f.recording = "02:14"; open(f)
            leave(LeaveFacts(title: t("leave.disconnectFrom", ["n": name]), lines: [t("recording.recording") + " `02:14`. " + t("leave.recordingStopsAndTheFile")], first: (t("leave.stay"), nil), leave: t("common.disconnect")))
        case "etat.invites.fin":
            open(); s.facts?.share = t("count.n1Guest")
            leave(LeaveFacts(title: t("leave.disconnectFrom", ["n": name]), lines: [t("leave.sharingStops", ["n": t("count.n1Guest")])], first: (t("leave.stay"), nil), leave: t("common.disconnect")))
        case "etat.enregistrement": s.signals = rec
        case "etat.invite": s.signals = rec; notice(.oeil, t("recording.isRecordingTheSession", ["n": "Camille"]))
        case "etat.invite.peut": s.signals = rec; notice(.pad, t("guest.youCanPlayWithA"))
        case "etat.faible":
            notice(.sessionStats, t("weakNetwork.theBitrateWentFromTo", ["n": "60", "m": "24"]), title: t("weakNetwork.theNetworkIsSlowingDown"), warns: true,
                   [NoticeAction("why", t("weakNetwork.seeWhy")) {}, NoticeAction("light", t("weakNetwork.lightenThePicture"), primary: true) {}])
        case "etat.faible.allege": s.cut = false; notice(.ok, t("weakNetwork.pictureAt19201080And"))
        case "etat.directe.passe": notice(.vite, t("path.directConnectionThePictureArrives", ["n": "6"]))
        case "etat.relais": notice(.globe, t("relayNotice.awayFromHomeThePicture"))
        case "etat.reprise.ok": notice(.ok, t("connectionLost.youreBackAfterAS", ["n": "6"]))
        case "etat.manette", "etat.manette.ds", "etat.manette.xbox":
            let view: PadView = id.hasSuffix("ds") ? .dualsense : id.hasSuffix("xbox") ? .xbox : .auto, fr = LanguageChoice.effective == "fr"
            var f = controls()
            f.pads[0].detail = "\(t("common.player", ["n": "1"])) · \(t("gamepadView.seenByGames"))\(fr ? "\u{A0}: " : ": ")\(t("gamepadView.\(view.rawValue)"))"
            f.pads[0].seen = .init(options: PadView.choices.map { .init(id: $0.rawValue, title: t("gamepadView.\($0.rawValue)")) }, selection: view.rawValue, help: t("gamepadViewHelp." + (view == .auto ? "theDualsenseForGamesThat" : view == .dualsense ? "gamesShowTheDualsenseButtons" : "forGamesThatOnlyKnow")) + " " + t("gamepadView.theControllerReconnectsForA"))
            f.pads[0].features = ["gyroscope", "touchpad", "adaptiveTriggers", "hdRumble", "rumble"].map {
                let lost = view == .xbox && $0 != "rumble"
                return (t("gamepadFeatures.\($0)"), lost ? t("gamepadFeatures.notAsXbox") : $0 == "hdRumble" ? t("gamepadFeatures.overUsb") : nil, !lost)
            }
            panel(.controls, "touche/ctrlAltDel", ControlsPanel(facts: f, maxHeight: high, close: {}, act: { _ in }, openPad: "1"))
            if view != .auto { notice(.pad, t("gamepadView.theControllerReconnectsForA")) }
        case "etat.hdr": notice(.displays, t("refus.theComputerCouldntSwitchTo"), warns: true)
        case "etat.pads": notice(.pad, t("controllers.controllersUnavailableOnThisComputer"), warns: true)
        case "raccourcis":
            let k = { (l: String, w: String) in ShortcutBoardFacts.Row(keys: t("shortcuts." + l), action: t("shortcuts." + w)) }
            s.dialog = AnyView(ShortcutBoard(facts: ShortcutBoardFacts(title: t("common.shortcuts"), close: t("raccourcis.closeShortcuts"), groups: [
                .init(title: t("shortcuts.controller"), rows: [k("l1R1StartSelect", "openOrCloseTheMenu"), k("dPadAB", "inTheBarOrMenu")]),
                .init(title: t("shortcuts.controllerAsMouse"), rows: [k("leftStick", "pointer"), k("rightStick", "scrollWheel"), k("aXB", "clickRightClickMiddleClick"), k("l1R1", "previousNextWindow")]),
                .init(title: t("shortcuts.remote"), rows: [k("back", "menu"), k("arrowsOkPlay", "arrowKeysReturnSpace")]),
            ]), size: CGSize(width: 1920, height: 1080)) {})
        case "etat.reprise", "etat.reprise.cours":
            s.cut = true
            s.dialog = AnyView(SessionDialog(title: t("connectionLost.theConnectionDropped"), text: t("connectionLost.yourComputerKeepsRunningThe"),
                                             status: id.hasSuffix("cours") ? t("connectionLost.reconnecting") : t("connectionLost.nextTryInS", ["n": "3"]),
                                             actions: [NoticeAction("end", t("common.disconnect")) {}, NoticeAction("again", t("connectionLost.tryAgain"), primary: true) {}]))
        case "etat.absent", "etat.absentInv", "etat.absentRec":
            let rec = id.hasSuffix("Rec"), inv = id.hasSuffix("Inv"), d = ["duree": "30 min"]
            if rec { s.signals = SignalFacts(recording: "45:10") }
            s.dialog = AnyView(SessionDialog(title: t("stillThere.areYouStillThere"), text: t(rec ? "stillThere.nothingHasMovedForThe" : inv ? "stillThere.nothingHasMovedForWithNo" : "stillThere.nothingHasMovedForWith", d),
                                             extra: AnyView(IdleCount(ends: rec ? nil : Date().addingTimeInterval(73.98), recording: { _ in "45:10" })), keys: false,
                                             actions: [NoticeAction("end", t(rec ? "stillThere.stopRecording" : inv ? "leave.leave" : "common.disconnect")) {}, NoticeAction("stay", t("stillThere.stay"), primary: true) {}]))
        default: return nil
        }
        return s
    }
}

/// La même mise en place que `TVSessionBoard`.
extension TVVitrineSession {
    /// Une partie sur une console : ses vrais panneaux, sur des mesures posées là.
    @MainActor static func console(_ what: String, _ c: PlayStationConsole, _ store: PlayStationStore, _ picture: CGImage?) -> TVVitrineSession? {
        let p = PlayStationSession(console: c, address: c.address, registered: "{}", settings: PlayStation.defaultSettings, layout: "{}", fullScreen: true, onFullScreen: { _ in }) { _, _ in }
        p.demoFacts(.init(width: 1920, height: 1080, hevc: true, hdr: true, targetKbps: 15_000, fps: 59, mbps: 12.4, lost: 0, recovered: 0), rates: (0 ..< 31).map { $0 == 30 ? 11 : 12 + sin(Double($0) * 0.7) }, lost: 2, repaired: 14)
        var s = TVVitrineSession(picture: picture, tint: .rubis)
        let high: CGFloat = 1080 - 292
        func open(_ part: TVBarPart? = nil, _ wanted: String? = nil, _ v: (some View)?) {
            (s.facts, s.sleep, s.part, s.panel) = (p.barFacts(custom: false), t("playstation.restMode"), part, v.map { AnyView($0) })
            if part != nil { (s.focus, s.wanted) = ("", wanted) }
        }
        switch what {
        case "partie", "partieC", "commandes": if what != "partie" { open(.controls, gm("settings.rumble") + " −", ConsoleControls(session: p, store: store, maxHeight: high) {}) }
        case "telepartie": s.notice = .arrival(t("arrival.backOrMenuAndShortcuts"), combo: "L1 + R1 + Options + Create")
        case "partieM": s.dialog = AnyView(TVConsoleWall())
        case "partieF": (s.cut, s.dialog) = (true, AnyView(TVConsoleStopped.dialog(PSText.end(.inUse) ?? "", close: {}, again: {})))
        case "ouvert": open(nil, nil, EmptyView?.none)
        case "image": open(.picture, t("common.upscaleThePictureToThe"), ConsolePicture(session: p, store: store, maxHeight: high) {})
        case "son": open(.sound, t("common.muteHere"), TVConsoleSound(session: p, maxHeight: high) {})
        case "stats": open(.state, t("statistics.keepOnScreen"), ConsoleFigures(session: p, maxHeight: high) {})
        default: return nil
        }
        return s
    }
}

struct TVVitrineBoard: View {
    let s: TVVitrineSession
    @State private var frames: [TVBarPart: CGRect] = [:]
    @FocusState private var focus: String?
    private let page = TVFocus()

    var body: some View {
        page.shown = s.focus
        return ZStack(alignment: .topLeading) {
            KN.color(0x05070A)
            if let p = s.picture { Image(decorative: p, scale: 1).resizable().interpolation(.high).aspectRatio(contentMode: .fill).frame(width: 1920, height: 1080).clipped() }
            if let signals = s.signals, s.facts == nil { SessionSignals(facts: signals).padding(44) }
            if s.cut == false { SessionCut(split: false, still: true) }
            if let f = s.facts {
                VStack(spacing: 19.1) {
                    TVSessionBar(facts: f, computerOpens: s.sleep == nil, sleep: s.sleep, giveBack: s.giveBack, open: s.part, focus: $focus) { _ in }
                    TVBarHelp(deep: s.part != nil, combo: s.sleep == nil ? SessionController.combo : "L1 + R1 + Options + Create")
                }
                .frame(width: 1920, height: 1080 - 26, alignment: .bottom)
                .environment(\.knUnit, 1)
                .environment(\.tvFocus, page)
                .disabled(s.panel != nil)
            }
            if let v = s.panel, let part = s.part, let from = frames[part] {
                TVPanelPlace(from: from, right: part == .picture) { v.environment(\.knWanted, s.wanted).environment(\.panelBare, true).modifier(TVPanelGlass()) }.frame(width: 1920, height: TVPanelPlace.floor(1))
            }
            if let n = s.notice {
                SessionNotice(facts: n, warn: KNPalette(dark: true, tint: .spectre).warn, room: 1920).disabled(true).padding(.top, 44).frame(width: 1920, height: 1080, alignment: .top)
            }
            if s.cut == true { SessionCut(split: true, still: true) }
            if let dialog = s.dialog { dialog.frame(width: 1920, height: 1080) }
        }
        .frame(width: 1920, height: 1080, alignment: .topLeading)
        .coordinateSpace(.named(SessionBoardSpace.name))
        .onPreferenceChange(TVBarFrames.self) { new in if !new.isEmpty { frames = new } }
        .environment(\.panelAtEnd, s.atEnd)
        .environment(\.panelStill, !s.atEnd)
        .environment(\.kn, KNPalette(dark: true, tint: s.tint))
        .environment(\.knUnit, 26 / 15)
        .environment(\.sessionSizes, .tele(1))
        .environment(\.colorScheme, .dark)
    }
}
#endif
