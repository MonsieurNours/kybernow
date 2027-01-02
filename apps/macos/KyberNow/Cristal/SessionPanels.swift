// Les panneaux de la barre de session : Ordinateur, Statistiques, Image, Son,
// Commandes, Partager. Chacun reçoit un état tout fait (`…Facts`) et rend une
// action ; l'app les remplit d'après la session (SessionDesk.swift), la vitrine
// d'après les données des maquettes.

import KyberKit
import SwiftUI

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.session(key, values) }
private func r(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.settings(key, values) }

/// Des mots à la suite, qui passent à la ligne.
struct Flow: Layout {
    var spacing: CGFloat
    var line: CGFloat
    var trailing = false

    private func rows(_ subviews: Subviews, _ width: CGFloat) -> [[(Int, CGSize)]] {
        var out: [[(Int, CGSize)]] = [[]], x: CGFloat = 0
        for (i, v) in subviews.enumerated() {
            let s = v.sizeThatFits(ProposedViewSize(width: width.isFinite ? width : nil, height: nil))
            if x > 0, x + s.width > width + 0.01 { out.append([]); x = 0 }
            out[out.count - 1].append((i, s))
            x += s.width + spacing
        }
        return out
    }
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let w = proposal.width ?? .infinity, all = rows(subviews, w)
        let h = all.reduce(0) { $0 + ($1.map(\.1.height).max() ?? 0) } + line * CGFloat(max(0, all.count - 1))
        let natural = all.map { $0.reduce(0) { $0 + $1.1.width } + spacing * CGFloat(max(0, $0.count - 1)) }.max() ?? 0
        return CGSize(width: w.isFinite ? w : natural, height: h)
    }
    func placeSubviews(in b: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var y = b.minY
        for row in rows(subviews, b.width) {
            let h = row.map(\.1.height).max() ?? 0
            var x = b.minX
            for (i, s) in row {
                subviews[i].place(at: CGPoint(x: x, y: y + (h - s.height) / 2), proposal: ProposedViewSize(width: s.width + 0.01, height: s.height))
                x += s.width + spacing
            }
            y += h + line
        }
    }
}

// MARK: - Image

struct PictureFacts {
    struct Dial { var auto: Bool; var help: String; var value: Double; var spoken: String }
    struct Toggle { var on: Bool; var help: String; var enabled = true; var warns = false }
    struct Pick<ID: Hashable> {
        var options: [PanelChoice<ID>.Option]; var selection: ID?; var help = ""; var warns = false
        /// Plus rien à choisir, et pourquoi.
        mutating func refuse(_ why: String) {
            (selection, help) = (nil, why)
            for i in options.indices { options[i].refused = why }
        }
    }

    /// Le profil choisi, ou celui dont on est parti quand `changed` n'est pas nul.
    var profile: Int?
    var changed = 0
    var name = ""
    var received: [String]
    var restarting = false
    var bitrate: Dial
    var adaptive: Toggle
    var upscale: Toggle?
    var sharpness: (value: Double, spoken: String)?
    var format: Pick<String>
    var colours: Pick<Int>
    var definition: Pick<Int>
    /// « Sur mesure » : laquelle.
    var sizes: Pick<Int>?
    /// « Comme la fenêtre », l'écran à refaire : pourquoi on ne le fait pas seul.
    var fit: String?
    var refresh: Pick<Int>
    var displays: Pick<Int>?
    /// À la télé, ce qu'un avis proposait : « Passer en HEVC », « Refaire le test ».
    var offers: [(id: String, title: String)] = []
}

enum PictureAction {
    case profile(Int), back, bitrateAuto, bitrate(Double, done: Bool), bitrateStep(Int), adaptive(Bool), upscale(Bool), sharpness(Double, done: Bool)
    case format(String), colours(Int), definition(Int), size(Int), refresh(Int), displays(Int), settings, fit, offer(String)
}

struct PicturePanel: View {
    let facts: PictureFacts
    var narrow = false
    var maxHeight: CGFloat = 722
    let close: () -> Void
    let act: (PictureAction) -> Void
    @Environment(\.kn) private var kn
    @Environment(\.sessionTouch) private var touch

    static let profiles: [(icon: KN.Icon, name: String)] = [(.pad, "game"), (.texte, "desktop"), (.max, "max"), (.auto, "auto")]
    @Environment(\.knUnit) private var u
    @Environment(\.sessionSizes) private var sizes
    /// Une seule colonne : une fenêtre étroite, le doigt, la télé.
    private var slim: Bool { narrow || touch != nil || sizes.tele }

    var body: some View {
        let narrow = slim
        return SessionPanel(title: t("panel.pictureAndQuality"), under: narrow && (touch == nil || u < 1.3) ? (facts.restarting ? t("common.thePictureIsRestarting") : facts.received.joined(separator: " · ")) : nil,
                     width: narrow ? 420 : 855, maxHeight: maxHeight, close: close) {
            if narrow {
                VStack(alignment: .leading, spacing: 0) {
                    chips.knPiece()
                    settings
                }
            } else {
                HStack(alignment: .top, spacing: 30 * u) {
                    VStack(alignment: .leading, spacing: 0) {
                        profiles.knPiece()
                        if facts.changed > 0 { custom.knPiece() }
                        ReceivedBox(items: facts.received, restarting: facts.restarting).padding(.top, 15 * u).knPiece()
                    }
                    .frame(width: 255)
                    settings
                }
            }
        }
        .environment(\.sessionTight, touch?.short == true)
        .environment(\.sessionSizes, sizes.picture)
    }

