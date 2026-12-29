// Ce que les panneaux Son et Commandes disent sur l'Apple TV, et ce qu'ils
// changent. Le reste (Image, Ordinateur, Statistiques, Partager, partir) est
// commun avec l'iPhone et l'iPad : SessionTouchDesk.swift.

import AVKit
import KyberKit
import SwiftUI

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.session(key, values) }
private func r(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.settings(key, values) }

// MARK: - Son

extension SessionController {
    var soundFacts: SoundFacts {
        let s = host.settings.audio
        var facts = SoundFacts(
            channels: isVisitor ? nil : .init(options: ["auto", "stereo", "51", "71", "onTheComputer"].enumerated().map { .init(id: $0, title: t("channels.\($1)")) },
                                              selection: AudioChoice.allCases.firstIndex(of: s), help: s != startedAudio ? r("prochaine") : ""),
            muted: soundMuted)
        if s != .off || isVisitor { facts.output = output }
        if cameraOffered, !isGuest {
            facts.camera = .init(on: cameraState != .off, help: t("camera.offAtTheStartOf"))
            facts.cameraPicker = cameraState != .off ? CameraText.turnOff : cameraReady ? CameraText.turnOn : t("camera.chooseAnIphoneOrIpad")
        }
        return facts
    }

    /// Par où sort le son, et son retard s'il gêne (docs/link-ui.md, « Son en retard »).
    private var output: SoundFacts.Output {
        let o = route, late = o.isLate && prefs.latencyAlert
        let name = "\(o.name) · \(o.channelsLabel) · \(t("common.ms", ["n": "\(o.latencyMs)"]))"
        let help: String = switch (late, o.kind) {
        case (false, _): String(localized: "Changer de sortie : AirPods, HomePod, téléviseur")
        case (true, .airpods): String(localized: "Pour jouer en rythme, préférez la sortie HDMI du téléviseur ou de l'ampli.")
        case (true, .airplay): String(localized: "Par AirPlay, l'Apple TV ne peut pas retarder un jeu en direct pour l'aligner. Gardez le son sur l'ordinateur ou passez par la sortie HDMI.")
        case (true, _): String(localized: "Une sortie Bluetooth ajoute du retard. Pour jouer en rythme, préférez la sortie HDMI.")
        }
        return .init(name: name, help: help, warns: late, change: String(localized: "Changer de sortie…"))
    }

    func change(_ a: SoundAction) {
        switch a {
        case let .channels(i): edit { $0.audio = AudioChoice.allCases[i] }
        case let .mute(on): soundMuted = on
        case .pickCamera: if cameraState == .off, !cameraReady { cameraPicking = true } else { toggleCamera() }
        case .output: SoundOutput.pick()
        case .keep, .microphone, .camera, .source: break
        }
    }
}

// MARK: - Commandes

extension SessionController {
    /// Les touches proposées et ce qu'elles envoient (usages HID, page 7).
    private static let pcKeyList: [(id: String, does: String, held: [UInt16], key: UInt16)] = [
        ("ctrlAltDel", "lockSwitchUser", [0xE0, 0xE2], 0x4C), ("alone", "startMenu", [], 0xE3), ("altTab", "switchApps", [0xE2], 0x2B), ("printScreen", "screenshot", [], 0x46),
        ("d", "desktop", [0xE3], 0x07), ("l", "lock", [0xE3], 0x0F), ("altF4", "closeTheWindow", [0xE2], 0x3D), ("esc", "cancel", [], 0x29),
        ("ctrlShiftEsc", "taskManager", [0xE0, 0xE1], 0x29), ("f11", "fullScreen", [], 0x44),
    ]
    private static let macKeyList: [(id: String, does: String, held: [UInt16], key: UInt16)] = [
        ("m1", "switchApp", [0xE3], 0x2B), ("space", "spotlight", [0xE3], 0x2C), ("q", "lock", [0xE0, 0xE3], 0x14), ("n5", "screenshot", [0xE1, 0xE3], 0x22),
        ("esc2", "forceQuit", [0xE2, 0xE3], 0x29), ("esc", "cancel", [], 0x29),
    ]

