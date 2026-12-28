// Les commandes de la 0.90 : boutons, choix à repère, interrupteurs, champs,
// lignes de menu. Tailles et rayons : brand/v3 (`KN.Size`, `KN.Radius`).

import SwiftUI

// MARK: - Focus

/// Le contour du focus : deux points de la teinte, à trois points du bord.
private struct KNFocusRing: ViewModifier {
    let on: Bool
    var radius: CGFloat = KN.Radius.control
    var gap: CGFloat = KN.Size.focusGap
    @Environment(\.kn) private var kn
    func body(content: Content) -> some View {
        content.overlay {
            if on {
                RoundedRectangle(cornerRadius: max(0, radius + gap), style: .circular)
                    .strokeBorder(kn.accent, lineWidth: KN.Size.focusWidth)
                    .padding(-(gap + KN.Size.focusWidth))
                    .allowsHitTesting(false)
            }
        }
    }
}

extension View {
    func knFocusRing(_ on: Bool, radius: CGFloat = KN.Radius.control, gap: CGFloat = KN.Size.focusGap) -> some View {
        modifier(KNFocusRing(on: on, radius: radius, gap: gap))
    }
}

/// Où en est une commande : survolée, enfoncée, utilisable.
struct KNPress { var hover = false, pressed = false, enabled = true }

/// Une commande quelconque, sans dessin à elle : survol, appui, clavier et
/// focus sont dits à son contenu.
struct KNPressable<Label: View>: View {
    let action: () -> Void
    var radius: CGFloat = KN.Radius.control
    var focusGap: CGFloat = KN.Size.focusGap
    @ViewBuilder let label: (KNPress) -> Label
    @State private var hover = false
    @FocusState private var focused: Bool
    @Environment(\.isEnabled) private var enabled

    var body: some View {
        Button(action: action) { EmptyView() }
            .buttonStyle(Style(hover: hover, enabled: enabled, label: label))
            .focused($focused)
            .focusEffectDisabled()
            .knFocusRing(focused, radius: radius, gap: focusGap)
            #if !os(tvOS)
            .onHover { hover = $0 }
            #endif
    }

    private struct Style: ButtonStyle {
        let hover, enabled: Bool
        let label: (KNPress) -> Label
        func makeBody(configuration: Configuration) -> some View {
            label(KNPress(hover: hover && enabled, pressed: configuration.isPressed && enabled, enabled: enabled))
                .contentShape(Rectangle())
                .animation(.easeInOut(duration: KN.Motion.componentHover / 1000), value: hover)
        }
    }
}

// MARK: - Boutons

struct KNButton: View {
    enum Kind { case primary, outline, bare }
    enum Size { case regular, small, large }

