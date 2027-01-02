// Ce que les panneaux de la barre disent de la session, et ce qu'ils y
// changent. Tout ce que le cœur sait changer en direct s'applique tout de
// suite ; le reste est gardé et le panneau le dit (« À partir de la prochaine
// connexion »).

import AppKit
import GameController
import KyberKit
import SwiftUI

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.session(key, values) }
private func r(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.settings(key, values) }

// MARK: - Image

extension SessionController {
    static let sizes: [(Int, Int)] = [(3840, 2160), (2560, 1440), (1920, 1080), (1280, 720)]

    /// Le mode de l'écran de ce Mac, sans plafond.
    private var screenMode: (width: Int, height: Int, refresh: Int) {
        let m = DisplayInfo.mode(for: deviceScreen, codec: host.settings.codec, limit4K: false)
        return (m.width, m.height, m.refresh)
    }

    var pictureFacts: PictureFacts {
        let s = host.settings, info = store.status[host.id]?.info, base = s.profile ?? s.profileBase
        let caps = DecoderCapabilities.current, hdr = hdrState, own = screenMode
        let name = host.name, wired = pyrowaveLink == .cable
        let codec = s.codec
        // Le débit : celui du profil pour ce mode, ou celui réglé à la main.
        let target = s.bitrate(width: max(1, mode.width), height: max(1, mode.height), refresh: max(1, mode.refresh))
        let range = ConnectionSettings.bitrateRange(codec), lo = Double(range.lowerBound), hi = Double(range.upperBound)
        let place = log(Double(min(max(target, range.lowerBound), range.upperBound)) / lo) / log(hi / lo)

        var refused: [String: String] = [:]
        if !caps.hevc { refused["hevc"] = String(localized: "Ce Mac ne décode pas l'HEVC en matériel.") }
        if !caps.av1 { refused["av1"] = String(localized: "Ce Mac ne décode pas l'AV1 en matériel.") } else if info?.av1 != true { refused["av1"] = host.isMac ? r("formats.av1Mac", ["n": name]) : r("formats.av1Non") }
        if info?.pyrowave?.available == false || !caps.pyrowave { refused["pyrowave"] = r("formats.pyroNon", ["n": name]) }
        let formats: [(VideoCodec, String, String)] = [(.hevc, "HEVC", "hevc"), (.h264, "H.264", "h264"), (.av1, "AV1", "av1"), (.pyrowave, "PyroWave", "pyrowave")]
        let followed = s.profile != nil
        var formatHelp = followed ? LinkFormat.codec(imageCodec) + "." : r("formats.\(formats.first { $0.0 == codec }?.2 ?? "hevc")")
        if followed, let p = s.profile { formatHelp = r("formats.autoT.\(imageCodec == .pyrowave ? 2 : p == .max && info?.pyrowave?.available == true && !wired ? 1 : 0)")
            // L'ordinateur n'encode pas toujours en HEVC : on dit ce qui arrive vraiment.
            if imageCodec != .hevc, imageCodec != .pyrowave { formatHelp = r("formats.autoT.0").replacingOccurrences(of: "HEVC", with: LinkFormat.codec(imageCodec)) }
        }
        let shaky = codec == .pyrowave && !followed && !wired

        let deep = !ConnectionSettings.decodes444(codec)
        var noColours: [Int: String] = [:]
        if deep { noColours[1] = r(codec == .h264 ? "couleursNon.h264" : "couleursNon.av1") }
        if !hdr.available { noColours[2] = HDRText.help(hdr) }
        let colours = s.hdrOn(info, screenHDR: sessionScreenHDR) ? 2 : s.yuv444 && !deep ? 1 : 0

        // « Sur mesure » à la taille de cet écran : seule la cadence a été choisie.
        let sameSize = s.display == .custom && s.customWidth == own.width && s.customHeight == own.height
        let definition = switch s.display {
        case .window: 3
        case .custom: sameSize ? 0 : 2
        case .match, .physical: s.limit4K ? 1 : 0
        }
        typealias Pick = PictureFacts.Pick
        let words = PictureFacts.Pick<String>(
            options: [.init(id: "auto", title: t("format.auto"))] + formats.map { .init(id: $0.2, title: $0.1, refused: refused[$0.2]) },
            selection: followed ? "auto" : formats.first { $0.0 == codec }?.2,
            help: shaky ? formatHelp + " " + r(pyrowaveLink == .relay ? "formats.relais" : "formats.wifi") : formatHelp, warns: shaky)
        let tones = Pick<Int>(options: (0..<3).filter { $0 != 2 || hdr.shown }.map { .init(id: $0, title: r("value.couleurs.\($0)"), refused: noColours[$0]) },
                              selection: colours, help: r("couleursT.\(colours)"))
        let shapes = Pick<Int>(options: (Available.followsWindow || s.display == .window ? [0, 3, 1, 2] : [0, 1, 2]).map { .init(id: $0, title: r("value.def.\($0)")) }, selection: definition)
        let pace = s.display != .custom || s.customRefresh == own.refresh ? 0 : s.customRefresh == 60 ? 1 : s.customRefresh == 30 ? 2 : nil
        let paces = Pick<Int>(options: (0..<3).map { .init(id: $0, title: r("value.hz.\($0)")) }, selection: pace)
        let index: [Profile: Int] = [.jeu: 0, .bureau: 1, .max: 2, .auto: 3]
        let dial = PictureFacts.Dial(auto: followed, help: followed ? r("debit.choisi", ["p": s.profileLabel]) : r("debit.main"), value: place, spoken: t("common.mbitS", ["n": "\(target)"]))
        var facts = PictureFacts(
            profile: base.flatMap { index[$0] }, changed: s.profile == nil ? max(1, s.changes(from: s.profileBase)) : 0, name: name,
            received: receivedParts, restarting: phase == .starting || replanning, bitrate: dial,
            adaptive: .init(on: s.adaptive, help: imageCodec == .pyrowave ? r("debit.pause") : r("setting.adaptatif.help")),
            format: words, colours: tones, definition: shapes, refresh: paces)
        if definition == 2 {
            facts.sizes = .init(options: Self.sizes.enumerated().map { .init(id: $0, title: LinkFormat.dims($1.0, $1.1)) },
                                selection: Self.sizes.firstIndex { $0.0 == s.customWidth && $0.1 == s.customHeight })
        }
        if let shown = followShown { facts.fit = shown.text }
        if NSScreen.screens.count > 1 || s.screens != .auto {
            facts.displays = .init(options: (0..<3).map { .init(id: $0, title: r("value.vus.\($0)")) }, selection: ScreensChoice.allCases.firstIndex(of: s.screens))
        }
        if Available.sharpUpscale, let state = upscaleState {
            facts.upscale = .init(on: s.upscales && !state.cut, help: s.upscaleHeld?.help ?? state.help, warns: state.cut || s.upscaleHeld?.cut == true)
            facts.sharpness = (Double(s.sharpness) / 100, t("common.pct", ["n": "\(s.sharpness)"]))
        }
        // Sans écran virtuel, l'ordinateur garde ses écrans : rien ne se choisit, et on dit pourquoi.
        if s.display == .physical {
            facts.definition.refuse(SettingsText.ownDefinition)
            facts.refresh.refuse(SettingsText.ownRefresh)
        }
        return facts
    }

