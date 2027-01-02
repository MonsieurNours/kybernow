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

    #if os(macOS)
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
        if id.hasPrefix("session.fenetre.") { s.size = CGSize(width: 853, height: 533) }
        func ms(_ a: String, _ b: String) -> String { t("common.ms", ["n": a + String(Ecran.comma) + b]) }
        func panel(_ part: SessionBarPart, _ view: some View) { s.open = part; s.panel = AnyView(view) }
        let end = id.hasSuffix(".bas")
        if id.hasPrefix("mouvement.") {
            let steps: [String: (from: VitrineMove.Step, to: VitrineMove.Step)] = [
                "mouvement.barre.ouvre": (.none, .bar), "mouvement.barre.ferme": (.bar, .none), "mouvement.panneau": (.bar, .panel(.picture)), "mouvement.panneau.change": (.panel(.picture), .panel(.sound))]
            guard let step = steps[id] else { return nil }
            return VitrineScene(view: AnyView(VitrineMove(picture: d.picture("main"), facts: bar(name), from: step.from, to: step.to)), wait: 700)
        }
        if let state = moment(id, name, d) { return VitrineScene(view: AnyView(state)) }
        if id.hasPrefix("session.pastille.") { return pastille(String(id.dropFirst(17)), name, d).map { VitrineScene(view: AnyView($0)) } }
        switch id.replacingOccurrences(of: ".bas", with: "") {
        case "session.bureau.ouvert", "session.bureau.ouvert.travail": break
        case "session.bureau.etat.faible.ouvert": s.facts = weakBar(name)
        case "session.bureau.etat.invite.ouvert": s.facts = guest(name)
        case "session.bureau.etat.ami.ouvert": s.facts = friend(name)
        case "session.bureau.etat.relais.ouvert": s.facts?.place = t("common.viaTheRelay"); s.facts?.latency = t("common.ms", ["n": "17\(Ecran.comma)2"])
        case "session.bureau.etat.enregistrement.ouvert": s.facts?.recording = "02:14"; s.facts?.latency = t("common.ms", ["n": "8\(Ecran.comma)8"])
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
        case "session.bureau.pan.image.perso": s.facts?.picture = t("profile.custom") + " · H.264"; s.facts?.latency = ms("8", "8"); panel(.picture, PicturePanel(facts: custom("h264"), close: {}) { _ in })
        case "session.bureau.pan.image.relance":
            var f = custom("h264"); f.restarting = true
            s.facts?.picture = t("profile.custom") + " · H.264"
            s.cut = false
            panel(.picture, PicturePanel(facts: f, close: {}) { _ in })
        case "session.bureau.etat.relance.fin":
            s.facts?.picture = t("profile.custom") + " · H.264"; s.facts?.latency = ms("8", "8")
            s.foot = AnyView(SessionNotice(icon: .ok, text: t("relance.newSettingsAreOn")))
            panel(.picture, PicturePanel(facts: custom("h264"), close: {}) { _ in })
        case "session.bureau.pan.image.pyrowave": s.facts?.picture = t("profile.custom") + " · PyroWave"; s.facts?.latency = ms("6", "7"); panel(.picture, PicturePanel(facts: custom("pyrowave"), close: {}) { _ in })
        case "session.bureau.pan.stats.debit": s.facts?.picture = t("profile.custom") + " · HEVC"; panel(.state, FiguresPanel(facts: figures(target: t("statistics.mbitSSetByHand", ["n": "80"])), close: {}) { _ in })
        case "session.bureau.pan.stats.fixe": panel(.state, FiguresPanel(facts: figures(target: t("statistics.mbitSFixed", ["n": "55"])), close: {}) { _ in })
        case "session.bureau.pan.stats.pyrowave":
            s.facts?.picture = t("profile.custom") + " · PyroWave"; s.facts?.latency = ms("6", "7")
            panel(.state, FiguresPanel(facts: figures(.pyrowave, again: true, target: t("statistics.mbitSPyrowaveAutoPaused", ["n": "732"])), close: {}) { _ in })
        case "session.bureau.etat.faible.stats", "session.bureau.pan.stats.points":
            s.facts = weakBar(name)
            panel(.state, FiguresPanel(facts: figures(.weak, again: true, target: t("statistics.mbitSLoweredNetworkSaturated", ["n": "24", "m": "55"])), close: {}) { _ in })
        case "session.bureau.pan.son.camera":
            var f = sound(); f.camera?.on = true; s.facts?.camera?.on = true
            f.sources = .init(options: [.init(id: "a", title: t("camera.builtInCamera")), .init(id: "b", title: "Logitech C920")], selection: "a")
            panel(.sound, SoundPanel(facts: f, close: {}) { _ in })
        case "session.bureau.pan.son.coupe":
            var f = sound(); f.muted = true; s.facts?.muted = true; s.facts?.sound = t("common.soundOff")
            panel(.sound, SoundPanel(facts: f, close: {}) { _ in })
        case "session.bureau.etat.micro":
            var f = sound()
            f.microphone = .init(on: false, help: t("refus.hasNoVirtualMicrophoneSee", ["n": name]), enabled: false, warns: true)
            f.camera = .init(on: false, help: t("refus.sVirtualCameraIsntInstalled", ["n": name]), enabled: false, warns: true)
            s.facts?.microphone?.enabled = false; s.facts?.camera?.enabled = false
            panel(.sound, SoundPanel(facts: f, close: {}) { _ in })
        case "session.bureau.etat.invite.image": s.facts = guest(name); panel(.picture, VisitorPicturePanel(facts: visitorPicture(guest: true), close: {}) { _ in })
        case "session.bureau.etat.invite.stats":
            s.facts = guest(name)
            var f = figures(again: true); f.rows[3].value = ["2560 × 1440", t("common.fps", ["n": "120"]), "HEVC"].joined(separator: " · ")
            panel(.state, FiguresPanel(facts: f, close: {}) { _ in })
        case "session.bureau.etat.ami.image": s.facts = friend(name); panel(.picture, VisitorPicturePanel(facts: visitorPicture(guest: false), close: {}) { _ in })
        case "session.bureau.etat.ami.fin":
            s.facts = friend(name)
            panel(.end, LeavePanel(facts: LeaveFacts(title: t("leave.giveTheComputerBackTo", ["n": "Sam"]), lines: [t("leave.disconnectingClosesTheSessionYou") + " " + t("leave.givingItBackEndsThe")],
                                                     first: (t("leave.giveBackTheComputer"), .lend), leave: t("common.disconnect")), close: {}) { _ in })
        case "session.bureau.etat.enregistrement.fin":
            s.facts?.recording = "02:14"; s.facts?.latency = ms("8", "8")
            panel(.end, LeavePanel(facts: LeaveFacts(title: t("leave.disconnectFrom", ["n": name]), lines: [t("recording.recording") + " `02:14`. " + t("leave.recordingStopsAndTheFile")],
                                                     first: (t("leave.stay"), nil), leave: t("common.disconnect")), close: {}) { _ in })
        case "session.bureau.etat.invites.fin":
            s.facts?.share = t("count.n1Guest")
            panel(.end, LeavePanel(facts: LeaveFacts(title: t("leave.disconnectFrom", ["n": name]), lines: [t("leave.sharingStops", ["n": t("count.n1Guest")])], first: (t("leave.stay"), nil), leave: t("common.disconnect")), close: {}) { _ in })
        case "session.bureau.pan.partage.demande", "session.bureau.pan.partage.copie":
            let asks = id.hasSuffix("demande")
            var f = SharingFacts(name: name)
            f.code = "305 718"; f.link = "https://share.kybernow.app/rejoindre#305718"; f.speak = false
            if asks { f.asks = [.init(id: "1", title: t("share.wantsToJoin", ["n": "Nadia"]), detail: t("share.iphoneOrIpadAwayFrom"))] } else { s.foot = AnyView(SessionNotice(icon: .ok, text: t("share.linkCopied"))) }
            s.facts?.share = asks ? t("count.n1Request") : "305 718"; s.facts?.shareCalls = asks
            if asks { s.facts?.latency = ms("9", "1") }
            panel(.share, SharingPanel(facts: f, close: {}) { _ in })
        case "session.bureau.pan.partage.arrete":
            s.foot = AnyView(SessionNotice(icon: .sessionPartage, text: t("share.sharingStopped")))
            panel(.share, SharingPanel(facts: SharingFacts(name: name), close: {}) { _ in })
        case "session.bureau.pan.preter.code":
            var f = SharingFacts(name: name, tab: .lend); f.lendCode = "864 207"; f.lendLink = "https://share.kybernow.app/pret#864207"
            panel(.share, SharingPanel(facts: f, close: {}) { _ in })
        case "session.bureau.pan.enreg.fini", "session.bureau.pan.enreg.non":
            let done = id.hasSuffix("fini")
            s.foot = AnyView(SessionNotice(icon: done ? .ok : .rec, text: t(done ? "recording.recordingSavedFindItIn" : "recording.pyrowaveAndAv1CantBe")))
            if !done { s.facts?.picture = t("profile.custom") + " · PyroWave" }
            panel(.share, SharingPanel(facts: SharingFacts(name: name, tab: .record), close: {}) { _ in })
        case "session.bureau.etat.manette", "session.bureau.etat.manette.ds", "session.bureau.etat.manette.xbox":
            var f = controls()
            let kind = id.hasSuffix("ds") ? 1 : id.hasSuffix("xbox") ? 2 : 0, words = ["auto", "dualsense", "xbox"][kind]
            f.pads[0].detail = "\(t("common.player", ["n": "1"])) · \(t("gamepadView.seenByGames"))\(french ? "\u{A0}: " : ": ")\(t("gamepadView.\(words)"))"
            f.pads[0].seen = .init(options: ["auto", "dualsense", "xbox"].map { .init(id: $0, title: t("gamepadView.\($0)")) }, selection: words, help: t("gamepadViewHelp." + ["theDualsenseForGamesThat", "gamesShowTheDualsenseButtons", "forGamesThatOnlyKnow"][kind]) + " " + t("gamepadView.theControllerReconnectsForA"))
            let usb = t("gamepadFeatures.overUsb"), no = t("gamepadFeatures.notAsXbox"), xbox = kind == 2
            f.pads[0].features = ["gyroscope", "touchpad", "adaptiveTriggers", "hdRumble", "rumble"].map {
                let lost = xbox && $0 != "rumble"
                return (t("gamepadFeatures.\($0)"), lost ? no : $0 == "hdRumble" ? usb : nil, !lost)
            }
            if kind > 0 { s.foot = AnyView(SessionNotice(icon: .pad, text: t("gamepadView.theControllerReconnectsForA"))) }
            panel(.controls, ControlsPanel(facts: f, close: {}, act: { _ in }, openPad: "1"))
        case "session.bureau.etat.relais.stats":
            s.facts?.place = t("common.viaTheRelay"); s.facts?.latency = ms("16", "8")
            var f = figures(.relay, again: true); f.direct = .init(on: true, help: t("path.thisNetworkDoesntAllowIt"))
            panel(.state, FiguresPanel(facts: f, close: {}) { _ in })
        case "session.bureau.etat.ordi.reveil", "session.bureau.etat.ordi.ouvre", "session.bureau.etat.quatre":
            var f = computer(d)
            if id.hasSuffix("reveil") { f.others[2].state = t("displays.wakingTheComputer"); f.others[2].alive = true; f.others[2].action = nil }
            if id.hasSuffix("ouvre") {
                f.others[0].state = t("displays.inSession"); f.others[0].action = t("displays.show")
                s.foot = AnyView(SessionNotice(icon: .laptop, text: t("displays.opensInAnotherWindow", ["n": f.others[0].name])))
            }
            if id.hasSuffix("quatre") {
                f.full = true
                let more = french ? ["Station 3D", "PC de l’accueil"] : ["3D workstation", "Reception PC"]
                f.others = [(d.name("studio"), 2, KN.Tint.spectre), (d.name("montage"), 2, .glacier), (d.name("attic"), 2, .spectre), (more[0], 1, .glacier), (more[1], 0, .spectre)].map {
                    .init(id: UUID(), name: $0.0, state: t(["displays.offline", "displays.online", "displays.inSession"][$0.1]), tint: $0.2, alive: $0.1 > 0, action: $0.1 == 2 ? t("displays.show") : nil)
                }
            }
            panel(.computer, ComputerPanel(facts: f, close: {}) { _ in })
        case "session.bureau.plein": s.noticeTop = 72; s.facts?.fullScreen = t("plein.exitFullScreen"); s.notice = AnyView(SessionNotice(icon: .plein, text: t("common.fullScreen")))
        case "session.fenetre.ouvert": break
        case "session.fenetre.pan.ordi": panel(.computer, ComputerPanel(facts: computer(d), maxHeight: 455, close: {}) { _ in })
        case "session.fenetre.pan.image":
            var f = picture()
            f.received[0] = "1706 × 1066"; f.received[4] = t("common.mbitS", ["n": "32"]); f.bitrate.spoken = f.received[4]; f.bitrate.value = 0.44
            panel(.picture, PicturePanel(facts: f, narrow: true, maxHeight: 455, close: {}) { _ in })
        case "session.fenetre.pan.son": panel(.sound, SoundPanel(facts: sound(), maxHeight: 455, close: {}) { _ in })
        case "session.fenetre.pan.commandes": panel(.controls, ControlsPanel(facts: controls(), narrow: true, maxHeight: 455, close: {}) { _ in })
        case "session.fenetre.pan.partage": panel(.share, SharingPanel(facts: SharingFacts(name: name), maxHeight: 455, close: {}) { _ in })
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
        case "session.fenetre.image": s.size = CGSize(width: 853, height: 533)
        case "session.fenetre.taille":
            // La maquette tire la fenêtre jusqu'à 930 × 460 points.
            s.size = CGSize(width: 930, height: 460); s.stretchedFrom = CGSize(width: 853, height: 533); s.tag = "1860\u{A0}×\u{A0}920"
            s.notice = AnyView(SessionNotice(icon: .displays, title: t("taille.matchTheDisplayToThis"), text: t("taille.theGameChangesResolutionIt"),
                                             actions: [NoticeAction("no", t("taille.keep")) {}, NoticeAction("yes", t("taille.match"), primary: true) {}], room: 930))
        case "session.bureau.souris": notice(.commandes, t("mouse.gameMouse"))
        case "session.bureau.etat.invite.peut": s.signals = SignalFacts(recording: "02:14"); notice(.pad, t("guest.youCanPlayWithA"))
        case "session.bureau.etat.invite.arrive": s.signals = SignalFacts(recording: "02:14"); notice(.oeil, t("recording.isRecordingTheSession", ["n": camille]))
        case "session.bureau.etat.directe.passe": notice(.vite, t("path.directConnectionThePictureArrives", ["n": "6"]))
        case "session.bureau.etat.directe.relais": notice(.globe, t("path.theSessionGoesThroughThe"))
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
        case "session.bureau.etat.absent", "session.bureau.etat.absentInv", "session.bureau.etat.absentRec":
            let rec = id.hasSuffix("Rec"), inv = id.hasSuffix("Inv"), d = ["duree": "30 min"]
            if rec { s.signals = SignalFacts(recording: "45:10") }
            s.dialog = AnyView(SessionDialog(title: t("stillThere.areYouStillThere"), text: t(rec ? "stillThere.nothingHasMovedForThe" : inv ? "stillThere.nothingHasMovedForWithNo" : "stillThere.nothingHasMovedForWith", d),
                                             extra: AnyView(IdleCount(ends: rec ? nil : Date().addingTimeInterval(73.6), recording: { _ in "45:10" })), keys: false,
                                             actions: [NoticeAction("end", t(rec ? "stillThere.stopRecording" : inv ? "leave.leave" : "common.disconnect")) {}, NoticeAction("stay", t("stillThere.stay"), primary: true) {}]))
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

    /// Le menu de session en bouton flottant.
    private static func pastille(_ id: String, _ name: String, _ d: VitrineData) -> VitrineSession? {
        var s = VitrineSession(picture: d.picture("main"))
        let end = id.hasSuffix(".bas")
        s.button = SessionButtonFace()
        s.atEnd = end
        let rec = SessionSign(id: "rec", icon: .rond, tone: .live, label: ""), weak = SessionSign(id: "weak", icon: .sessionStats, tone: .warn, label: "")
        func open(_ part: SessionBarPart? = nil, _ view: some View = EmptyView()) {
            s.button = SessionButtonFace(open: true)
            s.facts = s.facts ?? bar(name)
            s.open = part
            if part != nil { s.panel = AnyView(view) }
        }
        switch end ? String(id.dropLast(4)) : id {
        case "image": break
        case "arrivee": s.notice = AnyView(SessionNotice(text: t("arrival.theMenuIsInThis")))
        case "ouvert": open()
        case "pan.ordi": open(.computer, ComputerPanel(facts: computer(d), close: {}) { _ in })
        case "pan.image": open(.picture, PicturePanel(facts: picture(), close: {}) { _ in })
        case "pan.son": open(.sound, SoundPanel(facts: sound(), close: {}) { _ in })
        case "pan.commandes": var c = controls(); c.menu = 1; open(.controls, ControlsPanel(facts: c, close: {}) { _ in })
        case "pan.partage": open(.share, SharingPanel(facts: SharingFacts(name: name), close: {}) { _ in })
        case "etat.enregistrement": s.signs = [rec]
        case "etat.enregistrement.ouvert": s.facts = bar(name); s.facts?.recording = "02:14"; s.facts?.latency = t("common.ms", ["n": "8\(Ecran.comma)8"]); open()
        case "etat.invite": s.signs = [rec]; s.notice = AnyView(SessionNotice(icon: .oeil, text: t("recording.isRecordingTheSession", ["n": "Camille"])))
        case "etat.invite.ouvert": s.facts = guest(name); open()
        case "etat.faible.ouvert": s.facts = weakBar(name); open()
        case "etat.faible":
            s.signs = [weak]
            s.notice = AnyView(SessionNotice(icon: .sessionStats, tint: KNPalette(dark: true, tint: .spectre).warn, title: t("weakNetwork.theNetworkIsSlowingDown"), text: t("weakNetwork.theBitrateWentFromTo", ["n": "55", "m": "24"]),
                                             actions: [NoticeAction("why", t("weakNetwork.seeWhy")) {}, NoticeAction("light", t("weakNetwork.lightenThePicture"), primary: true) {}]))
        default: return nil
        }
        return s
    }
    #endif

    static func weakBar(_ name: String) -> SessionBarFacts {
        var f = bar(name)
        f.link = .weak; f.state = t("state.weakNetwork"); f.latency = t("common.ms", ["n": "28\(Ecran.comma)0"])
        return f
    }

    static func guest(_ name: String) -> SessionBarFacts {
        var f = bar(name)
        f.name = t("guest.guestOn", ["n": name]); f.place = t("role.spectator"); f.latency = t("common.ms", ["n": "8\(Ecran.comma)8"])
        f.picture = t("guestQuality.auto"); f.controls = nil; f.share = nil; f.recording = "02:14"; f.microphone = nil; f.camera = nil; f.end = t("leave.leave")
        return f
    }

    static func friend(_ name: String) -> SessionBarFacts {
        var f = bar(name)
        f.name = t("borrower.lentBy", ["n": "Sam"]); f.place = t("borrower.left", ["duree": "1 h 20"]); f.share = nil; f.picture = "HEVC"
        return f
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
                               .init(id: UUID(), name: d.name("attic"), state: t("displays.offline"), tint: .spectre, alive: false, action: t("displays.wake"))], canAdd: true, canContinue: true)
    }

    /// Les mesures des maquettes : le même hasard (`al`), tiré dans le même ordre.
    private struct Dice {
        var g = 7
        mutating func roll() -> Double { g = g * 16807 % 2147483647; return Double(g) / 2147483647 }
        mutating func chain(_ b: [Double]) -> [Double] { b.map { $0 * (0.92 + roll() * 0.16) } }
    }

    enum Net { case usual, weak, relay, pyrowave }

    /// `again` : les maquettes retirent leurs mesures quand l'état change.
    /// `rate`, `network` : les débits et le réseau des maquettes au doigt.
    static func figures(_ net: Net = .usual, again: Bool = false, target: String? = nil, rate top: Double = 55, network: Double = 1.2, size: String = "2560 × 1440", display: Double = 2.3, hz: Double = 120) -> FigureFacts {
        let usual = [0.9, 2.4, 0.5, network, 1.5, display]
        let base = net == .weak ? [0.9, 2.4, 0.5, 21, 1.5, 2.3] : net == .relay ? [0.9, 2.4, 0.5, 9.5, 1.5, 2.3] : net == .pyrowave ? [0.9, 0.8, 0.5, 1.2, 0.9, 2.3] : usual
        let goal: Double = net == .weak ? 24 : net == .pyrowave ? 732 : top
        var dice = Dice()
        _ = dice.chain(usual)
        func run(_ b: [Double], _ rates: (Int, Double) -> Double) -> ([Double], [Double], [Double]) {
            let l = (0..<31).map { _ in dice.chain(b).reduce(0, +) }
            let r = (0..<31).map { rates($0, dice.roll()) }
            let now = dice.chain(b)
            return (l.dropLast() + [now.reduce(0, +)], r, now)
        }
        let plain: (Int, Double) -> Double = { top * (0.82 + $1 * 0.15) }
        if again { _ = run(usual, plain) }
        let (latency, rate, now) = run(again ? base : usual, net == .weak ? { ($0 < 14 ? 55 : $0 < 17 ? 42 : $0 < 20 ? 31 : 24) * (0.86 + $1 * 0.12) } : { goal * (0.82 + $1 * 0.15) })
        let n = { (v: Double) in FiguresPanel.number(v) }
        let places: [FigureFacts.Place] = [.computer, .computer, .computer, .network, .here, .here]
        let trip = net == .weak ? "38\(Ecran.comma)0" : net == .relay ? "17\(Ecran.comma)2" : "2\(Ecran.comma)1", weak = net == .weak
        return FigureFacts(latency: latency[30], frame: 1000 / hz,
                           steps: ["capture", "encoding", "sending", "network", "decoding", "display"].enumerated().map { .init(place: places[$0], name: t("step.\($1)"), ms: now[$0]) },
                           curves: [.init(name: t("statistics.latency"), values: latency, guide: 1000 / hz, guideName: t("statistics.n1Frame")) { t("common.ms", ["n": n($0)]) },
                                    .init(name: t("statistics.bitrate"), values: rate, guide: goal, guideName: t("statistics.targetBitrate")) { t("common.mbitS", ["n": "\(Int($0.rounded()))"]) }],
                           rows: [(t("statistics.targetBitrate"), target ?? t("statistics.mbitSAuto", ["n": "\(Int(top))"])), (t("statistics.connection"), t(net == .relay ? "common.viaTheRelay" : "common.direct")),
                                  (t("statistics.network"), t("statistics.roundTripMs", ["n": trip])),
                                  (t("group.picture"), [size, t("common.fps", ["n": "\(Int(hz))"]), net == .pyrowave ? "PyroWave" : "HEVC", "HDR"].joined(separator: " · ")),
                                  (t("group.sound"), french ? "tampon 20 ms · sortie 12 ms" : "buffer 20 ms · output 12 ms"),
                                  (t("statistics.lostFrames"), weak ? "14" : "0"), (t("statistics.lostPackets"), weak ? "312" : "0"), (t("statistics.keyframes"), weak ? "3" : "0")], pinned: false)
    }

    /// Un format choisi à la main : « Personnalisé, à partir de Jeu, 1 réglage changé ».
    static func custom(_ format: String) -> PictureFacts {
        var f = picture()
        let pyro = format == "pyrowave"
        f.changed = 1; f.name = ""
        f.received = ["2560 × 1440", t("common.fps", ["n": "120"]), pyro ? "PyroWave" : "H.264"] + (pyro ? ["HDR"] : []) + [t("common.mbitS", ["n": pyro ? "732" : "55"])]
        f.format.selection = format
        f.format.help = r("formats.\(format)") + (pyro ? " " + r("formats.wifi") : "")
        f.format.warns = pyro
        if pyro { f.adaptive.help = r("debit.pause"); f.bitrate.spoken = t("common.mbitS", ["n": "732"]); f.bitrate.value = 0.8 } else {
            f.colours.selection = 0
            f.colours.help = r("couleursT.0") + " " + r("couleursNon.h264")
            f.colours.options = (0..<3).map { .init(id: $0, title: r("value.couleurs.\($0)"), refused: $0 == 0 ? nil : "") }
        }
        return f
    }

    static func visitorPicture(guest: Bool) -> VisitorPictureFacts {
        var f = VisitorPictureFacts(received: ["2560 × 1440", t("common.fps", ["n": "120"]), "HEVC"] + (guest ? [] : ["HDR"]) + [t("common.mbitS", ["n": "55"])])
        if guest {
            f.quality = .init(options: ["auto", "sameAsHost", "n4k60Hz", "n1080p60Hz", "n720p30Hz"].enumerated().map { .init(id: $0, title: t("guestQuality.\($1)")) }, selection: 0, help: t("qualite.theHostAlwaysComesFirst"))
        } else { f.hdr = .init(on: true, help: t("hdr.richerColoursAndBrighterHighlights")) }
        return f
    }
}

