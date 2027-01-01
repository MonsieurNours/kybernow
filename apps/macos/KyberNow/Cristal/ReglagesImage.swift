// La rubrique « Image » : les quatre profils, ce qu'ils choisissent, ce qui
// vaut quel que soit le profil, et la vitre qui montre la différence.

import CoreImage
import KyberKit
import SwiftUI

// La télé a sa propre page (ReglagesTV.swift) : ici, seulement les calculs et l'image d'exemple.
#if !os(tvOS)
struct RgImagePage: View {
    let desk: ComputerDesk
    @State private var text = false
    /// Le débit pendant que l'on tient la poignée.
    @State private var held: Int?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.rgPageHeight) private var page
    @Environment(\.rgPhone) private var phone

    private var live: ComputerDesk {
        guard let held else { return desk }
        var d = desk
        if let p = d.settings.profile { (d.settings.profileBase, d.settings.profile) = (p, nil) }
        d.settings.bitrateMbps = held
        return d
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            RgProfiles(desk: desk).knPiece(settles: true)
            if phone {
                KNText(rg("profils.phrases.\([Profile.jeu, .bureau, .max, .auto].firstIndex(of: desk.base ?? .jeu) ?? 0)"), .custom(16), color: kn.textSecond).padding(.top, 10 * u).knPiece(settles: true)
                RgGlass(picture: live.picture, screen: live.screen, text: text, name: live.name, size: CGSize(width: 350, height: 168))
                    .padding(EdgeInsets(top: 6 * u, leading: 20 * u, bottom: 8 * u, trailing: 20 * u)).background(kn.background).padding(.horizontal, -20 * u)
                    .modifier(RgPinned()).padding(.top, 8 * u).zIndex(4)
                changes
                RgGroup(title: rg("groupes.0"))
                RgList(rows: chosen, tight: true)
                RgGroup(title: rg("groupes.1"))
                RgList(rows: always, tight: true)
            } else { HStack(alignment: .top, spacing: 36 * u) {
                VStack(alignment: .leading, spacing: 0) {
                    RgGroup(title: rg("groupes.0"), top: 0)
                    RgList(rows: chosen, tight: true)
                    RgGroup(title: rg("groupes.1"))
                    RgList(rows: always, tight: true)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                aside.frame(width: 346 * u).modifier(RgSticky())
            }
            .padding(.top, 18 * u) }
        }
        .onAppear { text = desk.base == .bureau }
        .onChange(of: desk.picture.colours) { _, c in text = c == 1 }
        .onChange(of: desk.settings.profile) { _, p in if p != nil { text = p == .bureau } }
    }

    // MARK: Choisi par le profil

    private var chosen: [RgRow] {
        let c = desk.picture, s = desk.settings
        var tones: Set<Int> = []
        if !ConnectionSettings.decodes444(c.codec) { tones.insert(1) }
        if c.codec == .h264 || desk.hdrRefused != nil { tones.insert(2) }
        let why = c.codec == .h264 ? rg("couleursNon.h264") : c.codec == .av1 ? rg("couleursNon.av1") : desk.hdrShown ? desk.hdrRefused : nil
        let list = desk.hdrShown ? [0, 1, 2] : [0, 1]
        return [
            row("codec", stack: true, RgFormats(desk: desk)),
            row("debit", stack: true, RgRate(desk: live, held: $held)),
            row("couleurs", stack: true, VStack(alignment: .leading, spacing: 0) {
                RgChoice(label: rg("setting.couleurs.label"), titles: (0..<3).map { rg("value.couleurs.\($0)") }, selection: c.colours, refused: tones, order: list, wide: true, choose: colours)
                RgEffect(rg("couleursT.\(c.colours)") + (why.map { " " + $0 } ?? ""))
            }),
            row("transport", stack: true, VStack(alignment: .leading, spacing: 0) {
                RgChoice(label: rg("setting.transport.label"), titles: (0..<2).map { rg("value.transport.\($0)") }, selection: s.transport == .reliable ? 1 : 0, wide: true) { i in
                    if (i == 1) != (s.transport == .reliable) { desk.byHand { $0.transport = i == 1 ? .reliable : .fast } }
                }
                RgEffect(rg("transportT.\(s.transport == .reliable ? 1 : 0)"))
            }),
        ]
    }

    private func colours(_ i: Int) {
        if i == 2 { return desk.act(.hdr(true)) }
        if desk.settings.hdr { desk.act(.hdr(false)) }
        if (i == 1) != desk.settings.yuv444 { desk.byHand { $0.yuv444 = i == 1 } }
    }

    // MARK: Quel que soit le profil

    private var always: [RgRow] {
        let s = desk.settings, c = desk.picture, own = desk.screen
        let sameSize = s.display == .custom && s.customWidth == own.width && s.customHeight == own.height
        let size: Int? = switch s.display { case .window: 3; case .custom: sameSize ? 0 : 2; case .match: s.limit4K ? 1 : 0; case .physical: nil }
        let pace: Int? = s.display == .physical ? nil : s.display != .custom || s.customRefresh == own.hz ? 0 : s.customRefresh == 60 ? 1 : s.customRefresh == 30 ? 2 : nil
        var rows = [row("adaptatif", help: rg("setting.adaptatif.help") + (c.codec == .pyrowave ? " " + rg("debit.pause") : ""), toggle("adaptatif", s.adaptive) { on in desk.edit { $0.adaptive = on } })]
        var def = row("def", stack: true, RgChoice(label: rg("setting.def.label"), titles: (0..<4).map { rg("value.def.\($0)") }, selection: size, order: desk.device == .phone ? [0, 1, 2] : [0, 3, 1, 2], wide: true, choose: definition))
        // Écran virtuel coupé : l'ordinateur garde ses écrans. Choisir ici le rallumerait sans le dire.
        let physical = s.display == .physical
        if physical { (def.off, def.help) = (true, SettingsText.ownDefinition) }
        if size == 2 { def.below = AnyView(RgSize(desk: desk)) } else if size == 3 { def.below = AnyView(RgWindowSizes(desk: desk)) }
        rows.append(def)
        if desk.shows("agrandir") {
            var a = row("agrandir", toggle("agrandir", desk.upscale.on) { on in desk.edit { $0.upscale = on } })
            a.below = AnyView(RgUpscale(desk: desk))
            rows.append(a)
            var n = row("nettete", stack: true, HStack(spacing: 18 * u) {
                RgSlider(label: rg("setting.nettete.label"), spoken: "\(desk.upscale.sharpness)", value: Double(desk.upscale.sharpness) / 100, step: 0.05) { v, _ in desk.edit { $0.sharpness = Int((v * 20).rounded()) * 5 } }
                KNText(rg100(desk.upscale.sharpness), .custom(20, leading: 1, tracking: -0.06, mono: true), maxLines: 1).frame(minWidth: 64 * u, alignment: .trailing)
            })
            n.off = !desk.upscale.on
            rows.append(n)
        }
        var hz = row("hz", stack: true, RgChoice(label: rg("setting.hz.label"), titles: (0..<3).map { rg("value.hz.\($0)") }, selection: pace, wide: true, choose: refresh))
        if physical { (hz.off, hz.help) = (true, SettingsText.ownRefresh) }
        rows += [
            hz,
            // En session, la synchronisation ne change pas sur l'image affichée.
            row("sync", help: SettingsText.syncHelp, later: desk.inSession, stack: true, RgChoice(label: rg("setting.sync.label"), titles: (0..<2).map { rg("value.sync.\($0)") }, selection: s.vsync ? 0 : 1, wide: true) { i in desk.edit { $0.vsync = i == 0 } }),
            row("vus", stack: true, RgChoice(label: rg("setting.vus.label"), titles: (0..<3).map { rg("value.vus.\($0)") }, selection: ScreensChoice.allCases.firstIndex(of: s.screens), wide: true) { i in desk.edit { $0.screens = ScreensChoice.allCases[i] } }),
            row("garder", toggle("garder", s.keepLastImage) { on in desk.edit { $0.keepLastImage = on } }),
        ]
        return rows.filter { desk.shows($0.id) } + desk.more(.image)
    }

    private func rg100(_ n: Int) -> String { LanguageChoice.effective == "fr" ? "\(n)\u{A0}%" : "\(n)%" }

    private func row(_ id: String, help: String? = nil, later: Bool = false, stack: Bool = false, _ control: some View) -> RgRow {
        RgRow(id: id, title: rg("setting.\(id).label"), help: help ?? desk.t("setting.\(id).help"), later: later, stack: stack, beside: control is RgSwitch, control: AnyView(control))
    }
    private func toggle(_ id: String, _ on: Bool, _ change: @escaping (Bool) -> Void) -> RgSwitch { RgSwitch(label: rg("setting.\(id).label"), on: on, change: change) }

    private func definition(_ i: Int) {
        let hz = desk.screen.hz
        desk.edit {
            switch i {
            case 3: $0.display = .window
            case 2: $0.display = .custom; ($0.customWidth, $0.customHeight, $0.customRefresh) = (1920, 1080, min(60, hz))
            case 1: $0.display = .match; $0.limit4K = true
            default: $0.display = .match; $0.limit4K = false
            }
        }
    }

    private func refresh(_ i: Int) {
        let own = desk.screen
        desk.edit {
            if $0.display != .custom {
                guard i != 0 else { return }
                let size = $0.limit4K && own.width > 3840 ? (3840, 2160) : (own.width, own.height)
                ($0.display, $0.customWidth, $0.customHeight) = (.custom, size.0, size.1)
            }
            $0.customRefresh = i == 0 ? own.hz : i == 1 ? 60 : 30
            if i == 0, $0.customWidth == own.width, $0.customHeight == own.height { $0.display = .match }
        }
    }

    // MARK: Ce que ça change

    private var aside: some View {
        VStack(alignment: .leading, spacing: 0) {
            RgGlass(picture: live.picture, screen: live.screen, text: text, name: live.name)
            changes
        }
    }

    /// Sous la vitre : ce qu'elle compare, et les trois effets.
    private var changes: some View {
        let e = live.effects, c = live.picture, most = max(Double(c.mbps), Double(live.limit ?? 0), 100) * 1.12
        return VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 12 * u) {
                RgChoice(label: rg("comparison.aria"), titles: [rg("comparison.vues.0"), rg("comparison.vues.1")], selection: text ? 1 : 0, padding: 12) { text = $0 == 1 }.frame(width: phone ? 130 * u : nil)
                KNText(rg("comparison.note"), .custom(13.5, leading: 1.3), color: kn.muted)
            }
            .padding(.top, 8 * u)
            RgTitle(rg("effets.titre")).padding(.top, 18 * u).padding(.bottom, 2 * u)
            effect(rg("effets.net"), rg("effets.netT.\(e.sharpText)"), first: true) { RgRank(n: e.sharp) }
            effect(rg("effets.delai"), rg("effets.delaiT.\(e.delayText)")) { RgRank(n: e.delay, bad: e.tooMuch) }
            effect(rg("effets.debit"), live.limit != nil && e.tooMuch ? rg("debit.trop") : rg("effets.debitT.\(e.rateText)")) {
                RgGauge(value: Double(c.mbps) / most, mark: live.limit.map { Double($0) / most }, bad: e.tooMuch)
            }
        }
        .knPiece(settles: true)
    }

    private func effect(_ title: String, _ help: String, first: Bool = false, @ViewBuilder _ mark: () -> some View) -> some View {
        HStack(alignment: .top, spacing: 12 * u) {
            KNText(title, .custom(15, weight: 600), maxLines: 1).fixedSize().frame(width: 74 * u, alignment: .leading)
            VStack(alignment: .leading, spacing: 6 * u) {
                mark().padding(.top, 5 * u)
                KNText(help, .custom(14.5, leading: 1.34), color: kn.textSecond).frame(maxWidth: .infinity, minHeight: 14.5 * 2.68 * u, alignment: .topLeading)
            }
        }
        .padding(.top, 9 * u + (first ? 0 : 1)).padding(.bottom, 9 * u)
        .overlay(alignment: .top) { if !first { kn.line.frame(height: 1) } }
        .accessibilityElement(children: .combine)
    }
}

