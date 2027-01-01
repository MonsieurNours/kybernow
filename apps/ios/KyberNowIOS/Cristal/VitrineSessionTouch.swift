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
    /// Les touches de l'app, sans le clavier d'iOS.
    var keys: AnyView?
    /// Un spectateur : la poignée n'a pas de clavier.
    var guest = false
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
        let narrow = full.contains(".debout."), room: CGFloat = tablet ? 1180 : narrow ? 390 : 844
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
            s.notice = AnyView(SessionNotice(icon: icon, tint: warns ? KNPalette(dark: true, tint: .spectre).warn : nil, title: title, text: text, actions: actions, room: room, wraps: narrow))
        }
        let rec = SignalFacts(recording: "02:14"), rate = t("common.mbitS", ["n": tablet ? "57" : "49"])
        func leave(_ f: LeaveFacts) { panel(LeavePanel(facts: f, close: {}) { _ in }) }
        func visitor(_ guest: Bool) -> VisitorPictureFacts {
            var f = V.visitorPicture(guest: guest)
            f.received[0] = size; f.received[f.received.count - 1] = rate
            return f
        }
        func picture() -> PictureFacts {
            var f = V.picture()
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
        case "image": break
        case "arrivee": notice(nil, t("arrival.pullTheMenuInFrom"))
        case "ouvert": open()
        case "ouvert.travail": open(bar(V.bar(d.name("montage"), desktop: true)))
        case "clavier": s.keyboard = true; s.keys = AnyView(KeyRow(mac: false, held: []) { _ in }.environment(\.knUnit, 1).padding(.bottom, tablet ? 263 : 175))
        // Debout, la manette à l’écran couche l’app : cet écran n’y est pas.
        case "manette" where !full.contains(".debout."): s.pad = .full
        case "manette.complete" where !full.contains(".debout."): s.pad = .simple
        case "micro":
            var f = bar(V.bar(name)); f.bar.microphone?.on = true
            open(f)
            notice(.micro, t("micro.microphoneSentTo", ["n": name]))
        case "pan.image": panel(PicturePanel(facts: picture(), close: {}) { _ in })
        case "pan.son": panel(SoundPanel(facts: V.sound(), close: {}) { _ in })
        case "pan.commandes": panel(ControlsPanel(facts: controls(), close: {}) { _ in })
        case "pan.ordi": panel(ComputerPanel(facts: V.computer(d), close: {}) { _ in })
        case "pan.stats": panel(FiguresPanel(facts: V.figures(rate: tablet ? 57 : 49, network: 2.6, size: size), close: {}) { _ in })
        case "pan.partage": panel(sharing())
        case "pan.partage.code": panel(sharing { $0.code = "305 718"; $0.link = "https://share.kybernow.app/rejoindre#305718"; $0.speak = false })
        case "pan.preter": panel(sharing(.lend))
        case "pan.preter.code": panel(sharing(.lend) { $0.lendCode = "864 207"; $0.lendLink = "https://share.kybernow.app/pret#864207" })
        case "pan.enreg": panel(sharing(.record))
        case "etat.faible.ouvert": var f = bar(V.weakBar(name)); f.bar.latency = ms("28,0"); open(f)
        case "etat.relais.ouvert": var f = bar(V.bar(name)); f.bar.place = t("common.viaTheRelay"); f.bar.latency = ms("18,2"); open(f)
        case "etat.enregistrement.ouvert": var f = bar(V.bar(name)); f.bar.recording = "02:14"; f.bar.latency = ms("10,2"); s.signals = rec; open(f)
        case "etat.invite.ouvert": var f = bar(V.guest(name)); f.bar.latency = ms("10,2"); s.signals = rec; open(f)
        case "etat.ami.ouvert": var f = bar(V.friend(name)); f.bar.latency = ms("10,2"); f.giveBack = t("leave.giveBackTheComputer"); open(f)
        case "etat.enregistrement": s.signals = SignalFacts(recording: "02:14")
        case "etat.invite": s.signals = rec; s.guest = true; notice(.oeil, t("recording.isRecordingTheSession", ["n": "Camille"]))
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
                                             extra: AnyView(IdleCount(ends: rec ? nil : Date().addingTimeInterval(73.98), recording: { _ in "45:10" })), keys: false,
                                             actions: [NoticeAction("end", t(rec ? "stillThere.stopRecording" : inv ? "leave.leave" : "common.disconnect")) {}, NoticeAction("stay", t("stillThere.stay"), primary: true) {}]))
        case "etat.autre":
            s.cut = true
            s.dialog = AnyView(SessionDialog(title: t("openElsewhere.theSessionOnHasEnded", ["n": name]), text: t("openElsewhere.anotherDeviceTookOverOr"),
                                             actions: [NoticeAction("home", t("openElsewhere.backToHome")) {}, NoticeAction("back", t("openElsewhere.takeBackControl"), primary: true) {}]))
        case "etat.invite.peut": s.signals = rec; notice(.pad, t("guest.youCanPlayWithA"))
        case "etat.invite.image": s.signals = rec; panel(VisitorPicturePanel(facts: visitor(true), close: {}) { _ in })
        case "etat.ami.image": panel(VisitorPicturePanel(facts: visitor(false), close: {}) { _ in })
        case "etat.directe.ouvert": var f = bar(V.bar(name)); f.bar.latency = ms("11,1"); open(f)
        case "etat.directe.passe": notice(.vite, t("path.directConnectionThePictureArrives", ["n": "6"]))
        case "etat.relais": notice(.globe, t("relayNotice.awayFromHomeThePicture"))
        case "etat.reprise.ok": notice(.ok, t("connectionLost.youreBackAfterAS", ["n": "6"]))
        case "etat.faible.allege": s.cut = false; notice(.ok, t("weakNetwork.pictureAt19201080And"))
        case "etat.acces": notice(.microno, t("refus.kybernowLinkCantAccessThe"), warns: true)
        case "etat.hdr": notice(.displays, t("refus.theComputerCouldntSwitchTo"), warns: true)
        case "etat.pads": notice(.pad, t("controllers.controllersUnavailableOnThisComputer"), warns: true)
        case "etat.agrandirNon.avis": notice(.displays, t("upscaling.upscalingTurnedItselfOffThis"), warns: true, [NoticeAction("see", t("common.show")) {}])
        case "raccourcis.manette": s.notice = AnyView(SessionNotice(icon: .pad, combo: "L1 + R1 + Start + Select", text: fr ? "\u{A0}: barre et raccourcis" : ": bar and shortcuts", room: room, wraps: narrow))
        case "etat.micro":
            var f = V.sound()
            f.microphone = .init(on: false, help: t("refus.hasNoVirtualMicrophoneSee", ["n": name]), enabled: false, warns: true)
            f.camera = .init(on: false, help: t("refus.sVirtualCameraIsntInstalled", ["n": name]), enabled: false, warns: true)
            panel(SoundPanel(facts: f, close: {}) { _ in })
        case "etat.quatre":
            var f = V.computer(d)
            f.full = true
            let more = fr ? ["Station 3D", "PC de l’accueil"] : ["3D workstation", "Reception PC"]
            f.others = [(d.name("studio"), 2, KN.Tint.spectre), (d.name("montage"), 2, .glacier), (d.name("attic"), 2, .spectre), (more[0], 1, .glacier), (more[1], 0, .glacier)].map {
                .init(id: UUID(), name: $0.0, state: t(["displays.offline", "displays.online", "displays.inSession"][$0.1]), tint: $0.2, alive: $0.1 > 0, action: $0.1 == 2 ? t("displays.show") : nil)
            }
            panel(ComputerPanel(facts: f, close: {}) { _ in })
        case "etat.manette", "etat.manette.ds", "etat.manette.xbox":
            var f = controls()
            let view: PadView = id.hasSuffix("ds") ? .dualsense : id.hasSuffix("xbox") ? .xbox : .auto, words = t("gamepadView.\(view.rawValue)")
            f.pads[0].detail = "\(t("common.player", ["n": "1"])) · \(t("gamepadView.seenByGames"))\(fr ? "\u{A0}: " : ": ")\(words)"
            f.pads[0].seen = .init(options: PadView.choices.map { .init(id: $0.rawValue, title: t("gamepadView.\($0.rawValue)")) }, selection: view.rawValue,
                                   help: t("gamepadViewHelp." + [PadView.auto: "theDualsenseForGamesThat", .dualsense: "gamesShowTheDualsenseButtons"][view, default: "forGamesThatOnlyKnow"]) + " " + t("gamepadView.theControllerReconnectsForA"))
            f.pads[0].features = ["gyroscope", "touchpad", "adaptiveTriggers", "hdRumble", "rumble"].map {
                let lost = view == .xbox && $0 != "rumble"
                return (t("gamepadFeatures.\($0)"), lost ? t("gamepadFeatures.notAsXbox") : $0 == "hdRumble" ? t("gamepadFeatures.overUsb") : nil, !lost)
            }
            if view != .auto { notice(.pad, t("gamepadView.theControllerReconnectsForA")) }
            panel(ControlsPanel(facts: f, close: {}, act: { _ in }, openPad: "1"))
        case "pan.image.pyrowave":
            var f = V.custom("pyrowave")
            f.received[0] = size; f.definition.options.removeAll { $0.id == 3 }; f.displays = nil
            panel(PicturePanel(facts: f, close: {}) { _ in })
        // Le pavé de chiffres ; derrière lui, l'écran de l'ordinateur n'est pas à l'app.
        case "verrou": s.keyboard = true; s.keys = AnyView(PinPad(act: { _ in }, width: room).environment(\.knUnit, 1))
        case "pan.image.perso", "pan.image.relance":
            var f = V.custom("h264")
            f.received[0] = size; f.received[f.received.count - 1] = rate; f.bitrate.spoken = rate; f.bitrate.value = tablet ? 0.528 : 0.496; f.definition.options.removeAll { $0.id == 3 }; f.displays = nil
            if id.hasSuffix("relance") { f.restarting = true; s.cut = false }
            panel(PicturePanel(facts: f, close: {}) { _ in })
        case "pan.partage.arrete": notice(.sessionPartage, t("share.sharingStopped")); panel(sharing())
        case "pan.partage.invite", "pan.partage.demande":
            let asks = id.hasSuffix("demande")
            panel(sharing {
                $0.code = "305 718"; $0.link = "https://share.kybernow.app/rejoindre#305718"; $0.speak = false
                if asks { $0.asks = [.init(id: "1", title: t("share.wantsToJoin", ["n": "Nadia"]), detail: t("share.iphoneOrIpadAwayFrom"))] }
                else { $0.guests = [.init(id: "1", name: "Nadia", role: t("role.spectator"), detail: t("share.iphoneOrIpadAwayFromHome"), pads: false, keyboard: false)] }
            })
        case "pan.enreg.lance": notice(.rec, t("recording.recordingStartedOnTheComputer")); panel(sharing(.record) { $0.recording = "00:00" })
        case "pan.enreg.fini": notice(.ok, t("recording.recordingSavedFindItIn")); panel(sharing(.record))
        case "pan.enreg.non": notice(.rec, t("recording.pyrowaveAndAv1CantBe"), warns: true); panel(sharing(.record))
        case "etat.ami.fin":
            leave(LeaveFacts(title: t("leave.giveTheComputerBackTo", ["n": "Sam"]), lines: [t("leave.disconnectingClosesTheSessionYou") + " " + t("leave.givingItBackEndsThe")], first: (t("leave.giveBackTheComputer"), .lend), leave: t("common.disconnect")))
        case "etat.enregistrement.fin":
            s.signals = rec
            leave(LeaveFacts(title: t("leave.disconnectFrom", ["n": name]), lines: [t("recording.recording") + " `02:14`. " + t("leave.recordingStopsAndTheFile")], first: (t("leave.stay"), nil), leave: t("common.disconnect")))
        case "etat.invites.fin":
            leave(LeaveFacts(title: t("leave.disconnectFrom", ["n": name]), lines: [t("leave.sharingStops", ["n": t("count.n1Guest")])], first: (t("leave.stay"), nil), leave: t("common.disconnect")))
        case "raccourcis":
            let p = t("shortcuts.ctrlAltShift"), k = { (l: String, w: String) in ShortcutBoardFacts.Row(keys: p + l, action: t("shortcuts." + w)) }
            s.dialog = AnyView(ShortcutBoard(facts: ShortcutBoardFacts(title: t("common.shortcuts"), close: t("raccourcis.closeShortcuts"), groups: [
                .init(title: t("shortcuts.keyboard"), rows: [k("/", "allShortcuts"), k("C", "cameraOnOrOff"), k("D", "disconnect"), k("O", "displaysAndOtherComputers"), k("P", "penPressureOrMouse"), k("R", "recordOrStop"), k("S", "statistics"), k("V", "microphoneOnOrOff")]),
                .init(title: t("shortcuts.controller"), rows: [.init(keys: t("shortcuts.l1R1StartSelect"), action: t("shortcuts.openOrCloseTheBar")), .init(keys: t("shortcuts.dPadAB"), action: t("shortcuts.inTheBarOrMenu"))]),
            ]), size: tablet ? CGSize(width: 1180, height: 820) : narrow ? CGSize(width: 390, height: 844) : CGSize(width: 844, height: 390)) {}.environment(\.sessionTouch, SessionTouch()))
        default: return nil
        }
        return s
    }
}

