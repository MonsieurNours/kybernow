// Le texte de la 0.90, posé au point près comme dans les maquettes : même
// interligne, même ligne de base, mêmes coupures (équilibrées pour un titre,
// sans mot seul en fin de paragraphe pour un texte). `Text` de SwiftUI ne sait
// ni serrer un interligne sous la hauteur de la police, ni équilibrer des lignes.
//
//     KNText("Se connecter", .button)
//     KNText("*Demande envoyée* par Mac de l'atelier", .body)      // *gras*

import CoreText
import SwiftUI

/// Un style et sa mesure : la police des jetons, une taille, un interligne.
struct KNStyle {
    var text: KN.TextStyle
    var size: CGFloat
    /// Interligne en points (CSS `line-height` × taille).
    var line: CGFloat
    var tracking: CGFloat
    /// Penché (jaquettes) : degrés.
    var slant: CGFloat = 0

    init(_ text: KN.TextStyle, size: CGFloat? = nil, leading: CGFloat? = nil, tracking: CGFloat? = nil, slant: CGFloat = 0) {
        self.text = text
        self.size = size ?? text.size ?? 16
        line = (leading ?? text.leading ?? 1.45) * self.size
        self.tracking = (tracking ?? text.tracking) * self.size
        self.slant = slant
    }

    /// Une graisse et une largeur hors des styles nommés.
    static func custom(_ size: CGFloat, weight: CGFloat = 400, width: CGFloat = 100, leading: CGFloat = 1.45, tracking: CGFloat = 0, mono: Bool = false, slant: CGFloat = 0) -> KNStyle {
        KNStyle(KN.TextStyle(mono: mono, weight: weight, width: width, size: size, relativeSize: nil, tracking: tracking, leading: leading), slant: slant)
    }

    static func body(_ size: CGFloat = 16, weight: CGFloat = 400, leading: CGFloat = 1.45) -> KNStyle { .custom(size, weight: weight, leading: leading) }
    static func title(_ size: CGFloat, leading: CGFloat? = nil, tracking: CGFloat? = nil) -> KNStyle { KNStyle(KN.Text.title, size: size, leading: leading, tracking: tracking) }
    static func strong(_ size: CGFloat = 16) -> KNStyle { .custom(size, weight: 620) }

    func scaled(_ k: CGFloat) -> KNStyle {
        guard k != 1 else { return self }
        var s = self
        s.size *= k
        s.line *= k
        s.tracking *= k
        return s
    }

    func font(weight: CGFloat? = nil) -> CTFont {
        KNFonts.shared.font(mono: text.mono, weight: weight ?? text.weight, width: text.width, size: size, slant: slant)
    }
}

/// Les polices déjà faites : une fonte variable coûte une milliseconde à instancier.
final class KNFonts: @unchecked Sendable {
    static let shared = KNFonts()
    #if DEBUG
    /// Vitrine : une espace ordinaire à la place de la fine, comme l'écrivent certaines maquettes.
    nonisolated(unsafe) static var plainSpaces = false
    #endif
    private struct Key: Hashable { let mono: Bool, weight, width, size, slant: CGFloat }
    private var made: [Key: CTFont] = [:]
    private let lock = NSLock()

    func font(mono: Bool, weight: CGFloat, width: CGFloat, size: CGFloat, slant: CGFloat) -> CTFont {
        let key = Key(mono: mono, weight: weight, width: width, size: size, slant: slant)
        return lock.withLock {
            if let f = made[key] { return f }
            var f = KN.TextStyle(mono: mono, weight: weight, width: width, size: size, relativeSize: nil, tracking: 0, leading: nil).font(size)
            if slant != 0 {
                var m = CGAffineTransform(a: 1, b: 0, c: tan(slant * .pi / 180), d: 1, tx: 0, ty: 0)
                f = CTFontCreateCopyWithAttributes(f, size, &m, nil)
            }
            made[key] = f
            return f
        }
    }
}