extension EnvironmentValues {
    /// La hauteur visible de la page, et ce qui en est déjà passé en haut.
    @Entry var rgPageHeight: CGFloat = 760
}

/// Reste en vue pendant que la page défile, jusqu'au bas de sa colonne.
struct RgSticky: ViewModifier {
    static let space = "rg.page"
    @State private var free: CGFloat = 0
    func body(content: Content) -> some View {
        content
            .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { free = $0 }
            .frame(maxHeight: .infinity, alignment: .top)
            .visualEffect { [free] c, geo in
                let top = geo.frame(in: .named(RgSticky.space)).minY
                return c.offset(y: min(max(0, 10 - top), max(0, geo.size.height - free)))
            }
    }
}

/// Au téléphone : la vitre reste en haut de la page pendant qu'on règle.
struct RgPinned: ViewModifier {
    func body(content: Content) -> some View {
        content.visualEffect { c, geo in c.offset(y: max(0, -geo.frame(in: .named(RgSticky.space)).minY)) }
    }
}

// MARK: - Profils

private struct RgProfiles: View {
    let desk: ComputerDesk
    @Namespace private var space
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.accessibilityReduceMotion) private var reduce
    @Environment(\.rgPhone) private var phone
    private static let all = [Profile.jeu, .bureau, .max, .auto]

    private func cell(_ i: Int, _ base: Profile, _ free: Bool) -> some View {
        let p = Self.all[i], ruled = phone ? i == 1 && (free || p != base && base != .jeu) || i == 3 && (free || p != base && base != .max)
            : i > 0 && p != base && Self.all[i - 1] != base || (free && i > 0)
        return RgProfileCell(desk: desk, index: i, profile: p, on: p == base && !free, base: p == base, ruled: ruled)
            .background { if p == base { RgProfilePlate(corner: phone ? 52 : 70, size: phone ? 126 : 170).opacity(free ? 0 : 1).matchedGeometryEffect(id: "plaque", in: space) } }
            .overlay(alignment: .bottom) { if free, p == base { kn.accent.frame(height: 3 * u) } }
            .overlay(alignment: .top) { if phone, i > 1 { kn.line.frame(height: 1) } }
    }

    var body: some View {
        let base = desk.base ?? .jeu, free = desk.settings.profile == nil
        VStack(alignment: .leading, spacing: 0) {
            Group {
                if phone {
                    VStack(spacing: 0) {
                        HStack(spacing: 0) { cell(0, base, free); cell(1, base, free) }
                        HStack(spacing: 0) { cell(2, base, free); cell(3, base, free) }
                    }
                } else { HStack(spacing: 0) { ForEach(0..<4, id: \.self) { cell($0, base, free) } } }
            }
            // Le filet passe sous la plaque du profil choisi.
            .background { let r = RoundedRectangle(cornerRadius: 14 * u, style: .circular); r.fill(kn.surface).overlay { r.strokeBorder(kn.line, lineWidth: 1) } }
            .clipShape(RoundedRectangle(cornerRadius: 14 * u, style: .circular))
            .animation(reduce ? nil : KN.Motion.markerCurve.animation(KN.Motion.markerDuration), value: base)
            .accessibilityElement(children: .contain)
            .accessibilityLabel(Text(verbatim: rg("profils.titre")))
            if free { custom(base).transition(.opacity) }
        }
    }

    private func custom(_ base: Profile) -> some View {
        let n = desk.changes, name = rg("profils.noms.\([Profile.jeu, .bureau, .max, .auto].firstIndex(of: base) ?? 0)")
        let words = desk.settings.profileBase == nil ? "" : rg("profils.depuis", ["p": name]) + ", " + (n > 1 ? rg("profils.ecart", ["x": "\(n)"]) : rg("profils.ecart1"))
        return RgControls(spacing: 8) {
            KNText(rg("profils.perso"), .custom(15, weight: 620), color: kn.accent, maxLines: 1)
            KNText(words, .custom(15), color: kn.muted, maxLines: phone ? nil : 1)
            if !phone { Spacer(minLength: 0) }
            if desk.settings.profileBase != nil { KNButton(rg("profils.revenir", ["p": name]), icon: .retour, size: .small) { desk.act(.profile(base)) } }
        }
        .padding(.top, 10 * u)
    }
}