    /// « 2560 × 1440 · 120 i/s · HEVC · HDR · 47 Mbit/s » : ce qui arrive vraiment.
    var receivedParts: [String] {
        guard let s = stats, s.width > 0 else { return [LinkFormat.dims(mode.width, mode.height), LinkFormat.codec(imageCodec)] }
        return [LinkFormat.dims(s.width, s.height), t("common.fps", ["n": "\(Int(s.fps.rounded()))"]), LinkFormat.codec(imageCodec),
                s.format.contains("4:4:4") ? "4:4:4" : nil, hdrStreaming ? "HDR" : nil, t("common.mbitS", ["n": Self.rate(s.mbps)])].compactMap { $0 }
    }

    static func rate(_ v: Double) -> String { v >= 10 ? "\(Int(v.rounded()))" : FiguresPanel.number(v) }

    func change(_ a: PictureAction) {
        guard !isVisitor else { return }
        let own = screenMode
        switch a {
        case let .profile(i):
            let p: Profile = [.jeu, .bureau, .max, .auto][i]
            // Auto sans test gardé : l'app propose le test, à la fin de la session.
            if p == .auto, host.settings.auto == nil { return runAutoTest() }
            select(p)
        case .back: if let p = host.settings.profileBase { select(p) }
        case .bitrateAuto: if host.settings.profile == nil, let p = host.settings.profileBase { byHand { $0.bitrateMbps = Self.usual(p, for: $0.codec) } }
        case let .bitrate(v, done):
            let range = ConnectionSettings.bitrateRange(host.settings.codec), lo = Double(range.lowerBound), hi = Double(range.upperBound)
            let step = Double(max(1, ConnectionSettings.bitrateStep)), mbps = Int((lo * pow(hi / lo, v) / step).rounded() * step)
            byHand(live: done) { $0.bitrateMbps = CoreValues.clampManual(max(range.lowerBound, mbps), codec: $0.codec) }
        case let .adaptive(on): edit { $0.adaptive = on }
        case let .upscale(on): editUpscale(again: on) { $0.upscale = on }
        case let .sharpness(v, _): editUpscale { $0.sharpness = Int((v * 20).rounded()) * 5 }
        case let .format(id):
            if id == "auto" { if let p = host.settings.profileBase { select(p) }; return }
            let codec: VideoCodec = id == "h264" ? .h264 : id == "av1" ? .av1 : id == "pyrowave" ? .pyrowave : .hevc
            let size = mode
            byHand {
                let was = $0.codec
                $0.codec = codec
                if !ConnectionSettings.decodes444(codec) { $0.yuv444 = false }
                // PyroWave demande dix fois plus de débit : on suit, dans un sens comme dans l'autre.
                if (was == .pyrowave) != (codec == .pyrowave) { $0.bitrateMbps = codec == .pyrowave ? PyroWaveRules.mbps(width: size.width, height: size.height, refresh: size.refresh, yuv444: $0.yuv444) : CoreValues.mbpsAfterPyroWave($0.bitrateMbps)
                    $0.pyrowaveRateFollows = codec == .pyrowave }
            }
        case let .colours(i):
            if i == 2 { return setHDR(true) }
            if host.settings.hdr { setHDR(false) }
            if (i == 1) != host.settings.yuv444 { byHand { $0.yuv444 = i == 1 } }
        case let .definition(i):
            switch i {
            case 3: resize { $0.display = .window }
            case 2: resize { $0.display = .custom; ($0.customWidth, $0.customHeight, $0.customRefresh) = (1920, 1080, min(60, own.refresh)) }
            case 1: resize { $0.display = .match; $0.limit4K = true }
            default: resize { $0.display = .match; $0.limit4K = false }
            }
        case .fit: answerFollow(true)
        case .bitrateStep, .offer: break
        case let .size(i): resize { ($0.customWidth, $0.customHeight) = Self.sizes[i] }
        case let .refresh(i):
            let hz = i == 0 ? own.refresh : i == 1 ? 60 : 30
            resize {
                if $0.display != .custom {
                    guard i != 0 else { return }
                    let size = $0.limit4K && own.width > 3840 ? (3840, 2160) : (own.width, own.height)
                    ($0.display, $0.customWidth, $0.customHeight) = (.custom, size.0, size.1)
                }
                $0.customRefresh = hz
                if i == 0, $0.customWidth == own.width, $0.customHeight == own.height { $0.display = .match }
            }
        case let .displays(i): edit { $0.screens = ScreensChoice.allCases[i] }; screensChoiceChanged()
        case .settings: AppModel.shared.openSettingsFromOutside(host, section: nil)
        }
    }