#if DEBUG
final class KNCuts: @unchecked Sendable {
    private let lock = NSLock()
    private var all: Set<String> = []
    func add(_ s: String) { lock.withLock { _ = all.insert(s) } }
    /// Ceux vus depuis la dernière fois.
    func take() -> [String] { lock.withLock { defer { all = [] }; return all.sorted() } }
}
#endif

/// Un texte mis en lignes.
struct KNTextLayout {
    enum Wrap { case none, plain, balance, pretty }

    struct Line {
        let ct: CTLine
        let width: CGFloat
    }

    let lines: [Line]
    let size: CGSize
    let lineHeight: CGFloat
    /// De la tête de la ligne à sa ligne de base.
    let baseline: CGFloat
    #if DEBUG
    /// Un mot manque à la fin : « … ».
    private(set) var isCut = false
    /// Vitrine : les textes dessinés coupés, pour l'essai « jamais un mot coupé ».
    static let cuts = KNCuts()
    #endif

    init(_ asked: NSAttributedString, style: KNStyle, width available: CGFloat?, wrap: Wrap, maxLines: Int?) {
        // Un mot plus large que la place : tout le texte rapetisse, plutôt que de le couper.
        let (string, k) = wrap == .none ? (asked, 1) : available.map { Self.fit(asked, $0) } ?? (asked, 1)
        lineHeight = style.line * k
        // Comme Chrome : montée et descente arrondies au point, demi-interligne arrondi vers le bas.
        let f = style.font()
        let up = (CTFontGetAscent(f) * k).rounded(), down = (CTFontGetDescent(f) * k).rounded()
        baseline = ((lineHeight - up - down) / 2).rounded(.down) + up

        let whole = CTLineCreateWithAttributedString(string)
        let full = CTLineGetTypographicBounds(whole, nil, nil, nil)
        var out: [Line] = []
        let hasBreak = string.string.contains("\n")
        if wrap == .none || available == nil || (!hasBreak && full <= available! + 0.5) {
            if wrap == .none, let w = available, full > w + 0.5, let cut = Self.truncated(whole, string, w) {
                out = [Line(ct: cut, width: CTLineGetTypographicBounds(cut, nil, nil, nil))]
                #if DEBUG
                isCut = true
                #endif
            } else if hasBreak {
                out = Self.breaks(string, width: 1e6).map { Self.line(string, $0) }
            } else {
                out = [Line(ct: whole, width: full)]
            }
        } else {
            let w = available!
            var ranges = Self.breaks(string, width: w)
            if ranges.count > 1, !hasBreak {
                switch wrap {
                case .balance where ranges.count <= 6: ranges = Self.balanced(string, ranges, w)
                case .pretty: ranges = Self.pretty(string, ranges, w)
                default: break
                }
            }
            if let m = maxLines, ranges.count > m {
                let kept = ranges.prefix(m - 1).map { Self.line(string, $0) }
                let start = ranges[m - 1].location
                let rest = string.attributedSubstring(from: NSRange(location: start, length: string.length - start))
                let l = CTLineCreateWithAttributedString(rest)
                let cut = Self.truncated(l, rest, w) ?? l
                out = kept + [Line(ct: cut, width: CTLineGetTypographicBounds(cut, nil, nil, nil))]
                #if DEBUG
                isCut = true
                #endif
            } else {
                out = ranges.map { Self.line(string, $0) }
            }
        }
        lines = out
        size = CGSize(width: out.map(\.width).max() ?? 0, height: CGFloat(out.count) * lineHeight)
        #if DEBUG
        if wrap != .none, available != nil, out.count > 1, !hasBreak, Self.broken(string, Self.breaks(string, width: available!)) != nil { isCut = true }
        #endif
    }