    private var profiles: some View {
        VStack(spacing: 0) {
            ForEach(Array(Self.profiles.enumerated()), id: \.offset) { i, p in
                let on = facts.profile == i && facts.changed == 0
                KNPressable(action: { act(.profile(i)) }, radius: 8, focusGap: -3) { s in
                    HStack(alignment: .top, spacing: 12 * u) {
                        KNIcon(p.icon, side: 20.1 * u, color: on ? .white : SessionInk.quiet).padding(.top, 0.3 * u)
                        VStack(alignment: .leading, spacing: 0) {
                            KNText(t("profile.\(p.name)"), .custom(15, weight: 600, leading: 1.35), maxLines: 1)
                            KNText(r("profils.phrases.\(i)"), .custom(13.2, leading: 1.28), color: SessionInk.quiet)
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.vertical, 10.8 * u).padding(.horizontal, 13.5 * u)
                    .background {
                        if on {
                            RoundedRectangle(cornerRadius: 7).fill(SessionInk.chosen)
                                .overlay(alignment: .leading) { kn.accent.frame(width: 2).padding(.vertical, 10.8 * u) }
                        } else if s.hover { RoundedRectangle(cornerRadius: 8).fill(SessionInk.soft) }
                    }
                    .overlay(alignment: .leading) {
                        if facts.profile == i, facts.changed > 0 { DashedBar().frame(width: 2).padding(.vertical, 9 * u) }
                    }
                }
                .accessibilityLabel(Text(verbatim: "\(t("profile.\(p.name)")). \(r("profils.phrases.\(i)"))"))
                .accessibilityAddTraits(on ? .isSelected : [])
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(verbatim: t("common.profile")))
    }

    /// Les profils sur une ligne, dans une fenêtre étroite.
    private var chips: some View {
        VStack(alignment: .leading, spacing: 0) {
            if touch != nil {
                ViewThatFits(in: .horizontal) {
                    chipRow(0..<4, least: Self.profiles.map { KNText.width(t("profile.\($0.name)"), .custom(13.8, weight: 600)) + 26 }.max())
                    VStack(spacing: 4.5 * u) { chipRow(0..<2); chipRow(2..<4) }
                }
            } else { chipRow(0..<4) }
            if facts.changed > 0 { custom } else if let p = facts.profile, touch?.short != true {
                KNText(r("profils.phrases.\(p)"), .custom(13.8, leading: 1.35), color: SessionInk.quiet).padding(.top, 6.9 * u).padding(.bottom, 4.14 * u)
            }
        }
    }

    /// `least` : la largeur de la plus grande ; quatre parts égales plus étroites la couperaient.
    private func chipRow(_ range: Range<Int>, least: CGFloat? = nil) -> some View {
            HStack(spacing: 4.5 * u) {
                ForEach(Array(Self.profiles.enumerated())[range], id: \.offset) { i, p in
                    let on = facts.profile == i && facts.changed == 0
                    KNPressable(action: { act(.profile(i)) }, radius: 8, focusGap: -3) { s in
                        HStack(spacing: 5.52 * u) {
                            KNIcon(p.icon, side: 18.49 * u, color: s.lit ? SessionInk.onLit : on ? .white : SessionInk.quiet)
                            KNText(t("profile.\(p.name)"), .custom(13.8, weight: 600, leading: 1.35), color: s.lit ? SessionInk.onLit : nil, maxLines: 1)
                        }
                        .frame(idealWidth: least.map { $0 * u }, maxWidth: .infinity, minHeight: sizes.tele ? 64 * sizes.picture.control / 56 : 44)
                        .background(s.lit ? SessionInk.lit : on ? SessionInk.chosen : SessionInk.soft, in: RoundedRectangle(cornerRadius: 8))
                        .overlay(alignment: .bottom) {
                            if on, !s.lit { kn.accent.frame(height: 2).padding(.horizontal, 8.3 * u) }
                            // Le profil dont on est parti : le même trait, en pointillé.
                            else if sizes.tele, facts.profile == i, facts.changed > 0 { DashedLine().frame(height: 2).padding(.horizontal, 8.3 * u) }
                        }
                    }
                    .knNamed("profil/\(i)")
                    .accessibilityLabel(Text(verbatim: t("profile.\(p.name)")))
                    .accessibilityAddTraits(on ? .isSelected : [])
                }
            }
    }

    private var custom: some View {
        let base = facts.profile.map { t("profile.\(Self.profiles[$0].name)") } ?? ""
        // Réglé à la main avant la 0.90 : on ne sait pas d'où l'on est parti.
        let words = KNText(base.isEmpty ? "*\(t("profile.custom"))*" : "*\(t("profile.custom"))* \(r("profils.depuis", ["p": base])), \(r(facts.changed > 1 ? "profils.ecart" : "profils.ecart1", ["x": "\(facts.changed)"]))",
                           .custom(13.5, leading: 1.35), color: SessionInk.quiet, wrap: .balance, bold: 600, strong: sizes.tele ? kn.text : nil)
        let back = facts.profile == nil ? nil : PanelButton(title: r("profils.revenir", ["p": base]), icon: .retour, kind: .bare, small: true) { act(.back) }
        return Group {
            // À la télé, une ligne à la hauteur d'une commande, le retour au bout.
            if sizes.tele { HStack(spacing: 8.1 * u) { words; Spacer(minLength: 0); back }.frame(minHeight: 80.7 * sizes.control / 62).knRow() }
            else { Flow(spacing: 8.1 * u, line: 0) { words; back }.padding(.vertical, 5.4 * u) }
        }
    }

    private var settings: some View {
        VStack(alignment: .leading, spacing: 0) {
            if !facts.offers.isEmpty {
                Flow(spacing: 7.5 * u, line: 7.5 * u) { ForEach(facts.offers, id: \.id) { o in PanelButton(title: o.title, kind: .primary) { act(.offer(o.id)) } } }.padding(.top, 7.5 * u).knRow()
            }
            PanelEffect(icon: .vite, text: t("effet.appliesRightAway"), above: slim ? 5.4 : 0)
            PanelDial(name: t("common.bitrate"), help: slim ? nil : facts.bitrate.help, ruled: false, auto: (facts.bitrate.auto, t("debit.auto"), { act(.bitrateAuto) }),
                      spoken: facts.bitrate.spoken, value: facts.bitrate.value, step: 0.02, nudge: { act(.bitrateStep($0)) }) { act(.bitrate($0, done: $1)) }
            PanelRow(name: t("common.adaptiveBitrate"), help: facts.adaptive.help) {
                PanelSwitch(label: t("common.adaptiveBitrate"), on: facts.adaptive.on, enabled: facts.adaptive.enabled) { act(.adaptive($0)) }
            }
            if let up = facts.upscale {
                PanelRow(name: t("common.upscaleThePictureToThe"), help: up.help, warns: up.warns) {
                    PanelSwitch(label: t("common.upscaleThePictureToThe"), on: up.on, enabled: up.enabled) { act(.upscale($0)) }
                }
                if up.on, let sharp = facts.sharpness {
                    PanelDial(name: t("common.sharpness"), spoken: sharp.spoken, value: sharp.value) { act(.sharpness($0, done: $1)) }
                }
            }
            PanelEffect(icon: .update, text: t("effet.restartsThePictureBriefly"), ruled: facts.sharpness == nil || facts.upscale?.on != true, above: slim ? 5.4 : 0)
            PanelStack(name: t("common.videoFormat"), help: facts.format.help, warns: facts.format.warns, ruled: false) {
                PanelChoice(label: t("common.videoFormat"), options: facts.format.options, selection: facts.format.selection, wide: true) { act(.format($0)) }
            }
            PanelStack(name: r("setting.couleurs.label"), help: facts.colours.help, warns: facts.colours.warns) {
                PanelChoice(label: r("setting.couleurs.label"), options: facts.colours.options, selection: facts.colours.selection, wide: true) { act(.colours($0)) }
            }
            wide(r("setting.def.label"), facts.definition) { act(.definition($0)) }
            if let s = facts.sizes { PanelStack(name: r("value.def.2")) { PanelChoice(label: r("value.def.2"), options: s.options, selection: s.selection, wide: true) { act(.size($0)) } } }
            #if os(macOS)
            if let why = facts.fit { PanelRow(name: FollowShown.adapt, help: why) { PanelButton(title: t("taille.match")) { act(.fit) } } }
            #endif
            wide(r("setting.hz.label"), facts.refresh) { act(.refresh($0)) }
            if let d = facts.displays { wide(r("setting.vus.label"), d) { act(.displays($0)) } }
            PanelButton(title: t("common.allSettings"), icon: .reglages, kind: .bare) { act(.settings) }.padding(.top, 5.82 * u).padding(.leading, -11.64 * u).knRow()
        }
    }

    /// Une rangée à choix ; dans une fenêtre étroite, le choix passe dessous.
    @ViewBuilder private func wide(_ name: String, _ pick: PictureFacts.Pick<Int>, _ go: @escaping (Int) -> Void) -> some View {
        let why = pick.help.isEmpty ? nil : pick.help
        if touch != nil {
            PanelStack(name: name, help: why, low: true) { PanelChoice(label: name, options: pick.options, selection: pick.selection, wide: true, pick: go) }
        } else if slim, pick.options.count > 3 {
            PanelStack(name: name, help: why) { PanelChoice(label: name, options: pick.options, selection: pick.selection, wide: true, pick: go) }
        } else {
            PanelRow(name: name, help: why) { PanelChoice(label: name, options: pick.options, selection: pick.selection, pick: go).fixedSize() }
        }
    }
}

private struct DashedLine: View {
    @Environment(\.kn) private var kn
    var body: some View {
        Canvas { ctx, size in
            for x in stride(from: CGFloat(-3), to: size.width + 3, by: 8.49) {
                ctx.fill(Path { p in p.addLines([CGPoint(x: x + 2, y: 0), CGPoint(x: x + 6.24, y: 0), CGPoint(x: x + 4.24, y: 2), CGPoint(x: x, y: 2)]); p.closeSubpath() }, with: .color(kn.accent))
            }
        }
        .accessibilityHidden(true)
    }
}

private struct DashedBar: View {
    @Environment(\.kn) private var kn
    var body: some View {
        Canvas { ctx, size in
            var y: CGFloat = -3
            while y < size.height + 3 {
                var p = Path()
                p.move(to: CGPoint(x: 0, y: y + 2)); p.addLine(to: CGPoint(x: 2, y: y)); p.addLine(to: CGPoint(x: 2, y: y + 4.24)); p.addLine(to: CGPoint(x: 0, y: y + 6.24))
                p.closeSubpath()
                ctx.fill(p, with: .color(kn.accent))
                y += 8.49
            }
        }
        .accessibilityHidden(true)
    }
}

/// « Vous recevez » : ce qui arrive vraiment.
struct ReceivedBox: View {
    let items: [String]
    var restarting = false
    @Environment(\.kn) private var kn
    @Environment(\.accessibilityReduceMotion) private var reduce
    @State private var full = false
    @Environment(\.knUnit) private var u
    var body: some View {
        VStack(alignment: .leading, spacing: 4.515 * u) {
            KNText(restarting ? t("common.thePictureIsRestarting") : t("common.youReceive"), .custom(13.5, weight: 560, width: 112, leading: 1.06), color: SessionInk.quiet)
            Flow(spacing: 12.9 * u, line: 2.58 * u) { ForEach(items, id: \.self) { KNText($0, .figure(12.9), maxLines: 1).fixedSize() } }
        }
        .padding(.top, 12.75 * u).padding(.bottom, 13.5 * u).padding(.horizontal, 13.5 * u)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color.black.opacity(0.3), in: RoundedRectangle(cornerRadius: 8))
        .overlay(alignment: .bottomLeading) {
            if restarting {
                Rectangle().fill(kn.beam).frame(height: 2).scaleEffect(x: full || reduce ? 1 : 0, anchor: .leading)
                    .onAppear { withAnimation(.linear(duration: 1.75)) { full = true } }.onDisappear { full = false }
            }
        }
        .accessibilityElement(children: .combine)
    }
}

// MARK: - Son

struct SoundFacts {
    /// nil : un invité ou un ami, le son de l'hôte ne se règle pas d'ici.
    var channels: PictureFacts.Pick<Int>?
    var muted: Bool
    var keeps: Bool?
    var microphone: PictureFacts.Toggle?
    /// Le niveau du micro, de 0 à 1, quand il est envoyé.
    var level: Double?
    var camera: PictureFacts.Toggle?
    var sources: PictureFacts.Pick<String>?
    /// À la télé : « Choisir un iPhone ou un iPad… », dont la caméra sert.
    var cameraPicker: String?
    /// À la télé : par où sort le son, son retard s'il gêne, et de quoi en changer.
    var output: Output?
    struct Output { var name: String; var help: String; var warns: Bool; var change: String }
}

enum SoundAction { case channels(Int), mute(Bool), keep(Bool), microphone(Bool), camera(Bool), source(String), pickCamera, output }

struct SoundPanel: View {
    let facts: SoundFacts
    var maxHeight: CGFloat = 722
    let close: () -> Void
    let act: (SoundAction) -> Void
    @Environment(\.sessionSizes) private var sizes
    @Environment(\.knStill) private var still