    /// Un réglage qui fait quitter le profil : « Personnalisé, à partir de Jeu ».
    private func byHand(live: Bool = true, _ change: @escaping (inout ConnectionSettings) -> Void) {
        edit(live: live) {
            if let p = $0.profile { ($0.profileBase, $0.profile) = (p, nil) }
            change(&$0)
        }
    }

    private static func usual(_ p: Profile, for codec: VideoCodec) -> Int {
        var s = ConnectionSettings()
        s.apply(p)
        return codec == .pyrowave ? CoreValues.current.pyrowaveMbps : s.bitrateMbps
    }
}

extension ConnectionSettings {
    /// Combien de réglages de l'image s'écartent de ce profil.
    func changes(from base: Profile?) -> Int {
        guard let base else { return 1 }
        var s = self
        s.apply(base)
        return [s.codec != codec, s.yuv444 != yuv444, s.bitrateMbps != bitrateMbps, s.transport != transport].filter { $0 }.count
    }
}

// MARK: - Son

extension SessionController {
    var soundFacts: SoundFacts {
        let s = host.settings.audio, mic = self.mic, later = s != startedAudio
        return SoundFacts(
            channels: isVisitor ? nil : .init(options: ["auto", "stereo", "51", "71", "onTheComputer"].enumerated().map { .init(id: $0, title: t("channels.\($1)")) },
                            selection: AudioChoice.allCases.firstIndex(of: s), help: later ? r("prochaine") : ""),
            muted: soundMuted,
            keeps: s != .off && AppModel.shared.sessions.count >= 2 ? keepSound : nil,
            microphone: micShown ? .init(on: mic.lit, help: mic.reason ?? t("micro.sendsThisDevicesMicrophoneTo"), enabled: mic.reason == nil) : nil,
            camera: cameraOffered && !isGuest ? .init(on: cameraState != .off, help: t("camera.offAtTheStartOf")) : nil,
            sources: cameras.count > 1 ? .init(options: cameras.map { .init(id: $0.id, title: $0.name) }, selection: currentCamera) : nil)
    }