    let title: String
    var icon: KN.Icon?
    var trailing: KN.Icon?
    var kind: Kind = .outline
    var size: Size = .regular
    /// Une touche dessinée après le nom (« ⌘K »).
    var key: String?
    /// Marge de côté propre à un écran.
    var padding: CGFloat?
    var fontSize: CGFloat?
    /// Prend toute la largeur proposée.
    var wide = false
    let action: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knTextScale) private var scale

    init(_ title: String, icon: KN.Icon? = nil, trailing: KN.Icon? = nil, kind: Kind = .outline, size: Size = .regular,
         key: String? = nil, padding: CGFloat? = nil, fontSize: CGFloat? = nil, wide: Bool = false, action: @escaping () -> Void) {
        self.title = title
        self.icon = icon
        self.trailing = trailing
        self.kind = kind
        self.size = size
        self.key = key
        self.padding = padding
        self.fontSize = fontSize
        self.wide = wide
        self.action = action
    }

    private var text: CGFloat { fontSize ?? (size == .large ? 17 : size == .small ? 14.5 : 15) }
    private var side: CGFloat { padding ?? (size == .large ? KN.Size.buttonLargePadding : kind == .bare ? (size == .small ? KN.Size.buttonSmallPadding : KN.Size.buttonBarePadding) : size == .small ? KN.Size.buttonSmallPadding : KN.Size.buttonPadding) }
    private var height: CGFloat { size == .large ? KN.Size.buttonLargeHeight : KN.Size.buttonHeight }

    var body: some View {
        KNPressable(action: action) { s in
            HStack(spacing: text * 0.55 * scale) {
                if let icon { KNIcon(icon, side: KNIcon.side(for: text) * scale, color: ink(s)) }
                KNText(title, .custom(text, weight: kind == .bare ? 550 : 600), color: ink(s), maxLines: 1)
                if let key { KNKey(key) }
                if let trailing { KNIcon(trailing, side: KNIcon.side(for: text * (size == .small ? 0.9 : 1)) * scale, color: ink(s)) }
            }
            .padding(.horizontal, side)
            .frame(maxWidth: wide ? .infinity : nil, minHeight: height * max(1, scale))
            .background { ground(s) }
        }
        .accessibilityLabel(Text(verbatim: title))
    }

    private func ink(_ s: KNPress) -> Color {
        if !s.enabled { return kn.faint }
        switch kind {
        case .primary: return kn.onFill
        case .outline: return kn.text
        case .bare: return s.hover ? kn.text : kn.textSecond
        }
    }

    @ViewBuilder private func ground(_ s: KNPress) -> some View {
        let r = RoundedRectangle(cornerRadius: KN.Radius.control, style: .circular)
        let wash = s.pressed ? kn.text.opacity(KN.Mix.press) : s.hover ? kn.text.opacity(KN.Mix.hover) : .clear
        if !s.enabled {
            r.strokeBorder(kn.line, lineWidth: 1)
        } else if kind == .primary {
            KNCutShape(radius: KN.Radius.control, chamfer: KN.Chamfer.primaryButton)
                .fill(s.pressed ? kn.fillPress : s.hover ? kn.fillHover : kn.fill)
        } else if kind == .outline {
            r.fill(kn.overPicture ? kn.background.opacity(0.42) : .clear)
                .overlay { r.fill(wash) }
                .overlay { r.strokeBorder(kn.lineStrong, lineWidth: 1) }
        } else {
            r.fill(wash)
        }
    }
}

/// Une touche du clavier, dessinée.
struct KNKey: View {
    let label: String
    @Environment(\.kn) private var kn
    init(_ label: String) { self.label = label }
    var body: some View {
        KNText(label, .custom(12, weight: 500, leading: 1, mono: true), color: kn.muted, maxLines: 1)
            .padding(.horizontal, 6).padding(.vertical, 5)
            .overlay { RoundedRectangle(cornerRadius: 5, style: .circular).strokeBorder(kn.lineStrong, lineWidth: 1) }
            .accessibilityHidden(true)
    }
}

/// Un bouton carré, un picto seul.
struct KNIconButton: View {
    let icon: KN.Icon
    let label: String
    var side: CGFloat = 44
    var picto: CGFloat = KNIcon.side(for: 16)
    let action: () -> Void
    @Environment(\.kn) private var kn
    var body: some View {
        KNPressable(action: action, radius: KN.Radius.group) { s in
            KNIcon(icon, side: picto, color: s.hover ? kn.text : kn.textSecond)
                .frame(width: side, height: side)
                .background { RoundedRectangle(cornerRadius: KN.Radius.group, style: .circular).fill(s.hover || s.pressed ? kn.text.opacity(s.pressed ? KN.Mix.press : KN.Mix.hover) : .clear) }
        }
        .accessibilityLabel(Text(verbatim: label))
    }
}

// MARK: - Choix

/// Une rangée dont les éléments se partagent la place libre à parts égales
/// (`flex: 1 1 auto`) ; sans largeur imposée, chacun garde la sienne.
struct KNShareRow: Layout {
    var spacing: CGFloat = 0
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let s = subviews.map { $0.sizeThatFits(.unspecified) }
        let natural = s.map(\.width).reduce(0, +) + spacing * CGFloat(max(0, s.count - 1))
        let w = proposal.width.map { $0.isFinite ? max(natural, $0) : natural } ?? natural
        return CGSize(width: w, height: s.map(\.height).max() ?? 0)
    }
    func placeSubviews(in b: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let s = subviews.map { $0.sizeThatFits(.unspecified) }
        let natural = s.map(\.width).reduce(0, +) + spacing * CGFloat(max(0, s.count - 1))
        let more = subviews.isEmpty ? 0 : (b.width - natural) / CGFloat(subviews.count)
        var x = b.minX
        for (v, z) in zip(subviews, s) {
            let w = z.width + more
            v.place(at: CGPoint(x: x, y: b.minY), proposal: ProposedViewSize(width: w, height: b.height))
            x += w + spacing
        }
    }
}

