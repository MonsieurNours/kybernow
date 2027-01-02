// Les réglages à la télécommande (maquettes : scène « tvset ») : une liste à
// gauche, et à droite, toujours à la même place, ce que l'élément visé fait et
// ce que ça change. Trois niveaux : les rubriques, leurs réglages, leurs choix.
// OK ou droite avance, Retour ou gauche remonte d'un niveau, le focus revient
// d'où il est parti.

import KyberKit
import SwiftUI

func tvs(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.settings("tv." + key, values) }

/// Un réglage, tel que la télé le montre.
struct TVSetting: Identifiable {
    struct Option { var name: String, help = "", extra: String? = nil, refused = false }
    enum Kind {
        /// Une rubrique, une page : s'ouvre.
        case opens
        case toggle(Bool)
        case choice([Option], Int?)
        case dial(TVDial)
        /// Fait quelque chose tout de suite.
        case button
        /// Se lit seulement.
        case fact
    }
    let id: String
    var name: String
    var help = ""
    var value = ""
    /// À droite du titre de l'explication.
    var note = ""
    var icon: KN.Icon?
    var kind = Kind.opens
    /// Éteint, encore atteignable : l'explication dit pourquoi.
    var off = false
    var locked = false
    /// Un grand bouton au contour.
    var stands = false
    /// Le choix pris, l'interrupteur (0 ou 1), le bouton.
    var choose: (Int) -> Void = { _ in }
}

/// Une valeur qui se règle à gauche et à droite.
struct TVDial {
    var steps: [Int]
    var now: Int
    var unit = ""
    var words: (Int) -> String
    var part: (Int) -> Double
    /// « Reprendre 60 Mbit/s, le choix du profil ».
    var again: (title: String, act: () -> Void)?
}

/// Ce que la page montre en ce moment : l'aperçu et l'explication le lisent.
struct TVAim: Equatable {
    var level = 0
    var section = ""
    var setting = ""
    /// Le choix visé, avant de le prendre ; pour une valeur, celle qu'on règle.
    var option: Int?
}

/// Un groupe de rubriques, sous le nom de ce qu'il règle.
struct TVSettingsGroup: Identifiable { var id: Int, title: String?, computer = false, items: [TVSetting] }

/// L'explication, sous l'aperçu.
struct TVSettingsWords { var title: String, text: String, note = ""; static let none = TVSettingsWords(title: "", text: "") }

/// Où l'on est, gardé hors de la page : la session et la vitrine l'ouvrent où elles veulent.
@MainActor @Observable final class TVSettingsPlace {
    var level = 0
    var section = ""
    var setting = ""
    /// La valeur pendant qu'on la règle.
    var dial: Int?
    /// Le dernier élément visé de chaque liste.
    var kept: [String: String] = [:]
    var focused: String?
    /// « Réglé », un court instant.
    var told: String?
    var back = false
    /// Le choix pris a lancé quelque chose (le test d'Auto) : on reste dessus jusqu'au bout.
    var busy = false
    /// Vitrine : l'élément montré avec le focus.
    var pinned: String?
    @ObservationIgnored private var hush: Task<Void, Never>?

    var key: String { level == 0 ? "" : level == 1 ? section : section + "/" + setting }
    func open(section s: String) { (back, level, section, dial) = (false, 1, s, nil) }
    func open(setting s: String) { (back, level, setting, dial) = (false, 2, s, nil) }
    func up() {
        back = true
        if level == 2 { kept[section] = setting; level = 1 } else if level == 1 { kept[""] = section; level = 0 }
        dial = nil
    }
    func say(_ words: String) {
        told = words
        hush?.cancel()
        hush = Task { try? await Task.sleep(for: .milliseconds(1700)); if !Task.isCancelled { told = nil } }
    }
}

