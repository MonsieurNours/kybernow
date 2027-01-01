// Les commandes de la télé (maquettes : `.t-it`, docs/refonte-0.90/cristal/
// scenes.css et titres.css) : un seul élément a le focus, grand et clair. Le
// focus est celui de tvOS (télécommande, manette, VoiceOver) ; seul son dessin
// est à nous. Chaque élément lit son propre focus : passer de l'un à l'autre ne
// redessine que ces deux-là.

import KyberKit
import SwiftUI

/// Ce que montre une page de télé quand le focus bouge, et ce que la vitrine impose.
@Observable final class TVFocus {
    /// L'élément qui a le focus, prévenu par lui-même : la page se décale, la légende change.
    @ObservationIgnored var changed: (String, Bool) -> Void = { _, _ in }
    /// Celui qui l'a : dessiné devant ses voisins, son ombre avec lui.
    private(set) var current: String?
    func moved(_ id: String, _ on: Bool) {
        if on { current = id } else if current == id { current = nil }
        changed(id, on)
    }
    /// Ce qui est montré a changé sans la personne : une demi-seconde sans rien prendre.
    @ObservationIgnored private var quiet = Date.distantPast
    func settles() { quiet = Date().addingTimeInterval(0.5) }
    var takes: Bool { Date() >= quiet }
    /// Vitrine : l'élément montré avec le focus, à la place du vrai.
    var shown: String?
}

extension EnvironmentValues {
    /// La page est sous une fenêtre.
    @Entry var tvCovered = false
}

private struct TVFocusKey: EnvironmentKey { static let defaultValue = TVFocus() }
extension EnvironmentValues {
    var tvFocus: TVFocus {
        get { self[TVFocusKey.self] }
        set { self[TVFocusKey.self] = newValue }
    }
}

/// Le temps et la courbe de tout ce qui suit le focus.
extension KN.Motion {
    static var tvFocus: Animation { KN.Curves.out.animation(320) }
}

/// Une commande de la télé : OK choisit ; OK maintenu, `hold` si elle en a un.
struct TVPress<Label: View>: View {
    let id: String
    let focus: FocusState<String?>.Binding
    var enabled = true
    var hold: (() -> Void)?
    let action: () -> Void
    /// Vrai : elle a le focus.
    @ViewBuilder let label: (Bool) -> Label
    @Environment(\.tvFocus) private var page
    /// Lu à la même place que `focus` : `isFocused` ignore l'appui maintenu, qui a son propre élément.
    @FocusState private var mine: Bool

    /// Éteint, il reste atteignable et garde le focus : c'est l'appui qui ne fait rien.
    private func act() { if enabled, page.takes { action() } }

    var body: some View {
        if let hold {
            Look(id: id, focused: mine, label: label)
                .focusable()
                .modifier(Hold(action: act, hold: { if enabled, page.takes { hold() } }))
                .focused(focus, equals: id)
                .focused($mine)
                .accessibilityElement(children: .combine)
                .accessibilityAddTraits(.isButton)
                .accessibilityAction(.default, act)
        } else {
            Button(action: act) { EmptyView() }
                .buttonStyle(Style(id: id, focused: mine, label: label))
                .focused(focus, equals: id)
                .focused($mine)
                .accessibilityRespondsToUserInteraction(enabled)
        }
    }

    private struct Style: ButtonStyle {
        let id: String
        let focused: Bool
        let label: (Bool) -> Label
        func makeBody(configuration: Configuration) -> some View { Look(id: id, focused: focused, label: label) }
    }

    /// OK, bref ou maintenu : la même règle qu'à la manette et au clavier.
    private struct Hold: ViewModifier {
        let action: () -> Void
        let hold: () -> Void
        @State private var since: Date?
        func body(content: Content) -> some View {
            // tvOS annonce la fin de l'appui avant ou après l'avoir reconnu
            // maintenu, selon la version : seul le temps écoulé tranche.
            content.onLongPressGesture(minimumDuration: 0.56, perform: hold) { on in
                if on { since = Date(); return }
                guard let from = since else { return }
                since = nil
                if Date().timeIntervalSince(from) < 0.55 { action() }
            }
        }
    }

    private struct Look: View {
        let id: String
        let focused: Bool
        let label: (Bool) -> Label
        @Environment(\.tvFocus) private var page
        var body: some View {
            label(page.shown.map { $0 == id } ?? focused)
                .onChange(of: focused) { _, on in page.moved(id, on) }
        }
    }
}

/// Devant ses voisins quand il a le focus.
struct TVFront: ViewModifier {
    let id: String
    @Environment(\.tvFocus) private var page
    func body(content: Content) -> some View { content.zIndex((page.shown ?? page.current) == id ? 2 : 0) }
}