    func change(_ a: SoundAction) {
        switch a {
        case let .channels(i): edit { $0.audio = AudioChoice.allCases[i] }
        case let .mute(on): soundMuted = on
        case let .keep(on): AppModel.shared.sessions.setKeepSound(on, for: self)
        case let .microphone(on): if on != mic.lit { toggleMicrophone() }
        case let .camera(on): if on != (cameraState != .off) { toggleCamera() }
        case let .source(id): pickCamera(id)
        case .pickCamera, .output: break
        }
    }
}

// MARK: - Commandes

extension SessionController {
    /// Les touches proposées et ce qu'elles envoient (usages HID, page 7).
    private static let pcKeys: [(id: String, does: String, held: [UInt16], key: UInt16)] = [
        ("ctrlAltDel", "lockSwitchUser", [0xE0, 0xE2], 0x4C), ("alone", "startMenu", [], 0xE3), ("altTab", "switchApps", [0xE2], 0x2B), ("printScreen", "screenshot", [], 0x46),
        ("d", "desktop", [0xE3], 0x07), ("l", "lock", [0xE3], 0x0F), ("altF4", "closeTheWindow", [0xE2], 0x3D), ("esc", "cancel", [], 0x29),
        ("ctrlShiftEsc", "taskManager", [0xE0, 0xE1], 0x29), ("f11", "fullScreen", [], 0x44),
    ]
    private static let macKeys: [(id: String, does: String, held: [UInt16], key: UInt16)] = [
        ("m1", "switchApp", [0xE3], 0x2B), ("space", "spotlight", [0xE3], 0x2C), ("q", "lock", [0xE0, 0xE3], 0x14), ("n5", "screenshot", [0xE1, 0xE3], 0x22),
        ("esc2", "forceQuit", [0xE2, 0xE3], 0x29), ("esc", "cancel", [], 0x29),
    ]