/// Le cadre commun : l'ordinateur ou l'app donnent leurs listes, leur aperçu et leurs mots.
struct TVSettingsFrame<Preview: View, Extra: View>: View {
    let place: TVSettingsPlace
    /// Au-dessus du titre, puis le titre, à chaque niveau.
    let title: (TVSettingsPlace) -> (String, String)
    /// Le bloc de l'ordinateur ; nil : le symbole de Link.
    var alive: Bool?
    let groups: [TVSettingsGroup]
    let settings: (String) -> [TVSetting]
    /// Une rubrique fermée : pourquoi, et quoi faire.
    var closed: (String) -> TVClosed? = { _ in nil }
    /// Un réglage qui a sa page (le journal).
    var steps: (String) -> TVClosed? = { _ in nil }
    /// Sous la liste d'une rubrique.
    var foot: (String) -> (String, String)? = { _ in nil }
    let words: (TVAim) -> TVSettingsWords
    let close: () -> Void
    @ViewBuilder let preview: (TVAim) -> Preview
    /// Sous l'explication (« ce que ça change »).
    @ViewBuilder let extra: (TVAim) -> Extra
    @FocusState private var focus: String?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.accessibilityReduceMotion) private var reduce
    @State private var page = TVFocus()

    /// La page de mots ouverte en ce moment.
    private var card: TVClosed? { place.level == 1 ? closed(place.section) : place.level == 2 ? steps(place.setting) : nil }
    private var current: TVSetting? { place.level == 2 ? settings(place.section).first { $0.id == place.setting } : nil }
    private var aim: TVAim {
        var a = TVAim(level: place.level, section: place.section, setting: place.setting)
        let f = place.focused ?? first
        switch place.level {
        case 0: a.section = f; a.setting = ""
        case 1: a.setting = closed(place.section) == nil ? f : ""
        default:
            if case let .dial(d)? = current?.kind { a.option = place.dial ?? d.now } else { a.option = f.hasPrefix("o") ? Int(f.dropFirst()) : nil }
        }
        return a
    }
    /// L'élément visé en arrivant : le dernier de cette liste, sinon le choix pris, sinon le premier.
    private var first: String {
        let l = rows.map(\.id)
        if let k = place.kept[place.key], l.contains(k) { return k }
        if place.level == 2, case let .choice(_, now?)? = current?.kind { return "o\(now)" }
        return l.first ?? ""
    }
    private var rows: [TVSetting] {
        switch place.level {
        case 0: return groups.flatMap(\.items)
        case 1: return card?.actions ?? settings(place.section)
        default:
            if let card { return card.actions }
            switch current?.kind {
            case let .choice(o, now)?:
                return o.enumerated().map { i, o in TVSetting(id: "o\(i)", name: o.name, help: o.help, kind: .fact, off: o.refused, choose: { _ in take(i, now) }) }
            case let .dial(d)?:
                var r = [TVSetting(id: "reg", name: current?.name ?? "")]
                if let a = d.again { r.append(TVSetting(id: "auto", name: a.title, kind: .button, choose: { _ in a.act(); done() })) }
                return r
            default: return []
            }
        }
    }

    var body: some View {
        let aim = aim
        if page.shown != place.pinned { page.shown = place.pinned }
        return ZStack(alignment: .topLeading) {
            header.frame(width: 640 * u, alignment: .leading).padding(.leading, 96 * u).padding(.top, 56 * u)
            TVSettingsList(place: place, target: place.focused ?? first) { list }
                .padding(.leading, 72 * u).padding(.top, 206 * u)
            VStack(alignment: .leading, spacing: 0) {
                preview(aim)
                    .frame(width: 1010, height: 568)
                    .background(kn.band)
                    .clipShape(RoundedRectangle(cornerRadius: 24, style: .circular))
                    .accessibilityHidden(true)
                TVSettingsLegend(words: words(aim)) { extra(aim) }.frame(width: 1010, alignment: .leading).padding(.top, 28)
            }
            .padding(.leading, 800).padding(.top, 72)
            TVLegend(entries: help, size: 26, bare: true).frame(height: 40 * u).frame(maxHeight: .infinity, alignment: .bottomLeading).padding(.leading, 800).padding(.bottom, 36)
            if let told = place.told { TVSettingsTold(text: told).frame(maxHeight: .infinity, alignment: .bottomLeading).padding(.leading, 96).padding(.bottom, 36) }
        }
        .frame(width: 1920, height: 1080, alignment: .topLeading)
        .animation(reduce ? nil : .easeOut(duration: 0.2), value: place.told)
        .environment(\.tvFocus, page)
        .tvKeepsFocus($focus, first, takes: true)
        .onAppear { page.changed = { id, on in if on, place.pinned == nil { place.focused = id; place.kept[place.key] = id } } }
        .onChange(of: place.key) { _, _ in place.focused = nil }
        // Une autre liste (une rubrique, des choix, la fiche « hors ligne » qui laisse place aux réglages) : le
        // second appui d'un double appui n'agit pas sur sa première ligne.
        .onChange(of: [place.key, card?.title ?? ""]) { _, _ in page.settles() }
        .onExitCommand(perform: up)
    }

    private var help: [TVLegend.Entry] {
        let dial = if case .dial? = current?.kind { true } else { false }
        return [.init(id: "back", signs: [.icon(.retour)], text: tvs("back"))] + (dial ? [.init(id: "ok", signs: [.ok], text: tvs("confirm"))]
            : [.init(id: "move", signs: [.upDown], text: tvs("move")), .init(id: "ok", signs: [.ok], text: tvs("choose"))])
    }

    private var header: some View {
        let (over, name) = title(place)
        return HStack(spacing: 26 * u) {
            // Posés au demi-point, comme dans la maquette : un pixel de moins en haut du bloc, le trait du symbole sur ses pixels.
            if let alive { KNMiniBlock(side: 104 * u, alive: alive).scaleEffect(x: 1, y: 103 / 104, anchor: .bottom) } else { KNMark(product: .link, side: 78 * u).offset(y: -0.5) }
            VStack(alignment: .leading, spacing: 4 * u) {
                KNText(over, .custom(26, leading: 1.35), color: kn.muted, maxLines: 1)
                KNText(name, .custom(46, weight: 640, width: 125, leading: 1.08, tracking: -0.028), wrap: .balance, maxLines: 2).accessibilityAddTraits(.isHeader)
            }
            .id(name)
            .transition(reduce ? .opacity : .opacity.combined(with: .offset(x: place.back ? -18 : 18)))
        }
        .frame(minHeight: alive == nil ? nil : 104 * u)
        .animation(reduce ? nil : KN.Motion.swapCurve.animation(KN.Motion.swapDuration), value: name)
    }

    @ViewBuilder private var list: some View {
        VStack(alignment: .leading, spacing: 0) {
            if place.level == 0 {
                ForEach(Array(groups.enumerated()), id: \.offset) { i, g in
                    if let t = g.title { TVSettingsGroupTitle(title: t, computer: g.computer).padding(.top, i > 0 ? 18 * u : 0) }
                    ForEach(g.items) { row($0) }
                }
            } else if let card {
                TVClosedCard(closed: card)
                ForEach(card.actions) { row($0) }
            } else if place.level == 2, case let .dial(d)? = current?.kind {
                TVPress(id: "reg", focus: $focus, action: { keep(d) }) { on in
                    TVDialCard(dial: d, value: place.dial ?? d.now, name: current?.name ?? "", lit: on)
                }
                .onMoveCommand { way in turn(d, way) }
                .accessibilityLabel(Text(verbatim: current?.name ?? "")).accessibilityValue(Text(verbatim: spoken(d)))
                .accessibilityAdjustableAction { turn(d, $0 == .increment ? .right : .left) }
                .modifier(TVPlaced(id: "reg"))
                ForEach(rows.dropFirst()) { row($0) }
            } else {
                ForEach(rows) { row($0) }
                if place.level == 1, let f = foot(place.section) { TVSettingsFoot(title: f.0, text: f.1) }
            }
        }
        .id(place.key)
        .transition(reduce ? .opacity : .asymmetric(insertion: .opacity.combined(with: .offset(x: place.back ? -24 : 24)), removal: .opacity))
    }

    private func spoken(_ d: TVDial) -> String { let v = d.words(place.dial ?? d.now); return d.unit.isEmpty ? v : v + " " + d.unit }

    private func row(_ s: TVSetting) -> some View {
        let picked: Bool? = if place.level == 2, case let .choice(_, now)? = current?.kind { s.id == now.map { "o\($0)" } } else { nil }
        return TVPress(id: s.id, focus: $focus, action: { press(s) }) { on in TVSettingRow(setting: s, picked: picked, lit: on) }
            .onMoveCommand { way in
                // « Gauche » remonte d'une liste ; fermer la page, c'est Retour.
                if way == .left { if place.level > 0 { up() } } else if way == .right, place.level < 2, !s.stands {
                    switch s.kind { case .opens, .choice, .dial: press(s); default: break }
                }
            }
            .accessibilityLabel(Text(verbatim: s.name)).accessibilityValue(Text(verbatim: s.value)).accessibilityHint(Text(verbatim: s.help))
            .accessibilityAddTraits(picked == true ? .isSelected : [])
            .modifier(TVPlaced(id: s.id))
    }

    // MARK: Ce que font les touches

    private func press(_ s: TVSetting) {
        guard !place.busy else { return }
        if place.level == 0 { return place.open(section: s.id) }
        if s.off { return }
        if place.level == 2 || s.stands { return s.choose(0) }
        switch s.kind {
        case let .toggle(on): s.choose(on ? 0 : 1)
        case .choice, .dial: place.open(setting: s.id)
        case .opens: place.open(setting: s.id)
        case .button: s.choose(0)
        case .fact: break
        }
    }
    private func take(_ i: Int, _ now: Int?) {
        guard let s = current else { return }
        if i != now { s.choose(i) }
        guard place.level == 2, !place.busy else { return }
        done()
    }
    private func keep(_ d: TVDial) {
        if let v = place.dial, v != d.now { current?.choose(v) }
        done()
    }
    private func done() { place.up(); place.say(rg("saved")) }
    private func turn(_ d: TVDial, _ way: MoveCommandDirection) {
        guard way == .left || way == .right else { return }
        let v = place.dial ?? d.now, up = way == .right
        place.dial = up ? d.steps.first { $0 > v } ?? v : d.steps.last { $0 < v } ?? v
    }
    private func up() {
        if place.level == 0 { close() } else { place.up() }
    }
}