    /// Le premier mot qu'une fin de ligne coupe en deux : ses lettres de part et d'autre.
    private static func broken(_ s: NSAttributedString, _ lines: [NSRange]) -> NSRange? {
        let text = s.string as NSString
        // Le chinois et le japonais passent à la ligne entre deux signes ; une ponctuation collée au mot en fait partie.
        func scalar(_ i: Int) -> Unicode.Scalar? { let c = text.character(at: i); return c < 0x2E80 ? Unicode.Scalar(c) : nil }
        func letter(_ i: Int) -> Bool { scalar(i).map { CharacterSet.alphanumerics.contains($0) } ?? false }
        func tied(_ i: Int) -> Bool { scalar(i).map { $0 == "\u{A0}" || $0 == "\u{202F}" || !CharacterSet.whitespacesAndNewlines.contains($0) && !"-–—/_@\u{200B}".unicodeScalars.contains($0) } ?? false }
        for r in lines.dropLast() {
            let at = r.location + r.length
            guard r.length > 0, at < text.length, letter(at - 1), tied(at) else { continue }
            var from = at - 1, to = at
            while from > 0, tied(from - 1) { from -= 1 }
            while to + 1 < text.length, tied(to + 1) { to += 1 }
            return NSRange(location: from, length: to - from + 1)
        }
        return nil
    }

    /// Jusqu'où un texte rapetisse : de loin, à la télé, il reste lisible.
    #if os(iOS)
    private static let smallest: CGFloat = 0.5
    #else
    private static let smallest: CGFloat = 0.75
    #endif

    /// Le texte, rapetissé s'il le faut pour qu'aucun mot ne soit coupé, et de combien.
    /// Une adresse se coupe d'abord après un point, une barre ou deux-points.
    private static func fit(_ asked: NSAttributedString, _ width: CGFloat) -> (NSAttributedString, CGFloat) {
        guard width > 1, CGFloat(CTLineGetTypographicBounds(CTLineCreateWithAttributedString(asked), nil, nil, nil)) > width + 0.5 else { return (asked, 1) }
        var k: CGFloat = 1, whole = asked, now = asked
        while k > smallest, let word = broken(now, breaks(now, width: width)) {
            if let soft = softened(whole, word) { (whole, now) = (soft, scaled(soft, k)); continue }
            // Juste à la largeur : remis en lignes pour le dessin, il garde la même taille.
            k = max(smallest, k * min(0.995, width / line(now, word).width))
            now = scaled(whole, k)
        }
        return (now, k)
    }

    /// Des coupures permises dans une adresse ; nil : ce n'en est pas une, ou elle les a déjà.
    private static func softened(_ s: NSAttributedString, _ word: NSRange) -> NSAttributedString? {
        let text = s.string as NSString, out = NSMutableAttributedString(attributedString: s)
        var found = false
        for i in stride(from: word.location + word.length - 2, through: word.location + 1, by: -1) {
            func plain(_ i: Int) -> Bool { Unicode.Scalar(text.character(at: i)).map { CharacterSet.alphanumerics.contains($0) } ?? false }
            guard let c = Unicode.Scalar(text.character(at: i)), ".:/".unicodeScalars.contains(c), plain(i - 1), plain(i + 1) else { continue }
            out.insert(NSAttributedString(string: "\u{200B}", attributes: s.attributes(at: i, effectiveRange: nil)), at: i + 1)
            found = true
        }
        return found ? out : nil
    }

    private static func scaled(_ s: NSAttributedString, _ k: CGFloat) -> NSAttributedString {
        let out = NSMutableAttributedString(attributedString: s), all = NSRange(location: 0, length: s.length)
        s.enumerateAttributes(in: all) { a, r, _ in
            let font = NSAttributedString.Key(kCTFontAttributeName as String), kern = NSAttributedString.Key(kCTKernAttributeName as String)
            if let f = a[font] { let f = f as! CTFont; out.addAttribute(font, value: CTFontCreateCopyWithAttributes(f, CTFontGetSize(f) * k, nil, nil), range: r) }
            if let n = a[kern] as? CGFloat { out.addAttribute(kern, value: n * k, range: r) }
            if let t = a[thickened] as? CGFloat { out.addAttribute(thickened, value: t * k, range: r) }
        }
        return out
    }

    private static func line(_ s: NSAttributedString, _ r: NSRange) -> Line {
        var r = r
        // L'espace où la ligne se coupe ne compte pas dans sa largeur.
        let text = s.string as NSString
        while r.length > 0, let u = Unicode.Scalar(text.character(at: r.location + r.length - 1)), u == " " || u == "\n" { r.length -= 1 }
        let l = CTLineCreateWithAttributedString(s.attributedSubstring(from: r))
        return Line(ct: l, width: CTLineGetTypographicBounds(l, nil, nil, nil))
    }