    var controlsFacts: ControlsFacts {
        let s = host.settings, visitor = isVisitor
        let here = GCController.controllers().filter { $0.extendedGamepad != nil }
        let told = padReading?.paired(here.map { $0.extendedGamepad is GCDualSenseGamepad ? .dualsense : $0.extendedGamepad is GCDualShockGamepad ? .dualshock : .other })
        let pads = here.enumerated().map { i, pad in
            ControlsFacts.Pad(id: "\(i)", player: t("common.player", ["n": "\(i + 1)"]), name: pad.vendorName ?? t("common.controller"), told: told?[i], view: s.padView, chooses: !visitor)
        }
        return ControlsFacts(
            keys: (host.isMac ? Self.macKeys : Self.pcKeys).map { .init(id: $0.id, name: t("keys.\($0.id)"), does: t("keys.\($0.does)")) },
            mouse: .init(options: ["auto", "desktop", "game"].enumerated().map { .init(id: $0, title: t("mouseChoice.\($1)")) }, selection: MouseChoice.allCases.firstIndex(of: s.mouse)),
            pen: penShown ? .init(options: pen.choices.enumerated().map { .init(id: $0, title: $1.label) }, selection: pen.choices.firstIndex { $0.mode == pen.mode }) : nil,
            immersive: visitor ? nil : .init(options: ["inFullScreen", "always", "never"].enumerated().map { .init(id: $0, title: t("immersive.\($1)")) },
                             selection: ImmersiveChoice.allCases.firstIndex(of: s.immersive), help: t("immersif.altTabTheKeyAnd")),
            menu: visitor ? nil : s.menu == .button ? 1 : 0,
            clipboard: visitor ? nil : s.clipboard,
            clipboardHelp: s.clipboard != startedClipboard ? r("prochaine") : nil,
            pads: pads,
            padsRefused: visitor || host.gamepadsAvailable ? nil : LinkText.controllersUnavailable)
    }

    func change(_ a: ControlsAction) {
        switch a {
        case let .key(id): if let k = (Self.pcKeys + Self.macKeys).first(where: { $0.id == id }) { sendKeys(k.held, k.key) }
        case let .mouse(i): setMouse(MouseChoice.allCases[i])
        case let .pen(i): if pen.choices.indices.contains(i) { setPenMode(pen.choices[i].mode) }
        case .controlIsCommand, .touch, .autoKeyboard, .screenPad, .haptics, .flip, .type, .pads: break
        case let .immersive(i): edit { $0.immersive = ImmersiveChoice.allCases[i] }
        case let .menu(i): edit { $0.menu = i == 1 ? .button : .bar }
        case let .clipboard(on): edit { $0.clipboard = on }
        case let .padSeen(_, v): if let v = PadView(rawValue: v), v != host.settings.padView.shown { edit(live: false) { $0.padView = v } }
        case .shortcuts: closePanel(); toggleShortcuts()
        }
    }
}

// MARK: - Ordinateur