private struct RgProfilePlate: View {
    var corner: CGFloat = 70
    var size: CGFloat = 170
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        KN.color(0x090D14)
            .overlay(alignment: .bottomTrailing) {
                KNImage("d-\(kn.tint == .glacier ? "glacier" : "spectre")-nuit")
                    .frame(width: size * u, height: size * u)
                    .frame(width: corner * u, height: corner * u, alignment: .bottomTrailing)
                    .clipShape(RgCorner())
                    .overlay { Path { $0.move(to: CGPoint(x: 0, y: corner * u)); $0.addLine(to: CGPoint(x: corner * u, y: 0)) }.stroke(kn.tint == .glacier ? KN.color(0xF1FBFF) : KN.color(0xF4F1FF), lineWidth: 2.2 * u) }
                    .clipped()
            }
            .clipShape(RoundedRectangle(cornerRadius: 14 * u, style: .circular))
    }
}

struct RgCorner: Shape {
    func path(in r: CGRect) -> Path { var p = Path(); p.addLines([CGPoint(x: r.maxX, y: r.minY), CGPoint(x: r.maxX, y: r.maxY), CGPoint(x: r.minX, y: r.maxY)]); p.closeSubpath(); return p }
}

private struct RgProfileCell: View {
    let desk: ComputerDesk
    let index: Int
    let profile: Profile
    let on: Bool
    let base: Bool
    let ruled: Bool
    @Environment(\.rgPhone) private var phone
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private var lines: [String] {
        guard let s = desk.settings(for: profile) else { return [rg("profils.aTester")] }
        let p = desk.picture(s)
        return ["\(LinkFormat.codec(p.codec)) · \(RgRate.grouped(p.mbps)) Mbit/s", rg("value.couleurs.\(p.colours)") + " · " + rg("value.transport.\(p.reliable ? 1 : 0)")]
    }