/// Une page de mots et de boutons, à la place des réglages : une rubrique qui
/// ne s'ouvre pas et pourquoi, une étape du journal.
struct TVClosed {
    var title: String, text = "", actions: [TVSetting]
    var locked = true
    /// Quelque chose est en route.
    var waits = false
}

// MARK: - La liste

/// Où se tient chaque élément, dans la liste.
private struct TVPlacedKey: PreferenceKey {
    static let defaultValue: [String: CGRect] = [:]
    static func reduce(value: inout [String: CGRect], nextValue: () -> [String: CGRect]) { value.merge(nextValue()) { $1 } }
}
private struct TVPlaced: ViewModifier {
    let id: String
    func body(content: Content) -> some View {
        content.background { GeometryReader { g in Color.clear.preference(key: TVPlacedKey.self, value: [id: g.frame(in: .named("tv.liste"))]) } }
    }
}

/// La liste avance pour que l'élément visé reste entier, et ses voisins en vue ; ses bouts s'effacent.
private struct TVSettingsList<Content: View>: View {
    let place: TVSettingsPlace
    let target: String
    @ViewBuilder let content: () -> Content
    @State private var frames: [String: CGRect] = [:]
    @State private var tall: CGFloat = 0
    @State private var at: CGFloat = 0
    @Environment(\.knUnit) private var u
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        let h = 1080 - 206 * u, most = max(0, tall - h + 8 * u)
        content()
            .frame(width: 648 * u, alignment: .leading)
            .coordinateSpace(.named("tv.liste"))
            .padding(EdgeInsets(top: 10 * u, leading: 10 * u, bottom: 60 * u, trailing: 10 * u))
            .fixedSize(horizontal: false, vertical: true)
            .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { tall = $0; settle(h) }
            .offset(y: -at)
            .frame(width: 668 * u, height: h, alignment: .topLeading)
            .mask {
                VStack(spacing: 0) {
                    LinearGradient(colors: [at > 4 ? .clear : .black, .black], startPoint: .top, endPoint: .bottom).frame(height: 60 * u)
                    Color.black
                    LinearGradient(colors: [.black, at < most - 4 ? .clear : .black], startPoint: .top, endPoint: .bottom).frame(height: 120 * u)
                }
            }
            .focusSection()
            .onPreferenceChange(TVPlacedKey.self) { frames = $0; settle(h) }
            .onChange(of: target) { _, _ in withAnimation(reduce ? nil : KN.Curves.out.animation(280)) { settle(h) } }
            .onChange(of: place.key) { _, _ in at = 0 }
    }

    private func settle(_ h: CGFloat) {
        guard let f = frames[target] else { return }
        let y = f.minY + 10 * u, most = max(0, tall - h + 8 * u), top = frames.values.map(\.minY).min() == f.minY
        var z = at
        if y - z < 70 * u { z = y - (top ? 200 : 90) * u }
        if y + f.height - z > h - 130 * u { z = y + f.height - h + 140 * u }
        z = min(most, max(0, z))
        if abs(z - at) > 0.5 { at = z }
    }
}