    /// Le clavier et la souris vont à l'ordinateur : sa session, ou un invité à qui l'hôte les a donnés.
    var hasKeyboardAndMouse: Bool { !isGuest || shareRole.keyboardAndMouse }
    private var hasPads: Bool { !isGuest || shareRole.pads }

    var controlsFacts: ControlsFacts {
        let s = host.settings, french = LanguageChoice.effective == "fr", typing = hasKeyboardAndMouse
        let told = PadSeen.read(engine?.padChoice())
        let pads = !hasPads ? [] : GamepadBridge.shared.pads.map { pad in
            let place = pad.waiting ? String(localized: "En attente d'une place") : t("common.player", ["n": "\(pad.player)"])
            guard !isVisitor else { return ControlsFacts.Pad(id: "\(pad.id)", name: pad.name, detail: place) }
            return ControlsFacts.Pad(
                id: "\(pad.id)", name: pad.name, detail: "\(place) · \(t("gamepadView.seenByGames"))\(french ? "\u{202F}: " : ": ")\(s.padView.title)",
                seen: .init(options: PadView.choices.map { .init(id: $0.rawValue, title: $0.title) }, selection: s.padView.shown.rawValue,
                            help: s.padView.help + " " + t("gamepadView.theControllerReconnectsForA")),
                features: told.first { $0.id == pad.id }?.rows ?? [])
        }
        var facts = ControlsFacts(
            keys: !typing ? [] : (macKeys ? Self.macKeyList : Self.pcKeyList).map { .init(id: $0.id, name: t("keys.\($0.id)"), does: t("keys.\($0.does)")) },
            pads: pads,
            padsRefused: isVisitor || host.gamepadsAvailable ? nil : LinkText.controllersUnavailable)
        if typing {
            facts.switches = [.init(id: "remote", name: t("tvMouse.remoteAsMouse"), on: remoteMouse), .init(id: "pad", name: t("tvMouse.controllerAsMouse"), help: t("tvMouse.leftStickPointerAClick"), on: padMouse)]
        }
        if hasPads {
            facts.switches.append(.init(id: "rumble", name: t("common.rumble"), on: prefs.rumble))
            facts.padPage = String(localized: "Essayer les manettes")
        }
        facts.typing = typing
        return facts
    }

    func change(_ a: ControlsAction) {
        switch a {
        case let .key(id): if let k = (Self.pcKeyList + Self.macKeyList).first(where: { $0.id == id }) { chord(k.held, k.key) }
        case let .padSeen(_, v): if let view = PadView(rawValue: v), view != host.settings.padView.shown { seePads(as: view) }
        case .shortcuts: sheet = .shortcuts
        case .pads: sheet = .pads
        case .type: sheet = .typing
        case let .flip(id, on):
            switch id {
            case "remote": if on != remoteMouse { toggleRemoteMouse() }
            case "pad": if on != padMouse { togglePadMouse() }
            default:
                prefs.rumble = on
                GamepadBridge.shared.rumbleEnabled = on
                objectWillChange.send()
            }
        case .touch, .autoKeyboard, .screenPad, .haptics, .mouse, .pen, .controlIsCommand, .immersive, .menu, .clipboard: break
        }
    }
}

extension SessionController {
    /// « Manette vue par les jeux » : gardé, et pris tout de suite. Ce qui marche se relit une seconde après.
    func seePads(as view: PadView) {
        edit(live: false) { $0.padView = view }
        engine?.setPadView(view.rawValue)
        DispatchQueue.main.asyncAfter(deadline: .now() + 1) { [weak self] in self?.objectWillChange.send() }
    }
}

// MARK: - Les avis