    var body: some View {
        let ink = on ? KN.color(0xE3EDF0) : kn.text, soft = on ? KN.color(0xC3CFD8) : kn.muted, mono = on ? KN.color(0xC3CFD8) : kn.textSecond
        KNPressable(action: { desk.act(.profile(profile)) }, radius: 14 * u, focusGap: -4) { s in
            VStack(alignment: .leading, spacing: 0) {
                KNText(rg("profils.noms.\(index)"), .custom(phone ? 18 : 21, weight: 660, width: 120, leading: 1.1, tracking: -0.02), color: ink, maxLines: 1)
                if !phone { KNText(rg("profils.phrases.\(index)"), .custom(14.5, leading: 1.3), color: soft).frame(maxWidth: 195.75 * u, alignment: .leading).padding(.top, 6 * u) }
                Spacer(minLength: 8 * u)
                VStack(alignment: .leading, spacing: 3 * u) { ForEach(lines, id: \.self) { KNText($0, .custom(phone ? 12 : 12.5, leading: 1.3, tracking: -0.07, mono: true), color: mono, maxLines: 1).fixedSize() } }
            }
            .padding(phone ? EdgeInsets(top: 12 * u, leading: 14 * u, bottom: 11 * u, trailing: 6 * u) : EdgeInsets(top: 14 * u, leading: 18 * u, bottom: 13 * u, trailing: 14 * u))
            .frame(maxWidth: .infinity, minHeight: (phone ? 92 : 134) * u, alignment: .topLeading)
            .background { if s.hover, !on { kn.text.opacity(0.04) } }
            .overlay(alignment: .leading) { if ruled { kn.line.frame(width: 1).padding(.vertical, 18 * u) } }
        }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

// MARK: - Format et débit

private struct RgFormats: View {
    let desk: ComputerDesk
    @Environment(\.rgPhone) private var phone
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        let s = desk.settings, c = desk.picture, auto = s.profile != nil || desk.sameCodec
        let base = desk.settings(for: desk.base ?? .jeu).map(desk.picture)?.codec
        let words = base == .pyrowave ? 2 : (desk.base == .max || desk.base == .auto) && desk.pyrowave && !desk.wired ? 1 : 0
        let list: [(VideoCodec?, String, String, String?)] = [
            (nil, rg("formats.auto"), rg("formats.autoT.\(words)"), nil), (.hevc, "HEVC", rg("formats.hevc"), desk.refused["hevc"]), (.h264, "H.264", rg("formats.h264"), desk.refused["h264"]),
            (.av1, "AV1", rg("formats.av1"), desk.refused["av1"]), (.pyrowave, "PyroWave", rg("formats.pyrowave"), desk.refused["pyrowave"])]
        VStack(alignment: .leading, spacing: 0) {
            ForEach(Array(list.enumerated()), id: \.offset) { _, f in
                line(f.1, f.3 ?? f.2, on: f.0 == nil ? auto : !auto && s.codec == f.0, refused: f.3 != nil) { pick(f.0) }
            }
            if c.codec == .pyrowave, !desk.wired { RgWarn(rg(desk.link == .relay ? "formats.relais" : "formats.wifi")).padding(.top, 10 * u) }
            if c.codec == .pyrowave || c.codec == .av1 { KNText(rg("formats.video"), .custom(14.5, leading: 1.35), color: kn.muted).padding(.top, 8 * u) }
        }
    }

    private func line(_ name: String, _ help: String, on: Bool, refused: Bool, _ pick: @escaping () -> Void) -> some View {
        KNPressable(action: pick, radius: 8 * u) { s in
            HStack(spacing: 10 * u) {
                RgBox(on: on, refused: refused).frame(width: (phone ? 18 : 20) * u, alignment: .leading)
                KNText(name, .custom(15.5, weight: refused ? 500 : 620), color: refused ? kn.muted : kn.text, maxLines: 1).frame(width: (phone ? 78 : 92) * u, alignment: .leading)
                KNText(help, .custom(14.5, leading: 1.32), color: on ? kn.textSecond : kn.muted).frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(.horizontal, 10 * u).padding(.vertical, 4 * u).frame(minHeight: (phone ? 54 : 44) * u)
            .background {
                let r = RoundedRectangle(cornerRadius: 8 * u, style: .circular)
                r.fill(on || s.hover ? kn.surface : .clear).overlay { if on { r.strokeBorder(kn.line, lineWidth: 1) } }
            }
        }
        .padding(.horizontal, -10 * u)
        .disabled(refused)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    private func pick(_ codec: VideoCodec?) {
        guard let codec else {
            // Le format du profil : le seul écart, s'il y en avait un, disparaît.
            guard desk.settings.profile == nil, let p = desk.settings.profileBase, let s = desk.settings(for: p) else { return }
            return desk.byHand { $0.codec = s.codec; if !$0.pyroRate, $0.pyrowaveRateFollows { $0.bitrateMbps = s.bitrateMbps }; $0.pyrowaveRateFollows = false }
        }
        let m = desk.mode(desk.settings)
        desk.byHand {
            let was = $0.codec
            $0.codec = codec
            if !ConnectionSettings.decodes444(codec) { $0.yuv444 = false }
            // PyroWave demande dix fois plus de débit : on suit, dans un sens comme dans l'autre.
            guard (was == .pyrowave) != (codec == .pyrowave) else { return }
            $0.bitrateMbps = codec == .pyrowave ? PyroWaveRules.mbps(width: m.w, height: m.h, refresh: m.hz, yuv444: $0.yuv444) : min(300, ConnectionSettings.bitrateRange(codec).upperBound)
            $0.pyrowaveRateFollows = codec == .pyrowave
        }
    }
}

#endif

extension ComputerDesk {
    /// « Personnalisé », mais le format est celui du profil.
    var sameCodec: Bool { settings.profile == nil && settings.profileBase.flatMap { settings(for: $0) }.map { $0.codec == settings.codec } ?? false }
    /// Ce qui agrandit l'image reçue.
    /// Éteint sans choix de la personne : pourquoi.
    var upscaleHeld: String? { demoUpscale == nil ? settings.upscaleHeld?.help : nil }
    var upscale: (on: Bool, sharpness: Int) { demoUpscale ?? (settings.upscales, settings.sharpness) }
}

#if !os(tvOS)
struct RgRate: View {
    let desk: ComputerDesk
    @Binding var held: Int?
    @Environment(\.rgPhone) private var phone
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    /// « 1 250 » : un millier se lit.
    static func grouped(_ n: Int) -> String {
        n < 1000 ? "\(n)" : "\(n / 1000)" + (LanguageChoice.effective == "fr" ? "\u{202F}" : ",") + String(format: "%03d", n % 1000)
    }

    private func again(_ own: Int) -> some View {
        KNPressable(action: { desk.byHand { $0.bitrateMbps = desk.usualBase; $0.pyrowaveRateFollows = $0.codec == .pyrowave } }) { _ in
            KNText(rg("debit.reprendre", ["x": Self.grouped(own)]), .custom(14.5, weight: 600, leading: 1.3), color: kn.accent, maxLines: 1).frame(minHeight: 44 * u)
        }
    }

    var body: some View {
        let c = desk.picture, s = desk.settings, range = ConnectionSettings.bitrateRange(c.codec), lo = Double(range.lowerBound), hi = Double(range.upperBound)
        let place = { (v: Double) in min(1, max(0, log(max(lo, v) / lo) / log(hi / lo))) }
        let name = rg("profils.noms.\([Profile.jeu, .bureau, .max, .auto].firstIndex(of: desk.base ?? .jeu) ?? 0)")
        let own = desk.usualRate, byHand = s.profile == nil && c.mbps != own
        let warn = desk.limit.map { c.mbps > $0 } == true ? rg("debit.trop") : desk.link == .wifi && c.codec != .pyrowave && c.mbps > 300 ? rg("debit.exces") : nil
        VStack(alignment: .leading, spacing: 0) {
            // Au téléphone, « Reprendre » suit s'il tient, sinon il passe dessous.
            let head = HStack(alignment: .firstTextBaseline, spacing: 8 * u) {
                KNText(Self.grouped(c.mbps), .custom(32, leading: 1.2, tracking: -0.07, mono: true), maxLines: 1)
                KNText("Mbit/s", .custom(15, leading: 1.2, tracking: -0.03, mono: true), maxLines: 1)
                KNText(byHand ? rg("debit.main") : desk.sameCodec || s.profile != nil ? rg("debit.choisi", ["p": name]) : rg("debit.pour", ["p": LinkFormat.codec(c.codec)]), .custom(14.5, weight: 500, leading: 1.3), color: kn.muted, maxLines: 1).padding(.leading, 8 * u)
            }
            let line = HStack(alignment: .firstTextBaseline, spacing: 8 * u) {
                head
                if byHand { if phone { again(own) } else { Spacer(minLength: 0); again(own) } }
            }
            if byHand, phone {
                ViewThatFits(in: .horizontal) {
                    line.fixedSize(horizontal: true, vertical: false).frame(minHeight: 44 * u, alignment: .top)
                    VStack(alignment: .leading, spacing: 0) { head.frame(minHeight: 44 * u, alignment: .top); again(own) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            } else {
                line.frame(maxWidth: .infinity, minHeight: 44 * u, alignment: .topLeading)
            }
            ZStack(alignment: .topLeading) {
                RgSlider(label: rg("setting.debit.label"), spoken: "\(c.mbps) Mbit/s", value: place(Double(c.mbps)), limit: desk.limit.map { place(Double($0)) } ?? 1) { v, done in
                    let step = Double(max(1, ConnectionSettings.bitrateStep)), mbps = max(range.lowerBound, Int((lo * pow(hi / lo, v) / step).rounded() * step))
                    held = done ? nil : mbps
                    if done { desk.byHand { $0.bitrateMbps = CoreValues.clampManual(mbps, codec: $0.codec); $0.pyrowaveRateFollows = false } }
                }
                GeometryReader { g in
                    // Étroit, « 1 000 » toucherait « 2 500 ».
                    let marks = hi > 500 ? (phone ? [5, 50, 250, 2500] : [5, 50, 250, 1000, 2500]) : [5, 20, 50, 100, 250, 500]
                    ForEach(marks, id: \.self) { m in
                        KNText(Self.grouped(m), .custom(12.5, leading: 1, tracking: -0.04, mono: true), color: kn.muted, maxLines: 1).fixedSize()
                            .alignmentGuide(.leading) { d in m == marks.first ? 0 : m == marks.last ? d.width : d.width / 2 }
                            .frame(width: 0, alignment: .leading)
                            .offset(x: g.size.width * place(Double(m)), y: 44 * u)
                    }
                }
                .allowsHitTesting(false).accessibilityHidden(true)
            }
            .frame(height: 66 * u, alignment: .top)
            if let warn { RgWarn(warn).padding(.top, 10 * u) }
            if let n = desk.rateNote { RgHelp(n, size: 14.5).padding(.top, 8 * u) }
            HStack(spacing: 18 * u) {
                VStack(alignment: .leading, spacing: 0) {
                    if let l = desk.limit {
                        KNText(rg("debit.limite", ["x": Self.grouped(l)]), .custom(15, weight: 620, leading: 1.35))
                        if let d = desk.limitDate { KNText(rg("debit.limiteD", ["date": d]), .custom(15, leading: 1.35), color: kn.muted) }
                    } else {
                        KNText(rg("debit.jamais"), .custom(15, leading: 1.35), color: kn.muted)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                KNButton(rg(desk.limit == nil ? "debit.tester" : "debit.refaire"), size: .small) { desk.act(.test) }.fixedSize().knCommand("test")
            }
            .padding(.top, 6 * u)
        }
    }
}

#endif

extension ComputerDesk {
    /// Le débit que le profil aurait donné, dans ce format et à cette taille.
    var usualRate: Int {
        guard let p = base, var s = settings(for: p) else { return picture.mbps }
        (s.display, s.customWidth, s.customHeight, s.customRefresh, s.limit4K) = (settings.display, settings.customWidth, settings.customHeight, settings.customRefresh, settings.limit4K)
        let m = mode(s)
        if settings.codec == .pyrowave, s.codec != .pyrowave { return PyroWaveRules.mbps(width: m.w, height: m.h, refresh: m.hz, yuv444: settings.yuv444) }
        return picture(s).mbps
    }
    /// Le même, tel qu'il se garde : réglé à la main, il ne se cale plus sur la taille.
    var usualBase: Int { usualRate }
}

#if !os(tvOS)
/// La définition sur mesure : deux nombres et trois raccourcis.
private struct RgSize: View {
    let desk: ComputerDesk
    @State private var w = ""
    @State private var h = ""
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        VStack(alignment: .leading, spacing: 8 * u) {
            RgControls(spacing: 8) {
                KNField(title: rg("customResolution.width"), text: $w, height: 44, mono: true, submit: keep).frame(width: 104 * u)
                KNField(title: rg("customResolution.height"), text: $h, height: 44, mono: true, submit: keep).frame(width: 104 * u)
                ForEach([("1080p", 1920, 1080), ("1440p", 2560, 1440), ("4K", 3840, 2160)], id: \.0) { n, a, b in
                    KNButton(n, size: .small) { desk.edit { ($0.customWidth, $0.customHeight) = (a, b) } }
                }
            }
            KNText(rg("customResolution.aide"), .custom(14.5), color: kn.muted)
        }
        .padding(.top, 4 * u)
        .onAppear(perform: read)
        .onChange(of: desk.settings.customWidth) { _, _ in read() }
        .onChange(of: desk.settings.customHeight) { _, _ in read() }
        .onDisappear(perform: keep)
    }
    private func read() { (w, h) = ("\(desk.settings.customWidth)", "\(desk.settings.customHeight)") }
    private func keep() {
        let a = min(7680, max(640, Int(w) ?? 0)) & ~1, b = min(4320, max(360, Int(h) ?? 0)) & ~1
        guard Int(w) != nil, Int(h) != nil, a != desk.settings.customWidth || b != desk.settings.customHeight else { return read() }
        desk.edit { ($0.customWidth, $0.customHeight) = (a, b) }
    }
}

/// « Comme la fenêtre » : ce qui se passe quand la fenêtre change de taille.
private struct RgWindowSizes: View {
    let desk: ComputerDesk
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if Available.followsWindow {
                ForEach(0..<3, id: \.self) { i in
                    HStack(spacing: 16 * u) {
                        Canvas { c, _ in c.scaleBy(x: u, y: u); Self.draw(i, RgPen(c: c, kn: kn, u: u)) }.frame(width: 84 * u, height: 54 * u)
                        VStack(alignment: .leading, spacing: 0) {
                            KNText(rg("windowSize.\(i).0"), .custom(15, weight: 620))
                            KNText(i == 0 && desk.isWindows ? String(localized: "Sur cet ordinateur, changer de taille prend quelques secondes. L'app vous le propose, sans rien changer seule.") : desk.t("windowSize.\(i).1"), .custom(14.5, leading: 1.35), color: kn.muted)
                        }
                    }
                    .padding(.vertical, 7 * u).padding(.top, i == 0 ? 0 : 2 * u)
                }
                KNText(desk.t("windowSizeNote"), .custom(14.5), color: kn.textSecond).padding(.top, 6 * u)
            }
        }
        .padding(.top, 9 * u)
    }
    static func draw(_ i: Int, _ p: RgPen) {
        let glass = p.kn.accent.opacity(0.26)
        p.stroke(p.rect(5, 5, 74, 44), p.kn.muted, 1.2)
        switch i {
        case 0:
            p.stroke(p.rect(14, 11, 40, 26), p.kn.faint, 1.2)
            p.fill(p.rect(14, 11, 54, 32), glass)
            p.stroke(p.path("M14 11h54v32H14zM68 37v6h-6"), p.kn.accent, 2)
        case 1:
            p.fill(p.rect(14, 11, 54, 32), glass)
            p.fill(p.rect(24, 18, 36, 19), p.kn.surface); p.stroke(p.rect(24, 18, 36, 19), p.kn.muted, 1.5)
            p.fill(p.rect(43, 28, 12, 5), p.kn.accent)
            p.stroke(p.path("M29 23h20"), p.kn.faint, 1.6)
        default:
            p.fill(p.rect(5, 5, 74, 44), glass)
            p.stroke(p.path("M12 20v-8h8M72 34v8h-8"), p.kn.accent, 2)
        }
    }
}

private struct RgUpscale: View {
    let desk: ComputerDesk
    @Environment(\.rgPhone) private var phone
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        let c = desk.picture, pointless = UpscaleRule.pointless(width: c.width, height: c.height, on: (desk.screen.width, desk.screen.height))
        let frame = phone ? CGSize(width: 350, height: 150) : CGSize(width: 540, height: 158)
        let words = ["a": "\(c.width) × \(c.height)", "b": "\(desk.screen.width) × \(desk.screen.height)"]
        VStack(alignment: .leading, spacing: 8 * u) {
            RgSplit(left: rg("upscaling.avant"), right: rg(desk.upscale.on ? "upscaling.apres" : "upscaling.avant"), size: frame, beam: 2, label: rg("upscaling.aria"),
                    a: RgExample.shared.enlarged(sharp: nil, frame), b: RgExample.shared.enlarged(sharp: desk.upscale.on ? desk.upscale.sharpness : nil, frame))
            KNText(desk.upscaleHeld ?? (c.window ? rg("upscaling.fen") : pointless.map { c.width < desk.screen.width ? $0 : rg("upscaling.rien") } ?? rg(desk.upscale.on ? "upscaling.etat" : "upscaling.coupe", words)), .custom(14.5, leading: 1.38), color: kn.textSecond)
        }
        .padding(.top, 8 * u)
    }
}

// MARK: - Rangs et jauge

/// Un rang de 1 à 5 : un ordre entre les choix, pas une mesure.
struct RgRank: View {
    let n: Int
    var bad = false
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        HStack(spacing: -6 * u) {
            ForEach(1..<6, id: \.self) { i in RgSlant(cut: 12 * u).fill(i <= n ? (bad ? kn.warn : kn.accent) : kn.line).frame(width: 32 * u, height: 12 * u) }
        }
        .accessibilityElement().accessibilityLabel(Text(verbatim: rg("effets.rang", ["a": "\(n)"])))
    }
}

#endif

struct RgSlant: Shape {
    let cut: CGFloat
    func path(in r: CGRect) -> Path { var p = Path(); p.addLines([CGPoint(x: r.minX + cut, y: r.minY), CGPoint(x: r.maxX, y: r.minY), CGPoint(x: r.maxX - cut, y: r.maxY), CGPoint(x: r.minX, y: r.maxY)]); p.closeSubpath(); return p }
}

#if !os(tvOS)
struct RgGauge: View {
    let value: Double
    let mark: Double?
    let bad: Bool
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        GeometryReader { g in
            ZStack(alignment: .leading) {
                kn.line
                (bad ? kn.warn : kn.accent).frame(width: g.size.width * min(1, value))
                if let mark { Path { $0.move(to: CGPoint(x: 1 * u, y: 12 * u)); $0.addLine(to: CGPoint(x: 13 * u, y: 0)) }.stroke(kn.text, lineWidth: 2.2 * u).frame(width: 14 * u).offset(x: g.size.width * mark - 7 * u) }
            }
        }
        .frame(height: 12 * u)
        .clipShape(RgSlant(cut: 12 * u))
        .accessibilityHidden(true)
    }
}

// MARK: - La vitre

/// La même image des deux côtés de la coupe, la vôtre passée par le réglage.
private struct RgGlass: View {
    let picture: ComputerDesk.Picture
    let screen: ComputerDesk.Screen
    let text: Bool
    let name: String
    var size = CGSize(width: 346, height: 226)
    @State private var here: CGImage?