extension SessionController {
    var computerFacts: ComputerFacts {
        let app = AppModel.shared, open = app.sessions
        var facts = ComputerFacts(name: title, displays: canPickScreen || screens.count > 1 ? screens.enumerated().map {
            .init(id: $1.id, name: t("displays.display", ["n": "\($0 + 1)"]), size: LinkFormat.dims($1.width, $1.height))
        } : [], shown: shownDisplay ?? screens.first?.id, others: store.ordered.filter { $0.id != host.id }.map { h in
            let state = ComputerState(h, store: store), here = open.session(for: h.id) != nil
            let busy = state.restarting || state.updating || state.waking
            return .init(id: h.id, name: h.name,
                         state: here ? t("displays.inSession") : state.waking ? t("displays.wakingTheComputer") : state.online == false ? (state.updating ? StationText.updating : state.restarting ? StationText.restarting : t("displays.offline")) : t("displays.online"),
                         tint: h.crystal, alive: state.online != false || state.waking,
                         action: here ? t("displays.show") : busy ? nil : state.online == false ? (store.canWake(h) ? t("displays.wake") : nil) : open.isFull ? nil : t("displays.open"))
        }, full: open.isFull)
        facts.canAdd = canAddDisplay && addedDisplay == nil
        facts.canContinue = canContinue
        facts.watchers = nearWatchers
        if let a = addedDisplay, a.stage == .open { facts.added = (a.name, t("side.\(a.place.rawValue)")) }
        if let o = screenOffer { facts.offers.append(("adapt", t("displays.sizedForThisScreen") + " · " + LinkFormat.dims(o.width, o.height))) }
        if let o = modeRestoreOffer { facts.offers.append(("restore", o)) }
        return facts
    }

    func change(_ a: ComputerAction) {
        switch a {
        case let .display(id): showScreen(id)
        case let .offer(id): if id == "adapt" { adaptToScreen() } else { restoreMode() }
        case .addDisplay: setAddingDisplay(true)
        case .removeDisplay: removeAddedDisplay()
        case let .stopWatcher(id): stopWatcher(id)
        case .elsewhere: setAddingDisplay(true, continuing: true)
        case let .other(id):
            guard let h = store.host(id) else { return }
            if let s = AppModel.shared.sessions.session(for: id) { closePanel(); s.bringToFront() }
            else if store.status[id]?.online == false { store.wake(h) }
            else { closePanel(); AppModel.shared.connect(h) }
        case .settings: AppModel.shared.openSettingsFromOutside(host, section: nil)
        }
    }
}

// MARK: - Statistiques

