// Les rubriques d'un ordinateur, hors « Image » : ce qui vaut pour cet
// appareil, puis ce qui vaut pour l'ordinateur et tous ceux qui s'y connectent.

import KyberKit
import SwiftUI

struct RgComputerPage: View {
    let desk: ComputerDesk
    let section: RgSection
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        let lock = desk.lock(section)
        VStack(alignment: .leading, spacing: 0) {
            RgHeader(title: desk.t("section.\(section.rawValue).title"), help: desk.t("section.\(section.rawValue).help")) {
                if section != .fiche { RgFor(computer: section.onComputer, text: section.onComputer ? rg("tousApp") : desk.t("seulMoi")) }
                if section.onComputer, lock == nil, desk.alive, desk.trusted, desk.lock == nil { RgTrusted(desk: desk) }
            }
            if let lock { locked(lock) }
            // Prêté, « Prêt » et « Enregistrements » gardent ce qui ne change rien : reprendre, regarder une vidéo.
            page.modifier(RgInert(on: lock != nil && !(desk.readOnly && [.pret, .videos].contains(section))))
        }
    }

    @ViewBuilder private func locked(_ l: ComputerDesk.Lock) -> some View {
        switch l {
        case .offline:
            RgLock(title: desk.t("trust.hors"), text: desk.t("trust.horsT")) { if !desk.wake.isEmpty { KNButton(rg("wake.bouton"), size: .small) { desk.act(.wake) } } }
        case .untrusted:
            RgLock(title: desk.t("trust.manque"), text: desk.t("trust.manqueT")) {
                KNButton(rg("admin"), size: .small) { desk.act(.admin) }
                // Vitrine : le bouton de démonstration de la maquette, pour comparer le reste à sa place.
                if Available.everything { KNButton(rg("trust.avec"), kind: .bare, size: .small) {} }
            }
        case let .lent(title, text): RgLock(title: title, text: text) {}
        case let .other(title, text):
            RgLock(title: title, text: text) { KNButton(rg("admin"), size: .small) { desk.act(.admin) } }
        case .loading: EmptyView()
        }
    }

    @ViewBuilder private var page: some View {
        switch section {
        case .image: RgImagePage(desk: desk)
        case .son: with(.son, [channels,
                               toggle("micro", desk.settings.microphone, below: desk.micHelp) { on in desk.act(.microphone(on)) },
                               choice("camera", desk.settings.camera1080 ? 1 : 0) { i in desk.edit { $0.camera1080 = i == 1 } }])
        case .commandes: with(.commandes, controls)
        case .connexion: RgConnection(desk: desk)
        case .ecrans: with(.ecrans, displays)
        case .veille: RgWakePage(desk: desk)
        case .apps: RgAppsPage(desk: desk)
        case .invites: RgGuestsPage(desk: desk)
        case .pret: RgLendPage(desk: desk)
        case .videos: RgVideosPage(desk: desk)
        case .maj: with(.maj, updates)
        case .fiche: RgCardPage(desk: desk)
        }
    }

    private func with(_ s: RgSection, _ rows: [RgRow]) -> some View {
        VStack(alignment: .leading, spacing: 0) { RgSectionScene(desk: desk, section: s); RgList(rows: rows + desk.more(s)) }
    }

    // MARK: Lignes

    private func row(_ id: String, _ c: some View, help: String? = nil, later: Bool = false, below: AnyView? = nil) -> RgRow { desk.row(id, c, help: help, later: later, below: below) }
    private func choice(_ id: String, _ i: Int?, later: Bool = false, _ set: @escaping (Int) -> Void) -> RgRow { desk.choice(id, i, later: later, set) }
    private func toggle(_ id: String, _ on: Bool, below: String? = nil, _ set: @escaping (Bool) -> Void) -> RgRow { desk.toggle(id, on, below: below, set) }

    private var channels: RgRow {
        var r = choice("voies", AudioChoice.allCases.firstIndex(of: desk.settings.audio)) { i in desk.edit { $0.audio = AudioChoice.allCases[i] } }
        r.below = desk.soundNote.map { AnyView(RgWarn($0)) }
        return r
    }

    // MARK: Commandes

    private var controls: [RgRow] {
        let s = desk.settings
        var menu = row("menu", RgMenuModes(selection: s.menu == .button ? 1 : 0) { i in desk.edit { $0.menu = i == 1 ? .button : .bar } })
        menu.stack = true
        (menu.gap, menu.top, menu.bottom) = (12, 15, 20)
        var rows = [menu,
                    mouse,
                    choice("stylet", s.pen == .pressure ? 0 : 1) { i in desk.edit { $0.pen = i == 0 ? .pressure : .mouse } }]
        var full = choice("immersif", ImmersiveChoice.allCases.firstIndex(of: s.immersive)) { i in desk.edit { $0.immersive = ImmersiveChoice.allCases[i] } }
        if desk.immersiveDenied, s.immersive != .never {
            full.below = AnyView(HStack(spacing: 14 * u) {
                RgWarn(String(localized: "Autorisez KyberNow Link dans Réglages Système › Confidentialité et sécurité › Accessibilité.")).frame(maxWidth: .infinity, alignment: .leading)
                KNButton(String(localized: "Ouvrir les réglages"), size: .small) { desk.act(.accessibility) }
            })
        }
        rows.append(full)
        if desk.shows("cmd") { rows.append(toggle("cmd", s.commandAsControl) { on in desk.edit { $0.commandAsControl = on } }) }
        rows.append(pad)
        rows.append(toggle("presse", s.clipboard) { on in desk.edit { $0.clipboard = on } })
        rows.removeAll { !desk.shows($0.id) }
        // Ce que l'appareil touché règle d'abord : le doigt, le clavier de l'écran.
        // Le clavier vient après la souris, avec ce qu'il montre.
        guard var keys = desk.first.first(where: { $0.id == "clavauto" }) else { return desk.first + rows }
        keys.below = AnyView(VStack(alignment: .leading, spacing: 8 * u) {
            RgKeyboards(open: desk.autoKeyboard).padding(.top, 4 * u)
            RgEffect(rg("autoKeyboard.pinT") + " " + rg("autoKeyboard.main"))
        })
        rows.insert(keys, at: (rows.firstIndex { $0.id == "souris" } ?? -1) + 1)
        return desk.first.filter { $0.id != "clavauto" } + rows
    }

    private var mouse: RgRow {
        var r = choice("souris", MouseChoice.allCases.firstIndex(of: desk.settings.mouse)) { i in desk.edit { $0.mouse = MouseChoice.allCases[i] } }
        // Un téléphone n'a pas ce raccourci.
        if desk.device == .phone, let cut = r.help.range(of: " ⌃") { r.help.removeSubrange(cut.lowerBound...) }
        return r
    }

    private var pad: RgRow {
        let names = (0..<3).map { rg("value.manette.\($0)") }
        var r = row("manette", RgChoice(label: rg("setting.manette.label"), titles: names, selection: desk.padIndex) { i in
            if PadView.choices[i] != desk.settings.padView.shown { desk.edit { $0.padView = PadView.choices[i] } }
        })
        if let why = desk.padsRefused { r.below = AnyView(RgWarn(why)) } else if Available.everything || !desk.padParts.isEmpty { r.below = AnyView(RgPadParts(desk: desk)) }
        return r
    }

    // MARK: Écrans et son de l'ordinateur

    private var displays: [RgRow] {
        let j = desk.json
        func pick(_ id: String, _ path: String, _ values: [String], later: Bool = false) -> RgRow {
            let parts = path.split(separator: ".").map(String.init)
            return choice(id, values.firstIndex(of: j.text(path) ?? values[0]), later: later) { i in desk.put(parts[0], [parts[1]: values[i]], path, values[i]) }
        }
        var rows = [pick("virtuel", "screen.trigger", ["apps", "all", "off"], later: true), pick("jeudef", "screen.on_mode_change", ["follow", "restore"]),
                    toggle("hdrpc", j.text("screen.hdr") != "never") { on in desk.put("screen", ["hdr": on ? "auto" : "never"], "screen.hdr", on ? "auto" : "never") }]
        if desk.shows("gamma") { rows.append(pick("gamma", "screen.hdr_desktop_gamma", ["2.2", "srgb"])) }
        rows += [pick("sonpc", "sound.trigger", ["apps", "all", "off"], later: true), pick("qualite", "sound.quality", ["standard", "hd", "studio"])]
        let going = desk.busy == "essai"
        rows.append(row("essai", RgControls {
            KNButton(rg(going ? "button.essaiEn.label" : "button.essai.label"), size: .small) { desk.act(.tryScreen) }.disabled(going)
            KNButton(rg("button.essai.done"), size: .small) { desk.act(.restoreScreens) }
        }))
        return rows
    }

    // MARK: Mise à jour

    private var updates: [RgRow] {
        let j = desk.json, going = desk.stationTask, idle = going == nil || desk.stationTaskFailed
        let (state, dot): (String, KNDot.State) = switch desk.release {
        case .none: (rg("stationUpdate.ajour"), .on)
        case let .ready(v, _), let .setup(v), let .forbidden(v), let .blocked(v): (rg("stationUpdate.dispo", ["version": v]), .waiting)
        }
        let note: String? = switch desk.release {
        case .none: nil
        case let .ready(_, away): away ? desk.releaseNote : nil
        case let .setup(v): StationText.requiresSetup(v)
        case .forbidden: desk.restartRefused
        case .blocked: StationText.blocked
        }
        var version = row("version", RgControls {
            RgState(going ?? state, dot: desk.stationTaskFailed ? .warning : going != nil ? .waiting : dot, color: kn.muted)
            if idle {
                switch desk.release {
                case .ready: KNButton(rg("button.version.done"), kind: .primary, size: .small) { desk.act(.update) }
                case .none: KNButton(rg(desk.busy == "version" ? "stationUpdate.cherche" : "button.version.label"), size: .small) { desk.act(.check) }.disabled(!desk.canUpdate)
                default: EmptyView()
                }
            }
        }, below: note.map { AnyView(RgHelp($0)) })
        version.beside = !idle
        version.title = rg("setting.version.label", ["version": desk.stationVersion ?? "–"])
        var rows = [version]
        if j.has("update.channel") {
            var c = choice("canal", j.text("update.channel") == "beta" ? 1 : 0) { i in desk.put("update", ["channel": i == 1 ? "beta" : "stable"], "update.channel", i == 1 ? "beta" : "stable") }
            c.off = desk.readOnly
            rows.append(c)
        }
        rows.append(row("relance", KNButton(rg(desk.busy == "relance" ? "stationUpdate.redemarre" : "button.relance.label"), size: .small) { desk.act(.restart) }.disabled(desk.busy == "relance" || !desk.canRestart || !idle),
                        below: desk.canRestart || desk.release == .forbidden(latest) ? nil : desk.restartRefused.map { AnyView(RgHelp($0)) }))
        return rows
    }

    private var latest: String { if case let .forbidden(v) = desk.release { v } else { "" } }
}

