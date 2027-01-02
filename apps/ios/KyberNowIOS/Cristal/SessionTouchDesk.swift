// Ce que le tiroir (la barre, sur l'Apple TV) et ses panneaux disent de la
// session, et ce qu'ils y changent, sur iPhone, iPad et Apple TV. Même partage que sur Mac (SessionDesk.swift) :
// ce que le cœur sait changer s'applique tout de suite ; le reste est gardé et
// le panneau le dit (« À partir de la prochaine connexion »).

import GameController
import KyberKit
import SwiftUI
import UIKit

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.session(key, values) }
private func r(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.settings(key, values) }

// MARK: - Changer un réglage en session

extension SessionController {
    func edit(live: Bool = true, _ change: (inout ConnectionSettings) -> Void) {
        guard !isVisitor else { return }
        let codec = host.settings.codec, pads = host.settings.padView, direct = host.settings.direct
        commit { change(&$0.settings) }
        if host.settings.padView != pads { padViewChanged() }
        if host.settings.codec != codec { codecOverride = nil }
        if host.settings.direct != direct { engine?.setDirect(host.settings.direct) }
        guard live else { return }
        engine?.setSettings(engineSettings)
    }

    /// « Manette vue par les jeux » : tout de suite, la manette se reconnecte un instant.
    func padViewChanged() {
        engine?.setPadView(host.settings.padView.rawValue)
        if isLive, !GamepadBridge.shared.pads.isEmpty { show(notice: t("gamepadView.theControllerReconnectsForA"), for: 3) }
        // L'ordinateur répond une fois la manette revenue.
        DispatchQueue.main.asyncAfter(deadline: .now() + 1) { [weak self] in self?.readPads() }
    }

    /// Ce que les jeux voient, relu à l'ouverture de « Commandes » et après un changement.
    func readPads() {
        let now = PadReading.read(engine?.padChoice())
        if now != padReading { padReading = now }
    }

    /// Une autre définition ou cadence : l'écran de l'ordinateur est refait, l'image relancée.
    func resize(_ change: (inout ConnectionSettings) -> Void) {
        edit(change)
        guard virtualDisplay, host.settings.display != .physical else { return }
        let m = wantedMode
        guard m.width != streamMode.width || m.height != streamMode.height || m.refresh != streamMode.refresh else { return }
        KyberLog.app.notice("définition changée en session : \(m.width)×\(m.height) à \(m.refresh) Hz")
        engine?.setMode(SessionEngine.Mode(width: m.width, height: m.height, refresh: m.refresh))
    }