    var body: some View {
        SessionPanel(title: t(sizes.tele ? "panel.soundAndCamera" : "panel.soundMicrophoneAndCamera"), maxHeight: maxHeight, close: close) {
            VStack(alignment: .leading, spacing: 0) {
                if let channels = facts.channels {
                    PanelStack(name: t("common.sound"), help: channels.help, ruled: false) {
                        PanelChoice(label: t("common.sound"), options: channels.options, selection: channels.selection, wide: true) { act(.channels($0)) }
                    }
                }
                PanelRow(name: t("common.muteHere"), help: t("muted.soundKeepsPlayingOnThe"), ruled: facts.channels != nil) {
                    PanelSwitch(label: t("common.muteHere"), on: facts.muted) { act(.mute($0)) }
                }
                if let out = facts.output {
                    PanelStack(name: out.name, help: out.help, warns: out.warns) {
                        PanelButton(title: out.change, icon: .sound, wide: true) { act(.output) }
                    }
                }
                if let keeps = facts.keeps {
                    PanelRow(name: t("common.keepSound"), help: t("garder.thisSessionStaysAudibleWhen")) {
                        PanelSwitch(label: t("common.keepSound"), on: keeps) { act(.keep($0)) }
                    }
                }
                if let mic = facts.microphone {
                    PanelRow(name: t("common.microphone"), help: mic.help, dimmed: !mic.enabled) {
                        PanelSwitch(label: t("common.microphone"), on: mic.on, enabled: mic.enabled) { act(.microphone($0)) }
                    }
                    if mic.on, !still, let level = facts.level { MicLevel(level: level) }
                }
                if let pick = facts.cameraPicker, let cam = facts.camera {
                    PanelStack(name: t("common.camera"), help: cam.help) {
                        PanelButton(title: pick, icon: cam.on ? .cam : .camno, enabled: cam.enabled, wide: true) { act(.pickCamera) }
                    }
                } else if let cam = facts.camera {
                    PanelRow(name: t("common.camera"), help: cam.help, dimmed: !cam.enabled) {
                        PanelSwitch(label: t("common.camera"), on: cam.on, enabled: cam.enabled) { act(.camera($0)) }
                    }
                    if cam.on, let s = facts.sources {
                        PanelStack(name: t("camera.cameraToSend")) {
                            PanelChoice(label: t("camera.cameraToSend"), options: s.options, selection: s.selection, wide: true) { act(.source($0)) }
                        }
                    }
                }
            }
        }
    }
}

/// Le niveau du micro : vingt-quatre barres.
private struct MicLevel: View {
    let level: Double
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        HStack(alignment: .bottom, spacing: 3) {
            ForEach(0..<24, id: \.self) { i in
                Rectangle().fill(kn.ok).opacity(i >= 16 ? 0.35 : 1)
                    .scaleEffect(y: max(0.12, min(0.86, level * 1.4 - abs(Double(i) - 11.5) / 24)), anchor: .bottom)
            }
        }
        .frame(height: 18)
        .padding(.top, -1.5 * u).padding(.bottom, 10.5 * u)
        .animation(.linear(duration: 0.12), value: level)
        .accessibilityHidden(true)
    }
}