/// La même mise en place que `TouchBoard`.
struct TouchVitrineBoard: View {
    let s: TouchVitrineSession
    let size: CGSize
    let insets: EdgeInsets
    @Environment(\.dynamicTypeSize) private var type
    private var form: DrawerForm { DrawerForm(size) }

    var body: some View {
        ZStack(alignment: .topLeading) {
            KN.color(0x05070A)
            if let p = s.picture {
                // L'image de l'ordinateur : pleine largeur, à ses proportions.
                Image(decorative: p, scale: 1).resizable().interpolation(.high).aspectRatio(contentMode: form == .sheet ? .fit : .fill)
                    .frame(width: size.width, height: size.height).clipped()
                    // La maquette la remonte un peu ; l'app la centre, comme le calcul du pointeur.
                    .offset(y: form == .sheet ? -0.12 * (size.height - size.width * CGFloat(p.height) / CGFloat(p.width)) : 0)
            }
            if let pad = s.pad { ScreenPadOverlay(layout: pad, size: .medium, opacity: 0.6, haptics: .off) {} }
            if let signals = s.signals { SessionSignals(facts: signals).padding(.leading, 14).padding(.top, form == .sheet ? 54 : 14) }
            if s.handle, s.over == nil {
                let high = s.keyboard || s.pad != nil
                SessionHandle(keyboard: s.guest ? nil : s.keyboard, pad: s.pad != nil, open: {}, toggle: {})
                    .position(x: size.width - 22, y: high ? 62 : (form == .sheet ? 0.58 : 0.5) * size.height)
            }
            // L'image s'assombrit pendant qu'elle se relance ; le tiroir reste devant.
            if s.cut == false { SessionCut(split: false, still: true) }
            if let keys = s.keys { keys.frame(width: size.width, height: size.height, alignment: .bottom) }
            if let f = s.facts, let over = s.over { drawer(f, over) }
            if s.cut == true { SessionCut(split: true, still: true) }
            if let dialog = s.dialog { dialog.padding(12).frame(width: size.width, height: size.height) }
            if let n = s.notice { n.padding(.top, form == .sheet ? 54 : 14).frame(width: size.width, alignment: .top) }
        }
        .frame(width: size.width, height: size.height)
        .environment(\.panelAtEnd, s.atEnd)
        .environment(\.kn, KNPalette(dark: true, tint: s.tint))
        .environment(\.knUnit, 16 / 15 * min(1.4, type.knScale))
        .environment(\.sessionTouch, SessionTouch())
        .environment(\.colorScheme, .dark)
    }

    private func drawer(_ f: DrawerFacts, _ over: TouchVitrineSession.Over) -> some View {
        let high = form == .sheet ? 0.76 * size.height : form == .card ? size.height - 40 : size.height
        return Group {
            switch over {
            case .root: SessionDrawer(facts: f, form: form, fills: form == .side, room: high - (form == .sheet ? 16 : 0)) { _ in }.frame(maxHeight: form == .side ? .infinity : nil, alignment: .top)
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