extension SessionController {
    var figureFacts: FigureFacts {
        let s = stats, c = s?.chain, frame = 1000 / max(30, s?.fps ?? Double(max(30, mode.refresh)))
        let local = (s?.decodeMs ?? 0) > 0 || c != nil
        let steps: [(FigureFacts.Place, String, Double?, String)] = [
            (.computer, "capture", c?.capture, String(localized: "De la capture de l'image au début de son encodage")),
            (.computer, "encoding", c?.encode, String(localized: "Compression de l'image par la carte graphique de l'ordinateur")),
            (.computer, "sending", c?.send, String(localized: "Mise en paquets et départ sur le réseau")),
            (.network, "network", c?.network, String(localized: "Du départ de l'ordinateur à l'image complète reçue ici")),
            (.here, "decoding", local ? c?.decode ?? s?.decodeMs : nil, String(localized: "Décompression de l'image par ce Mac")),
            (.here, "display", local ? c?.display ?? max(0, (s?.displayMs ?? 0) - (s?.decodeMs ?? 0)) : nil, String(localized: "Rendu et attente du prochain rafraîchissement de l'écran")),
        ]
        let pad = Array(repeating: Double?.none, count: max(0, 31 - statsHistory.count))
        let goal = s?.target?.mbps ?? Double(host.settings.bitrate(width: max(1, mode.width), height: max(1, mode.height), refresh: max(1, mode.refresh)))
        var rows: [(String, String)] = []
        if let target = s?.target { rows.append((t("statistics.targetBitrate"), target.text)) }
        rows.append((t("statistics.connection"), route))
        rows.append((t("statistics.network"), t("statistics.roundTripMs", ["n": s?.rttMs.map(FiguresPanel.number) ?? "–"])))
        rows.append((t("group.picture"), (screenCount > 1 ? [String(localized: "\(screenCount) écrans")] : []).joined() + (screenCount > 1 ? " · " : "") + receivedParts.dropLast().joined(separator: " · ")))
        if let l = lowered { rows.append((t("common.resolution"), PyroWaveRules.loweredText(width: l.width, height: l.height, refresh: l.refresh, mbps: l.mbps))) }
        if let a = audioStats, a.channels > 0 {
            rows.append((t("group.sound"), String(localized: "tampon \(Moment.ms(a.bufferMs)) · sortie \(Moment.ms(a.outputMs))")))
            let lag = a.bufferMs + a.outputMs - (s?.displayMs ?? 0)
            rows.append((String(localized: "Synchro"), String(localized: "son \(lag >= 0 ? "+" : "−")\(Moment.ms(abs(lag))) après l'image") + (a.gaps > 0 ? " · " + String(localized: "\(a.gaps) trous") : "")))
        }
        if let cam = cameraStatsLine { rows.append((t("common.camera"), cam)) }
        func sum(_ f: (VideoStats) -> Int) -> String { "\(statsHistory.reduce(0) { $0 + f($1) })" }
        rows.append((t("statistics.lostFrames"), sum(\.lostFrames)))
        rows.append((t("statistics.lostPackets"), sum(\.lostPackets)))
        rows.append((t("statistics.keyframes"), sum(\.keyframeRequests)))
        return FigureFacts(
            latency: s?.latencyMs, frame: frame, steps: steps.map { .init(place: $0.0, name: t("step.\($0.1)"), ms: $0.2, help: $0.3) },
            curves: [.init(name: t("statistics.latency"), values: pad + statsHistory.map(\.latencyMs), guide: frame, guideName: t("statistics.n1Frame")) { t("common.ms", ["n": FiguresPanel.number($0)]) },
                     .init(name: t("statistics.bitrate"), values: pad + statsHistory.map { $0.mbps }, guide: goal, guideName: t("statistics.targetBitrate")) { t("common.mbitS", ["n": Self.rate($0)]) }],
            rows: rows, pinned: figuresPinned, direct: directToggle)
    }

    /// « Connexion directe », hors de chez soi, pour qui tient la session.
    private var directToggle: PictureFacts.Toggle? {
        guard Available.directPath, !isVisitor, path.viaRelay, let d = directPath else { return nil }
        return .init(on: host.settings.direct && d.state != .notAllowed, help: d.text.replacingOccurrences(of: "{n}", with: host.name), enabled: d.state != .notAllowed)
    }

    private var route: String { path.viaRelay ? path.label : t("common.direct") }

    func change(_ a: FigureAction) {
        switch a {
        case let .pin(on): figuresPinned = on
        case let .direct(on): edit { $0.direct = on }
        }
    }

    /// Ce que l'étiquette épinglée montre.
    var pinnedItems: [String] {
        [stats?.latencyMs.map { t("common.ms", ["n": FiguresPanel.number($0)]) }, t("common.fps", ["n": "\(Int((stats?.fps ?? 0).rounded()))"]), t("common.mbitS", ["n": Self.rate(stats?.mbps ?? 0)])].compactMap { $0 }
    }
}

// MARK: - Partager