extension SessionController {
    /// L'avis du moment ; nil : l'image seule. Un seul à la fois.
    var noticeShown: NoticeFacts? {
        guard phase == .streaming, idle == nil, sheet == nil else { return nil }
        if let g = isVisitor ? nil : share.requests.first, !sharePanelOpen {
            return NoticeFacts(id: "ask." + g.id, icon: .sessionPartage, title: t("share.wantsToJoin", ["n": g.name]), text: ShareText.requestDetail(g), actions: [
                NoticeAction("no", t("common.decline")) { [weak self] in self?.answer(g, false) },
                NoticeAction("yes", t("common.accept"), primary: true) { [weak self] in self?.answer(g, true) },
            ])
        }
        // Un créneau qui commence n'attend pas de réponse.
        if let q = isVisitor ? nil : lend.requests.first(where: { !$0.slot }), !lendPanelOpen {
            return NoticeFacts(id: "lend." + q.id, icon: .lend, title: LendText.wantsToBorrow(q.name), text: [LendText.requestDetail(q), LendText.acceptCloses].compactMap { $0 }.joined(separator: " · "), actions: [
                NoticeAction("no", t("common.decline")) { [weak self] in self?.answer(q, false) },
                NoticeAction("yes", t("common.accept"), primary: true) { [weak self] in self?.answer(q, true) },
            ])
        }
        if pyrowaveBanner {
            return NoticeFacts(id: "pyrowave", icon: .alerte, warns: true, title: pyrowaveBannerTitle, text: [PyroWaveText.bannerBody, loweredText].compactMap { $0 }.joined(separator: " "),
                               actions: isVisitor ? [] : [NoticeAction("hevc", PyroWaveText.switchToHEVC, primary: true) { [weak self] in self?.switchToHEVC() }])
        }
        if autoNetworkBanner {
            return NoticeFacts(id: "auto", icon: .sessionStats, title: AutoText.otherNetwork, text: AutoText.otherNetworkText,
                               actions: isVisitor ? [] : [NoticeAction("again", AutoText.again, primary: true) { [weak self] in self?.runAutoTest() }])
        }
        if let note = fallbackNote { return NoticeFacts(id: note, icon: .alerte, warns: true, text: note) }
        if let note = notice {
            let warns = noticeIcon == "warning" || noticeIcon == "exclamationmark.triangle.fill"
            let actions = modeRestoreOffer.map { offer in [NoticeAction("restore", offer) { [weak self] in self?.restoreMode() }] } ?? []
            return NoticeFacts(id: note, icon: warns ? .alerte : noticeIcon == "game-controller" ? .pad : noticeIcon == "monitor" ? .displays : nil, warns: warns, text: note, actions: actions)
        }
        if let pad = GamepadBridge.shared.notice { return NoticeFacts(id: pad, icon: .pad, text: pad) }
        return arrival
    }

    private func answer(_ g: ShareGuest, _ yes: Bool) { Task { await share.answer(g, accept: yes) } }
    private func answer(_ q: LendRequest, _ yes: Bool) { Task { await lend.answer(q, accept: yes) } }

    /// À l'arrivée : par où le menu s'ouvre, selon les réglages.
    private var arrival: NoticeFacts? {
        guard let r = shortcutsReminder, !menuOpen else { return nil }
        guard prefs.menuBack, prefs.menuCombo else { return NoticeFacts(id: "arrival", icon: .pad, text: r.text) }
        return .arrival(Ecran.session("arrival.backOrMenuAndShortcuts"))
    }
}

extension NoticeFacts {
    /// « Retour ou {c} : menu et raccourcis », la combinaison dessinée à sa place.
    static func arrival(_ s: String) -> NoticeFacts {
        let p = s.components(separatedBy: "{c}")
        return NoticeFacts(id: "arrival", icon: .pad, lead: p[0].trimmingCharacters(in: .whitespaces), combo: SessionController.combo, text: p.count > 1 ? p[1] : "")
    }
}

extension SessionController {
    static let combo = "L1 + R1 + Start + Select"
}

// MARK: - La sortie du son

/// Le choix de sortie d'Apple (AirPods, HomePod, téléviseur), ouvert par une
/// commande de l'app : son bouton est là, invisible.
@MainActor enum SoundOutput {
    fileprivate static weak var picker: AVRoutePickerView?
    static func pick() {
        func button(_ v: UIView) -> UIButton? { v as? UIButton ?? v.subviews.lazy.compactMap(button).first }
        guard let b = picker.flatMap(button) else { return }
        b.sendActions(for: .primaryActionTriggered)
        b.sendActions(for: .touchUpInside)
    }
}

struct SoundOutputPicker: UIViewRepresentable {
    func makeUIView(context: Context) -> AVRoutePickerView {
        let v = AVRoutePickerView()
        v.isUserInteractionEnabled = false
        v.alpha = 0.011
        SoundOutput.picker = v
        return v
    }
    func updateUIView(_ v: AVRoutePickerView, context: Context) {}
}