#if os(macOS)
/// Un geste de la session, figé à l'instant demandé : la barre qui s'ouvre ou se
/// ferme, un panneau qui naît de sa commande, puis laisse la place à un autre.
struct VitrineMove: View {
    enum Step: Equatable { case none, bar, panel(SessionBarPart) }
    let picture: CGImage?
    let facts: SessionBarFacts
    let from: Step
    let to: Step
    @State private var step: Step?
    @State private var frames: [SessionBarPart: CGRect] = [:]
    @Environment(\.knFrozen) private var frozen

    private var part: SessionBarPart? { if case let .panel(p)? = step { p } else { nil } }

    var body: some View {
        let still = step == from && from != .none
        ZStack(alignment: .top) {
            if let picture { Image(decorative: picture, scale: 2).resizable().aspectRatio(contentMode: .fill).frame(width: 1280, height: 800).clipped() }
            // Ce qui était déjà là est entier ; seul le geste demandé est figé.
            KNSurface(shown: step != nil && step != Step.none, space: SessionBoardSpace.name, chamfer: KN.Chamfer.session) {
                SessionBarView(facts: facts, slot: { _, label in label }, open: part)
            }
            .environment(\.knFrozen, still || to != .none && from != .none ? 100_000 : frozen)
            if let part, let at = frames[part] {
                SessionPanelPlace(from: at, bar: (frames[.end]?.maxX ?? 0) + 3 - (frames[.computer]?.minX ?? 0)) {
                    KNSurface(shown: true, from: at, space: SessionBoardSpace.name, chamfer: KN.Chamfer.session) {
                        KNPage(id: part) { p in
                            if p == .picture { PicturePanel(facts: VitrineSessions.picture(), close: {}) { _ in } } else { SoundPanel(facts: VitrineSessions.sound(), close: {}) { _ in } }
                        }
                        .environment(\.knFrozen, frozen)
                        .environment(\.panelBare, true)
                        .modifier(PanelGlass())
                    }
                    .environment(\.knFrozen, from == .bar ? frozen : 100_000)
                }
            }
        }
        .coordinateSpace(.named(SessionBoardSpace.name))
        .onPreferenceChange(SessionPartFrames.self) { if !$0.isEmpty { frames = $0 } }
        .environment(\.kn, KNPalette(dark: true, tint: .spectre))
        .environment(\.colorScheme, .dark)
        .onAppear {
            step = from
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.35) { step = to }
        }
    }
}