/// Une page n'est jamais sans focus : à son arrivée, et à chaque fois que
/// `first` change, il va au bouton principal ; perdu (son élément est parti), il
/// y revient. Demandé pendant une transition, le focus se perd avec l'ancienne
/// page : on le redemande jusqu'à ce qu'il y soit, une seconde au plus.
struct TVKeepsFocus<ID: Hashable>: ViewModifier {
    let focus: FocusState<ID?>.Binding
    let first: ID?
    /// Faux : un changement de `first` laisse la personne où elle est (accueil, liste vivante).
    var takes = true
    /// Vrai : à l'arrivée de la page seulement. Ensuite, un focus posé reste où il est.
    var once = false
    /// D'où l'on vient, au retour d'une fenêtre : essayé d'abord.
    var last: () -> ID? = { nil }
    @State private var arrived = false
    /// Celui à qui le focus a déjà été donné d'office.
    @State private var taken: ID?
    /// Le dernier qui l'a eu sur cette page : le clavier fermé, on y revient, pas au premier champ.
    @State private var held: Held?
    private struct Held { let id: ID; let first: ID? }
    /// Le clavier est ouvert : il a le focus, rien n'est perdu.
    @State private var typing = false

    /// Une fenêtre est ouverte devant : réclamer le focus ici le ferait sauter là-bas.
    @Environment(\.tvCovered) private var covered

    private struct Turn: Equatable { var first: ID?; var lost: Bool; var quiet: Bool }

    func body(content: Content) -> some View {
        content.task(id: Turn(first: first, lost: focus.wrappedValue == nil, quiet: typing || covered)) {
            guard let first, !typing, !covered else { return }
            let from = focus.wrappedValue
            // Retrouvé après une absence (clavier, fenêtre), le focus reste où il est : seul un autre `first` le prend.
            guard takes && !(once && arrived) && first != taken || from == nil else { return }
            taken = first
            defer { if focus.wrappedValue != nil { arrived = true } }
            let back = from == nil ? last() ?? held.flatMap { $0.first == first ? $0.id : nil } : nil
            for i in 0 ..< 12 {
                let wanted = i < 4 ? back ?? first : first
                let now = focus.wrappedValue
                // Déjà là, ou la personne a bougé entre-temps.
                if now == wanted || (now != nil && now != from) { return }
                focus.wrappedValue = wanted
                do { try await Task.sleep(for: .milliseconds(80)) } catch { return }
            }
        }
        .onChange(of: focus.wrappedValue) { _, now in if let now { held = Held(id: now, first: first) } }
        .onReceive(NotificationCenter.default.publisher(for: UITextField.textDidBeginEditingNotification)) { _ in typing = true }
        .onReceive(NotificationCenter.default.publisher(for: UITextField.textDidEndEditingNotification)) { _ in typing = false }
    }
}

/// Le focus à l'arrivée d'une page, et là seulement : tvOS le pose souvent
/// d'abord sur le premier bouton de l'écran, « Retour ». Pour une page dont les
/// volets gardent leur propre focus, que `TVKeepsFocus` croirait perdu.
struct TVArrives<ID: Hashable>: ViewModifier {
    let focus: FocusState<ID?>.Binding
    let wanted: ID
    func body(content: Content) -> some View {
        content.defaultFocus(focus, wanted).task {
            let id = wanted
            for _ in 0 ..< 12 where focus.wrappedValue != id {
                focus.wrappedValue = id
                do { try await Task.sleep(for: .milliseconds(80)) } catch { return }
            }
        }
    }
}

extension View {
    func tvArrives<ID: Hashable>(_ focus: FocusState<ID?>.Binding, _ wanted: ID) -> some View { modifier(TVArrives(focus: focus, wanted: wanted)) }
    /// `first` nil : une fenêtre est ouverte devant, rien ici ne réclame le focus.
    func tvKeepsFocus<ID: Hashable>(_ focus: FocusState<ID?>.Binding, _ first: ID?, takes: Bool = true, once: Bool = false, last: @escaping () -> ID? = { nil }) -> some View {
        modifier(TVKeepsFocus(focus: focus, first: first, takes: takes, once: once, last: last))
    }
}

/// Un bouton de la télé.
struct TVItem: View {
    enum Look {
        /// Un grand bouton, son contour ; `primary` : aplat de la teinte quand il a le focus.
        case plain, primary
        /// En haut, dans un bandeau : sans contour. `boxed` : avec.
        case bar, boxed
        /// Un choix parmi quelques-uns ; `on` : celui qui est pris.
        case choice(on: Bool)
    }

    let title: String
    let id: String
    let focus: FocusState<String?>.Binding
    var icon: KN.Icon?
    var look = Look.plain
    var enabled = true
    /// Dit au lecteur d'écran à la place du titre.
    var label: String?
    /// Un choix pris, dans une fenêtre : contour de la teinte.
    var accented = false
    let action: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private var size: CGFloat { switch look { case .plain, .primary: 30; case .bar, .boxed: 25; case .choice: 27 } }
    private var height: CGFloat { switch look { case .plain, .primary: 84; case .bar, .boxed: 64; case .choice: 68 } }
    private var side: CGFloat { switch look { case .plain: 34; case .primary: 48; case .bar, .boxed, .choice: 24 } }
    private var weight: CGFloat { switch look { case .bar, .boxed: 550; default: 600 } }
    private var primary: Bool { if case .primary = look { true } else { false } }