private struct TVSettingsGroupTitle: View {
    let title: String
    let computer: Bool
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        HStack(spacing: 14 * u) {
            TVScope(computer: computer).frame(width: 26 * u, height: 26 * u)
            KNText(title, .custom(26, weight: 600, width: 104, leading: 1.06), color: kn.muted, maxLines: 1)
        }
        .padding(.horizontal, 24 * u)
        .frame(height: 58 * u)
        .accessibilityElement(children: .combine).accessibilityAddTraits(.isHeader)
    }
}

/// Le symbole, une moitié pleine : ici, ou l'ordinateur.
private struct TVScope: View {
    let computer: Bool
    @Environment(\.kn) private var kn
    var body: some View {
        Canvas { c, s in
            c.scaleBy(x: s.width / 50, y: s.height / 50)
            c.translateBy(x: 1, y: 1)
            let (left, right) = (KN.path(KN.Mark.topLeft), KN.path(KN.Mark.bottomRight))
            if computer { c.fill(left, with: .color(kn.plaster)); c.stroke(right, with: .color(kn.faint), lineWidth: 2.5) }
            else { c.stroke(left, with: .color(kn.faint), lineWidth: 2.5); c.fill(right, with: .color(kn.accent)) }
        }
        .accessibilityHidden(true)
    }
}