/// Un choix parmi quelques-uns ; le repère glisse sous celui qui est pris.
struct KNChoice<ID: Hashable>: View {
    struct Option: Identifiable {
        let id: ID
        let title: String
        var enabled = true
    }
    /// Ce que l'on choisit, dit au lecteur d'écran.
    let label: String
    let options: [Option]
    let selection: ID?
    var padding: CGFloat = KN.Size.fieldPadding
    let choose: (ID) -> Void
    @Namespace private var space
    @FocusState private var focused: ID?
    @Environment(\.kn) private var kn
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        KNShareRow {
            ForEach(options) { o in
                Item(title: o.title, on: o.id == selection, padding: padding) { choose(o.id) }
                    .background {
                        if o.id == selection {
                            RoundedRectangle(cornerRadius: KN.Radius.control, style: .circular)
                                .fill(kn.choiceActive)
                                .overlay { RoundedRectangle(cornerRadius: KN.Radius.control, style: .circular).strokeBorder(kn.lineStrong, lineWidth: 1) }
                                .matchedGeometryEffect(id: "repere", in: space)
                        }
                    }
                    .focused($focused, equals: o.id)
                    .disabled(!o.enabled)
            }
        }
        .padding(KN.Size.choicePadding)
        .background {
            let r = RoundedRectangle(cornerRadius: KN.Radius.group, style: .circular)
            r.fill(kn.band).overlay { r.strokeBorder(kn.line, lineWidth: 1) }
        }
        .animation(reduce ? nil : KN.Motion.markerCurve.animation(KN.Motion.markerDuration), value: selection)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(verbatim: label))
        #if os(macOS)
        .onMoveCommand { d in
            guard let i = options.firstIndex(where: { $0.id == (focused ?? selection) }) else { return }
            let step = d == .right || d == .down ? 1 : -1
            var j = i
            repeat { j = (j + step + options.count) % options.count } while !options[j].enabled && j != i
            focused = options[j].id
            choose(options[j].id)
        }
        #endif
    }

    private struct Item: View {
        let title: String
        let on: Bool
        let padding: CGFloat
        let action: () -> Void
        @Environment(\.kn) private var kn
        var body: some View {
            KNPressable(action: action) { s in
                KNText(title, KN.Text.choice, color: !s.enabled ? kn.faint : on || s.hover ? kn.text : kn.muted)
                    .padding(.horizontal, padding)
                    .frame(maxWidth: .infinity, minHeight: KN.Size.buttonHeight)
            }
            .accessibilityLabel(Text(verbatim: title))
            .accessibilityAddTraits(on ? .isSelected : [])
        }
    }
}

// MARK: - Interrupteur

struct KNToggle: View {
    let label: String
    let isOn: Bool
    let change: (Bool) -> Void
    @Environment(\.kn) private var kn
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        KNPressable(action: { change(!isOn) }, radius: KN.Radius.toggle) { s in
            ZStack(alignment: .leading) {
                RoundedRectangle(cornerRadius: KN.Radius.toggle, style: .circular)
                    .fill(isOn ? (s.enabled ? kn.fill : kn.faint) : kn.band)
                    .overlay { if !isOn { RoundedRectangle(cornerRadius: KN.Radius.toggle, style: .circular).strokeBorder(kn.faint, lineWidth: 1.5) } }
                    .frame(width: KN.Size.toggleWidth, height: KN.Size.toggleHeight)
                RoundedRectangle(cornerRadius: KN.Radius.knob, style: .circular)
                    .fill(isOn ? kn.onFill : kn.faint)
                    .frame(width: KN.Size.toggleKnob, height: KN.Size.toggleKnob)
                    .offset(x: 4 + (isOn ? KN.Size.toggleTravel : 0))
            }
            .frame(width: 52, height: 44)
            .animation(reduce ? nil : KN.Curves.out.animation(200), value: isOn)
        }
        .accessibilityRepresentation { Toggle(isOn: Binding(get: { isOn }, set: change)) { Text(verbatim: label) } }
    }
}