    /// Un réglage qui fait quitter le profil : « Personnalisé, à partir de Jeu ».
    private func byHand(live: Bool = true, _ change: (inout ConnectionSettings) -> Void) {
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

// MARK: - Image

extension SessionController {
    static let sizes: [(Int, Int)] = [(3840, 2160), (2560, 1440), (1920, 1080), (1280, 720)]

    /// Le mode de l'écran de cet appareil (ou de l'écran externe), sans plafond.
    private var screenMode: (width: Int, height: Int, refresh: Int) {
        var s = host.settings
        s.display = .match
        s.limit4K = false
        #if os(tvOS)
        return TVDisplay.mode(for: s)
        #else
        return ExternalDisplay.shared.mode(for: s) ?? DeviceDisplay.mode(for: s, screen: deviceScreen)
        #endif
    }

    var pictureFacts: PictureFacts {
        let s = host.settings, info = store.status[host.id]?.info, base = s.profile ?? s.profileBase
        let caps = DecoderCapabilities.current, hdr = hdrState, own = screenMode
        let name = host.name, wired = pyrowaveLink == .cable
        let codec = s.codec
        // Le débit : celui du profil pour ce mode, ou celui réglé à la main.
        let target = s.bitrate(width: max(1, streamMode.width), height: max(1, streamMode.height), refresh: max(1, streamMode.refresh))
        let range = ConnectionSettings.bitrateRange(codec), lo = Double(range.lowerBound), hi = Double(range.upperBound)
        let place = log(Double(min(max(target, range.lowerBound), range.upperBound)) / lo) / log(hi / lo)

        var refused: [String: String] = [:]
        if !caps.hevc { refused["hevc"] = String(localized: "Cet appareil ne décode pas l'HEVC en matériel.") }
        if !caps.av1 { refused["av1"] = String(localized: "Cet appareil ne décode pas l'AV1 en matériel.") } else if info?.av1 != true { refused["av1"] = host.isMac ? r("formats.av1Mac", ["n": name]) : r("formats.av1Non") }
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
        let colours = hdrShown ? 2 : s.yuv444 && !deep ? 1 : 0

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
        #if os(tvOS)
        // L'Apple TV va à 4K : il n'y a rien à limiter, sauf un choix fait ailleurs.
        let kinds = definition == 1 ? [0, 1, 2] : [0, 2]
        #else
        let kinds = [0, 1, 2]
        #endif
        let shapes = Pick<Int>(options: kinds.map { .init(id: $0, title: r("value.def.\($0)")) }, selection: definition)
        let pace = s.display != .custom || s.customRefresh == own.refresh ? 0 : s.customRefresh == 60 ? 1 : s.customRefresh == 30 ? 2 : nil
        let paces = Pick<Int>(options: (0..<3).map { .init(id: $0, title: r("value.hz.\($0)")) }, selection: pace)
        let index: [Profile: Int] = [.jeu: 0, .bureau: 1, .max: 2, .auto: 3]
        let dial = PictureFacts.Dial(auto: followed, help: followed ? r("debit.choisi", ["p": s.profileLabel]) : r("debit.main"), value: place, spoken: t("common.mbitS", ["n": "\(target)"]))
        var facts = PictureFacts(
            profile: base.flatMap { index[$0] }, changed: s.profile == nil ? max(1, s.changes(from: s.profileBase)) : 0, name: name,
            received: receivedParts, restarting: phase == .starting, bitrate: dial,
            adaptive: .init(on: s.adaptive, help: imageCodec == .pyrowave ? r("debit.pause") : r("setting.adaptatif.help")),
            format: words, colours: tones, definition: shapes, refresh: paces)
        if definition == 2 {
            facts.sizes = .init(options: Self.sizes.enumerated().map { .init(id: $0, title: LinkFormat.dims($1.0, $1.1)) },
                                selection: Self.sizes.firstIndex { $0.0 == s.customWidth && $0.1 == s.customHeight })
        }
        // Le téléviseur agrandit déjà l'image : rien à choisir sur l'Apple TV.
        #if !os(tvOS)
        if Available.sharpUpscale, let state = upscaleState {
            facts.upscale = .init(on: s.upscales && !state.cut, help: s.upscaleHeld?.help ?? state.help, warns: state.cut || s.upscaleHeld?.cut == true)
            facts.sharpness = (Double(s.sharpness) / 100, t("common.pct", ["n": "\(s.sharpness)"]))
        }
        #endif
        // Sans écran virtuel, l'ordinateur garde ses écrans : rien ne se choisit, et on dit pourquoi.
        if s.display == .physical {
            facts.definition.refuse(SettingsText.ownDefinition)
            facts.refresh.refuse(SettingsText.ownRefresh)
        }
        return facts
    }

    /// « 2560 × 1440 · 120 i/s · HEVC · HDR · 47 Mbit/s » : ce qui arrive vraiment.
    var receivedParts: [String] {
        guard let s = stats, s.width > 0 else { return [LinkFormat.dims(streamMode.width, streamMode.height), LinkFormat.codec(imageCodec)] }
        return [LinkFormat.dims(s.width, s.height), t("common.fps", ["n": "\(Int(s.fps.rounded()))"]), LinkFormat.codec(imageCodec),
                s.format.contains("4:4:4") ? "4:4:4" : nil, sessionHDR ? "HDR" : nil, t("common.mbitS", ["n": Self.rate(s.mbps)])].compactMap { $0 }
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
        #if os(tvOS)
        case .upscale: break
        #else
        case let .upscale(on): setUpscale(on)
        #endif
        case let .sharpness(v, _): edit(live: false) { $0.sharpness = Int((v * 20).rounded()) * 5 }
        case let .format(id):
            if id == "auto" { if let p = host.settings.profileBase { select(p) }; return }
            let codec: VideoCodec = id == "h264" ? .h264 : id == "av1" ? .av1 : id == "pyrowave" ? .pyrowave : .hevc
            let size = streamMode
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
        // « Comme la fenêtre » : l'app Mac seule.
        case .displays, .fit: break
        case let .bitrateStep(n): bitrateStep(n)
        case let .offer(id): if id == "hevc" { switchToHEVC() } else { runAutoTest() }
        case .settings: allSettings()
        }
    }

    /// Un cran de débit, à la télé : 1 sous 20 Mbit/s, 5 sous 100, 10, puis 50.
    private func bitrateStep(_ n: Int) {
        let s = host.settings, range = ConnectionSettings.bitrateRange(s.codec)
        let now = s.bitrate(width: max(1, streamMode.width), height: max(1, streamMode.height), refresh: max(1, streamMode.refresh))
        byHand { $0.bitrateMbps = CoreValues.clampManual(BitrateSteps.next(from: now, by: n, in: range), codec: $0.codec) }
    }
}

// MARK: - Son

#if os(iOS)
extension SessionController {
    var soundFacts: SoundFacts {
        let s = host.settings.audio, mic = self.mic, later = s != startedAudio
        return SoundFacts(
            channels: isVisitor ? nil : .init(options: ["auto", "stereo", "51", "71", "onTheComputer"].enumerated().map { .init(id: $0, title: t("channels.\($1)")) },
                            selection: AudioChoice.allCases.firstIndex(of: s), help: later ? r("prochaine") : ""),
            muted: soundMuted,
            keeps: nil,
            microphone: micShown ? .init(on: mic.lit, help: mic.reason ?? t("micro.sendsThisDevicesMicrophoneTo"), enabled: mic.reason == nil) : nil,
            camera: cameraOffered && !isGuest ? .init(on: cameraState != .off, help: t("camera.offAtTheStartOf")) : nil,
            sources: cameras.count > 1 ? .init(options: cameras.map { .init(id: $0.id, title: $0.name) }, selection: currentCamera) : nil)
    }