// MARK: - Commandes

struct ControlsFacts {
    struct Key: Identifiable { let id: String; let name: String; let does: String }
    struct Pad: Identifiable {
        let id: String
        let name: String
        var detail: String
        /// « Manette vue par les jeux » ; nil : ce n'est pas à cette personne de le choisir.
        var seen: PictureFacts.Pick<String>?
        /// L'ordinateur dit la voir comme une Xbox.
        var xbox = true
        var features: [(name: String, note: String?, works: Bool)] = []
    }
    var keys: [Key]
    /// Pavé tactile ou toucher direct (iPhone, iPad).
    var touch: PictureFacts.Pick<Int>?
    /// « Ouvrir le clavier tout seul ».
    var autoKeyboard: PictureFacts.Toggle?
    /// La manette à l'écran : complète ou simple.
    var screenPad: PictureFacts.Pick<Int>?
    var haptics: Bool?
    var mouse: PictureFacts.Pick<Int>?
    var pen: PictureFacts.Pick<Int>?
    /// Face à un Mac : « Ctrl agit comme ⌘ ».
    var controlIsCommand: Bool?
    /// nil : un invité ou un ami.
    var immersive: PictureFacts.Pick<Int>?
    /// 0 : barre en haut, 1 : bouton flottant.
    var menu: Int?
    var clipboard: Bool?
    var clipboardHelp: String?
    var pads: [Pad]
    /// L'ordinateur ne crée pas les manettes.
    var padsRefused: String?
    /// Un clavier ou une manette est là : la liste des raccourcis sert.
    var shortcuts = true
    /// À la télé : télécommande en souris, manette en souris, vibrations.
    var switches: [Switch] = []
    /// À la télé : « Taper du texte ».
    var typing = false
    struct Switch: Identifiable { let id: String; let name: String; var help: String?; let on: Bool }
    /// À la télé : la page des manettes, où on les essaie.
    var padPage: String?
}

enum ControlsAction {
    case key(String), touch(Int), autoKeyboard(Bool), screenPad(Int), haptics(Bool), mouse(Int), pen(Int), controlIsCommand(Bool), immersive(Int), menu(Int), clipboard(Bool), padSeen(String, String), shortcuts, flip(String, Bool), type, pads
}

struct ControlsPanel: View {
    let facts: ControlsFacts
    var narrow = false
    var maxHeight: CGFloat = 722
    let close: () -> Void
    let act: (ControlsAction) -> Void
    @State var openPad: String?
    @Environment(\.kn) private var kn
    @Environment(\.sessionTouch) private var finger
    @Environment(\.sessionSizes) private var sizes
    @Environment(\.knUnit) private var u

    var body: some View {
        SessionPanel(title: t("group.controls"), width: narrow ? 465 : 855, maxHeight: maxHeight, close: close,
                     extra: { if facts.shortcuts { PanelButton(title: t("common.shortcuts"), icon: .aide, kind: .bare) { act(.shortcuts) } } }) {
            if finger != nil {
                VStack(alignment: .leading, spacing: 18 * u) { rest; keys.knPiece() }
            } else if narrow {
                VStack(alignment: .leading, spacing: 18 * u) { keys.knPiece(); rest }
            } else {
                HStack(alignment: .top, spacing: 30 * u) {
                    if !facts.keys.isEmpty { keys.knRow().frame(width: sizes.tele ? 404.6 * u : 364.88).knPiece() }
                    rest
                }
            }
        }
    }