extension ComputerDesk {
    /// Au téléphone, sans les phrases qui donnent un raccourci du clavier.
    private func plain(_ s: String) -> String {
        guard device == .phone, s.contains("⌃") else { return s }
        return s.replacingOccurrences(of: ". ", with: ".\n").split(separator: "\n").filter { !$0.contains("⌃") }.joined(separator: " ")
    }
    func row(_ id: String, _ c: some View, help: String? = nil, later: Bool = false, below: AnyView? = nil) -> RgRow {
        RgRow(id: id, title: t("setting.\(id).label"), help: help ?? plain(t("setting.\(id).help")), later: later, control: AnyView(c), below: below)
    }
    func choice(_ id: String, _ i: Int?, later: Bool = false, help: String? = nil, _ set: @escaping (Int) -> Void) -> RgRow {
        row(id, RgChoice(label: rg("setting.\(id).label"), titles: RgWords.values(id), selection: i, choose: set), help: help, later: later)
    }
    func toggle(_ id: String, _ on: Bool, below: String? = nil, _ set: @escaping (Bool) -> Void) -> RgRow {
        var r = row(id, RgSwitch(label: t("setting.\(id).label"), on: on, change: set), below: below.map { AnyView(RgWarn($0)) })
        r.beside = true
        return r
    }
}

/// « Appareil de confiance » : ce que ce droit permet, et où il se retire.
private struct RgTrusted: View {
    let desk: ComputerDesk
    @State private var open = false
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        KNPressable(action: { open.toggle() }, radius: 9 * u) { s in
            HStack(spacing: 9 * u) {
                KNIcon(.lend, side: KNIcon.side(for: 18) * u, color: kn.accent)
                KNText(rg("trust.badge"), .custom(14.5, weight: 620), color: kn.textSecond, maxLines: 1)
            }
            .padding(.horizontal, 12 * u).frame(minHeight: 44 * u)
            .background { let r = RoundedRectangle(cornerRadius: 9 * u, style: .circular); r.fill(s.hover ? kn.surface : .clear).overlay { r.strokeBorder(kn.line, lineWidth: 1) } }
        }
        .fixedSize()
        .popover(isPresented: $open, arrowEdge: .bottom) {
            VStack(alignment: .leading, spacing: 6) {
                KNText(rg("trust.titre"), .strong())
                KNText(rg("trust.texte"), .custom(15), color: kn.textSecond)
                KNButton(rg("admin"), size: .small) { open = false; desk.act(.admin) }.padding(.top, 6)
            }
            .padding(20).frame(width: 340).background(kn.surface).environment(\.kn, kn)
        }
    }
}

// MARK: - Menu de session

/// Barre en haut ou bouton flottant : deux aperçus, animés au survol.
private struct RgMenuModes: View {
    let selection: Int
    let choose: (Int) -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        HStack(alignment: .top, spacing: 16 * u) { ForEach(0..<2, id: \.self) { i in RgMenuMode(index: i, on: i == selection) { choose(i) } } }
            .accessibilityElement(children: .contain).accessibilityLabel(Text(verbatim: rg("setting.menu.label")))
    }
}

private struct RgMenuMode: View {
    let index: Int
    let on: Bool
    let action: () -> Void
    @State private var since: Date?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.accessibilityReduceMotion) private var reduce
    var body: some View {
        let frame = RoundedRectangle(cornerRadius: 12 * u, style: .circular)
        KNPressable(action: action, radius: 12 * u) { s in
            VStack(alignment: .leading, spacing: 0) {
                TimelineView(.animation(paused: since == nil || reduce)) { time in
                    Canvas { c, size in
                        let k = max(size.width / 440, size.height / 168)
                        c.translateBy(x: (size.width - 440 * k) / 2, y: 0)
                        c.scaleBy(x: k, y: k)
                        let p = reduce ? nil : since.map { time.date.timeIntervalSince($0).truncatingRemainder(dividingBy: 4.8) / 4.8 }
                        RgMenuDrawing(pen: RgPen(c: c, kn: kn, u: u)).draw(index, p)
                    }
                }
                .frame(height: 168 * u)
                .background { KNImage(kn.tint == .glacier ? "exemple-paysage-pro" : "exemple-paysage").scaledToFill() }
                .clipShape(RoundedRectangle(cornerRadius: 8 * u, style: .circular))
                .padding(.horizontal, 6 * u).padding(.top, 6 * u)
                RgControls { RgBox(on: on); KNText(rg("value.menu.\(index)"), .custom(17, weight: 620), maxLines: 1) }
                    .padding(.top, 14 * u).padding(.horizontal, 16 * u)
                KNText(rg("menuT.\(index)"), .custom(15, leading: 1.38), color: kn.muted, wrap: .plain).padding(EdgeInsets(top: 3 * u, leading: 42 * u, bottom: 14 * u, trailing: 16 * u))
            }
            .frame(maxWidth: .infinity, alignment: .topLeading)
            .background { frame.fill(kn.surface) }
            .clipShape(frame)
            .overlay { frame.strokeBorder(on ? kn.accent : s.hover ? kn.faint : kn.line, lineWidth: on ? 2 * u : 1) }
            .onChange(of: s.hover) { _, h in since = h ? .now : nil }
        }
        .accessibilityElement(children: .combine).accessibilityAddTraits(on ? .isSelected : [])
    }
}

private struct RgMenuDrawing {
    let pen: RgPen
    private static let ease = UnitCurve.bezier(startControlPoint: UnitPoint(x: 0.6, y: 0), endControlPoint: UnitPoint(x: 0.2, y: 1))
    private let glass = KN.color(0x0C1118, 0.9), rule = KN.color(0x2B3742), words = KN.color(0xC3CFD8)

    /// Une valeur qui passe par ces points ; entre deux, la courbe des animations.
    private func key(_ p: Double?, _ list: [(Double, [CGFloat])]) -> [CGFloat] {
        guard let p else { return list[0].1 }
        var last = list[0]
        for k in list { if p <= k.0 { guard k.0 > last.0 else { return k.1 }
            let t = CGFloat(Self.ease.value(at: (p - last.0) / (k.0 - last.0))); return zip(last.1, k.1).map { $0 + ($1 - $0) * t } }; last = k }
        return last.1
    }
    private func line(_ p: RgPen, _ x: CGFloat, _ y: CGFloat, _ w: CGFloat, _ color: Color? = nil) { p.stroke(p.path("M\(x) \(y)h\(w)"), color ?? words, 5) }
    private func symbol(_ p: RgPen, _ x: CGFloat, _ y: CGFloat, _ k: CGFloat) { let s = p.moved(x, y, k); s.fill(s.path(KN.Mark.topLeft), KN.color(0xE3EDF0)); s.fill(s.path(KN.Mark.bottomRight), p.kn.fill) }
    private func cursor(_ x: CGFloat, _ y: CGFloat) { let p = pen.moved(x, y), d = p.path("M0 0l13 10.5 -6.5 .3 -3.3 5.7z"); p.fill(d, .white); p.stroke(d, KN.color(0x05070A), 1.2) }

