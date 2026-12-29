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
    var part: TVBarPart?
    var panel: AnyView?
    /// La commande qui a le focus.
    var focus = TVBarPart.resume.focusID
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
        let rate = t("common.mbitS", ["n": "72"]), fps = t("common.fps", ["n": "60"])
        func bar(_ of: SessionBarFacts) -> SessionBarFacts {
            var f = of
            f.latency = ms("16,6")
            f.sound = t("channels.51")
            f.controls = f.controls == nil ? nil : t("manettes.controllers", ["n": "2"])
            return f
        }
        func open(_ f: SessionBarFacts? = nil) { s.facts = f ?? s.facts ?? bar(V.bar(name)) }
        func panel(_ part: TVBarPart, _ v: some View) { open(); (s.part, s.panel, s.focus) = (part, AnyView(v), part.focusID) }
        func notice(_ icon: KN.Icon?, _ text: String, title: String? = nil, warns: Bool = false, _ actions: [NoticeAction] = []) {
            s.notice = NoticeFacts(id: "v", icon: icon, warns: warns, title: title, text: text, actions: actions)
        }
        func leave(_ f: LeaveFacts) { panel(.end, LeavePanel(facts: f, close: {}) { _ in }) }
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
            f.pads.append(.init(id: "2", name: t("gamepadView.xbox"), detail: "\(t("common.player", ["n": "2"])) · \(t("gamepadView.seenByGames")) : \(t("gamepadView.xbox"))"))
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
        let rec = SignalFacts(recording: "02:14")
        switch id {
        case "image": break
        case "arrivee": s.notice = .arrival(t("arrival.backOrMenuAndShortcuts"))
        case "ouvert", "ouvert.clair": open()
        case "ouvert.travail": open(bar(V.bar(d.name("montage"), desktop: true)))
        case "pan.ordi":
            var f = V.computer(d)
            f.displays = [.init(id: 1, name: f.displays[0].name, size: size), f.displays[1]]
            panel(.computer, ComputerPanel(facts: f, maxHeight: high, close: {}) { _ in })
        case "pan.stats": panel(.state, FiguresPanel(facts: V.figures(rate: 72, network: 2.6, size: size), maxHeight: high, close: {}) { _ in })
        case "pan.image": panel(.picture, PicturePanel(facts: picture(), maxHeight: high, close: {}) { _ in })
        case "pan.image.perso", "pan.image.relance", "pan.image.pyrowave":
            var f = tuned(V.custom(id.hasSuffix("pyrowave") ? "pyrowave" : "h264"))
            if id.hasSuffix("relance") { f.restarting = true; s.cut = false }
            panel(.picture, PicturePanel(facts: f, maxHeight: high, close: {}) { _ in })
        case "pan.son":
            var f = V.sound()
            f.microphone = nil
            f.cameraPicker = t("camera.chooseAnIphoneOrIpad")
            panel(.sound, SoundPanel(facts: f, maxHeight: high, close: {}) { _ in })
        case "pan.commandes": panel(.controls, ControlsPanel(facts: controls(), maxHeight: high, close: {}) { _ in })
        case "pan.partage": panel(.share, sharing())
        case "pan.partage.code": panel(.share, sharing { $0.code = "305 718"; $0.link = "https://share.kybernow.app/rejoindre#305718"; $0.speak = false }); s.facts?.share = "305 718"
        case "pan.partage.demande", "pan.partage.invite":
            let asks = id.hasSuffix("demande")
            panel(.share, sharing {
                $0.code = "305 718"; $0.link = "https://share.kybernow.app/rejoindre#305718"; $0.speak = false
                if asks { $0.asks = [.init(id: "1", title: t("share.wantsToJoin", ["n": "Nadia"]), detail: t("share.iphoneOrIpadAwayFrom"))] }
                else { $0.guests = [.init(id: "1", name: "Nadia", role: t("role.spectator"), detail: t("share.iphoneOrIpadAwayFromHome"), pads: false, keyboard: false)] }
            })
            (s.facts?.share, s.facts?.shareCalls) = (t(asks ? "count.n1Request" : "count.n1Guest"), asks)
        case "pan.partage.arrete": panel(.share, sharing()); notice(.sessionPartage, t("share.sharingStopped"))
        case "pan.preter": panel(.share, sharing(.lend))
        case "pan.preter.code": panel(.share, sharing(.lend) { $0.lendCode = "864 207"; $0.lendLink = "https://share.kybernow.app/pret#864207" })
        case "pan.enreg": panel(.share, sharing(.record))
        case "pan.enreg.lance": panel(.share, sharing(.record) { $0.recording = "00:00" }); s.facts?.recording = "00:00"; notice(.rec, t("recording.recordingStartedOnTheComputer"))
        case "pan.enreg.fini": panel(.share, sharing(.record)); notice(.ok, t("recording.recordingSavedFindItIn"))
        case "pan.enreg.non": panel(.share, sharing(.record)); notice(.rec, t("recording.pyrowaveAndAv1CantBe"), warns: true)
        case "etat.faible.ouvert": var f = bar(V.weakBar(name)); f.latency = ms("36,0"); open(f)
        case "etat.relais.ouvert": var f = bar(V.bar(name)); f.place = t("common.viaTheRelay"); open(f)
        case "etat.directe.ouvert": open()
        case "etat.enregistrement.ouvert": var f = bar(V.bar(name)); f.recording = "02:14"; open(f)
        case "etat.invite.ouvert", "etat.invite.image":
            open(bar(V.guest(name)))
            if id.hasSuffix("image") { panel(.picture, VisitorPicturePanel(facts: visitor(true), maxHeight: high, close: {}) { _ in }) }
        case "etat.ami.ouvert", "etat.ami.image", "etat.ami.fin":
            open(bar(V.friend(name)))
            s.giveBack = t("leave.giveBackTheComputer")
            if id.hasSuffix("image") { panel(.picture, VisitorPicturePanel(facts: visitor(false), maxHeight: high, close: {}) { _ in }) }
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
            notice(.sessionStats, t("weakNetwork.theBitrateWentFromTo", ["n": "72", "m": "24"]), title: t("weakNetwork.theNetworkIsSlowingDown"), warns: true,
                   [NoticeAction("why", t("weakNetwork.seeWhy")) {}, NoticeAction("light", t("weakNetwork.lightenThePicture"), primary: true) {}])
        case "etat.faible.allege": s.cut = false; notice(.ok, t("weakNetwork.pictureAt19201080And"))
        case "etat.directe.passe": notice(.vite, t("path.directConnectionThePictureArrives", ["n": "6"]))
        case "etat.relais": notice(.globe, t("relayNotice.awayFromHomeThePicture"))
        case "etat.reprise.ok": notice(.ok, t("connectionLost.youreBackAfterAS", ["n": "6"]))
        case "etat.hdr": notice(.displays, t("refus.theComputerCouldntSwitchTo"), warns: true)
        case "etat.pads": notice(.pad, t("controllers.controllersUnavailableOnThisComputer"), warns: true)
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
                    TVSessionBar(facts: f, giveBack: s.giveBack, open: s.part, focus: $focus) { _ in }
                    TVBarHelp(deep: s.part != nil, combo: SessionController.combo)
                }
                .frame(width: 1920, height: 1080 - 26, alignment: .bottom)
                .environment(\.knUnit, 1)
                .environment(\.tvFocus, page)
            }
            if let v = s.panel, let part = s.part, let from = frames[part] {
                TVPanelPlace(from: from, right: part == .picture) { v.environment(\.panelBare, true).environment(\.sessionFlat, part == .state).modifier(TVPanelGlass()) }.frame(width: 1920, height: 1080)
            }
            if let n = s.notice {
                SessionNotice(facts: n, warn: KNPalette(dark: true, tint: .spectre).warn, room: 1920).padding(.top, 44).frame(width: 1920, height: 1080, alignment: .top)
            }
            if s.cut == true { SessionCut(split: true, still: true) }
            if let dialog = s.dialog { dialog.frame(width: 1920, height: 1080) }
        }
        .frame(width: 1920, height: 1080, alignment: .topLeading)
        .coordinateSpace(.named(SessionBoardSpace.name))
        .onPreferenceChange(TVBarFrames.self) { new in if !new.isEmpty { frames = new } }
        .environment(\.panelAtEnd, s.atEnd)
        .environment(\.kn, KNPalette(dark: true, tint: s.tint))
        .environment(\.knUnit, 26 / 15)
        .environment(\.sessionSizes, .tele(1))
        .environment(\.colorScheme, .dark)
    }
}
#endif