    private struct Key: Hashable { let q: Double, net: Bool, small: Double, text: Bool }
    private var key: Key {
        let c = picture, w: Double = switch c.codec { case .h264: 0.65; case .av1: 1.25; case .pyrowave: 0.45; default: 1 }
        let bpp = Double(c.mbps) * 1e6 / Double(max(1, c.width * c.height * c.hz)) * w
        let small = c.window ? 1 : min(1, (Double(c.width * c.height) / Double(max(1, screen.width * screen.height))).squareRoot())
        return Key(q: min(0.98, max(0.03, -0.03 + log2(max(0.006, bpp) / 0.006) * 0.125)), net: c.colours == 1, small: small, text: text)
    }

    var body: some View {
        RgSplit(left: name, right: rg("comparison.ici"), size: size, beam: 1.4 + log2(max(5, Double(picture.mbps)) / 5) * 0.42, label: rg("comparison.aria"),
                a: RgExample.shared.source(text: text, size), b: here ?? RgExample.shared.source(text: text, size), vivid: picture.colours == 2 && !text)
            .task(id: key) {
                let k = key
                let size = size
                let made = await Task.detached(priority: .userInitiated) { RgExample.shared.received(text: k.text, size, quality: k.q, full: k.net, small: k.small) }.value
                if !Task.isCancelled { here = made }
            }
    }
}

/// Deux images séparées par la coupe à 45°, que l'on déplace.
struct RgSplit: View {
    let left: String
    let right: String
    let size: CGSize
    let beam: CGFloat
    let label: String
    let a: CGImage?
    let b: CGImage?
    var vivid = false
    /// Où la coupe rencontre le haut, en points de la maquette.
    @State private var cut: CGFloat?
    @FocusState private var focused: Bool
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        GeometryReader { g in
            let w = g.size.width / u, h = g.size.height / u, c = min(w + h - 30, max(30, cut ?? (w + h) * 0.47))
            let half = c - h / 2, x = min(w - 6, max(6, half)) , y = h / 2 + (half < 6 ? half - 6 : half > w - 6 ? half - w + 6 : 0)
            ZStack(alignment: .topLeading) {
                if let a { Image(decorative: a, scale: 1).resizable().interpolation(.high) }
                if let b {
                    Image(decorative: b, scale: 1).resizable().interpolation(.high)
                        .contrast(vivid ? 1.1 : 1).saturation(vivid ? 1.22 : 1).brightness(vivid ? 0.03 : 0)
                        .mask { RgHalf(cut: c * u) }
                }
                Path { $0.move(to: CGPoint(x: (c + 20) * u, y: -20 * u)); $0.addLine(to: CGPoint(x: (c - h - 20) * u, y: (h + 20) * u)) }
                    .stroke(kn.tint == .glacier ? KN.color(0xF1FBFF) : KN.color(0xF4F1FF), lineWidth: beam * u)
                    .shadow(color: kn.tint == .glacier ? KN.color(0x5CC8E8) : KN.color(0x9A8CFF), radius: 3.5 * u)
                    .shadow(color: kn.tint == .glacier ? KN.color(0x1F9CC4) : KN.color(0x6D5BFF), radius: 9 * u)
                handle.position(x: x * u, y: y * u)
            }
            .contentShape(Rectangle())
            .gesture(DragGesture(minimumDistance: 0).onChanged { cut = min(w + h - 30, max(30, ($0.location.x + $0.location.y) / u)) })
            #if os(macOS)
            .onMoveCommand { d in cut = min(w + h - 30, max(30, c + (d == .right || d == .down ? 20 : -20))) }
            #endif
            .accessibilityElement().accessibilityLabel(Text(verbatim: label)).accessibilityValue(Text(verbatim: "\(Int(c / (w + h) * 100)) %"))
            .accessibilityAdjustableAction { d in cut = min(w + h - 30, max(30, c + (d == .increment ? 20 : -20))) }
        }
        .aspectRatio(size.width / size.height, contentMode: .fit)
        .background(KN.color(0x05070A))
        .overlay(alignment: .topLeading) { tag(left).padding(10 * u) }
        .overlay(alignment: .bottomTrailing) { tag(right).padding(10 * u) }
        .clipShape(RoundedRectangle(cornerRadius: 12 * u, style: .circular))
        .focusable().focused($focused).focusEffectDisabled()
        .knFocusRing(focused, radius: 12 * u)
    }