    private static func truncated(_ l: CTLine, _ s: NSAttributedString, _ w: CGFloat) -> CTLine? {
        guard CTLineGetTypographicBounds(l, nil, nil, nil) > w, s.length > 0 else { return nil }
        let token = NSAttributedString(string: "…", attributes: s.attributes(at: 0, effectiveRange: nil))
        return CTLineCreateTruncatedLine(l, w, .end, CTLineCreateWithAttributedString(token))
    }

    private static func breaks(_ s: NSAttributedString, width: CGFloat) -> [NSRange] {
        let setter = CTTypesetterCreateWithAttributedString(s)
        var out: [NSRange] = [], start = 0
        while start < s.length {
            let n = max(1, CTTypesetterSuggestLineBreak(setter, start, Double(width) + 0.01))
            out.append(NSRange(location: start, length: n))
            start += n
        }
        return out
    }

    /// `text-wrap: balance` : la plus petite largeur qui garde le même nombre de lignes.
    private static func balanced(_ s: NSAttributedString, _ greedy: [NSRange], _ w: CGFloat) -> [NSRange] {
        var lo: CGFloat = 0, hi = w
        while hi - lo > 1 {
            let mid = (lo + hi) / 2
            let tried = breaks(s, width: mid)
            // Plus étroit qu'un mot, elle le couperait.
            if tried.count > greedy.count || broken(s, tried) != nil { lo = mid } else { hi = mid }
        }
        var b = breaks(s, width: hi)
        guard b.count == greedy.count else { return greedy }
        // Trois lignes et plus : un mot seul à la fin en prend un à la ligne d'avant.
        if b.count > 2, let last = b.last {
            let text = s.string as NSString, before = b[b.count - 2]
            let lone = !text.substring(with: last).trimmingCharacters(in: .whitespaces).contains(" ")
            let words = text.substring(with: before) as NSString
            let cut = words.range(of: " ", options: .backwards, range: NSRange(location: 0, length: max(0, words.length - 1)))
            if lone, cut.location != NSNotFound {
                let at = before.location + cut.location + 1
                let down = NSRange(location: at, length: last.location + last.length - at)
                if line(s, down).width <= hi { b.replaceSubrange((b.count - 2)..., with: [NSRange(location: before.location, length: at - before.location), down]) }
            }
        }
        return b
    }

    /// `text-wrap: pretty` : quand la dernière ligne tient dans moins d'un tiers
    /// de la largeur, assez de mots descendent pour qu'aucun n'y soit seul.
    private static func pretty(_ s: NSAttributedString, _ greedy: [NSRange], _ w: CGFloat) -> [NSRange] {
        guard let last = greedy.last, line(s, last).width < w / 3 else { return greedy }
        // Les quatre dernières lignes sont recoupées : la somme des carrés des vides la plus petite.
        let head = Array(greedy.dropLast(4)), from = greedy.suffix(4).first!.location, count = min(4, greedy.count)
        let tail = s.attributedSubstring(from: NSRange(location: from, length: s.length - from))
        var lo: CGFloat = 0, hi = w
        while hi - lo > 1 {
            let mid = (lo + hi) / 2
            if breaks(tail, width: mid).count > count { lo = mid } else { hi = mid }
        }
        // Entre la coupe d'office et la plus serrée : la première dont la fin a deux mots.
        func alone(_ r: NSRange) -> Bool {
            // Un trait d'union coupe aussi : « acceptez-la » vaut deux mots.
            !(tail.string as NSString).substring(with: r).trimmingCharacters(in: .whitespaces).contains { $0 == " " || $0 == "-" }
        }
        var best = breaks(tail, width: w), width = w
        while width >= hi {
            let b = breaks(tail, width: width)
            guard b.count == count else { break }
            best = b
            if !alone(b.last!) || line(tail, b.last!).width >= w / 3 { break }
            width -= 1
        }
        return head + best.map { NSRange(location: $0.location + from, length: $0.length) }
    }