private struct TVSettingRow: View {
    let setting: TVSetting
    /// Un choix : pris ou non ; nil : un réglage.
    let picked: Bool?
    let lit: Bool
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private var on: Bool { if case .toggle(true) = setting.kind { true } else { false } }
    private var section: Bool { if case .opens = setting.kind { setting.icon != nil } else { false } }

    var body: some View {
        let s = setting, dim = lit && !s.off ? KN.color(0x2F3B45) : s.off ? kn.faint : kn.muted
        let ink = s.stands && lit ? kn.onFill : s.off ? (lit ? kn.textSecond : kn.faint) : lit ? KN.color(0x05070A) : kn.textSecond
        HStack(spacing: 20 * u) {
            if let picked { TVPick(on: picked, lit: lit) }
            if let i = s.icon { KNIcon(i, side: KNIcon.side(for: 28) * u, color: dim) }
            KNText(s.name, .custom(29, weight: 560, leading: 1.18), color: ink, wrap: .balance)
                .overlay { if picked != nil, s.off { ink.frame(height: 2) } }
                .frame(maxWidth: s.stands ? nil : .infinity, alignment: .leading)
            if !s.value.isEmpty, !s.stands {
                KNText(s.value, .custom(26, weight: 450, leading: 1.18), color: on && !lit ? kn.text : dim, align: .trailing)
                    .frame(maxWidth: 270 * u, alignment: .trailing).fixedSize(horizontal: true, vertical: false).layoutPriority(1)
            }
            if section { KNIcon(s.locked ? .cadenas : .suite, side: KNIcon.side(for: 22) * u, color: lit ? KN.color(0x2F3B45) : s.locked ? kn.muted : kn.faint) }
        }
        .padding(.horizontal, 24 * u).padding(.vertical, 10 * u)
        .frame(maxWidth: .infinity, minHeight: 72 * u, alignment: s.stands ? .center : .leading)
        .background {
            let r = RoundedRectangle(cornerRadius: 14 * u, style: .circular)
            if s.stands { if lit { KNCutShape(radius: 14 * u, chamfer: 14 * u).fill(kn.fill) } else { r.strokeBorder(kn.lineStrong, lineWidth: 2 * u) } }
            else if lit { r.fill(s.off ? kn.lineStrong : kn.text) }
        }
        .padding(.top, s.stands ? 12 * u : 0)
        .animation(.easeOut(duration: 0.16), value: lit)
    }
}