// MARK: - Champ

struct KNField: View {
    var title: String?
    var prompt = ""
    @Binding var text: String
    var icon: KN.Icon?
    var secure = false
    /// Le message d'erreur, sous le champ ; le contour devient rouge.
    var error: String?
    var submit: () -> Void = {}
    @FocusState private var focused: Bool
    @Environment(\.kn) private var kn

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if let title { KNText(title, KN.Text.fieldLabel).accessibilityHidden(true) }
            Group {
                if secure { SecureField("", text: $text) } else { TextField("", text: $text) }
            }
            .textFieldStyle(.plain)
            .font(Font(KNStyle(KN.Text.field).font()))
            .foregroundStyle(kn.text)
            .focused($focused)
            .focusEffectDisabled()
            .onSubmit(submit)
            .background(alignment: .leading) { if text.isEmpty { KNText(prompt, KN.Text.field, color: icon == nil ? kn.faint : kn.muted).accessibilityHidden(true) } }
            .padding(.leading, icon == nil ? KN.Size.fieldPadding : 44)
            .padding(.trailing, KN.Size.fieldPadding)
            .frame(height: KN.Size.fieldHeight)
            .background {
                let r = RoundedRectangle(cornerRadius: KN.Radius.field, style: .circular)
                r.fill(kn.band).overlay { r.strokeBorder(error == nil ? kn.lineStrong : kn.bad, lineWidth: error == nil ? 1 : 1.5) }
            }
            .overlay(alignment: .leading) { if let icon { KNIcon(icon, side: KNIcon.side(for: 16), color: kn.muted).padding(.leading, 14) } }
            .knFocusRing(focused, radius: KN.Radius.field)
            .accessibilityLabel(Text(verbatim: title ?? prompt))
            if let error { KNText(error, .custom(14.5, weight: 550), color: kn.bad) }
        }
    }
}

// MARK: - Menu

/// Une ligne de menu : un picto, une phrase.
struct KNMenuRow: View {
    let icon: KN.Icon?
    let title: String
    var detail: String?
    let action: () -> Void
    @Environment(\.kn) private var kn

    init(_ title: String, icon: KN.Icon?, detail: String? = nil, action: @escaping () -> Void) {
        self.title = title
        self.icon = icon
        self.detail = detail
        self.action = action
    }

    var body: some View {
        KNPressable(action: action, radius: KN.Radius.field, focusGap: -2 - KN.Size.focusWidth) { s in
            HStack(spacing: 13) {
                if let icon { KNIcon(icon, side: KNIcon.side(for: 16), color: kn.muted) }
                KNText(title, .body(16, weight: 550), color: s.enabled ? kn.text : kn.faint, maxLines: 1)
                Spacer(minLength: 0)
                if let detail { KNText(detail, .body(14.5), color: kn.muted, maxLines: 1) }
            }
            .padding(.horizontal, 14)
            .frame(minHeight: 46)
            .background { RoundedRectangle(cornerRadius: KN.Radius.field, style: .circular).fill(s.pressed ? kn.text.opacity(KN.Mix.press) : s.hover ? kn.text.opacity(KN.Mix.hover) : .clear) }
        }
        .accessibilityLabel(Text(verbatim: title))
        .knItem()
    }
}

/// La dalle d'une surface : fond plein, bord fin, coin coupé s'il y en a un.
struct KNPanelGround: ViewModifier {
    var radius: CGFloat = KN.Radius.card
    var chamfer: CGFloat = 0
    @Environment(\.kn) private var kn
    func body(content: Content) -> some View {
        let shape = KNCutShape(radius: radius, chamfer: chamfer)
        content
            .background { shape.fill(kn.surface).overlay { shape.strokeBorder(kn.line, lineWidth: 1) } }
            .contentShape(shape)
    }
}

extension View {
    func knPanel(radius: CGFloat = KN.Radius.card, chamfer: CGFloat = 0) -> some View { modifier(KNPanelGround(radius: radius, chamfer: chamfer)) }
}

/// Un mot bref en bas de la fenêtre. Toujours sombre, quel que soit le thème.
struct KNNotice: View {
    let text: String
    var icon: KN.Icon = .ok
    var warning = false
    @Environment(\.kn) private var kn