    func draw(_ i: Int, _ t: Double?) {
        if i == 0 {
            let y = key(t, [(0.08, [0]), (0.18, [-40]), (0.52, [-40]), (0.6, [0]), (1, [0])])[0]
            let p = pen.moved(0, y)
            p.fill(p.path("M52 0h336v24l-10 10h-326z"), glass)
            symbol(p, 62, 8, 0.38)
            line(p, 88, 17, 50); line(p, 150, 17, 14, KN.color(0x4ADE80))
            p.stroke(p.path("M190 0l-34 34"), KN.color(0xF4F1FF), 1.6)
            for j in 0..<4 { line(p, CGFloat(204 + j * 34), 17, 8); line(p, CGFloat(216 + j * 34), 17, 14) }
            line(p, 346, 17, 26, KN.color(0xFF9A9A))
            let c = key(t, [(0, [250, 24]), (0.16, [212, 112]), (0.36, [212, 112]), (0.5, [250, 24]), (1, [250, 24])])
            cursor(c[0], c[1])
        } else {
            let g = key(t, [(0.06, [1, 0, 0]), (0.09, [0, -8, -8]), (0.83, [0, -8, -8]), (0.9, [1, 0, 0]), (1, [1, 0, 0])])
            let d = t == nil ? [0, 8, -8] : key(t, [(0.4, [0, 8, -8]), (0.46, [1, 0, 0]), (0.52, [1, 0, 0]), (0.55, [0, 8, -8]), (1, [0, 8, -8])])
            column(52, g); column(276, d)
            let b = key(t, [(0.12, [14, 20]), (0.3, [330, 34]), (0.38, [398, 20]), (0.56, [398, 20]), (0.72, [80, 40]), (0.8, [14, 20]), (1, [14, 20])])
            let p = pen.moved(b[0], b[1])
            p.fill(p.path("M0 6a6 6 0 0 1 6 -6h16a6 6 0 0 1 6 6v16a6 6 0 0 1 -6 6h-16a6 6 0 0 1 -6 -6z"), glass)
            symbol(p, 6, 6, 0.34)
            p.fill(Path(ellipseIn: CGRect(x: 24, y: -3, width: 8, height: 8)), KN.color(0xFF5A5A))
            let c = key(t, [(0.12, [32, 38]), (0.3, [348, 52]), (0.38, [410, 40]), (0.56, [410, 40]), (0.72, [98, 58]), (0.8, [32, 38]), (1, [32, 38])])
            cursor(c[0], c[1])
        }
    }

    private func column(_ x: CGFloat, _ v: [CGFloat]) {
        guard v[0] > 0.01 else { return }
        var p = pen.moved(v[1], v[2])
        p.c.opacity = v[0]
        p.fill(p.path("M\(x) 20h112v106l-10 10h-102z"), glass)
        p.stroke(p.path("M\(x) 46h112"), rule, 1)
        line(p, x + 12, 33, 46); line(p, x + 84, 33, 14, KN.color(0x4ADE80))
        for y: CGFloat in [62, 82, 102] { line(p, x + 12, y, 9); line(p, x + 30, y, 38 + y.truncatingRemainder(dividingBy: 19)) }
        line(p, x + 12, 122, 34, KN.color(0xFF9A9A))
    }
}

/// Ce que vos jeux peuvent utiliser de la manette : ce que le cœur en dit pendant une
/// session. Hors session, rien n'est promis ; la vitrine a la liste de la maquette.
private struct RgPadParts: View {
    let desk: ComputerDesk
    @Environment(\.rgPhone) private var phone
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        let xbox = desk.padIndex == 2 || !desk.padDriver, demo = xbox ? [2, 2, 0, 0, 0, 0] : [2, 2, 2, 2, 2, 1]
        let parts = Available.everything ? demo.enumerated().map { (name: rg("gamepadView.rows.\($0)"), state: $1) } : desk.padParts.map { (name: $0.name, state: $0.works ? 2 : 0) }
        VStack(alignment: .leading, spacing: 0) {
            KNText(rg("gamepadView.titre"), .custom(15, weight: 620))
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 28 * u), count: phone ? 1 : 3), spacing: 0) {
                ForEach(Array(parts.enumerated()), id: \.offset) { _, p in
                    HStack(spacing: 10 * u) {
                        KNIcon(p.state == 2 ? .ok : p.state == 1 ? .horloge : .non, side: KNIcon.side(for: 14) * u, color: p.state == 2 ? kn.ok : p.state == 1 ? kn.warn : kn.faint)
                        KNText(p.name, .custom(15), color: p.state == 0 ? kn.muted : kn.text, maxLines: 1).frame(maxWidth: .infinity, alignment: .leading)
                        KNText(rg("gamepadView.\(["non", "pas", "oui"][p.state])"), .custom(14), color: kn.muted, maxLines: 1)
                    }
                    .frame(minHeight: 38 * u).overlay(alignment: .bottom) { kn.line.frame(height: 1) }
                    .accessibilityElement(children: .combine)
                }
            }
            .padding(.top, 4 * u).padding(.bottom, 10 * u)
            if !desk.padDriver, desk.padIndex != 2 { RgWarn(desk.t("gamepadView.pilote")).padding(.bottom, 10 * u) }
            KNText(rg("gamepadView.triche"), .custom(14.5, leading: 1.35), color: kn.muted)
        }
        .padding(EdgeInsets(top: 14 * u, leading: (phone ? 14 : 18) * u, bottom: 16 * u, trailing: (phone ? 14 : 18) * u))
        .background { let r = RoundedRectangle(cornerRadius: 12 * u, style: .circular); r.fill(kn.surface).overlay { r.strokeBorder(kn.line, lineWidth: 1) } }
        .padding(.top, 6 * u)
    }
}

// MARK: - Connexion

private struct RgConnection: View {
    let desk: ComputerDesk
    @Environment(\.rgPhone) private var phone
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if desk.last?.chain != nil { RgSectionScene(desk: desk, section: .connexion) }
            if let l = desk.last { last(l).knPiece(settles: true) }
            RgList(rows: rows)
        }
    }

    private var rows: [RgRow] {
        var path = desk.row("chemin", RgPath(desk: desk))
        path.stack = true
        var all = [path]
        if desk.shows("directe") {
            var d = desk.toggle("directe", desk.direct && desk.directAllowed) { on in
                if on, !desk.directAllowed { desk.put("away", ["direct": true], "away.direct", true) }
                desk.edit { $0.direct = on }
            }
            if !desk.directAllowed, !desk.directGrant { d.control = AnyView(RgState(rg("no"))); d.off = true; d.below = AnyView(RgWarn(desk.t("path.adm"))) }
            else if desk.directForAll { d.below = AnyView(RgWarn(desk.t("path.tous"))) }
            all.append(d)
        }
        var guests = desk.row("invrelais", RgState(rg("path.toujours"), color: kn.textSecond, icon: .cadenas))
        guests.beside = true
        all.append(guests)
        all.append(desk.toggle("reconnexion", desk.settings.autoReconnect) { on in desk.edit { $0.autoReconnect = on } })
        return all
    }

    private func last(_ l: ComputerDesk.LastSession) -> some View {
        VStack(alignment: .leading, spacing: (phone ? 16 : 4) * u) {
            RgColumns(spacing: 24) {
                VStack(alignment: .leading, spacing: 0) {
                    RgTitle(rg("lastSession.0"))
                    KNText(l.when, .custom(15), color: kn.muted)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                HStack(alignment: .firstTextBaseline, spacing: 10.5 * u) {
                    KNText(LinkFormat.decimal(l.median), .custom(30, leading: 1, tracking: -0.06, mono: true), maxLines: 1)
                    KNText("ms", .custom(15, leading: 1, mono: true), color: kn.muted, maxLines: 1)
                    KNText(rg("scene.mediane"), .custom(15, leading: 1), color: kn.muted, maxLines: 1)
                }
                .accessibilityElement(children: .combine)
            }
            GeometryReader { g in
                Canvas { c, size in
                    c.scaleBy(x: u, y: u)
                    let p = RgPen(c: c, kn: kn, u: u), w = size.width / u, top = max(20, (l.p95 ?? l.median) * 1.2), at = { (v: Double) in CGFloat(v / top) * w }
                    p.stroke(p.path("M0 34H\(w)"), kn.faint, 1.6)
                    if let q = l.p95 { p.fill(p.rect(at(l.median), 28, at(q) - at(l.median), 12), kn.accent.opacity(0.55)) }
                    p.stroke(p.path("M\(at(l.median)) 18V50"), kn.text, 3)
                    for (v, n) in [(6.25, "160 Hz"), (8.33, "120 Hz"), (16.67, "60 Hz")] where v < top && !(phone && v < 7) {
                        p.stroke(p.path("M\(at(v)) 26v16"), kn.faint, 1.6)
                        p.word(at(v) + (v < 9 ? -6 : 6), 14, n, .measure, v < 9 ? .trailing : .leading)
                    }
                    p.word(0, 60, "0", .measure)
                    p.word(w, 60, "\(Int(top.rounded())) ms", .measure, .trailing)
                }
            }
            .frame(height: 64 * u).accessibilityHidden(true)
            KNText((l.p95.map { rg("scene.sous", ["latence": LinkFormat.decimal($0)]) + ". " } ?? "") + rg("lastSession.1"), .custom(15), color: kn.muted)
        }
        .padding(.top, 10 * u).padding(.bottom, 17 * u)
        .overlay(alignment: .bottom) { kn.line.frame(height: 1) }
    }
}