    private var keys: some View {
        VStack(alignment: .leading, spacing: 0) {
            KNText(t("common.keys"), .part).accessibilityAddTraits(.isHeader)
            KNText(t("touches.sentToTheComputerEven"), .custom(13.5, leading: 1.35), color: SessionInk.quiet).padding(.top, 2.025 * u).padding(.bottom, 10.8 * u)
            Grid(horizontalSpacing: 1, verticalSpacing: 1) {
                ForEach(Array(stride(from: 0, to: facts.keys.count, by: 2)), id: \.self) { i in
                    GridRow {
                        key(facts.keys[i])
                        if i + 1 < facts.keys.count { key(facts.keys[i + 1]) } else { KN.color(0x0C1117).frame(maxWidth: .infinity, minHeight: sizes.key) }
                    }
                }
            }
            .background(SessionInk.line)
            .clipShape(RoundedRectangle(cornerRadius: 8))
            .overlay { RoundedRectangle(cornerRadius: 9).stroke(SessionInk.line, lineWidth: 1).padding(-0.5) }
        }
    }

    private func key(_ k: ControlsFacts.Key) -> some View {
        KNPressable(action: { act(.key(k.id)) }, radius: 4, focusGap: -3) { s in
            VStack(alignment: .leading, spacing: 0) {
                KNText(k.name, .custom(14.4, weight: 600, leading: 1.22), color: s.lit ? SessionInk.onLit : nil, maxLines: finger == nil ? 1 : nil)
                KNText(k.does, .custom(13.05, leading: 1.4023), color: s.lit ? SessionInk.onLit : SessionInk.quiet, maxLines: finger == nil ? 1 : nil).offset(y: 0.65 * u)
            }
            .padding(.horizontal, 12.75 * u).padding(.vertical, finger == nil ? 0 : 6 * u)
            // Au doigt, un nom long passe à la ligne, et sa rangée grandit.
            .frame(maxWidth: .infinity, minHeight: sizes.key, maxHeight: finger == nil ? sizes.key : .infinity, alignment: .leading)
            .background(s.lit ? SessionInk.lit : s.pressed ? KN.color(0x343E48) : s.hover ? KN.color(0x202830) : KN.color(0x0C1117))
        }
        .knNamed("touche/\(k.id)")
        .accessibilityLabel(Text(verbatim: "\(k.name), \(k.does)"))
    }

    private var rest: some View {
        VStack(alignment: .leading, spacing: 0) {
            if let touch = facts.touch {
                PanelStack(name: t("common.touch"), help: t("toucher.touchpadTheWholeScreenMoves"), ruled: false) {
                    PanelChoice(label: t("common.touch"), options: touch.options, selection: touch.selection, wide: true) { act(.touch($0)) }
                }
            }
            if let k = facts.autoKeyboard {
                PanelRow(name: t("common.openTheKeyboardAutomatically"), help: k.help, ruled: facts.touch != nil) { PanelSwitch(label: t("common.openTheKeyboardAutomatically"), on: k.on, enabled: k.enabled) { act(.autoKeyboard($0)) } }
            }
            if let pad = facts.screenPad {
                PanelStack(name: t("common.onScreenController"), low: true) {
                    PanelChoice(label: t("common.onScreenController"), options: pad.options, selection: pad.selection, wide: true) { act(.screenPad($0)) }
                }
            }
            if let mouse = facts.mouse {
                PanelStack(name: t("common.mouse"), help: t("souris.autoSwitchesToTheGame"), ruled: facts.touch != nil) {
                    PanelChoice(label: t("common.mouse"), options: mouse.options, selection: mouse.selection, wide: true) { act(.mouse($0)) }
                }
            }
            if let pen = facts.pen {
                if finger != nil {
                    PanelStack(name: t("common.pen"), low: true) { PanelChoice(label: t("common.pen"), options: pen.options, selection: pen.selection, wide: true) { act(.pen($0)) } }
                } else {
                    PanelRow(name: t("common.pen")) { PanelChoice(label: t("common.pen"), options: pen.options, selection: pen.selection) { act(.pen($0)) }.fixedSize() }
                }
            }
            if let h = facts.haptics {
                PanelRow(name: t("common.hapticFeedback")) { PanelSwitch(label: t("common.hapticFeedback"), on: h) { act(.haptics($0)) } }
            }
            if let c = facts.controlIsCommand {
                PanelRow(name: t("common.ctrlActsAs"), help: t("ctrlCmd.copyPasteAndTheMacs")) { PanelSwitch(label: t("common.ctrlActsAs"), on: c) { act(.controlIsCommand($0)) } }
            }
            if let full = facts.immersive {
                PanelStack(name: t("common.immersiveMode"), help: full.help, warns: full.warns) {
                    PanelChoice(label: t("common.immersiveMode"), options: full.options, selection: full.selection, wide: true) { act(.immersive($0)) }
                }
            }
            if let menu = facts.menu {
                PanelStack(name: t("common.sessionMenu")) {
                    HStack(spacing: 7.5 * u) {
                        MenuPreview(bar: true, on: menu == 0, title: t("sessionMenu.topBar")) { act(.menu(0)) }
                        MenuPreview(bar: false, on: menu == 1, title: t("sessionMenu.floatingButton")) { act(.menu(1)) }
                    }
                }
            }
            if let c = facts.clipboard {
                PanelRow(name: t("common.sharedClipboard"), help: facts.clipboardHelp) { PanelSwitch(label: t("common.sharedClipboard"), on: c) { act(.clipboard($0)) } }
            }
            if !facts.pads.isEmpty || facts.padsRefused != nil {
                VStack(alignment: .leading, spacing: 0) {
                    KNText(t("common.controllers"), .part).accessibilityAddTraits(.isHeader)
                    if let no = facts.padsRefused { KNText(no, .custom(13.2, leading: 1.35), color: kn.warn).padding(.top, 9.24 * u) }
                    ForEach(facts.pads) { pad in padRow(pad) }
                    if let page = facts.padPage { PanelButton(title: page, icon: .pad, kind: .bare) { act(.pads) }.padding(.leading, -11.64 * u).knRow() }
                }
                .padding(.top, 12 * u + 1)
                .frame(maxWidth: .infinity, alignment: .leading)
                .overlay(alignment: .top) { if !sizes.tele { PanelHair(ink: SessionInk.hair) } }
            }
            ForEach(facts.switches) { w in
                PanelRow(name: w.name, help: w.help, ruled: w.id != facts.switches.first?.id) { PanelSwitch(label: w.name, on: w.on) { act(.flip(w.id, $0)) } }
            }
            if sizes.tele {
                HStack(spacing: 7.5 * u) {
                    if facts.typing { PanelButton(title: t("tvMouse.typeText"), icon: .texte) { act(.type) } }
                    if facts.shortcuts { PanelButton(title: t("common.shortcuts"), icon: .aide) { act(.shortcuts) } }
                }
                .padding(.top, 15 * u)
                .knRow()
            }
        }
        .knRow()
    }