    private func ink(_ on: Bool) -> Color {
        if !enabled { return kn.faint }
        if on { return primary ? kn.onFill : KN.color(0x05070A) }
        switch look {
        case .plain, .primary, .boxed: return kn.text
        case .bar: return kn.textSecond
        case let .choice(taken): return taken ? kn.text : kn.muted
        }
    }

    var body: some View {
        TVPress(id: id, focus: focus, enabled: enabled, action: action) { on in
            HStack(spacing: 14 * u) {
                if let icon { KNIcon(icon, side: KNIcon.side(for: size) * u, color: ink(on)) }
                KNText(title, .custom(size, weight: weight), color: ink(on), maxLines: 1).environment(\.knTextShadowOff, on)
            }
            .fixedSize()
            .padding(.horizontal, side * u)
            .frame(height: height * u)
            .background { ground(on) }
            .scaleEffect(on && primary && enabled ? 1.04 : 1)
            .animation(KN.Motion.tvFocus, value: on)
        }
        .accessibilityLabel(Text(verbatim: label ?? title))
        .accessibilityAddTraits(chosen ? .isSelected : [])
    }

    private var chosen: Bool { if case let .choice(on) = look { on } else { false } }

    @ViewBuilder private func ground(_ on: Bool) -> some View {
        let r = RoundedRectangle(cornerRadius: 12 * u, style: .circular)
        if on, enabled {
            if primary { KNCutShape(radius: 12 * u, chamfer: 20.4 * u).fill(kn.fill) } else { r.fill(KN.color(0xE3EDF0)) }
        } else if on {
            // Éteint, mais le focus se voit.
            r.strokeBorder(KN.color(0xE3EDF0), lineWidth: 3 * u)
        } else {
            switch look {
            case .plain, .primary, .boxed: r.strokeBorder(enabled ? kn.lineStrong : kn.line, lineWidth: 2 * u)
            case let .choice(taken): if taken { r.strokeBorder(accented ? kn.accent : kn.lineStrong, lineWidth: (accented ? 3 : 2) * u) }
            case .bar: Color.clear
            }
        }
    }
}

/// Une touche de la légende : ronde (OK), ronde et cerclée (OK maintenu), ou un picto.
struct TVKey: View {
    enum Sign { case ok, hold, icon(KN.Icon), upDown }
    let sign: Sign
    /// Sans fond : un trait sur la page.
    var bare = false
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        let r = RoundedRectangle(cornerRadius: 9 * u, style: .circular)
        r.fill(bare ? .clear : kn.relief)
            .overlay { r.strokeBorder(kn.lineStrong, lineWidth: 2 * u) }
            .overlay {
                switch sign {
                case .ok: dot
                case .hold: dot.background { Circle().fill(KN.color(0x05070A)).padding(-4 * u) }.overlay { Circle().stroke(kn.muted, lineWidth: 2 * u).padding(-5 * u) }
                case .upDown: TVUpDown().fill(kn.muted).frame(width: 12 * u, height: 20 * u)
                case let .icon(i): KNIcon(i, side: KNIcon.side(for: 20) * u, color: kn.muted)
                }
            }
            .frame(width: 40 * u, height: 40 * u)
            .accessibilityHidden(true)
    }
    private var dot: some View { Circle().fill(kn.muted).frame(width: 15 * u, height: 15 * u) }
}

/// Haut et bas : deux pointes dos à dos.
private struct TVUpDown: Shape {
    func path(in r: CGRect) -> Path {
        var p = Path()
        p.addLines([CGPoint(x: r.midX, y: r.minY), CGPoint(x: r.maxX, y: r.minY + r.height * 0.4), CGPoint(x: r.minX, y: r.minY + r.height * 0.4)]); p.closeSubpath()
        p.addLines([CGPoint(x: r.midX, y: r.maxY), CGPoint(x: r.maxX, y: r.minY + r.height * 0.6), CGPoint(x: r.minX, y: r.minY + r.height * 0.6)]); p.closeSubpath()
        return p
    }
}

/// La légende, en bas à droite : ce que fait chaque touche ici.
struct TVLegend: View {
    struct Entry: Identifiable {
        let id: String
        let signs: [TVKey.Sign]
        let text: String
    }
    let entries: [Entry]
    var size: CGFloat = 24
    var bare = false
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    static var home: [Entry] {
        [Entry(id: "move", signs: [.icon(.retour), .icon(.suite)], text: Ecran.link("tv.hints.move")), Entry(id: "ok", signs: [.ok], text: Ecran.link("tv.hints.select"))]
    }
    static var hold: Entry { Entry(id: "hold", signs: [.hold], text: Ecran.link("titles.maintenir")) }
    static var back: Entry { Entry(id: "back", signs: [.icon(.retour)], text: Ecran.link("tv.hints.back")) }

    var body: some View {
        HStack(spacing: 36 * u) {
            ForEach(entries) { e in
                HStack(spacing: 12 * u) {
                    HStack(spacing: 6 * u) { ForEach(Array(e.signs.enumerated()), id: \.offset) { TVKey(sign: $0.element, bare: bare) } }
                    KNText(e.text, .body(size), color: kn.muted, maxLines: 1).fixedSize()
                }
                .accessibilityElement(children: .combine)
            }
        }
    }
}