/// Le chemin que prend l'image : par le relais en haut, tout droit en bas.
private struct RgPath: View {
    let desk: ComputerDesk
    @Environment(\.rgPhone) private var phone
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.accessibilityReduceMotion) private var reduce
    @Environment(\.rgStill) private var still
    var body: some View {
        let far = desk.link == .relay, straight = !far || desk.direct && desk.directAllowed, k = straight ? (far ? "loin" : "local") : "relais"
        VStack(alignment: .leading, spacing: 0) {
            TimelineView(.animation(minimumInterval: 1 / 30, paused: reduce || still)) { time in
                Canvas { c, size in
                    c.scaleBy(x: u, y: u)
                    let w = size.width / u, a: CGFloat = 54, b = w - 54, m = w / 2
                    let p = RgPen(c: c, kn: kn, u: u, phase: reduce || still ? 0 : CGFloat(time.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 1.4) / 1.4 * 12))
                    p.icon(.ecran, 4, 56, 1.7, on: true); p.icon(desk.device == .phone ? .phone : desk.device == .tablet ? .tablet : .laptop, w - 45, 56, 1.7, on: true)
                    p.wire(p.path("M\(a) 68L\(a + 44) 24H\(m - 26)"), straight ? .off : .back)
                    p.wire(p.path("M\(m + 26) 24H\(b - 44)L\(b) 68"), straight ? .off : .back)
                    p.wire(p.path("M\(a + 6) 82H\(b - 6)"), straight ? .back : .off)
                    let s = p.moved(m - 15, 9, 0.62)
                    s.fill(s.path(KN.Mark.topLeft), straight ? kn.lineStrong : kn.dark ? kn.plaster : kn.textSecond)
                    s.fill(s.path(KN.Mark.bottomRight), straight ? kn.lineStrong : kn.accent)
                    p.word(m + 22, 46, rg("path.noeud"), straight ? .quiet : .strong)
                }
            }
            .frame(height: 104 * u).accessibilityHidden(true)
            HStack(alignment: .firstTextBaseline, spacing: 0) {
                // Au téléphone, la phrase reprend sous le point : des espaces lui gardent sa place.
                KNDot(state: .on, text: 15 * u).padding(.trailing, 10 * u).alignmentGuide(.firstTextBaseline) { $0[.bottom] }.frame(width: phone ? 0 : nil, alignment: .leading)
                KNText((phone ? "\u{A0}\u{A0}\u{A0}\u{A0}\u{202F}\u{202F}" : "") + "*" + rg("path.\(k)") + "* " + rg("path.\(k)T", ["relais": desk.relayName]) + (k == "local" && !desk.direct ? " " + rg("path.relaisA") : ""), .custom(15, leading: 1.4), color: kn.muted, strong: kn.text)
            }
        }
        .accessibilityElement(children: .combine)
    }
}

/// Deux vues côte à côte ; la première vaut `first` fois la seconde.
private struct KNPair: Layout {
    let first: CGFloat
    let gap: CGFloat
    private func widths(_ w: CGFloat) -> [CGFloat] { let b = max(0, w - gap) / (first + 1); return [b * first, b] }
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let w = proposal.width.flatMap { $0.isFinite ? $0 : nil } ?? 350
        return CGSize(width: w, height: zip(subviews, widths(w)).map { $0.sizeThatFits(ProposedViewSize(width: $1, height: nil)).height }.max() ?? 0)
    }
    func placeSubviews(in b: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var x = b.minX
        for (v, w) in zip(subviews, widths(b.width)) { v.place(at: CGPoint(x: x, y: b.minY), proposal: ProposedViewSize(width: w, height: b.height)); x += w + gap }
    }
}

/// Le clavier de l'écran qui s'ouvre sur un champ, et le pavé d'un code PIN.
struct RgKeyboards: View {
    let open: Bool
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        let letters = LanguageChoice.effective == "fr" ? ["azertyuiop", "qsdfghjklm", "wxcvbn"] : ["qwertyuiop", "asdfghjkl", "zxcvbnm"]
        KNPair(first: 1.35, gap: 10 * u) {
            screen(typed: "") {
                ForEach(letters, id: \.self) { l in row(l.map { (String($0), 1) }, side: Double(10 - l.count) * 0.04) }
                row([("", 2), ("", 5), ("", 2)])
            }
            screen(typed: "••", dark: true) {
                ForEach([["1", "2", "3"], ["4", "5", "6"], ["7", "8", "9"], ["", "0", "⌫"]], id: \.self) { l in row(l.map { ($0, 1) }) }
            }
        }
        .frame(maxWidth: 520 * u)
        .environment(\.colorScheme, .dark)
        .accessibilityHidden(true)
    }

    private func screen(typed: String, dark: Bool = false, @ViewBuilder _ keys: () -> some View) -> some View {
        let shape = RoundedRectangle(cornerRadius: 14 * u, style: .circular), field = RoundedRectangle(cornerRadius: 7 * u, style: .circular)
        return ZStack(alignment: .top) {
            // En surimpression : plus large que son cadre, l'image le poussait sur le voisin.
            KN.color(0x0B1016).overlay { if !dark, let i = KNImages.shared.image("exemple-pro") { Image(decorative: i, scale: 1).resizable().interpolation(.high).aspectRatio(contentMode: .fill) } }.clipped()
            KN.color(0x05070A, 0.66)
            HStack(spacing: 3 * u) {
                if !typed.isEmpty { KNText(typed, .custom(15, weight: 620, leading: 1, mono: true), color: KN.color(0xE3EDF0), maxLines: 1).fixedSize() }
                KN.color(0xE3EDF0).frame(width: 1.6 * u, height: 16 * u).opacity(open ? 1 : 0)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 10 * u).frame(height: 32 * u)
            .background { field.fill(KN.color(0x0C1118)).overlay { field.strokeBorder(open ? kn.accent : KN.color(0x2B3742), lineWidth: (open ? 2 : 1) * u) } }
            .padding(16 * u)
            VStack(spacing: 4 * u, content: keys)
                .padding(EdgeInsets(top: 7 * u, leading: 6 * u, bottom: 8 * u, trailing: 6 * u)).background(KN.color(0x1A212B))
                .frame(maxHeight: .infinity, alignment: .bottom)
                .offset(y: open ? 0 : 116 * u)
                .animation(reduce ? nil : .timingCurve(0.2, 0.9, 0.1, 1, duration: 0.26), value: open)
        }
        .frame(height: 172 * u).clipShape(shape).overlay { shape.strokeBorder(kn.line, lineWidth: 1) }
    }

    /// `side` : la marge de chaque côté, en part de la largeur.
    private func row(_ keys: [(String, Double)], side: Double = 0) -> some View {
        GeometryReader { g in
            let w = g.size.width * (1 - 2 * side), gap = 3 * u, all = keys.reduce(0) { $0 + $1.1 }, one = max(0, (w - gap * CGFloat(keys.count - 1)) / all)
            HStack(spacing: gap) {
                ForEach(Array(keys.enumerated()), id: \.offset) { _, k in
                    KNText(k.0, .custom(11.5, weight: 500, leading: 1), color: KN.color(0xE3EDF0), maxLines: 1).fixedSize()
                        .frame(width: one * k.1, height: 21 * u).background(KN.color(0x33404D), in: RoundedRectangle(cornerRadius: 4 * u, style: .circular))
                }
            }
            .frame(width: g.size.width)
        }
        .frame(height: 21 * u)
    }
}

// MARK: - Veille et réveil