    private var handle: some View {
        let fill = kn.fill
        return RoundedRectangle(cornerRadius: 4 * u, style: .circular)
            .fill(LinearGradient(stops: [.init(color: .white, location: 0.46), .init(color: KN.color(0x05070A), location: 0.46), .init(color: KN.color(0x05070A), location: 0.54), .init(color: fill, location: 0.54)], startPoint: .topLeading, endPoint: .bottomTrailing))
            .frame(width: 20 * u, height: 20 * u)
            .background { RoundedRectangle(cornerRadius: 5.5 * u, style: .circular).fill(KN.color(0x05070A)).padding(-1.5 * u) }
    }

    private func tag(_ s: String) -> some View {
        KNText(s, .custom(13.5, weight: 600, leading: 1.2), color: .white, maxLines: 1)
            .padding(.horizontal, 9 * u).padding(.vertical, 5 * u)
            .background { RoundedRectangle(cornerRadius: 6 * u, style: .circular).fill(KN.color(0x05070A, 0.85)) }
            .allowsHitTesting(false)
    }
}

private struct RgHalf: Shape {
    let cut: CGFloat
    func path(in r: CGRect) -> Path { var p = Path(); p.addLines([CGPoint(x: cut, y: 0), CGPoint(x: cut + r.width + r.height, y: 0), CGPoint(x: cut + r.width + r.height, y: r.height), CGPoint(x: cut - r.height, y: r.height)]); p.closeSubpath(); return p }
}