    /// Un signe sans graisse, épaissi d'autant (points).
    static let thickened = NSAttributedString.Key("kn.thickened")

    func draw(in cg: CGContext, bounds: CGRect, align: TextAlignment, color: CGColor, scale: CGFloat) {
        cg.saveGState()
        cg.setShouldSmoothFonts(false)
        cg.setShouldAntialias(true)
        cg.setAllowsFontSubpixelPositioning(true)
        cg.setShouldSubpixelPositionFonts(true)
        cg.setAllowsFontSubpixelQuantization(false)
        cg.setShouldSubpixelQuantizeFonts(false)
        cg.setFillColor(color)
        cg.setStrokeColor(color)
        cg.textMatrix = CGAffineTransform(scaleX: 1, y: -1)
        for (i, l) in lines.enumerated() {
            let x: CGFloat = switch align {
            case .leading: 0
            case .center: (bounds.width - l.width) / 2
            case .trailing: bounds.width - l.width
            }
            // La ligne de base tombe sur un pixel entier.
            let y = ((CGFloat(i) * lineHeight + baseline) * scale).rounded() / scale
            cg.textPosition = CGPoint(x: bounds.minX + x, y: bounds.minY + y)
            for case let run as CTRun in CTLineGetGlyphRuns(l.ct) as! [Any] {
                let thick = (CTRunGetAttributes(run) as NSDictionary)[Self.thickened] as? CGFloat
                cg.setTextDrawingMode(thick == nil ? .fill : .fillStroke)
                if let thick { cg.setLineWidth(thick) }
                cg.textPosition = CGPoint(x: bounds.minX + x, y: bounds.minY + y)
                CTRunDraw(run, cg, CFRange())
            }
        }
        cg.restoreGState()
    }
}

struct KNText: View {
    private let string: String
    private let style: KNStyle
    private var color: Color?
    private var wrap: KNTextLayout.Wrap
    private var maxLines: Int?
    private var align: TextAlignment = .leading
    private var bold: CGFloat = 620
    /// Les mots en gras, d'une autre couleur.
    private var strong: Color?
    @Environment(\.self) private var environment
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var unit
    @Environment(\.displayScale) private var displayScale
    @Environment(\.knTextShadowOff) private var shadowOff

    init(_ string: String, _ style: KNStyle = .body(), color: Color? = nil, wrap: KNTextLayout.Wrap = .pretty, maxLines: Int? = nil, align: TextAlignment = .leading, bold: CGFloat = 620, strong: Color? = nil) {
        self.strong = strong
        self.string = string
        self.style = style
        self.color = color
        self.wrap = maxLines == 1 ? .none : wrap
        self.maxLines = maxLines
        self.align = align
        self.bold = bold
    }

    init(_ string: String, _ style: KN.TextStyle, color: Color? = nil, maxLines: Int? = 1) {
        self.init(string, KNStyle(style), color: color, maxLines: maxLines)
    }

    var body: some View {
        let s = style.scaled(unit)
        let text = Self.attributed(string, s, bold: bold, strong: strong?.resolve(in: environment).cgColor, base: strong == nil ? nil : (color ?? kn.text).resolve(in: environment).cgColor)
        KNTextSizing(string: text, style: s, wrap: wrap, maxLines: maxLines) {
            Canvas(opaque: false, rendersAsynchronously: false) { ctx, size in
                let l = KNTextLayout(text, style: s, width: size.width - 2 * KNTextSizing.bleed + 0.5, wrap: wrap, maxLines: maxLines)
                #if DEBUG
                #if os(iOS)
                // L'accueil caché derrière une session ou une page ne se lit pas.
                let read = ctx.environment.knDefaultKeys
                #else
                let read = true
                #endif
                if l.isCut, read { KNTextLayout.cuts.add(text.string) }
                #endif
                let c = (color ?? kn.text).resolve(in: ctx.environment).cgColor
                ctx.withCGContext { cg in
                    // La toile déborde d'une marge : une lettre penchée ou un jambage n'est pas coupé.
                    l.draw(in: cg, bounds: CGRect(origin: .zero, size: size).insetBy(dx: KNTextSizing.bleed, dy: KNTextSizing.bleed),
                           align: align, color: c, scale: displayScale)
                }
            }
        }
        .modifier(KNTextShadow(shadow: shadowOff ? nil : kn.textShadow))
        #if DEBUG && os(iOS)
        .modifier(KNTouchSpot(name: string, main: false, words: true))
        #endif
        .accessibilityElement()
        .accessibilityLabel(Text(verbatim: Self.pieces(Self.pieces(string[...], "*").joined()[...], "`").joined()))
        .accessibilityAddTraits(.isStaticText)
    }