private struct RgWakePage: View {
    let desk: ComputerDesk
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        let asleep = !desk.alive || desk.waking?.state == .ligne, off = desk.lock == .offline
        VStack(alignment: .leading, spacing: 0) {
            RgSectionScene(desk: desk, section: .veille)
            if asleep {
                RgWaking(desk: desk, name: desk.name)
                if let by = helper { RgList(rows: [by]).overlay(alignment: .bottom) { kn.line.frame(height: 1) } }
            }
            if desk.lock == .offline { RgLock(title: desk.t("trust.hors"), text: desk.t("trust.horsT")) {}.padding(.top, -1) }
            RgList(rows: rows(asleep)).modifier(RgInert(on: off))
        }
    }

    private var helper: RgRow? {
        guard desk.shows("reveilpar"), !desk.wakers.isEmpty else { return nil }
        let names = [rg("value.reveilpar.0")] + desk.wakers.map(\.name)
        return desk.row("reveilpar", RgChoice(label: rg("setting.reveilpar.label"), titles: names, selection: desk.wakers.firstIndex { $0.id == desk.wokenBy }.map { $0 + 1 } ?? 0) { i in
            desk.act(.wokenBy(i == 0 ? nil : desk.wakers[i - 1].id))
        }, help: desk.wakerNote)
    }

    private func rows(_ asleep: Bool) -> [RgRow] {
        let j = desk.json
        var all = [desk.row("reveil", RgControls {
            RgState(desk.wakeArmed ? String(localized: "Autorisé") : rg("no"), dot: desk.wakeArmed ? .on : .off, color: kn.muted)
            KNButton(rg("button.reveil.label"), size: .small) { desk.act(.admin) }
        })]
        if !asleep, let by = helper { all.append(by) }
        if desk.shows("reveille") { all.append(desk.toggle("reveille", j.bool("waking.others") ?? true) { on in desk.put("wake/others", ["enabled": on], "waking.others", on) }) }
        if !asleep, let s = desk.sleeper {
            var r = desk.row("essaireveil", KNButton(rg("button.essaireveil.label", ["c": s.name]), size: .small) { desk.act(.tryWake(s.id)) }.disabled(desk.waking?.state == .envoi || desk.waking?.state == .attente),
                             help: desk.t("setting.essaireveil.help", ["c": s.name]))
            if desk.waking != nil { r.below = AnyView(RgWaking(desk: desk, name: s.name, small: true)) }
            all.append(r)
        }
        all.append(desk.toggle("eveille", j.bool("awake.session") ?? true) { on in desk.put("awake", ["session": on], "awake.session", on) })
        // Pas dessiné dans Link : la ligne d'Admin. Une Station d'avant ne la connaît pas.
        let idle = (j.any("idle.choices") as? [NSNumber] ?? []).map(\.intValue)
        if !Available.everything, !idle.isEmpty {
            let w: (String) -> String = { Ecran.named("admin:features.inactif.\($0)") }, minutes = j.int("idle.minutes") ?? 0
            all.append(RgRow(id: "inactif", title: w("titre"), help: w("aide"), later: false,
                             control: AnyView(RgChoice(label: w("titre"), titles: idle.map { $0 == 0 ? w("choix.0") : "\($0) min" }, selection: idle.firstIndex(of: minutes)) { i in
                                 desk.put("idle", ["minutes": idle[i]], "idle.minutes", idle[i])
                             }), below: nil))
        }
        if desk.shows("demarrer") { all.append(desk.toggle("demarrer", j.bool("startup.with_computer") ?? true) { on in desk.put("startup", ["with_computer": on], "startup.with_computer", on) }) }
        return all
    }
}

/// Où en est le réveil : une demande envoyée n'est pas une réussite.
private struct RgWaking: View {
    let desk: ComputerDesk
    let name: String
    var small = false
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        let s = desk.waking?.state ?? .repos, by = desk.waking?.by ?? desk.wakers.first?.name, words = ["c": name, "par": by ?? "KyberNow"]
        let going = s == .envoi || s == .attente
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .firstTextBaseline, spacing: 12 * u) {
                KNDot(state: s == .ligne ? .on : going ? .waiting : .off, text: 16 * u).frame(width: 14 * u, alignment: .leading).alignmentGuide(.firstTextBaseline) { $0[.bottom] }
                VStack(alignment: .leading, spacing: 3 * u) {
                    KNText(s == .envoi ? rg("wake.envoi") : rg("wake.\(s.rawValue)", words), .custom(small ? 16.5 : 19, weight: 620, width: small ? 106 : 112, leading: 1.25, tracking: -0.006))
                    let text = desk.wakeText ?? (s == .envoi ? "" : by == nil ? rg("wake.aucun") : rg("wake.\(s.rawValue)T", words))
                    if !text.isEmpty { KNText(text, .custom(15, leading: 1.4), color: kn.muted) }
                }
            }
            if s == .rien {
                VStack(alignment: .leading, spacing: 0) {
                    ForEach(0..<3, id: \.self) { i in
                        KNText(rg("wake.pistes.\(i)"), .custom(15), color: kn.textSecond).padding(.leading, 16 * u).padding(.vertical, 3 * u)
                            .overlay(alignment: .topLeading) { RgCorner().fill(kn.muted).frame(width: 7 * u, height: 7 * u).offset(y: 10.8 * u) }
                    }
                }
                .padding(.top, 10 * u).padding(.leading, 26 * u)
            }
            if !small, s != .ligne, desk.canWake { KNButton(rg(s == .rien ? "wake.encore" : "wake.bouton"), kind: .primary) { desk.act(.wake) }.disabled(going).padding(.top, 14 * u).padding(.leading, 26 * u) }
        }
        .padding(.top, (small ? 4 : 14) * u).padding(.bottom, (small ? 2 : 16) * u)
        .frame(maxWidth: .infinity, alignment: .leading)
        .overlay(alignment: .bottom) { if !small { kn.line.frame(height: 1) } }
        .accessibilityElement(children: .contain)
        .knPiece(settles: true)
    }
}

// MARK: - Applications