    private func padRow(_ pad: ControlsFacts.Pad) -> some View {
        let open = openPad == pad.id
        return VStack(alignment: .leading, spacing: 0) {
            KNPressable(action: { withAnimation(.easeOut(duration: KN.Motion.expandOpen / 1000)) { openPad = open ? nil : pad.id } }, radius: 8, focusGap: -3) { s in
                HStack(spacing: 12 * u) {
                    KNIcon(.pad, side: 20.1 * u, color: s.lit ? SessionInk.onLit : SessionInk.quiet)
                    VStack(alignment: .leading, spacing: 0) {
                        KNText(pad.name, .rowName, color: s.lit ? SessionInk.onLit : nil, maxLines: finger == nil ? 1 : nil)
                        KNText(pad.detail, .custom(13.2, leading: 1.3), color: s.lit ? SessionInk.onLit : SessionInk.quiet, maxLines: finger == nil ? 1 : nil)
                    }
                    .layoutPriority(1)
                    Spacer(minLength: 0)
                    KNIcon(.bas, side: 19.1 * u, color: s.lit ? SessionInk.onLit : SessionInk.quiet).rotationEffect(.degrees(open ? 180 : 0))
                }
                .padding(.vertical, 5.25 * u).padding(.horizontal, 9 * u)
                .frame(minHeight: sizes.pad)
                .background(s.lit ? SessionInk.lit : s.hover ? SessionInk.soft : .clear, in: RoundedRectangle(cornerRadius: 8))
            }
            .padding(.horizontal, -9 * u)
            .accessibilityLabel(Text(verbatim: "\(pad.name), \(pad.detail)"))
            if open {
                VStack(alignment: .leading, spacing: 0) {
                    if let seen = pad.seen {
                        VStack(alignment: .leading, spacing: 5.25 * u) {
                            PanelLabel(name: t("common.controllerSeenByGames"), help: seen.help)
                            PanelChoice(label: t("common.controllerSeenByGames"), options: seen.options, selection: seen.selection, wide: true) { act(.padSeen(pad.id, $0)) }
                        }
                        .padding(.top, (sizes.tele ? 3.8 : 1.5) * u).padding(.bottom, (sizes.tele ? 3.8 : 7.5) * u)
                        if !pad.features.isEmpty { FeatureList(features: pad.features) }
                    } else if pad.xbox {
                        KNText(t("gamepadView.gamesSeeItAsAn"), .custom(13.8, leading: 1.35), color: SessionInk.quiet).padding(.top, 6.9 * u).padding(.bottom, 4.14 * u)
                    }
                }
                .padding(.bottom, 7.5 * u)
                .transition(.opacity)
            }
        }
    }
}

extension ControlsFacts.Pad {
    /// La manette d'après le cœur (`padChoice`) : ce que les jeux en voient, et ce qui
    /// marche. Une Station d'avant ne dit rien : sa place seule, le choix n'est pas ce que les jeux voient.
    init(id: String, player: String, name: String, told: PadReading.Pad?, view: PadView, chooses: Bool) {
        let what = told?.seen.map { ["dualsense": t("gamepadView.dualsense"), "dualshock4": "DualShock 4"][$0] ?? t("gamepadView.xbox") }
        let colon = LanguageChoice.effective == "fr" ? "\u{202F}: " : ": "
        self.init(id: id, name: name, detail: [player, what.map { t("gamepadView.seenByGames") + colon + $0 }].compactMap { $0 }.joined(separator: " · "))
        xbox = told?.seen == "xbox"
        guard chooses else { return }
        let help = [PadView.auto: "theDualsenseForGamesThat", .dualsense: "gamesShowTheDualsenseButtons", .xbox: "forGamesThatOnlyKnow"][view.shown] ?? ""
        seen = .init(options: PadView.choices.map { .init(id: $0.rawValue, title: t("gamepadView.\($0.rawValue)")) }, selection: view.shown.rawValue, help: t("gamepadViewHelp.\(help)"))
        features = (told?.told ?? []).compactMap { f in
            f.name.map { ($0, f.works ? nil : f.why == "xbox" ? t("gamepadFeatures.notAsXbox") : String(localized: "pas sur cet ordinateur"), f.works) }
        }
    }
}

extension PadReading.Feature {
    /// nil : une clé que cette version ne connaît pas.
    var name: String? {
        switch key {
        case "gyroscope", "touchpad", "adaptiveTriggers", "hdRumble": t("gamepadFeatures.\(key)")
        case "lightbar": String(localized: "Lumière")
        default: nil
        }
    }
}

private struct FeatureList: View {
    let features: [(name: String, note: String?, works: Bool)]
    @Environment(\.kn) private var kn
    @Environment(\.sessionSizes) private var sizes
    @Environment(\.knUnit) private var u
    @Environment(\.sessionTouch) private var finger
    var body: some View {
        Group {
            // À la télé, une rangée grandit quand un nom passe à la ligne.
            if sizes.tele {
                VStack(spacing: 0) {
                    ForEach(Array(stride(from: 0, to: features.count, by: 2)), id: \.self) { i in
                        HStack(spacing: 15 * u) { item(features[i]); if i + 1 < features.count { item(features[i + 1]) } else { Color.clear.frame(maxWidth: .infinity, maxHeight: 0) } }
                    }
                }
            } else {
                Grid(alignment: .leading, horizontalSpacing: 15 * u, verticalSpacing: 0) {
                    ForEach(Array(stride(from: 0, to: features.count, by: 2)), id: \.self) { i in
                        GridRow {
                            item(features[i])
                            if i + 1 < features.count { item(features[i + 1]) }
                        }
                    }
                }
            }
        }
        .padding(.top, 3 * u).padding(.bottom, 4.5 * u)
    }
    private func item(_ f: (name: String, note: String?, works: Bool)) -> some View {
        HStack(spacing: 7.755 * u) {
            KNIcon(f.works ? .ok : .non, side: 16.25 * u, color: f.works ? kn.ok : SessionInk.quiet)
            if finger != nil || sizes.tele {
                // Une demi-largeur de téléphone, la télé : le nom et sa raison passent à la ligne, le tiroir garde sa largeur.
                KNText("*\(f.name)*" + (f.note.map { " " + $0 } ?? ""), .custom(14.1, leading: 1.35), color: SessionInk.quiet, wrap: .plain, bold: 400, strong: f.works ? kn.text : SessionInk.quiet)
            } else {
                KNText(f.name, .custom(14.1, leading: 1.35), color: f.works ? kn.text : SessionInk.quiet, maxLines: 1).fixedSize()
            }
            if finger == nil, !sizes.tele, let note = f.note { KNText(note, .custom(12.97, leading: 1.35), color: SessionInk.quiet, maxLines: 1).padding(.leading, -3.8 * u) }
        }
        .frame(maxWidth: .infinity, minHeight: sizes.tele ? sizes.row * 46 / 74 : 32, alignment: .leading)
        .accessibilityElement(children: .combine)
    }
}