    var body: some View {
        let night = KNPalette(dark: true, tint: kn.tint)
        HStack(spacing: 12) {
            KNIcon(icon, side: KNIcon.side(for: 16), color: warning ? night.warn : night.accent)
            KNText(text, .body(16, weight: 550), color: night.text)
        }
        .padding(EdgeInsets(top: 10, leading: 16, bottom: 10, trailing: 20))
        .frame(minHeight: 48)
        .background {
            let r = RoundedRectangle(cornerRadius: KN.Radius.window, style: .circular)
            r.fill(night.surface).overlay { r.strokeBorder(night.lineStrong, lineWidth: 1) }
        }
        .accessibilityElement(children: .combine)
    }
}

// MARK: - Images

/// Le bloc en petit, pour une liste : la teinte de l'ordinateur, ou éteint.
struct KNMiniBlock: View {
    let side: CGFloat
    var alive = true
    @Environment(\.kn) private var kn
    var body: some View {
        let glacier = kn.tint == .glacier
        KNImage("p-\(alive ? (glacier ? "glacier" : "spectre") : "eteint")-\(kn.dark ? "nuit" : "jour")")
            .aspectRatio(contentMode: .fit)
            .frame(width: side, height: side)
            .accessibilityHidden(true)
    }
}

/// Une image des produits de `brand/v3`, lue une fois dans le paquet.
struct KNImage: View {
    let name: String
    init(_ name: String) { self.name = name }
    var body: some View {
        if let cg = KNImages.shared.image(name) {
            Image(decorative: cg, scale: 1).resizable().interpolation(.high)
        }
    }
}

final class KNImages: @unchecked Sendable {
    static let shared = KNImages()
    private var made: [String: CGImage] = [:]
    private let lock = NSLock()
    func image(_ name: String) -> CGImage? {
        lock.withLock {
            if let i = made[name] { return i }
            guard let url = Bundle.main.url(forResource: name, withExtension: "webp"),
                  let s = CGImageSourceCreateWithURL(url as CFURL, nil), let i = CGImageSourceCreateImageAtIndex(s, 0, nil) else { return nil }
            made[name] = i
            return i
        }
    }
}

/// Le symbole d'un produit, en volume plat : deux moitiés, un trait.
struct KNMark: View {
    enum Product { case link, station, share, kybernow }
    let product: Product
    let side: CGFloat
    @Environment(\.kn) private var kn

    var body: some View {
        Canvas { ctx, size in
            ctx.scaleBy(x: size.width / 50, y: size.height / 50)
            ctx.translateBy(x: 1, y: 1)
            func crystal(_ under: String, _ facets: [(String, UInt32)]?) {
                guard let facets else { return }
                if let first = facets.first { ctx.fill(KN.path(under), with: .color(KN.color(first.1))) }
                for (d, c) in facets {
                    let p = KN.path(d)
                    ctx.fill(p, with: .color(KN.color(c)))
                    ctx.stroke(p, with: .color(KN.color(c)), lineWidth: KN.Mark.facetStroke)
                }
            }
            let top = product == .station || product == .share || product == .kybernow
            let bottom = product == .link || product == .share || product == .kybernow
            if top { crystal(KN.Mark.topLeftUnder, KN.Mark.topLeftFacets[kn.tint]) } else { ctx.fill(KN.path(KN.Mark.topLeft), with: .color(kn.plaster)) }
            if bottom { crystal(KN.Mark.bottomRightUnder, KN.Mark.bottomRightFacets[kn.tint]) } else { ctx.fill(KN.path(KN.Mark.bottomRight), with: .color(kn.plaster)) }
            var seam = Path()
            seam.move(to: KN.Mark.seam.from)
            seam.addLine(to: KN.Mark.seam.to)
            ctx.stroke(seam, with: .color(kn.sheath), style: StrokeStyle(lineWidth: KN.Mark.sheathWidth, lineCap: .round))
            ctx.stroke(seam, with: .color(KN.color(KN.Fixed.core)), style: StrokeStyle(lineWidth: KN.Mark.coreWidth, lineCap: .round))
        }
        .frame(width: side, height: side)
        .accessibilityHidden(true)
    }
}