private struct RgAppsPage: View {
    let desk: ComputerDesk
    @State private var picking = false
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        let list = desk.devices.list("devices"), i = desk.launchIndex, none = i == 0
        VStack(alignment: .leading, spacing: 0) {
            RgSectionScene(desk: desk, section: .apps)
            if list.isEmpty { KNText(String(localized: "Vos appareils s'affichent ici après leur première session."), .custom(16), color: kn.muted).frame(minHeight: 78 * u) } else { RgColumns(spacing: 36) {
                VStack(spacing: 0) {
                    ForEach(Array(list.enumerated()), id: \.offset) { _, d in device(d, on: d.text("id") == desk.launchDevice?.text("id")) }
                }
                .rgWidth(300).accessibilityElement(children: .contain).accessibilityLabel(Text(verbatim: rg("apps.pour")))
                RgList(rows: [open(i), sub("fermer", "close_at_end", none), sub("saufbureau", "skip_desktop", none)])
            }
            .knPiece(settles: true) }
            if let titles = desk.titles { RgTitlesRows(desk: desk, titles: titles) }
        }
    }

    private func device(_ d: RgJSON, on: Bool) -> some View {
        var one = desk
        one.devices = RgJSON(["devices": [d.root]])
        let name = one.deviceName, app = one.launchName
        return KNPressable(action: { desk.pickDevice(d.text("id") ?? "") }, focusGap: -2) { s in
            HStack(spacing: 14 * u) {
                KNIcon(one.deviceIcon, side: KNIcon.side(for: 24) * u, color: on ? kn.accent : kn.muted)
                VStack(alignment: .leading, spacing: 0) {
                    KNText(name, .custom(15.5, weight: 620, leading: 1.25), maxLines: 1)
                    RgSmall(app)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(.horizontal, 14 * u).frame(minHeight: 67 * u)
            .background(on || s.hover ? kn.surface : .clear)
            .overlay(alignment: .topTrailing) { if on { Path { $0.addLines([.zero, CGPoint(x: 18 * u, y: 0), CGPoint(x: 18 * u, y: 18 * u)]); $0.closeSubpath() }.fill(kn.accent).frame(width: 18 * u, height: 18 * u) } }
        }
        .padding(.bottom, 1).overlay(alignment: .bottom) { kn.line.frame(height: 1) }
        .accessibilityElement(children: .combine).accessibilityAddTraits(on ? .isSelected : [])
    }

    private func open(_ i: Int) -> RgRow {
        var r = desk.row("ouvrir", LazyVGrid(columns: [GridItem(.flexible(), spacing: 6 * u), GridItem(.flexible())], spacing: 6 * u) {
            ForEach(0..<4, id: \.self) { k in tile(k, on: k == i) }
        })
        r.stack = true
        r.gap = 10
        return r
    }

    /// Les apps que cet ordinateur connaît : Steam et Playnite d'abord s'il les a.
    private var known: [RgJSON] { desk.apps.list("suggestions") + desk.apps.list("apps") }
    private func suggestion(_ k: Int) -> RgJSON? {
        known.first { a in let w = ((a.text("target") ?? "") + (a.text("name") ?? "")).lowercased(); return k == 1 ? w.contains("bigpicture") || w.contains("big picture") : w.contains("playnite") }
    }

    @ViewBuilder private func tile(_ k: Int, on: Bool) -> some View {
        let title = k == 3 && on ? desk.launchName : rg("apps.liste.\(k)"), there = k == 0 || k == 3 || suggestion(k) != nil || Available.everything
        KNPressable(action: { if k == 3 { picking.toggle() } else if k == 0 { launch(nil) } else if let a = suggestion(k) { launch(a) } }, radius: 8 * u) { s in
            HStack(spacing: 8 * u) {
                KNText(title, .custom(15, weight: 560), color: there ? kn.text : kn.faint, maxLines: 1).frame(maxWidth: .infinity, alignment: .leading)
                if k == 3 { KNIcon(.bas, side: KNIcon.side(for: 12) * u, color: kn.muted).rotationEffect(.degrees(picking ? 180 : 0)) }
            }
            .padding(.horizontal, 14 * u).frame(minHeight: 50 * u)
            .background { let r = RoundedRectangle(cornerRadius: 8 * u, style: .circular); r.fill(on ? kn.accent.opacity(0.11) : s.hover ? kn.surface : .clear).overlay { r.strokeBorder(on ? kn.accent : kn.line, lineWidth: on ? 1.6 * u : 1) } }
        }
        .disabled(!there)
        .accessibilityAddTraits(on ? .isSelected : [])
        .popover(isPresented: k == 3 ? $picking : .constant(false), arrowEdge: .bottom) {
            let names = known.map { $0.text("name") ?? "" }
            ScrollView { RgMenu(titles: names, selection: names.firstIndex(of: desk.launchName)) { picking = false; launch(known[$0]) } }.frame(maxHeight: 380).environment(\.kn, kn).environment(\.knUnit, u).rgPopover()
        }
    }

    private func launch(_ a: RgJSON?) {
        guard let id = desk.launchDevice?.text("id") else { return }
        desk.act(.launch(device: id, a.map { ["kind": $0.text("kind") ?? "app", "target": $0.text("target") ?? "", "close_at_end": desk.launchDevice?.bool("launch.close_at_end") ?? true, "skip_desktop": desk.launchDevice?.bool("launch.skip_desktop") ?? true] }))
    }

    private func sub(_ id: String, _ key: String, _ off: Bool) -> RgRow {
        let d = desk.launchDevice, on = off ? desk.launchDefaults : d?.bool("launch.\(key)") ?? false
        var r = desk.toggle(id, on) { v in
            guard let d, let device = d.text("id"), let kind = d.text("launch.kind") else { return }
            var l: [String: Any] = ["kind": kind, "target": d.text("launch.target") ?? "", "close_at_end": d.bool("launch.close_at_end") ?? false, "skip_desktop": d.bool("launch.skip_desktop") ?? false]
            l[key] = v
            desk.act(.launch(device: device, l))
        }
        r.off = off || key == "close_at_end" && d?.bool("launch.can_close") == false
        return r
    }
}

// MARK: - Invités

private struct RgGuestsPage: View {
    let desk: ComputerDesk
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        let j = desk.share, open = j.bool("share.open") ?? false, ok = desk.json.bool("share.enabled") ?? true
        VStack(alignment: .leading, spacing: 0) {
            RgSectionScene(desk: desk, section: .invites)
            if open { sharing(j).knPiece(settles: true) } else {
                RgCall(title: rg("guests.partager"), note: desk.shareNote, primary: true, off: !ok || !desk.canShare) { desk.act(.shareStart) }
            }
            RgList(rows: [desk.toggle("partage", ok) { on in desk.put("share", ["enabled": on], "share.enabled", on) }, talk(j, open)])
        }
    }

    private func talk(_ j: RgJSON, _ open: Bool) -> RgRow {
        var r = desk.toggle("parler", j.bool("share.guests_speak") ?? false) { on in desk.put("share", ["guests_speak": on], "", nil) }
        r.off = !open && !Available.everything
        return r
    }

    private func sharing(_ j: RgJSON) -> some View {
        RgColumns(spacing: 40) {
            VStack(alignment: .leading, spacing: 12 * u) {
                RgTitle(rg("guests.code"))
                KNCodeTiles(Share.formatCode(j.text("share.code") ?? ""), size: 28)
                KNText(rg("guests.aide"), .custom(15, leading: 1.38), color: kn.muted, wrap: .plain)
                HStack(spacing: 8 * u) {
                    KNButton(rg(desk.busy == "copie" ? "guests.copie" : "guests.copier"), icon: desk.busy == "copie" ? .ok : nil, size: .small) { desk.act(.shareCopy) }
                    KNButton(rg("guests.nouveau"), kind: .bare, size: .small) { desk.act(.shareCode) }
                }
            }
            .rgWidth(330)
            VStack(spacing: 0) {
                ForEach(desk.guests) { g in
                    HStack(spacing: 12 * u) {
                        if g.pending { KNDot(state: .waiting, text: 16 * u) }
                        VStack(alignment: .leading, spacing: 0) {
                            KNText(g.pending ? desk.asks(g.name) : g.name, .custom(16, weight: 620, leading: 1.25))
                            RgSmall(g.detail)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        if g.pending {
                            KNButton(rg("guests.accepter"), kind: .primary, size: .small) { desk.act(.guest(g.id, "accept")) }
                            KNButton(rg("guests.refuser"), kind: .bare, size: .small) { desk.act(.guest(g.id, "refuse")) }
                        } else {
                            RgPicker(label: rg("guests.role", ["p": g.name]), titles: (0..<3).map { rg("guests.roles.\($0)") }, selection: g.role) { desk.act(.guestRole(g.id, ["spectator", "player", "kbm"][$0])) }
                            RgIconButton(icon: .non, label: rg("guests.retirer") + " " + g.name) { desk.act(.guestOut(g.id)) }
                        }
                    }
                    .padding(.vertical, g.pending ? 8 * u : 0)
                    .frame(minHeight: 61 * u).padding(.bottom, 1).overlay(alignment: .bottom) { kn.line.frame(height: 1) }
                }
                KNButton(rg("guests.arreter"), size: .small) { desk.act(.shareStop) }.frame(maxWidth: .infinity, minHeight: 62 * u, alignment: .trailing)
            }
        }
        .padding(.top, 12 * u).padding(.bottom, 19 * u)
        .overlay(alignment: .bottom) { kn.line.frame(height: 1) }
    }
}

/// Un grand bouton et ce qu'il faut savoir avant.
private struct RgCall: View {
    let title: String
    let note: String
    let primary: Bool
    var off = false
    let action: () -> Void
    @Environment(\.rgPhone) private var phone
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        RgColumns(alignment: .center, spacing: 26, gap: 12) {
            KNButton(title, kind: primary ? .primary : .outline, size: .large, action: action).fixedSize()
            KNText(note, .custom(16), color: kn.muted).frame(maxWidth: 544 * u, alignment: .leading)
            if !phone { Spacer(minLength: 0) }
        }
        .modifier(RgInert(on: off))
        .padding(.top, 12 * u).padding(.bottom, 23 * u)
        .overlay(alignment: .bottom) { kn.line.frame(height: 1) }
        .knPiece(settles: true)
    }
}

/// Un code, une tuile par chiffre.
struct KNCodeTiles: View {
    let code: String
    let size: CGFloat
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    init(_ code: String, size: CGFloat = 26) { self.code = code; self.size = size }
    var body: some View {
        HStack(spacing: 5 * u) {
            ForEach(Array(code.enumerated()), id: \.offset) { _, c in
                if c.isWhitespace { Color.clear.frame(width: 0.3 * size * u, height: 1) } else {
                    KNText(String(c), .custom(size, weight: 500, leading: 1, mono: true), maxLines: 1)
                        .frame(width: 1.42 * size * u, height: 1.86 * size * u)
                        .background { let r = RoundedRectangle(cornerRadius: 6 * u, style: .circular); r.fill(kn.relief).overlay { r.strokeBorder(kn.lineStrong, lineWidth: 1) } }
                }
            }
        }
        .accessibilityElement().accessibilityLabel(Text(verbatim: code.map(String.init).joined(separator: " ")))
    }
}

// MARK: - Prêt