#endif

/// L'image d'exemple et ce qu'en ferait le réglage : couleurs réduites,
/// compression, définition. Une simulation, dite comme telle à côté.
final class RgExample: @unchecked Sendable {
    static let shared = RgExample()
    /// Assez de points pour voir la compression : à la télé, le cadre est trois fois plus grand.
    #if os(tvOS)
    private static let fine: CGFloat = 0.7
    #else
    private static let fine: CGFloat = 1
    #endif
    private let lock = NSLock()
    private var kept: [String: CGImage] = [:]

    private func once(_ key: String, _ make: () -> CGImage?) -> CGImage? {
        if let i = lock.withLock({ kept[key] }) { return i }
        guard let i = make() else { return nil }
        lock.withLock { kept[key] = i }
        return i
    }
    private static func canvas(_ w: Int, _ h: Int, _ draw: (CGContext) -> Void) -> CGImage? {
        guard let c = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue) else { return nil }
        c.interpolationQuality = .high
        draw(c)
        return c.makeImage()
    }
    private static func scaled(_ i: CGImage, _ w: Int, _ h: Int, _ q: CGInterpolationQuality = .high) -> CGImage? {
        canvas(w, h) { $0.interpolationQuality = q; $0.draw(i, in: CGRect(x: 0, y: 0, width: w, height: h)) }
    }

    /// Le haut du jeu d'exemple, aux proportions du cadre : jamais écrasé.
    private static func part(_ size: CGSize) -> CGImage? {
        #if os(tvOS)
        return KNImages.shared.image("exemple-tele")
        #else
        guard let s = KNImages.shared.image("exemple-jeu") else { return nil }
        let w = min(CGFloat(s.width), size.width * 1.7), h = min(CGFloat(s.height), w * size.height / size.width)
        return s.cropping(to: CGRect(x: 0, y: 0, width: w, height: h)) ?? s
        #endif
    }

    /// Ce que l'ordinateur montre : un jeu, ou un tableau de chiffres.
    /// `size` : le cadre, en points de la maquette ; l'image a ses proportions.
    func source(text: Bool, _ size: CGSize) -> CGImage? {
        once("source.\(text).\(size.width)x\(size.height)") {
            guard text else { return Self.part(size).flatMap { Self.scaled($0, Int(size.width * Self.fine), Int(size.height * Self.fine)) } }
            let w = Int(size.width * 0.62), h = Int(size.height * 0.62)
            return Self.canvas(w, h) { c in Self.sheet(c, CGFloat(w), CGFloat(h)) }
        }
    }

    private static func sheet(_ c: CGContext, _ w: CGFloat, _ h: CGFloat) {
        func paint(_ hex: UInt32, _ r: CGRect) { c.setFillColor(red: CGFloat(hex >> 16 & 255) / 255, green: CGFloat(hex >> 8 & 255) / 255, blue: CGFloat(hex & 255) / 255, alpha: 1); c.fill(CGRect(x: r.minX, y: h - r.maxY, width: r.width, height: r.height)) }
        func write(_ s: String, _ x: CGFloat, _ y: CGFloat, _ hex: UInt32, _ size: CGFloat, _ weight: CGFloat) {
            let font = KNStyle.custom(size, weight: weight, leading: 1).font()
            let color = CGColor(red: CGFloat(hex >> 16 & 255) / 255, green: CGFloat(hex >> 8 & 255) / 255, blue: CGFloat(hex & 255) / 255, alpha: 1)
            let line = CTLineCreateWithAttributedString(NSAttributedString(string: s, attributes: [.font: font, .init(kCTForegroundColorAttributeName as String): color]))
            c.textPosition = CGPoint(x: x, y: h - y - CTFontGetAscent(font))
            CTLineDraw(line, c)
        }
        paint(0x10151C, CGRect(x: 0, y: 0, width: w, height: h))
        paint(0x1A212B, CGRect(x: 0, y: 0, width: w, height: 24))
        let rows: [(UInt32, String, UInt32, String)] = [(0xFF5A5A, "Budget 2027", 0x8A99A3, "  v3"), (0x5CC8E8, "Montage", 0xE3EDF0, "  12 400"), (0xFFD166, "Lumière", 0xE3EDF0, "  3 850"), (0xFF7AD9, "Voix", 0xE3EDF0, "  1 200"),
                                                        (0x7DFF9A, "Musique", 0xE3EDF0, "  2 600"), (0xFF8A5A, "Total", 0xFFFFFF, "  20 050"), (0x9A8CFF, "Reste", 0xE3EDF0, "  4 950")]
        for (i, r) in rows.enumerated() { let y = 27 + CGFloat(i) * 15.5; write(r.1, 8, y, r.0, 10.5, 600); write(r.3, w * 0.42, y, r.2, 10.5, 600) }
        paint(0x7A1F3D, CGRect(x: w * 0.7, y: 24, width: w * 0.3, height: h))
        for (i, s) in ["Rouge", "Vif", "Net"].enumerated() { write(s, w * 0.73, 31 + CGFloat(i) * 20, 0xFF4D6D, 14, 700) }
    }

    /// Ce qui arrive ici.
    func received(text: Bool, _ size: CGSize, quality q: Double, full: Bool, small: Double) -> CGImage? {
        guard var s = source(text: text, size) else { return nil }
        let w = s.width, h = s.height
        if small < 0.97, let p = Self.scaled(s, max(20, Int(Double(w) * small * (text ? 1 : 0.8))), max(14, Int(Double(h) * small * (text ? 1 : 0.8)))), let back = Self.scaled(p, w, h, .low) { s = back }
        guard let c = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue) else { return s }
        c.draw(s, in: CGRect(x: 0, y: 0, width: w, height: h))
        guard let raw = c.data else { return s }
        let d = raw.bindMemory(to: UInt8.self, capacity: w * h * 4), n = w * h
        var y = [Float](repeating: 0, count: n), b = y, r = y
        for i in 0..<n {
            let (p, g, v) = (Float(d[i * 4]), Float(d[i * 4 + 1]), Float(d[i * 4 + 2]))
            y[i] = 0.2126 * p + 0.7152 * g + 0.0722 * v
            (b[i], r[i]) = (v - y[i], p - y[i])
        }
        // Les couleurs réduites de moitié (4:2:0), davantage quand le débit manque.
        let step = q < 0.2 ? 6 : q < 0.45 ? 4 : full ? 1 : 2
        if step > 1 {
            func average(_ a: inout [Float]) {
                for y0 in stride(from: 0, to: h, by: step) { for x0 in stride(from: 0, to: w, by: step) {
                    var t: Float = 0, k: Float = 0
                    for v in y0..<min(h, y0 + step) { for u in x0..<min(w, x0 + step) { t += a[v * w + u]; k += 1 } }
                    t /= k
                    for v in y0..<min(h, y0 + step) { for u in x0..<min(w, x0 + step) { a[v * w + u] = t } }
                } }
            }
            average(&b); average(&r)
        }
        var l = y
        if q < 0.9, let packed = Self.pressed(y, w, h, q) { l = packed }
        for i in 0..<n {
            let p = l[i] + r[i], v = l[i] + b[i]
            func byte(_ x: Float) -> UInt8 { UInt8(max(0, min(255, x.rounded()))) }
            d[i * 4] = byte(p); d[i * 4 + 2] = byte(v); d[i * 4 + 1] = byte((l[i] - 0.2126 * p - 0.0722 * v) / 0.7152)
        }
        return c.makeImage()
    }

    /// Les lumières, passées par une vraie compression.
    private static func pressed(_ y: [Float], _ w: Int, _ h: Int, _ q: Double) -> [Float]? {
        var bytes = y.map { UInt8(max(0, min(255, $0))) }
        guard let c = CGContext(data: &bytes, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: 0), let i = c.makeImage() else { return nil }
        let out = NSMutableData()
        guard let dest = CGImageDestinationCreateWithData(out, "public.jpeg" as CFString, 1, nil) else { return nil }
        CGImageDestinationAddImage(dest, i, [kCGImageDestinationLossyCompressionQuality: q] as CFDictionary)
        guard CGImageDestinationFinalize(dest), let src = CGImageSourceCreateWithData(out, nil), let back = CGImageSourceCreateImageAtIndex(src, 0, nil) else { return nil }
        var read = [UInt8](repeating: 0, count: w * h)
        guard let c2 = CGContext(data: &read, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: 0) else { return nil }
        c2.draw(back, in: CGRect(x: 0, y: 0, width: w, height: h))
        return read.map(Float.init)
    }

    /// Du 1080p étiré, ou agrandi et rendu plus net (`sharp`, de 0 à 100).
    func enlarged(sharp: Int?, _ size: CGSize) -> CGImage? {
        once("grand.\(sharp ?? -1).\(size.width)x\(size.height)") {
            guard let part = Self.part(size) else { return nil }
            let w = Int(size.width) * 2, h = Int(size.height) * 2
            guard let p = Self.scaled(part, w / 4, h / 4), let big = Self.scaled(p, w, h, sharp == nil ? .low : .high) else { return nil }
            guard let sharp else { return big }
            let f = CIFilter(name: "CIUnsharpMask", parameters: [kCIInputImageKey: CIImage(cgImage: big), kCIInputRadiusKey: 2.5, kCIInputIntensityKey: 0.35 + Double(sharp) / 100 * 2.6])
            return f?.outputImage.flatMap { CIContext().createCGImage($0, from: CGRect(x: 0, y: 0, width: w, height: h)) } ?? big
        }
    }
}