    /// La largeur d'une espace fine, en part de la taille.
    private static func thinSpace(mono: Bool) -> CGFloat { mono ? 0.2 : 0.107 }

    /// Les morceaux entre deux signes. Un signe seul est un caractère : la touche « * » ou « ` » d'un clavier.
    private static func pieces(_ s: Substring, _ mark: Character) -> [Substring] {
        s.reduce(0) { $0 + ($1 == mark ? 1 : 0) } % 2 == 1 ? [s] : s.split(separator: mark, omittingEmptySubsequences: false)
    }

    /// `*mot*` : en gras ; la couleur vient du contexte de dessin. Avec `strong`, chaque
    /// morceau porte la sienne : sur iOS, celle du gras restait au reste de la phrase.
    static func attributed(_ s: String, _ style: KNStyle, bold: CGFloat, strong: CGColor? = nil, base: CGColor? = nil) -> NSAttributedString {
        let out = NSMutableAttributedString()
        for (i, part) in pieces(s[...], "*").enumerated() where !part.isEmpty {
            var a: [NSAttributedString.Key: Any] = [
                NSAttributedString.Key(kCTFontAttributeName as String): style.font(weight: i % 2 == 1 ? bold : nil),
                NSAttributedString.Key(kCTForegroundColorFromContextAttributeName as String): true,
            ]
            if let own = i % 2 == 1 ? strong : base {
                a[NSAttributedString.Key(kCTForegroundColorFromContextAttributeName as String)] = nil
                a[NSAttributedString.Key(kCTForegroundColorAttributeName as String)] = own
            }
            if style.tracking != 0 { a[NSAttributedString.Key(kCTKernAttributeName as String)] = style.tracking }
            // `02:14` : un chiffre dans la phrase, en Martian Mono.
            for (k, piece) in pieces(part, "`").enumerated() where !piece.isEmpty {
                var b = a
                if k % 2 == 1 {
                    let mono = KNStyle.custom((style.text.size ?? 15) * 0.84, tracking: -0.035, mono: true)
                    b[NSAttributedString.Key(kCTFontAttributeName as String)] = mono.font(weight: nil)
                    b[NSAttributedString.Key(kCTKernAttributeName as String)] = mono.tracking
                }
                out.append(NSAttributedString(string: String(piece), attributes: b))
            }
        }
        // « ⊞ » vient d'une police de secours, sans graisse : on l'épaissit avec le reste.
        if (style.text.weight) >= 550, let r = out.string.range(of: "\u{229E}") {
            out.addAttribute(KNTextLayout.thickened, value: (style.text.size ?? 15) * 0.045, range: NSRange(r, in: out.string))
        }
        // Ni Archivo ni Martian Mono n'ont l'espace fine insécable : celle d'une
        // autre police est trop large. On prend l'espace insécable, resserrée.
        while let r = out.string.range(of: "\u{202F}") {
            let n = NSRange(r, in: out.string)
            var a = out.attributes(at: n.location, effectiveRange: nil)
            let wide = CGFloat(CTLineGetTypographicBounds(CTLineCreateWithAttributedString(NSAttributedString(string: "\u{A0}", attributes: a)), nil, nil, nil))
            #if DEBUG
            // Devant « : » seulement : elles gardent la fine devant « ? ».
            if KNFonts.plainSpaces, !out.string[r.upperBound...].hasPrefix("?") {
                out.replaceCharacters(in: n, with: NSAttributedString(string: "\u{A0}", attributes: a))
                continue
            }
            #endif
            a[NSAttributedString.Key(kCTKernAttributeName as String)] = style.size * thinSpace(mono: style.text.mono) - wide + style.tracking * 2
            out.replaceCharacters(in: n, with: NSAttributedString(string: "\u{A0}", attributes: a))
        }
        return out
    }