    func change(_ a: SoundAction) {
        switch a {
        case let .channels(i): edit { $0.audio = AudioChoice.allCases[i] }
        case let .mute(on): soundMuted = on
        case .keep, .pickCamera, .output: break
        case let .microphone(on): if on != mic.lit { toggleMicrophone() }
        case let .camera(on): if on != (cameraState != .off) { toggleCamera() }
        case let .source(id): pickCamera(id)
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

    var controlsFacts: ControlsFacts {
        let s = host.settings, visitor = isVisitor
        // Les vraies manettes ; celle de l'écran se règle à part.
        let pads = GamepadBridge.shared.pads.filter { $0.name != ScreenPadText.name }.map { p in
            ControlsFacts.Pad(id: "\(p.id)", player: p.waiting ? p.label : t("common.player", ["n": "\(p.player)"]), name: p.name, told: padReading?.pad(p.id), view: s.padView, chooses: !visitor)
        }
        var facts = ControlsFacts(
            keys: (macKeys ? Self.macKeyList : Self.pcKeyList).map { .init(id: $0.id, name: t("keys.\($0.id)"), does: t("keys.\($0.does)")) },
            pen: penShown ? .init(options: pen.choices.enumerated().map { .init(id: $0, title: $1.label) }, selection: pen.choices.firstIndex { $0.mode == pen.mode }) : nil,
            clipboard: visitor ? nil : s.clipboard,
            clipboardHelp: s.clipboard != startedClipboard ? r("prochaine") : nil,
            pads: pads,
            padsRefused: visitor || host.gamepadsAvailable ? nil : LinkText.controllersUnavailable,
            shortcuts: shortcutsReachable)
        let typing = hasKeyboardAndMouse
        if typing {
            facts.touch = .init(options: [.init(id: 0, title: t("touch.touchpad")), .init(id: 1, title: t("touch.directTouch"))], selection: directTouch ? 1 : 0)
            facts.autoKeyboard = .init(on: prefs.autoKeyboard, help: t("kbAuto.itOpensWhenYouTap"))
            // Une souris ou un trackpad est là : son mode se choisit aussi.
            if !GCMouse.mice().isEmpty {
                facts.mouse = .init(options: ["auto", "desktop", "game"].enumerated().map { .init(id: $0, title: t("mouseChoice.\($1)")) }, selection: MouseChoice.allCases.firstIndex(of: s.mouse))
            }
        }
        if !isGuest || shareRole.pads {
            facts.screenPad = .init(options: [.init(id: 0, title: t("onScreenPad.full")), .init(id: 1, title: t("onScreenPad.simple"))], selection: s.screenPadLayout == .full ? 0 : 1)
            if PadHaptics.available { facts.haptics = s.screenPadHaptics != .off }
        }
        if !typing { facts.keys = [] }
        return facts
    }

    /// Le clavier et la souris vont à l'ordinateur : sa session, ou un invité à qui l'hôte les a donnés.
    var hasKeyboardAndMouse: Bool { !isGuest || shareRole.keyboardAndMouse }

    func change(_ a: ControlsAction) {
        switch a {
        case let .key(id): if let k = (Self.pcKeyList + Self.macKeyList).first(where: { $0.id == id }) { chord(k.held, k.key) }
        case let .touch(i): setDirectTouch(i == 1)
        case let .autoKeyboard(on): setAutoKeyboard(on)
        case let .screenPad(i): if (i == 0) != (host.settings.screenPadLayout == .full) { toggleScreenPadLayout() }
        case let .haptics(on): commit { $0.settings.screenPadHaptics = on ? .medium : .off }
        case let .mouse(i): setMouse(MouseChoice.allCases[i])
        case let .pen(i): if pen.choices.indices.contains(i) { setPenMode(pen.choices[i].mode) }
        case .controlIsCommand, .immersive, .menu, .flip, .type, .pads: break
        case let .clipboard(on): edit(live: false) { $0.clipboard = on }
        case let .padSeen(_, v): if let v = PadView(rawValue: v), v != host.settings.padView.shown { edit(live: false) { $0.padView = v } }
        case .shortcuts: toggleShortcuts()
        }
    }
}

#endif

// MARK: - Ordinateur

extension SessionController {
    var computerFacts: ComputerFacts {
        var facts = ComputerFacts(name: title, displays: canPickScreen || screens.count > 1 ? screens.enumerated().map {
            .init(id: $1.id, name: t("displays.display", ["n": "\($0 + 1)"]), size: LinkFormat.dims($1.width, $1.height))
        } : [], shown: shownDisplay ?? screens.first?.id, others: store.ordered.filter { $0.id != host.id }.map { h in
            let s = store.status[h.id], waking = store.waking.contains(h.id), off = s?.online == false
            return .init(id: h.id, name: h.name, state: waking ? t("displays.wakingTheComputer") : t(off ? "displays.offline" : "displays.online"), tint: h.crystal, alive: !off || waking,
                         action: waking ? nil : off ? (store.canWake(h) ? t("displays.wake") : nil) : t("displays.open"))
        })
        if let o = modeRestoreOffer { facts.offers.append(("restore", o)) }
        #if os(iOS)
        facts.canAdd = canAddDisplay && addedDisplay == nil
        facts.canContinue = canContinue
        if let a = addedDisplay, a.stage == .open { facts.added = (a.name, t(a.place == .left ? "side.left" : "side.right")) }
        #endif
        return facts
    }

    func change(_ a: ComputerAction) {
        switch a {
        case let .display(id): showScreen(id)
        case .offer: restoreMode()
        #if os(iOS)
        case .addDisplay: setAddingDisplay(true)
        case .removeDisplay: removeAddedDisplay()
        case .elsewhere: setAddingDisplay(true, continuing: true)
        #else
        // L'Apple TV n'ajoute pas d'écran.
        case .addDisplay, .removeDisplay, .elsewhere: break
        #endif
        case let .other(id):
            guard let h = store.host(id) else { return }
            // Une session à la fois : ouvrir l'autre termine celle-ci.
            if store.status[id]?.online == false { store.wake(h) } else { goTo(h) }
        case .settings: allSettings()
        }
    }
}

// MARK: - Statistiques

extension SessionController {
    var figureFacts: FigureFacts {
        let s = stats, c = s?.chain, frame = 1000 / max(30, s?.fps ?? Double(max(30, streamMode.refresh)))
        let local = (s?.decodeMs ?? 0) > 0 || c != nil
        let steps: [(FigureFacts.Place, String, Double?, String)] = [
            (.computer, "capture", c?.capture, String(localized: "De la capture de l'image au début de son encodage")),
            (.computer, "encoding", c?.encode, String(localized: "Compression de l'image par la carte graphique de l'ordinateur")),
            (.computer, "sending", c?.send, String(localized: "Mise en paquets et départ sur le réseau")),
            (.network, "network", c?.network, String(localized: "Du départ de l'ordinateur à l'image complète reçue ici")),
            (.here, "decoding", local ? c?.decode ?? s?.decodeMs : nil, String(localized: "Décompression de l'image par cet appareil")),
            (.here, "display", local ? c?.display ?? max(0, (s?.displayMs ?? 0) - (s?.decodeMs ?? 0)) : nil, String(localized: "Rendu et attente du prochain rafraîchissement de l'écran")),
        ]
        let pad = Array(repeating: Double?.none, count: max(0, 31 - statsHistory.count))
        let goal = s?.target?.mbps ?? Double(host.settings.bitrate(width: max(1, streamMode.width), height: max(1, streamMode.height), refresh: max(1, streamMode.refresh)))
        var rows: [(String, String)] = []
        if let target = s?.target { rows.append((t("statistics.targetBitrate"), target.text)) }
        rows.append((t("statistics.connection"), way))
        rows.append((t("statistics.network"), t("statistics.roundTripMs", ["n": s?.rttMs.map(FiguresPanel.number) ?? "–"])))
        rows.append((t("group.picture"), receivedParts.dropLast().joined(separator: " · ")))
        if let loweredText { rows.append((t("common.resolution"), loweredText)) }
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

    private var way: String { path.viaRelay ? path.label : t("common.direct") }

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
            if recordingShown, let rec = recording {
                f.refused = rec.allowed || rec.active ? (imageCodec == .pyrowave || imageCodec == .av1) && !rec.active ? t("recording.pyrowaveAndAv1CantBe") : nil : rec.texts.disabled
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
        case let .answer(id, yes):
            if sharingTab == .share, let g = share.requests.first(where: { $0.id == id }) { Task { await share.answer(g, accept: yes) } }
            if sharingTab == .lend, let q = lend.requests.first(where: { $0.id == id }) { answerLoan(q, yes) }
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
        // L'Apple TV n'a pas de presse-papiers : elle montre le QR code.
        #if !os(tvOS)
        guard let text else { return }
        UIPasteboard.general.string = text
        copied = t("share.linkCopied")
        DispatchQueue.main.asyncAfter(deadline: .now() + 3) { [weak self] in if self?.copied == t("share.linkCopied") { self?.copied = nil } }
        #endif
    }
}

// MARK: - Ce que dit le tiroir

extension SessionController {
    func barFacts(at now: Date) -> SessionBarFacts {
        let lost = if case .reconnecting = phase { true } else { false }
        let weak = !lost && networkWeak
        let latency = stats?.latencyMs.map { t("common.ms", ["n": FiguresPanel.number($0)]) } ?? stats.map { t("common.fps", ["n": "\(Int($0.fps.rounded()))"]) } ?? "–"
        let codec = LinkFormat.codec(imageCodec), asks = share.requests.count + lend.requests.filter { !$0.slot }.count, guests = share.guests.count
        // PyroWave sans câble : dit à la place du format, en ambre (l'ancienne puce de la barre).
        let warn = isVisitor ? nil : pyrowaveChip
        let place: String, picture: String
        if isGuest {
            let role = shareRole
            place = t(role.pads && role.keyboardAndMouse ? "role.playerKeyboardAndMouse" : role.pads ? "role.player" : role.keyboardAndMouse ? "role.keyboardAndMouse" : "role.spectator")
            picture = shareImageLabel
        } else if isBorrower {
            place = BorrowClock.label(until: loan?.until, notice: lendNotice, host: lendHost, now: now)
            picture = codec
        } else {
            place = path.transport == .directAway || !path.viaRelay ? t("common.directConnection") : t("common.viaTheRelay")
            picture = "\(host.settings.profileLabel) · \(codec)"
        }
        let channels = switch audioStats?.channels { case 6?: t("channels.51"); case 8?: t("channels.71"); case 2?: t("channels.stereo"); default: t("channels.\(["auto", "stereo", "51", "71", "onTheComputer"][AudioChoice.allCases.firstIndex(of: host.settings.audio) ?? 0])") }
        #if os(tvOS)
        let pads = GamepadBridge.shared.pads
        let controls: String? = isGuest && !hasKeyboardAndMouse && !shareRole.pads ? nil : pads.isEmpty ? String(localized: "Aucune manette") : pads.count == 1 ? pads[0].name : t("manettes.controllers", ["n": "\(pads.count)"])
        let microphone: SessionBarFacts.Switch? = nil
        #else
        let controls: String? = isGuest && !hasKeyboardAndMouse && !shareRole.pads ? nil : screenPad ? t("common.onScreenController") : t(directTouch ? "touch.directTouch" : "touch.touchpad")
        let microphone: SessionBarFacts.Switch? = micShown ? .init(on: mic.lit, enabled: mic.reason == nil, help: t(mic.lit ? "micro.microphoneSentToTheComputer" : "micro.microphoneOff")) : nil
        #endif
        let muted = soundMuted || host.settings.audio == .off && !isVisitor
        let recorded = recordingActive ? recording?.clock(at: now) : nil
        return SessionBarFacts(
            name: isGuest ? t("guest.guestOn", ["n": host.name]) : isBorrower ? t("borrower.lentBy", ["n": lendHost]) : title, place: place,
            link: lost ? .lost : weak ? .weak : .ok, state: t(lost ? "state.reconnecting" : weak ? "state.weakNetwork" : "state.smooth"), latency: latency,
            picture: warn ?? picture, pictureWarns: warn != nil, sound: soundMuted ? t("common.soundOff") : channels, muted: muted,
            controls: controls,
            share: isVisitor ? nil : asks > 0 ? (asks == 1 ? t("count.n1Request") : ShareText.requestCount(asks)) : guests == 1 ? t("count.n1Guest") : guests > 1 ? t("count.guests", ["n": "\(guests)"]) : share.state.map { Share.formatCode($0.code) } ?? t("sharePages.withACode"),
            shareCalls: asks > 0, recording: recorded,
            microphone: microphone,
            camera: cameraOffered && !isGuest ? .init(on: cameraState != .off, help: t(cameraState == .off ? "camera.turnOnCamera" : "camera.turnOffCamera")) : nil,
            end: isWatching ? Share.watchWord(.stop) : t(isGuest ? "leave.leave" : "common.disconnect"))
    }

    /// « Réseau faible », expliqué dans l'infobulle.
    var weakness: String? {
        guard networkWeak else { return nil }
        guard !pyrowaveStrained, let aim = stats?.target else { return PyroWaveText.strained + ". " + PyroWaveText.bannerBody }
        return t("weakNetwork.theBitrateWentFromTo", ["n": "\(aim.profile / 1_000_000)", "m": "\(aim.bitrate / 1_000_000)"])
    }

    /// Le réseau tient moins que ce que l'on vise.
    var networkWeak: Bool { pyrowaveStrained || (stats?.target).map { $0.reason == 1 && Double($0.bitrate) < 0.67 * Double($0.profile) } ?? false }

    // MARK: Un invité, un ami

    var visitorPictureFacts: VisitorPictureFacts {
        var f = VisitorPictureFacts(received: receivedParts)
        if isGuest {
            let keys = ["auto", "sameAsHost", "n4k60Hz", "n1080p60Hz", "n720p30Hz"]
            f.quality = .init(options: ShareQuality.allCases.enumerated().map { .init(id: $0, title: keys.indices.contains($0) ? t("guestQuality.\(keys[$0])") : $1.label) },
                              selection: ShareQuality.allCases.firstIndex(of: shareQuality), help: t("qualite.theHostAlwaysComesFirst"))
            if !watchScreens.isEmpty { f.displays = .init(options: watchScreens.map { .init(id: $0.id, title: $0.label) }, selection: watchDisplay) }
        } else {
            let h = hdrState
            if h.shown { f.hdr = .init(on: hdrShown, help: h.available ? t("hdr.richerColoursAndBrighterHighlights") : HDRText.help(h), enabled: h.available) }
        }
        return f
    }

    func change(_ a: VisitorPictureAction) {
        switch a {
        case let .quality(i): setShareQuality(ShareQuality.allCases[i])
        case let .hdr(on): setHDR(on)
        case let .display(id): watchScreen(id)
        }
    }

    // MARK: Partir

    /// La question avant de partir ; nil : partir n'arrête rien d'autre.
    var leaveFacts: LeaveFacts? {
        if isBorrower {
            return LeaveFacts(title: t("leave.giveTheComputerBackTo", ["n": lendHost]), lines: [t("leave.disconnectingClosesTheSessionYou") + " " + t("leave.givingItBackEndsThe")],
                              first: (t("leave.giveBackTheComputer"), .lend), leave: t("common.disconnect"))
        }
        guard SessionRules.asksBeforeLeaving(borrower: isBorrower, guest: isGuest, recording: recordingActive, guests: share.guests.count) else { return nil }
        var lines: [String] = []
        if recordingActive, let r = recording { lines.append("\(t("recording.recording")) `\(r.clock())`. \(t("leave.recordingStopsAndTheFile"))") }
        if !share.guests.isEmpty { lines.append(t("leave.sharingStops", ["n": share.guests.count == 1 ? t("count.n1Guest") : t("count.guests", ["n": "\(share.guests.count)"])])) }
        guard !lines.isEmpty else { return nil }
        return LeaveFacts(title: t("leave.disconnectFrom", ["n": host.name]), lines: lines, first: (t("leave.stay"), nil), leave: t("common.disconnect"))
    }

    func answerLeave(_ leave: Bool) {
        let next = leavingFor
        leavingFor = nil
        if leave {
            end()
            if let next { AppModel.shared?.reconnect(next) }
        } else if isBorrower { giveBack() } else { panel = nil }
    }

    #if os(iOS)
    /// Ce que montre le tiroir.
    func drawerFacts(at now: Date) -> DrawerFacts {
        DrawerFacts(bar: barFacts(at: now), keyboard: hasKeyboardAndMouse ? keyboardShown : nil, pad: !isGuest || shareRole.pads ? screenPad : nil,
                    giveBack: isBorrower ? t("leave.giveBackTheComputer") : nil)
    }

    func act(_ a: DrawerAction) {
        switch a {
        case .close: setBar(false)
        case let .open(part): openPanel(part)
        case .keyboard: toggleKeyboard()
        case .pad:
            toggleScreenPad()
            if screenPad { setBar(false) }
        case .microphone: toggleMicrophone()
        case .camera: toggleCamera()
        case .stopRecording: if !isGuest { toggleRecording() }
        case .rest: break
        // Rendre ou se déconnecter ne font pas la même chose : le panneau le dit avant.
        case .giveBack: openPanel(.end)
        case .end:
            leavingFor = nil
            leaveFacts == nil ? end() : openPanel(.end)
        }
    }
    #endif
}