extension SessionController {
    var sharingFacts: SharingFacts {
        var f = SharingFacts(name: host.name, tab: sharingTab)
        switch sharingTab {
        case .share:
            f.refused = shareAvailability.reason
            f.busy = share.busy
            f.error = share.error
            f.waiting = share.waitingForRelayLink
            f.copied = copied
            f.note = share.relay == .connecting ? ShareText.relayConnecting : share.relay == .unreachable ? ShareText.relayUnreachable : nil
            if let s = share.state {
                f.code = Share.formatCode(s.code); f.link = s.link; f.speak = s.guestsSpeak
                f.asks = s.requests.map { .init(id: $0.id, title: t("share.wantsToJoin", ["n": $0.name]), detail: ShareText.requestDetail($0)) }
                f.guests = s.accepted.map {
                    let role = $0.role
                    return .init(id: $0.id, name: $0.name, role: t(role.pads && role.keyboardAndMouse ? "role.playerKeyboardAndMouse" : role.pads ? "role.player" : role.keyboardAndMouse ? "role.keyboardAndMouse" : "role.spectator"),
                                 detail: ShareText.guestDetail($0), pads: role.pads, keyboard: role.keyboardAndMouse)
                }
                if share.full { f.full = ShareText.fourGuests }
            }
        case .lend:
            f.refused = lend.availability.reason
            f.busy = lend.busy
            f.error = lend.error
            f.waiting = lend.waitingForRelayLink
            f.copied = copied
            f.note = lend.relay == .connecting ? ShareText.relayConnecting : lend.relay == .unreachable ? ShareText.relayUnreachable : nil
            f.lendCode = lend.code.map { Share.formatCode($0.code) }; f.lendLink = lend.code?.link
            f.duration = [LendDuration.oneHour, .twoHours, .fourHours, .untilTakenBack].firstIndex(of: lend.duration) ?? 1
            f.steam = lend.steam.rawValue
            f.asks = lend.requests.map { .init(id: $0.id, title: $0.slot ? LendText.slotStarts($0.name) : LendText.wantsToBorrow($0.name), detail: [LendText.requestDetail($0), LendText.acceptCloses].compactMap { $0 }.joined(separator: " · "), answers: !$0.slot) }
        case .record:
            if let rec = recordingShown {
                f.refused = rec.allowed || rec.active ? (imageCodec == .pyrowave || imageCodec == .av1) && !rec.active ? t("recording.pyrowaveAndAv1CantBe") : nil : rec.texts.disabled
                f.busy = recordingBusy
                f.recording = rec.active ? rec.clock() : nil
            } else { f.refused = String(localized: "L'enregistrement demande une KyberNow Station plus récente.") }
        }
        return f
    }

    func change(_ a: SharingAction) {
        switch a {
        case let .tab(v):
            sharingTab = v
            copied = nil
            if v == .lend { Task { await lend.load() } }
        case .create: Task { if share.state == nil { await share.openIfNeeded() } else { await share.newCode() } }
        case .copy: copy(share.linkToCopy)
        case .copyLend: copy(lend.linkToCopy)
        // Une demande arrivée sous le pointeur : son bouton attend une demi-seconde.
        case let .answer(id, yes): sharingGate.run {
            if sharingTab == .share, let g = share.requests.first(where: { $0.id == id }) { Task { await share.answer(g, accept: yes) } }
            if sharingTab == .lend, let q = lend.requests.first(where: { $0.id == id }) { Task { await lend.answer(q, accept: yes) } }
        }
        case let .right(id, pads, on): if let g = share.guests.first(where: { $0.id == id }) { Task { await share.setRight(pads ? .pads : .keyboardAndMouse, on: on, of: g) } }
        case let .remove(id): if let g = share.guests.first(where: { $0.id == id }) { Task { await share.kick(g) } }
        case let .speak(on): Task { await share.setGuestsSpeak(on) }
        case .stop: Task { await share.close() }
        case let .duration(i): lend.duration = [.oneHour, .twoHours, .fourHours, .untilTakenBack][i]
        case let .steam(i): lend.steam = LendSteam(rawValue: i) ?? .friend
        case .createLend: lend.warningSeen(); Task { await lend.createCode() }
        case .cancelLend: Task { await lend.cancelCode() }
        case .record: toggleRecording()
        }
    }

    private func copy(_ text: String?) {
        guard let text else { return }
        let board = NSPasteboard.general
        board.clearContents()
        guard board.setString(text, forType: .string) else { copied = text; return }
        copied = t("share.linkCopied")
        DispatchQueue.main.asyncAfter(deadline: .now() + 3) { [weak self] in if self?.copied == t("share.linkCopied") { self?.copied = nil } }
    }
}