/// La case d'un choix : la coupe de la marque quand il est pris.
private struct TVPick: View {
    let on: Bool
    let lit: Bool
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        let r = RoundedRectangle(cornerRadius: 7 * u, style: .circular)
        Group {
            if on {
                let a = lit ? KN.color(0x0B1117) : kn.plaster, b = lit ? KN.color(0x5340E6) : kn.accent
                r.fill(LinearGradient(stops: [.init(color: a, location: 0.45), .init(color: .clear, location: 0.45), .init(color: .clear, location: 0.55), .init(color: b, location: 0.55)], startPoint: .topLeading, endPoint: .bottomTrailing))
            } else { r.strokeBorder(lit ? KN.color(0x55636E) : kn.faint, lineWidth: 2.6 * u) }
        }
        .frame(width: 28 * u, height: 28 * u)
    }
}

private struct TVClosedCard: View {
    let closed: TVClosed
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if closed.locked {
                KNIcon(.cadenas, side: KNIcon.side(for: 44) * u, color: kn.accent)
                KNText(closed.title, .custom(36, weight: 640, width: 125, leading: 1.06, tracking: -0.018), wrap: .balance).padding(.top, 16 * u).padding(.bottom, 12 * u)
                KNText(closed.text, .custom(28, leading: 1.35), color: kn.muted)
            } else {
                KNText(closed.title, .custom(34, weight: 560, leading: 1.3), wrap: .balance)
                if !closed.text.isEmpty { KNText(closed.text, .custom(28, leading: 1.35), color: kn.muted).padding(.top, 18 * u) }
                if closed.waits { TVWaits().padding(.top, 28 * u) }
            }
        }
        .padding(EdgeInsets(top: 6 * u, leading: 24 * u, bottom: 26 * u, trailing: 24 * u))
        .accessibilityElement(children: .combine)
    }
}

/// Une attente dont on ne connaît pas la durée : une lueur qui passe.
private struct TVWaits: View {
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.rgStill) private var still
    @Environment(\.accessibilityReduceMotion) private var reduce
    var body: some View {
        TimelineView(.animation(paused: still || reduce)) { t in
            GeometryReader { g in
                // Une plage de deux largeurs et demie, dont les deux premiers cinquièmes sont pleins.
                let w = g.size.width * 2.5, part = still || reduce ? 0 : t.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 1.3) / 1.3
                let at = -(w - g.size.width) * (1.4 - 1.7 * part)
                ForEach(-1 ..< 3, id: \.self) { i in kn.accent.frame(width: w * 0.4).offset(x: at + CGFloat(i) * w) }
            }
        }
        .frame(height: 8 * u).background(kn.line).clipShape(RoundedRectangle(cornerRadius: 2 * u, style: .circular))
        .accessibilityHidden(true)
    }
}

private struct TVSettingsFoot: View {
    let title: String
    let text: String
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        HStack(alignment: .top, spacing: 20 * u) {
            KNIcon(.phone, side: KNIcon.side(for: 36) * u, color: kn.muted)
            VStack(alignment: .leading, spacing: 4 * u) {
                KNText(title, .custom(26, weight: 620, leading: 1.36), color: kn.textSecond)
                KNText(text, .custom(26, leading: 1.36), color: kn.muted)
            }
        }
        .padding(.top, 22 * u)
        .overlay(alignment: .top) { kn.line.frame(height: 2 * u) }
        .padding(.horizontal, 24 * u).padding(.top, 22 * u)
        .accessibilityElement(children: .combine)
    }
}

private struct TVDialCard: View {
    let dial: TVDial
    let value: Int
    let name: String
    let lit: Bool
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        let r = RoundedRectangle(cornerRadius: 20 * u, style: .circular)
        VStack(alignment: .leading, spacing: 26 * u) {
            HStack(alignment: .firstTextBaseline, spacing: 16 * u) {
                KNText(dial.words(value), .custom(104, leading: 1, tracking: -0.08, mono: true), maxLines: 1).fixedSize()
                if !dial.unit.isEmpty { KNText(dial.unit, .custom(30, leading: 1, tracking: -0.03, mono: true), color: kn.muted, maxLines: 1).fixedSize() }
            }
            GeometryReader { g in
                HStack(spacing: 0) { kn.accent.frame(width: g.size.width * min(1, max(0, dial.part(value)))); kn.lineStrong }
            }
            .frame(height: 18 * u).clipShape(RoundedRectangle(cornerRadius: 3 * u, style: .circular))
            HStack(spacing: 8 * u) {
                TVKey(sign: .icon(.retour)); TVKey(sign: .icon(.suite))
                KNText(tvs("adjust"), .custom(26, leading: 1.18), color: kn.muted, maxLines: 1).padding(.leading, 4 * u)
            }
        }
        .padding(EdgeInsets(top: 38 * u, leading: 34 * u, bottom: 32 * u, trailing: 34 * u))
        .frame(maxWidth: .infinity, alignment: .leading)
        .background { if lit { r.fill(kn.surface).overlay { r.strokeBorder(kn.text, lineWidth: 4 * u) } } }
    }
}