/// Une session ouverte : l'image de l'ordinateur, la barre, un panneau, un avis.
struct VitrineSession: View {
    var picture: CGImage?
    var size = CGSize(width: 1280, height: 800)
    /// La taille de la fenêtre avant le geste.
    var stretchedFrom: CGSize?
    var tint: KN.Tint = .spectre
    var facts: SessionBarFacts?
    var open: SessionBarPart?
    var panel: AnyView?
    var notice: AnyView?
    var foot: AnyView?
    /// La taille de la fenêtre qu'on tire.
    var tag: String?
    /// En haut à droite : la carte et le préavis du prêt.
    var corner: AnyView?
    var noticeTop: CGFloat = 14
    var signals: SignalFacts?
    /// L'image assombrie ; vrai : fendue.
    var cut: Bool?
    var dialog: AnyView?
    var button: SessionButtonFace?
    var signs: [SessionSign] = []
    var atEnd = false
    @State private var frames: [SessionBarPart: CGRect] = [:]
    @State private var column = CGRect.zero
    private static let spot = CGRect(x: 12, y: 12, width: 48, height: 48)

    var body: some View {
        ZStack(alignment: .top) {
            if let picture {
                // Pendant le geste, la dernière image s'étire avec la fenêtre.
                let was = stretchedFrom ?? size
                Image(decorative: picture, scale: 2).resizable().aspectRatio(contentMode: .fill).frame(width: was.width, height: was.height).clipped()
                    .scaleEffect(x: size.width / was.width, y: size.height / was.height).frame(width: size.width, height: size.height)
            }
            if let signals { SessionSignals(facts: signals).padding(14).frame(maxWidth: .infinity, alignment: .leading) }
            if let cut { SessionCut(split: cut, still: true) }
            if let dialog { dialog.frame(maxHeight: .infinity) }
            if let button {
                HStack(spacing: 5) { button; if !signs.isEmpty { SessionSigns(signs: signs) } }.padding(12).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                if let facts {
                    SessionColumnPlace(button: Self.spot, spot: .zero) {
                        SessionBarView(facts: facts, slot: { _, label in label }, open: open, column: true)
                            .onGeometryChange(for: CGRect.self) { $0.frame(in: .named(SessionBoardSpace.name)) } action: { column = $0 }
                    }
                }
            } else if let facts { SessionBarView(facts: facts, slot: { _, label in label }, open: open) }
            if let panel, let open, let from = frames[open] { SessionPanelPlace(from: from, column: button == nil ? nil : column, bar: (frames[.end]?.maxX ?? 0) + 3 - (frames[.computer]?.minX ?? 0)) { panel } }
            if let notice { notice.padding(.top, noticeTop) }
            if let tag { WindowSizeTag(size: tag).frame(maxHeight: .infinity, alignment: .bottom) }
            if let corner { corner.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topTrailing) }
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
#endif