/// Les deux menus de session, en tout petit : l'image dessous, la commande à sa place.
private struct MenuPreview: View {
    let bar: Bool
    let on: Bool
    let title: String
    let action: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        KNPressable(action: action, radius: 8, focusGap: -3) { s in
            VStack(spacing: 6.28 * u) {
                Canvas { ctx, _ in
                    func path(_ p: [CGPoint]) -> Path { var q = Path(); q.addLines(p); q.closeSubpath(); return q }
                    let frame = Path(CGRect(x: 0.5, y: 0.5, width: 103, height: 61))
                    ctx.fill(frame, with: .color(KN.color(0x0B1016)))
                    ctx.stroke(frame, with: .color(KN.color(KN.Fixed.sessionLine, 0.4)), lineWidth: 1)
                    ctx.fill(path([CGPoint(x: 1, y: 61), CGPoint(x: 62, y: 1), CGPoint(x: 103, y: 1), CGPoint(x: 103, y: 61)]), with: .color(KN.color(KN.Fixed.sessionLine, 0.1)))
                    var line = Path()
                    if bar {
                        ctx.fill(path([CGPoint(x: 18, y: 1), CGPoint(x: 86, y: 1), CGPoint(x: 86, y: 7), CGPoint(x: 82, y: 11), CGPoint(x: 18, y: 11)]), with: .color(KN.color(0xDCE6EA)))
                        line.move(to: CGPoint(x: 39, y: 11)); line.addLine(to: CGPoint(x: 49, y: 1))
                    } else {
                        ctx.fill(path([CGPoint(x: 8, y: 8), CGPoint(x: 19, y: 8), CGPoint(x: 19, y: 15), CGPoint(x: 15, y: 19), CGPoint(x: 8, y: 19)]), with: .color(KN.color(0xDCE6EA)))
                        line.move(to: CGPoint(x: 9.5, y: 17.5)); line.addLine(to: CGPoint(x: 17.5, y: 9.5))
                        ctx.fill(path([CGPoint(x: 23, y: 8), CGPoint(x: 48, y: 8), CGPoint(x: 48, y: 38), CGPoint(x: 44, y: 42), CGPoint(x: 23, y: 42)]), with: .color(KN.color(0xDCE6EA, 0.45)))
                    }
                    ctx.stroke(line, with: .color(kn.fill), lineWidth: 1.6)
                }
                .frame(width: 104, height: 62)
                KNText(title, .custom(13.95, weight: 560, leading: 1.35), color: on || s.hover ? .white : SessionInk.quiet, maxLines: 1)
            }
            .padding(.top, 9.765 * u).padding(.bottom, 7.67 * u)
            .frame(maxWidth: .infinity)
            .background(on ? SessionInk.chosen : .clear, in: RoundedRectangle(cornerRadius: 8))
            .overlay { RoundedRectangle(cornerRadius: 8).strokeBorder(on ? kn.accent : SessionInk.line, lineWidth: on ? 2 : 1) }
        }
        .accessibilityLabel(Text(verbatim: title))
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

// MARK: - Ordinateur

struct ComputerFacts {
    struct Display: Identifiable { let id: UInt32; let name: String; let size: String }
    struct Other: Identifiable {
        let id: UUID
        let name: String
        var state: String
        let tint: KN.Tint
        var alive: Bool
        /// Ouvrir, Afficher, Réveiller ; nil : rien à faire pour l'instant.
        var action: String?
    }
    var name: String
    var displays: [Display]
    var shown: UInt32?
    /// « À la taille de cet écran », « Remettre 2560 × 1440 ».
    var offers: [(id: String, title: String)] = []
    var others: [Other]
    var full = false
    /// « Ajouter un écran » : cet ordinateur sait le faire, et n'en a pas déjà un.
    var canAdd = false
    /// Qui la regarde de son accueil, chacun avec « Arrêter ».
    var watchers: [NearLeaving] = []
    /// « Continuer sur… » : cette session peut passer à un autre appareil.
    var canContinue = false
    /// L'appareil qui en est un, et son côté.
    var added: (name: String, side: String)?
}

enum ComputerAction { case display(UInt32), offer(String), addDisplay, removeDisplay, elsewhere, stopWatcher(String), other(UUID), settings }

struct ComputerPanel: View {
    let facts: ComputerFacts
    var maxHeight: CGFloat = 722
    let close: () -> Void
    let act: (ComputerAction) -> Void
    @Environment(\.kn) private var kn
    @Environment(\.sessionTouch) private var touch
    @Environment(\.sessionSizes) private var sizes
    @Environment(\.knUnit) private var u
    private var screen: (first: CGFloat, other: CGFloat) { sizes.tele ? (81, 81) : (90, 72) }