// MARK: - L'explication

private struct TVSettingsLegend<Extra: View>: View {
    let words: TVSettingsWords
    @ViewBuilder let extra: () -> Extra
    @Environment(\.kn) private var kn
    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .firstTextBaseline, spacing: 20) {
                KNText(words.title, .custom(36, weight: 640, width: 125, leading: 1.06, tracking: -0.018), maxLines: 1)
                Spacer(minLength: 0)
                if !words.note.isEmpty { KNText(words.note, .custom(26, leading: 1.35), color: kn.muted, maxLines: 1).fixedSize() }
            }
            KNText(words.text, .custom(28, leading: 1.38), color: kn.textSecond, maxLines: 3).frame(maxWidth: .infinity, minHeight: 28 * 2.76, alignment: .topLeading).padding(.top, 8)
            extra()
        }
        .accessibilityElement(children: .combine)
    }
}

/// « Net, délai, débit » : ce que le réglage visé change.
struct TVEffects: View {
    let desk: ComputerDesk
    @Environment(\.kn) private var kn
    var body: some View {
        let e = desk.effects, c = desk.picture
        HStack(alignment: .top, spacing: 24) {
            one(rg("effets.net"), rg("effets.netT.\(e.sharpText)")) { rank(e.sharp, false) }
            one(rg("effets.delai"), rg("effets.delaiT.\(e.delayText)")) { rank(e.delay, e.tooMuch) }
            one(rg("effets.debit"), desk.limit != nil && e.tooMuch ? rg("debit.trop") : rg("effets.debitT.\(e.rateText)")) {
                KNText(TVNumbers.grouped(c.mbps) + " Mbit/s", .custom(27, leading: 20 / 27, tracking: -0.06, mono: true), maxLines: 1)
            }
        }
        .padding(.top, 16)
        .overlay(alignment: .top) { kn.line.frame(height: 2) }
        .padding(.top, 10)
    }
    private func one(_ t: String, _ help: String, @ViewBuilder _ mark: () -> some View) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            KNText(t, .custom(26, weight: 600, leading: 1.35), maxLines: 1)
            mark().frame(height: 20)
            KNText(help, .custom(26, leading: 1.26), color: kn.muted)
        }
        .frame(maxWidth: .infinity, alignment: .topLeading)
    }
    private func rank(_ n: Int, _ bad: Bool) -> some View {
        HStack(spacing: -11) { ForEach(1 ..< 6, id: \.self) { i in RgSlant(cut: 20).fill(i <= n ? (bad ? kn.warn : kn.accent) : kn.line).frame(width: 58, height: 20) } }
            .padding(.trailing, -11).accessibilityLabel(Text(verbatim: rg("effets.rang", ["a": "\(n)"])))
    }
}

enum TVNumbers {
    /// « 1 250 » : un millier se lit.
    static func grouped(_ n: Int) -> String { n < 1000 ? "\(n)" : "\(n / 1000)" + (LanguageChoice.effective == "fr" ? "\u{202F}" : ",") + String(format: "%03d", n % 1000) }
    static func percent(_ n: Int) -> String { LanguageChoice.effective == "fr" ? "\(n)\u{A0}%" : "\(n)%" }
}

/// « C'est réglé », en bas à gauche, un court instant.
private struct TVSettingsTold: View {
    let text: String
    @Environment(\.kn) private var kn
    var body: some View {
        HStack(spacing: 18) {
            KNIcon(.ok, side: KNIcon.side(for: 28), color: KN.color(0x05070A))
            KNText(text, .custom(28, weight: 600, leading: 1.35), color: KN.color(0x05070A), maxLines: 1).fixedSize()
        }
        .padding(.leading, 26).padding(.trailing, 32)
        .frame(minHeight: 76)
        .background { RoundedRectangle(cornerRadius: 16, style: .circular).fill(kn.text) }
        .transition(.opacity)
        .accessibilityElement(children: .combine)
    }
}