private struct RgLendPage: View {
    let desk: ComputerDesk
    @State private var picking = false
    @State private var naming = false
    @State private var first = ""
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        let j = desk.json, ok = j.bool("lend.enabled") ?? false, who = desk.borrower
        VStack(alignment: .leading, spacing: 0) {
            RgSectionScene(desk: desk, section: .pret)
            RgCall(title: rg(who == nil ? "pret.preter" : "pret.reprendre"), note: who.map { "*" + desk.lentWords($0) + "* " + rg("pret.avis", ["personne": $0.name]) } ?? rg("pret.note"), primary: who == nil, off: who == nil && (!ok || desk.readOnly)) { desk.act(who == nil ? .lend : .takeBack) }
            RgList(rows: rows(j, ok)).modifier(RgInert(on: desk.readOnly))
            if !desk.friends.list("friends").isEmpty || Available.everything { RgFriends(desk: desk).modifier(RgInert(on: !ok || desk.readOnly)).knPiece(settles: true) }
        }
    }

    private func rows(_ j: RgJSON, _ ok: Bool) -> [RgRow] {
        var r = [desk.toggle("pretok", ok) { on in desk.put("lend", ["enabled": on], "lend.enabled", on) },
                 desk.choice("duree", desk.durationIndex) { i in let s: Any = [3600, 7200, 14400][safe: i].map { $0 as Any } ?? NSNull(); desk.put("lend", ["duration": s], "lend.duration", s) }]
        if desk.shows("steam") { r.append(desk.choice("steam", j.bool("lend.steam") == true ? 1 : 0) { i in desk.put("lend", ["steam": i == 1], "lend.steam", i == 1) }) }
        r.append(desk.row("permises", apps(j)))
        r.append(desk.row("prenom", RgControls {
            if naming { KNField(prompt: j.text("lend.host_default") ?? "", text: $first, height: 44) { save() }.frame(width: 220 * u) }
            KNButton(rg("button.prenom.label"), size: .small) { if naming { save() } else { first = j.text("lend.host_name") ?? ""; naming = true } }
        }, help: rg("setting.prenom.help", ["personne": desk.hostName])))
        for i in 1..<r.count { r[i].off = !ok }
        return r
    }

    private func save() { naming = false; desk.put("lend", ["host_name": first], "lend.host_name", first) }

    private func apps(_ j: RgJSON) -> some View {
        let mine = j.list("lend.apps"), more = (desk.apps.list("suggestions") + desk.apps.list("apps")).filter { a in !mine.contains { $0.text("target") == a.text("target") } }
        func send(_ list: [RgJSON]) { desk.put("lend", ["apps": list.map { ["kind": $0.text("kind") ?? "app", "target": $0.text("target") ?? ""] }], "lend.apps", list.map(\.root)) }
        return RgControls {
            RgControls(spacing: 6) {
                ForEach(Array(mine.enumerated()), id: \.offset) { i, a in
                    KNPressable(action: { var l = mine; l.remove(at: i); send(l) }) { s in
                        HStack(spacing: 8 * u) { KNText(a.text("name") ?? "", .custom(14.5, weight: 600), maxLines: 1).fixedSize(); KNIcon(.non, side: KNIcon.side(for: 12) * u, color: kn.muted) }
                            .padding(.horizontal, 12 * u).frame(minHeight: 44 * u)
                            .background { let r = RoundedRectangle(cornerRadius: 6 * u, style: .circular); r.fill(s.hover ? kn.surface : .clear).overlay { r.strokeBorder(kn.lineStrong, lineWidth: 1) } }
                    }
                    .accessibilityLabel(Text(verbatim: rg("pret.retireApp", ["a": a.text("name") ?? ""])))
                }
            }
            KNButton(rg("pret.app"), icon: .plus, size: .small) { picking.toggle() }
                .popover(isPresented: $picking, arrowEdge: .bottom) {
                    ScrollView { RgMenu(titles: more.map { $0.text("name") ?? "" }, selection: nil) { picking = false; send(mine + [more[$0]]) } }.frame(maxHeight: 380).environment(\.kn, kn).environment(\.knUnit, u).rgPopover()
                }
        }
    }
}

extension Array { subscript(safe i: Int) -> Element? { indices.contains(i) ? self[i] : nil } }

/// La semaine des habitués : à quelles heures l'ordinateur leur est prêté.
private struct RgFriends: View {
    let desk: ComputerDesk
    @Environment(\.rgPhone) private var phone
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private struct Slot { var friend: RgJSON, name: String, from: Double, to: Double, words: String }
    private func hour(_ s: String) -> Double { let p = s.split(separator: ":").compactMap { Double($0) }; return p.count == 2 ? p[0] + p[1] / 60 : 0 }
    private func short(_ s: String) -> String { let p = s.split(separator: ":").compactMap { Int($0) }; return p.count == 2 && p[1] > 0 ? "\(p[0]):\(String(format: "%02d", p[1]))" : "\(p.first ?? 0)" }

    private func slots(_ day: Int) -> [Slot] {
        desk.friends.list("friends").flatMap { f in
            f.list("slots").filter { (($0.any("days") as? [NSNumber]) ?? []).contains { $0.intValue == day } }.map { s in
                let a = s.text("start") ?? "0:00", b = s.text("end") ?? "0:00", n = f.text("name") ?? ""
                return Slot(friend: f, name: n, from: hour(a), to: hour(b), words: n + " " + short(a) + "–" + short(b) + (LanguageChoice.effective == "fr" ? "\u{A0}h" : ""))
            }
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            (phone ? AnyLayout(VStackLayout(alignment: .leading, spacing: 12 * u)) : AnyLayout(HStackLayout(alignment: .top, spacing: 20 * u))) {
                VStack(alignment: .leading, spacing: 3 * u) { RgTitle(rg("pret.semaine")); KNText(rg("pret.semaineT"), .custom(15), color: kn.muted) }.frame(maxWidth: .infinity, alignment: .leading)
                KNButton(rg("pret.ami"), icon: .plus, size: .small) { desk.act(.admin) }
            }
            HStack(alignment: .top, spacing: (phone ? 4 : 8) * u) {
                ForEach(0..<7, id: \.self) { d in
                    let list = slots(d), name = rg("pret.jours.\(d)")
                    VStack(spacing: 7 * u) {
                        KNText(name, .custom(14.5, weight: 620), maxLines: 1)
                        GeometryReader { g in
                            ZStack(alignment: .topLeading) {
                                ForEach(0..<4, id: \.self) { i in kn.line.frame(height: 1).offset(y: g.size.height * CGFloat(i) / 4) }
                                ForEach(Array(list.enumerated()), id: \.offset) { _, s in
                                    KNCutShape(radius: 0, chamfer: 9 * u).fill(kn.fill).frame(height: max(6, g.size.height * CGFloat(min(24, s.to < s.from ? 24 : s.to) - max(8, s.from)) / 16)).offset(y: g.size.height * CGFloat(max(8, s.from) - 8) / 16)
                                }
                            }
                        }
                        .frame(height: 92 * u)
                        .background(kn.band).clipShape(RoundedRectangle(cornerRadius: 6 * u, style: .circular))
                        .overlay { RoundedRectangle(cornerRadius: 6 * u, style: .circular).strokeBorder(kn.line, lineWidth: 1) }
                        KNText(list.first?.words ?? " ", .custom(phone ? 12 : 13.5), color: kn.muted, maxLines: phone ? 3 : 1, align: .center)
                    }
                    .frame(maxWidth: .infinity)
                    .accessibilityElement(children: .ignore).accessibilityLabel(Text(verbatim: name + ", " + list.map(\.words).joined(separator: ", ")))
                }
            }
            .padding(.top, 14 * u)
        }
        .padding(.top, 19 * u)
        .overlay(alignment: .top) { kn.lineStrong.frame(height: 1) }
        .padding(.top, 20 * u)
    }
}

// MARK: - Enregistrements

private struct RgVideosPage: View {
    let desk: ComputerDesk
    @State private var asked: String?
    @State private var folder: String?
    @Environment(\.rgPhone) private var phone
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        let j = desk.json, codec = desk.picture.codec, files = desk.recordings.list("files")
        VStack(alignment: .leading, spacing: 0) {
            RgSectionScene(desk: desk, section: .videos)
            if codec == .pyrowave || codec == .av1 { RgWarn(desk.t("videos.format")).padding(.bottom, 8 * u) }
            RgList(rows: [desk.toggle("enreg", j.bool("recordings.allowed") ?? true) { on in desk.put("recordings", ["allowed": on], "recordings.allowed", on) },
                          desk.choice("gardervid", desk.keepIndex) { i in desk.put("recordings", ["keep_days": [7, 30, 90, 0][i]], "recordings.keep_days", [7, 30, 90, 0][i]) }, place(j)]).modifier(RgInert(on: desk.readOnly))
            RgGroup(title: rg("videos.titre"))
            if files.isEmpty { KNText(rg("videos.vide"), .custom(16), color: kn.muted).frame(minHeight: 78 * u) }
            ForEach(Array(files.enumerated()), id: \.offset) { i, f in
                video(f, i).frame(minHeight: 77 * u).padding(.bottom, 1).overlay(alignment: .bottom) { kn.line.frame(height: 1) }.knPiece(settles: true)
            }
        }
    }

    private func place(_ j: RgJSON) -> RgRow {
        let now = j.bool("recordings.custom_folder") == false ? "" : j.text("recordings.folder") ?? "", words = now.isEmpty ? String(localized: "Vidéos › KyberNow") : now
        let free = desk.freeSpace.map { rg("setting.dossier.help", ["place": $0]) }
        return desk.row("dossier", RgControls {
            if folder != nil { KNField(prompt: String(localized: "Vidéos › KyberNow"), text: Binding(get: { folder ?? "" }, set: { folder = $0 }), height: 44) { save() }.rgWidth(340) }
            KNButton(rg("button.dossier.label"), size: .small) { if folder == nil { folder = now } else { save() } }
        }, help: now.isEmpty ? free ?? words + "." : words + (desk.freeSpace.map { " · \($0)" } ?? ""))
    }
    private func save() { if let f = folder { desk.act(.folder(f)) }; folder = nil }
    private func title(_ f: RgJSON) -> String {
        guard let at = f.int("modified") else { return f.text("name") ?? "" }
        let s = Moment.describe(Date(timeIntervalSince1970: Double(at)))
        return s.prefix(1).uppercased() + s.dropFirst()
    }
    private func detail(_ f: RgJSON) -> String {
        [f.int("duration_ms").map { Duration.seconds(Double($0) / 1000).formatted(.time(pattern: $0 >= 3_600_000 ? .hourMinuteSecond : .minuteSecond)) }, f.int("size").map { Int64($0).formatted(.byteCount(style: .file)) }].compactMap { $0 }.joined(separator: " · ")
    }

    @ViewBuilder private func video(_ f: RgJSON, _ i: Int) -> some View {
        let name = f.text("name") ?? "", title = f.text("shown") ?? title(f), detail = f.text("detail") ?? detail(f)
        if asked == name {
            HStack(spacing: 8 * u) {
                KNText(rg("videos.confirme"), .custom(16)).frame(maxWidth: .infinity, alignment: .leading)
                KNButton(rg("videos.supprimer"), size: .small) { asked = nil; desk.act(.deleteRecording(name)) }
                KNButton(rg("videos.annuler"), kind: .bare, size: .small) { asked = nil }
            }
        } else {
            HStack(spacing: 8 * u) {
                Group { if let p = f.any("picture") as? String { KNImage(p).scaledToFill() } else { KNIcon(.recordings, side: 26 * u, color: kn.muted) } }
                    .frame(width: 96 * u, height: 54 * u).background(kn.surface).clipShape(RoundedRectangle(cornerRadius: 6 * u, style: .circular)).padding(.trailing, 10 * u)
                VStack(alignment: .leading, spacing: 0) { KNText(title, .strong(), maxLines: phone ? 3 : 1); RgSmall(desk.downloads[name] ?? detail) }.frame(maxWidth: .infinity, alignment: .leading)
                if desk.downloads[name] != nil { RgIconButton(icon: .non, label: rg("videos.annuler") + ", " + title) { desk.act(.stopDownload(name)) } } else {
                    RgIconButton(icon: .lire, label: rg("videos.lire") + ", " + title) { desk.act(.play(name)) }
                    RgIconButton(icon: .telecharger, label: rg("videos.telecharger") + ", " + title) { desk.act(.download(name)) }
                }
                RgIconButton(icon: .corbeille, label: rg("videos.supprimer") + ", " + title) { asked = name }.disabled(desk.readOnly)
            }
        }
    }
}