    var body: some View {
        SessionPanel(title: facts.name, maxHeight: maxHeight, close: close) {
            VStack(alignment: .leading, spacing: 0) {
                if !facts.displays.isEmpty || facts.canAdd {
                    KNText(t("displays.displayShown"), .part).knPiece().accessibilityAddTraits(.isHeader)
                    DisplayRow(gap: 9 * u) {
                        ForEach(Array(facts.displays.enumerated()), id: \.element.id) { i, d in display(d, first: i == 0) }
                        if facts.canAdd { addDisplay }
                    }
                    .padding(.top, 9 * u).padding(.bottom, 15 * u).knRow().knPiece()
                }
                ForEach(facts.watchers, id: \.id) { w in
                    PanelRow(name: w.name, help: Near.word("watches_help")) { PanelButton(title: Near.word("watches_stop")) { act(.stopWatcher(w.id)) } }
                }
                if let a = facts.added {
                    PanelRow(name: a.name, help: a.side) { PanelButton(title: t("displays.remove")) { act(.removeDisplay) } }
                }
                if !facts.offers.isEmpty {
                    Flow(spacing: 7.5 * u, line: 7.5 * u) { ForEach(facts.offers, id: \.id) { o in PanelButton(title: o.title) { act(.offer(o.id)) } } }.padding(.bottom, 9 * u).knRow()
                }
                if facts.canContinue {
                    if touch != nil {
                        PanelStack(name: t("continueOn.continueOn"), help: Near.word("continue_help"), low: true) { PanelButton(title: t("continueOn.choose"), wide: true) { act(.elsewhere) } }
                    } else {
                        PanelRow(name: t("continueOn.continueOn"), help: Near.word("continue_help")) { PanelButton(title: t("continueOn.choose")) { act(.elsewhere) } }
                    }
                }
                if !facts.others.isEmpty {
                    KNText(t("displays.yourOtherComputers"), .part).knPiece().accessibilityAddTraits(.isHeader).padding(.top, facts.canContinue ? 16.5 * u : 0)
                    VStack(spacing: 0) { ForEach(Array(facts.others.enumerated()), id: \.element.id) { i, o in other(o, ruled: i > 0).knPiece() } }.padding(.top, 5.25 * u)
                    if facts.full { KNText(t("displays.fourComputersAtMostAt"), .custom(13.2, leading: 1.35), color: SessionInk.quiet).padding(.top, 9.24 * u) }
                }
                PanelButton(title: t("displays.yourComputer"), icon: .reglages, kind: .bare) { act(.settings) }
                    .padding(.top, (facts.full ? 15 : facts.others.isEmpty ? 0 : 4.5) * u).padding(.leading, facts.full ? 0 : -12 * u).padding(.bottom, facts.full ? 0 : -6 * u).knRow()
            }
        }
    }

    private func display(_ d: ComputerFacts.Display, first: Bool) -> some View {
        let on = d.id == facts.shown
        return KNPressable(action: { act(.display(d.id)) }, radius: 6, focusGap: 2) { s in
            VStack(spacing: 0) {
                KNText(d.name, .custom(15, weight: 600, leading: 1.2), color: s.lit ? SessionInk.onLit : nil, maxLines: 1)
                KNText(d.size, .figure(12), color: s.lit ? SessionInk.onLit : SessionInk.quiet, maxLines: 1)
            }
            .frame(maxWidth: .infinity, minHeight: (first ? screen.first : screen.other) * u, maxHeight: (first ? screen.first : screen.other) * u)
            // Le repère passe sous la vitre de l'écran, comme dans les maquettes.
            .background {
                let shape = RoundedRectangle(cornerRadius: 6)
                if s.lit { shape.fill(SessionInk.lit) } else { ZStack {
                    if on { shape.fill(SessionInk.chosen); shape.strokeBorder(kn.accent, lineWidth: 2) }
                    shape.fill(.black.opacity(0.3))
                    shape.strokeBorder(KN.color(KN.Fixed.sessionLine, s.hover ? 0.5 : 0.32), lineWidth: 1.5)
                } }
            }
        }
        .layoutValue(key: DisplayRow.Share.self, value: first ? (120 * u, 1.3) : (96 * u, 1))
        .knNamed("écran/\(d.id)")
        .accessibilityLabel(Text(verbatim: "\(d.name), \(d.size)"))
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    private var addDisplay: some View {
        KNPressable(action: { act(.addDisplay) }, radius: 6, focusGap: 2) { s in
            VStack(spacing: 2.76 * u) {
                KNIcon(.plus, side: 18.49 * u, color: s.lit ? SessionInk.onLit : s.hover ? .white : kn.textSecond)
                KNText(t("displays.addADisplay"), .custom(13.8, weight: 560, leading: 1.2), color: s.lit ? SessionInk.onLit : s.hover ? .white : kn.textSecond, align: .center)
            }
            .padding(.horizontal, 5.6 * u)
            .frame(maxWidth: .infinity, minHeight: 66.24 * u, maxHeight: 66.24 * u)
            .background(s.lit ? SessionInk.lit : s.hover ? SessionInk.soft : .clear, in: RoundedRectangle(cornerRadius: 6))
            .overlay { RoundedRectangle(cornerRadius: 6).inset(by: 0.5).stroke(KN.color(KN.Fixed.sessionLine, 0.4), style: StrokeStyle(lineWidth: 1, dash: [3, 3])) }
        }
        .layoutValue(key: DisplayRow.Share.self, value: (82.8 * u, 1))
    }

    private func other(_ o: ComputerFacts.Other, ruled: Bool) -> some View {
        HStack(spacing: 13.5 * u) {
            KNMiniBlock(side: sizes.block, alive: o.alive).environment(\.kn, kn.with(tint: o.tint))
            VStack(alignment: .leading, spacing: 0) {
                KNText(o.name, .custom(15, weight: 600, leading: 1.25), maxLines: 1)
                KNText(o.state, .custom(13.5, leading: 1.5), color: SessionInk.quiet, maxLines: 1).offset(y: 1)
            }
            Spacer(minLength: 0)
            if let a = o.action { PanelButton(title: a) { act(.other(o.id)) } }
        }
        .frame(minHeight: sizes.computer)
        .overlay(alignment: .top) { if ruled { PanelHair(ink: SessionInk.hair) } }
        .knRow()
        .accessibilityElement(children: .contain)
    }
}

/// Les écrans côte à côte, posés sur la même ligne : chacun sa base et sa part du reste.
private struct DisplayRow: Layout {
    struct Share: LayoutValueKey { static let defaultValue: (base: CGFloat, grow: CGFloat) = (96, 1) }
    let gap: CGFloat
    private func widths(_ subviews: Subviews, _ width: CGFloat) -> [CGFloat] {
        let s = subviews.map { $0[Share.self] }, rest = width - gap * CGFloat(max(0, s.count - 1)) - s.reduce(0) { $0 + $1.base }
        let grow = s.reduce(0) { $0 + $1.grow }
        return s.map { rest >= 0 ? $0.base + rest * $0.grow / max(1, grow) : $0.base + rest * $0.base / max(1, s.reduce(0) { $0 + $1.base }) }
    }
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        CGSize(width: proposal.width ?? 379.5, height: subviews.map { $0.sizeThatFits(ProposedViewSize(width: 100, height: nil)).height }.max() ?? 0)
    }
    func placeSubviews(in b: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var x = b.minX
        for (v, w) in zip(subviews, widths(subviews, b.width)) {
            v.place(at: CGPoint(x: x, y: b.maxY), anchor: .bottomLeading, proposal: ProposedViewSize(width: w, height: nil))
            x += w + gap
        }
    }
}