    /// La largeur d'une ligne, pour une mise en page qui en a besoin d'avance.
    static func width(_ s: String, _ style: KNStyle) -> CGFloat {
        CGFloat(CTLineGetTypographicBounds(CTLineCreateWithAttributedString(attributed(s, style, bold: 620)), nil, nil, nil))
    }
}

/// L'ombre douce d'un texte posé sur une image sombre.
private struct KNTextShadow: ViewModifier {
    let shadow: (color: Color, radius: CGFloat, y: CGFloat)?
    @Environment(\.knUnit) private var u
    func body(content: Content) -> some View {
        if let shadow { content.shadow(color: shadow.color, radius: shadow.radius * u, y: shadow.y * u) } else { content }
    }
}

/// Donne au dessin la taille de ses lignes, et une marge autour qui ne compte pas dans la mise en page.
private struct KNTextSizing: Layout {
    static let bleed: CGFloat = 6
    let string: NSAttributedString
    let style: KNStyle
    let wrap: KNTextLayout.Wrap
    let maxLines: Int?

    struct Cache { var made: [CGFloat: CGSize] = [:]; var string: NSAttributedString }
    func makeCache(subviews: Subviews) -> Cache { Cache(string: string) }
    func updateCache(_ cache: inout Cache, subviews: Subviews) {
        if !cache.string.isEqual(to: string) { cache = Cache(string: string) }
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout Cache) -> CGSize {
        let w = proposal.width.map { $0.isFinite ? max(0, $0) : 1e6 } ?? 1e6
        if let s = cache.made[w] { return s }
        var s = KNTextLayout(string, style: style, width: w, wrap: wrap, maxLines: maxLines).size
        #if os(tvOS)
        // Un point de la télé peut valoir un pixel : arrondie en dessous, la largeur ferait passer un mot à une
        // ligne de trop, hors de la hauteur mesurée.
        if wrap != .none { s.width = min(w, s.width.rounded(.up)) }
        #endif
        cache.made[w] = s
        return s
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout Cache) {
        let b = Self.bleed
        subviews.first?.place(at: CGPoint(x: bounds.minX - b, y: bounds.minY - b),
                              proposal: ProposedViewSize(width: bounds.width + 2 * b, height: bounds.height + 2 * b))
    }

    /// La ligne de base, pour les alignements `firstTextBaseline`.
    func explicitAlignment(of guide: VerticalAlignment, in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout Cache) -> CGFloat? {
        guard guide == .firstTextBaseline || guide == .lastTextBaseline else { return nil }
        // Rapetissé, sa ligne de base l'est aussi.
        if wrap != .none {
            let l = KNTextLayout(string, style: style, width: bounds.width + 0.5, wrap: wrap, maxLines: maxLines)
            return bounds.minY + l.baseline + (guide == .lastTextBaseline ? CGFloat(l.lines.count - 1) * l.lineHeight : 0)
        }
        let f = style.font()
        let up = CTFontGetAscent(f).rounded(), down = CTFontGetDescent(f).rounded()
        let first = bounds.minY + ((style.line - up - down) / 2).rounded(.down) + up
        if guide == .firstTextBaseline { return first }
        if guide == .lastTextBaseline { return first + bounds.height - style.line }
        return nil
    }
}

private struct KNTextShadowOffKey: EnvironmentKey { static let defaultValue = false }
extension EnvironmentValues {
    /// Un bandeau, une carte : leur fond suffit, pas d'ombre sous leurs textes.
    var knTextShadowOff: Bool {
        get { self[KNTextShadowOffKey.self] }
        set { self[KNTextShadowOffKey.self] = newValue }
    }
}