// MARK: - Fiche

private struct RgCardPage: View {
    let desk: ComputerDesk
    @State private var name = ""
    @State private var asked = false
    @Environment(\.rgPhone) private var phone
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            RgColumns(alignment: .center, spacing: 36) {
                KNMiniBlock(side: (phone ? 150 : 240) * u, alive: desk.alive).frame(width: (phone ? 156 : 250) * u, height: (phone ? 156.5 : 246) * u, alignment: .topLeading)
                VStack(alignment: .leading, spacing: 0) {
                    KNField(title: rg("computerCard.nom"), text: $name) { rename() }.frame(maxWidth: 420 * u).padding(.bottom, 22 * u)
                    RgTitle(rg("computerCard.teinte"))
                    KNText(rg("computerCard.teinteT"), .custom(16), color: kn.muted)
                    HStack(spacing: 8 * u) { ForEach([KN.Tint.spectre, .glacier], id: \.self) { tint($0) } }.padding(.top, 12 * u)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .knPiece(settles: true)
            RgGroup(title: rg("computerCard.infos"))
            let facts: [(String, Bool)] = [(desk.os, false), (desk.gpu ?? "–", false), (desk.address, true), (desk.fingerprint ?? "–", true), (desk.accessWords, false)]
            ForEach(Array(facts.enumerated()), id: \.offset) { i, f in fact(rg("computerCard.lignes.\(i)"), f.0, mono: f.1) }
            if let p = desk.presented { certificate(p) }
            RgList(rows: desk.more(.fiche))
            RgColumns(alignment: .center, spacing: 8, gap: 12) {
                VStack(alignment: .leading, spacing: 0) {
                    KNText(asked ? desk.t("computerCard.confirme") : rg("computerCard.retirer"), .custom(16))
                    KNText(desk.t("computerCard.retirerT"), .custom(15), color: kn.muted)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                if asked {
                    KNButton(rg("computerCard.oui"), size: .small) { desk.act(.remove) }
                    KNButton(rg("computerCard.non"), kind: .bare, size: .small) { asked = false }
                } else { KNButton(rg("computerCard.oui"), size: .small) { asked = true } }
            }
            .padding(.top, 20 * u).knPiece(settles: true)
        }
        .onAppear { name = desk.name }
        .onChange(of: desk.name) { _, n in name = n }
        .onDisappear { rename() }
    }

    private func rename() { let n = name.trimmingCharacters(in: .whitespaces); if !n.isEmpty, n != desk.name { desk.act(.rename(n)) } }

    private func tint(_ t: KN.Tint) -> some View {
        let on = desk.tint == t
        return KNPressable(action: { desk.act(.tint(t)) }, radius: 10 * u) { s in
            HStack(spacing: 10 * u) {
                KNMiniBlock(side: 42 * u).environment(\.kn, kn.with(tint: t))
                KNText(Ecran.link("teintes.\(t == .glacier ? "glacier" : "spectre")"), .custom(16, weight: 560), maxLines: 1)
            }
            .padding(.leading, 10 * u).padding(.trailing, 18 * u).frame(minHeight: 60 * u)
            .background { let r = RoundedRectangle(cornerRadius: 10 * u, style: .circular); r.fill(s.hover ? kn.surface : .clear).overlay { r.strokeBorder(on ? kn.accent : kn.line, lineWidth: on ? 1.6 * u : 1) } }
        }
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    private func fact(_ label: String, _ value: String, mono: Bool) -> some View {
        RgFact {
            KNText(label, .custom(15.5), color: kn.muted, maxLines: 1).fixedSize()
            KNText(value, mono ? .custom(15.5 * 0.86, tracking: -0.02, mono: true) : .custom(15.5), maxLines: 2, align: phone ? .leading : .trailing).textSelection(.enabled)
        }
        .padding(.vertical, (phone ? 8 : 0) * u).frame(minHeight: 45 * u).padding(.bottom, 1).overlay(alignment: .bottom) { kn.line.frame(height: 1) }
        .accessibilityElement(children: .combine).knPiece(settles: true)
    }

    /// Station réinstallée : l'empreinte présentée, à comparer avant de la retenir.
    private func certificate(_ p: String) -> some View {
        VStack(alignment: .leading, spacing: 10 * u) {
            fact(StatsText.presented, p, mono: true)
            RgWarn(StatsText.compare)
            KNButton(StatsText.trust, kind: .primary, size: .small) { desk.act(.trust) }
        }
    }
}

/// Un nom et sa valeur, aux deux bouts ; au téléphone, l'une sous l'autre quand elles ne tiennent pas.
private struct RgFact<Content: View>: View {
    @ViewBuilder let content: () -> Content
    @Environment(\.rgPhone) private var phone
    @Environment(\.knUnit) private var u
    var body: some View {
        if phone {
            KNSpread(gap: 12 * u) { content() }
        } else { KNSpread(gap: 20 * u, wraps: false) { content() } }
    }
}

/// Deux vues écartées ; trop larges ensemble, la seconde passe dessous.
private struct KNSpread: Layout {
    let gap: CGFloat
    var wraps = true
    private func fits(_ s: Subviews, _ w: CGFloat) -> Bool { s[0].sizeThatFits(.unspecified).width + gap + s[1].sizeThatFits(.unspecified).width <= w }
    func sizeThatFits(proposal: ProposedViewSize, subviews s: Subviews, cache: inout ()) -> CGSize {
        let w = proposal.width ?? 400, a = s[0].sizeThatFits(.unspecified)
        if fits(s, w) || !wraps { return CGSize(width: w, height: max(a.height, s[1].sizeThatFits(ProposedViewSize(width: max(0, w - a.width - gap), height: nil)).height)) }
        return CGSize(width: w, height: a.height + s[1].sizeThatFits(ProposedViewSize(width: w, height: nil)).height)
    }
    func placeSubviews(in b: CGRect, proposal: ProposedViewSize, subviews s: Subviews, cache: inout ()) {
        let a = s[0].sizeThatFits(.unspecified)
        if fits(s, b.width) || !wraps {
            let p = ProposedViewSize(width: max(0, b.width - a.width - gap), height: nil), v = s[1].sizeThatFits(p)
            s[0].place(at: CGPoint(x: b.minX, y: b.midY - a.height / 2), proposal: .unspecified)
            s[1].place(at: CGPoint(x: b.maxX - v.width, y: b.midY - v.height / 2), proposal: p)
        } else {
            s[0].place(at: b.origin, proposal: .unspecified)
            s[1].place(at: CGPoint(x: b.minX, y: b.minY + a.height), proposal: ProposedViewSize(width: b.width, height: nil))
        }
    }
}
