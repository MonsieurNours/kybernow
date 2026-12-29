// Les jeux et les apps de l'ordinateur choisi : celui que l'on reprend, puis
// les favoris, puis les plus récents (maquettes : `titres.css`, `link.js`).
// Un invité les voit sans pouvoir les ouvrir (`TitleList.canLaunch`).

import KyberKit
import SwiftUI

struct TitleRow: View {
    struct Actions {
        var open: (GameTitle) -> Void = { _ in }
        var star: (GameTitle) -> Void = { _ in }
        var all: () -> Void = {}
        var choose: () -> Void = {}
    }
    /// Le nom de l'ordinateur.
    let name: String
    let shelf: TitleStore.Shelf
    let off: Bool
    /// Le titre qui attend que l'ordinateur réponde.
    var planned: GameTitle?
    /// La dernière image de l'ordinateur, derrière le titre que l'on reprend.
    var picture: CGImage?
    let layout: HomeLayout
    let act: Actions
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        Group {
            switch shelf {
            case .reading: reading
            case .empty: empty
            case let .titles(l): row(l)
            }
        }
        .frame(width: 1200 * u, alignment: .leading)
        .padding(.leading, layout.point(40, 0).x)
        .padding(.top, layout.point(0, 434).y)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    private func head(_ name: String, note: String?, all: Bool) -> some View {
        HStack(spacing: 16 * u) {
            KNText(name, .custom(17, weight: 620, leading: 1.06, tracking: -0.005), maxLines: 1).accessibilityAddTraits(.isHeader)
            if let note { KNText(note, .body(15), color: kn.muted, maxLines: 1) }
            Spacer(minLength: 0)
            if all { KNButton(Ecran.link("titles.tout"), trailing: .suite, kind: .bare, size: .small, action: act.all).fixedSize().knCommand("titles").padding(.trailing, -12 * u) }
        }
        .frame(height: 44 * u)
    }

    private func row(_ l: TitleList) -> some View {
        // Rien à reprendre encore : huit jaquettes d'un bord à l'autre.
        let wide = l.resume == nil ? 0 : 1, places = 8 - 2 * wide
        return VStack(alignment: .leading, spacing: 6 * u) {
            head(l.heading, note: !off || !l.canLaunch ? nil : planned.map { Ecran.link("titles.prevu", ["t": $0.name, "n": name]) } ?? Ecran.link("titles.eteint"), all: !l.lent || l.others.count > places)
            // Une grande tuile et six jaquettes, l'espace partagé entre elles.
            ZStack(alignment: .topLeading) {
                if let r = l.resume { Resume(title: r, picture: picture, off: off) { act.open(r) } }
                ForEach(Array(l.others.prefix(places).enumerated()), id: \.element.id) { i, t in
                    CoverTile(title: t, favorite: l.favorites.contains(t.id), off: off, canStar: l.canStar) { act.open(t) } star: { act.star(t) }
                        .offset(x: wide == 1 ? Self.x(i, u) : (CGFloat(i) * (120 + (1200 - 8 * 120) / 7) * u * 2).rounded() / 2)
                }
            }
            .modifier(Seen(only: !l.canLaunch))
        }
        .accessibilityElement(children: .contain)
    }

    /// La place d'une jaquette, au demi-point près : la place libre se partage en sixièmes.
    private static func x(_ i: Int, _ u: CGFloat) -> CGFloat {
        ((316 + (1200 - 316 - 6 * 120) / 6 + CGFloat(i) * (120 + (1200 - 316 - 6 * 120) / 6)) * u * 2).rounded() / 2
    }

    private var reading: some View {
        VStack(alignment: .leading, spacing: 6 * u) {
            head(Ecran.link("titles.mixte"), note: Ecran.link("titles.lecture", ["n": name]), all: false)
            ZStack(alignment: .topLeading) {
                ForEach(0..<7, id: \.self) { i in
                    let r = RoundedRectangle(cornerRadius: 9 * u, style: .circular)
                    r.fill(kn.text.opacity(0.09)).overlay { r.strokeBorder(kn.line, lineWidth: 1) }
                        .frame(width: (i == 0 ? 316 : 120) * u, height: 180 * u)
                        .modifier(Waiting(delay: i % 3 == 2 ? 0.36 : i % 2 == 1 ? 0.18 : 0))
                        .offset(x: i == 0 ? 0 : Self.x(i - 1, u))
                }
            }
            .accessibilityHidden(true)
        }
    }

    private var empty: some View {
        HStack(spacing: 34 * u) {
            HStack(spacing: -26 * u) {
                ForEach(0..<3, id: \.self) { i in
                    let r = RoundedRectangle(cornerRadius: 8 * u, style: .circular)
                    r.fill(kn.background.opacity(0.7))
                        .overlay { r.strokeBorder(kn.lineStrong, style: StrokeStyle(lineWidth: 1 * u, dash: [3 * u, 2 * u])) }
                        .frame(width: 76 * u, height: 114 * u)
                        .offset(y: i == 1 ? 0 : 5 * u)
                        .rotationEffect(.degrees(i == 0 ? -7 : i == 2 ? 7 : 0))
                        .zIndex(i == 1 ? 1 : 0)
                }
            }
            .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 0) {
                KNText(Ecran.link("titles.vide.0"), .custom(21, weight: 640, width: 112, leading: 1.06, tracking: -0.005)).accessibilityAddTraits(.isHeader)
                KNText(Ecran.link("titles.vide.1", ["n": name]), .body(), color: kn.muted)
                    .frame(maxWidth: 52 * KNText.width("0", .body()) * u, alignment: .leading)
                    .padding(.top, 8 * u).padding(.bottom, 18 * u)
                KNButton(Ecran.link("titles.vide.2"), icon: .apps, action: act.choose).fixedSize()
            }
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 34 * u)
        .frame(width: 1200 * u, height: 224 * u)
        .background {
            let r = RoundedRectangle(cornerRadius: 14 * u, style: .circular)
            r.fill(kn.background.opacity(0.46)).overlay { r.strokeBorder(kn.line, lineWidth: 1) }
        }
        .padding(.top, 14 * u)
    }
}

/// Des titres qui se voient sans s'ouvrir (un invité) : ni survol, ni appui,
/// ni focus, et VoiceOver les lit comme des images.
struct Seen: ViewModifier {
    let only: Bool
    func body(content: Content) -> some View {
        content.environment(\.knInert, only).disabled(only).allowsHitTesting(!only)
    }
}

/// Le dernier titre ouvert, en large.
private struct Resume: View {
    let title: GameTitle
    let picture: CGImage?
    let off: Bool
    let open: () -> Void
    @Environment(\.knUnit) private var u

    var body: some View {
        KNPressable(action: open, radius: 11 * u, focusGap: 4) { s in
            let shape = RoundedRectangle(cornerRadius: 11 * u, style: .circular)
            ZStack(alignment: .bottomLeading) {
                RemotePicture(title.art.map(PictureSource.file) ?? picture.map(PictureSource.ready), dim: off ? (s.hover ? .stirred : .asleep) : nil)
                    .frame(width: 316 * u, height: 180 * u)
                    .scaleEffect(s.hover ? 1.03 : 1)
                LinearGradient(stops: [.init(color: KN.color(0x05070A, 0), location: 0.34), .init(color: KN.color(0x05070A, 0.86), location: 1)], startPoint: .top, endPoint: .bottom)
                HStack(alignment: .bottom, spacing: 14 * u) {
                    Cover(title: title, width: 52, radius: title.isApp ? 12 : 5, off: off, hover: s.hover)
                        .overlay { RoundedRectangle(cornerRadius: (title.isApp ? 12 : 5) * u + 0.5, style: .circular).inset(by: -0.5).stroke(.white.opacity(0.2), lineWidth: 1) }
                    VStack(alignment: .leading, spacing: 0) {
                        KNText(Ecran.link("titles.reprendre"), .body(14, leading: 1.35), color: KN.color(0xDCE5E9), maxLines: 1)
                        KNText(title.name, .custom(20, weight: 660, width: 112, leading: 1.15, tracking: -0.015), color: .white, maxLines: 1)
                        KNText(title.lastPlayed ?? "", .body(14, leading: 1.35), color: KN.color(0xDCE5E9), maxLines: 1)
                    }
                    .shadow(color: KN.color(0x05070A, 0.6), radius: 4 * u, y: 1 * u)
                    .environment(\.knTextShadowOff, true)
                    .padding(.bottom, -1 * u)
                }
                .padding(.leading, 14 * u).padding(.bottom, 14 * u)
            }
            .clipShape(shape)
            .overlay { shape.strokeBorder(.white.opacity(0.16), lineWidth: 1) }
            .frame(width: 316 * u, height: 180 * u)
            .knShadow(shape, KN.color(0x05070A, s.hover ? 0.42 : 0.32), blur: (s.hover ? 28 : 22) * u, y: (s.hover ? 14 : 8) * u)
            .offset(y: s.hover ? -3 * u : 0)
        }
        .accessibilityLabel(Text(verbatim: "\(Ecran.link("titles.reprendre")), \(title.name)"))
    }
}

private struct CoverTile: View {
    let title: GameTitle
    let favorite: Bool
    let off: Bool
    var canStar = true
    let open: () -> Void
    let star: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        KNPressable(action: open, radius: 11 * u, focusGap: 4) { s in
            VStack(spacing: 10 * u) {
                Cover(title: title, width: 120, radius: title.isApp ? 0.22 * 120 : 9, off: off, hover: s.hover)
                    .knShadow(RoundedRectangle(cornerRadius: (title.isApp ? 0.22 * 120 : 9) * u, style: .circular),
                              KN.color(0x05070A, s.hover ? 0.42 : 0.32), blur: (s.hover ? 28 : 22) * u, y: (s.hover ? 14 : 8) * u)
                    .offset(y: s.hover ? -4 * u : 0)
                if title.isApp { KNText(title.name, .custom(14.5, weight: 600, leading: 1.2), maxLines: 1).frame(width: 120 * u) }
            }
        }
        .overlay(alignment: title.id == "potager" || title.id == "cita" ? .bottomTrailing : .topTrailing) {
            if favorite {
                KNIcon(.etoile, side: KNIcon.side(for: 12) * u, color: .white, filled: true)
                    .frame(width: 24 * u, height: 24 * u)
                    .background { RoundedRectangle(cornerRadius: 6 * u, style: .circular).fill(KN.color(0x05070A, 0.62)) }
                    .padding(6 * u)
            }
        }
        .contextMenu { if canStar { Button(Ecran.link(favorite ? "titles.retirer" : "titles.mettre", ["t": title.name]), action: star) } }
        .accessibilityLabel(Text(verbatim: favorite ? "\(title.name), \(Ecran.link("titles.favori"))" : title.name))
    }
}

/// Une jaquette : deux tiers pour un jeu, un carré pour une app. Sans image,
/// ses initiales sur une des huit teintes que le cœur choisit.
struct Cover: View {
    let title: GameTitle
    let width: CGFloat
    let radius: CGFloat
    var off = false
    var hover = false
    @Environment(\.knUnit) private var u
    private var dim: PictureDim? { off ? (hover ? .stirred : .asleep) : nil }

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: radius * u, style: .circular)
        RemotePicture(title.cover.map(PictureSource.file) ?? title.data.map(PictureSource.data), dim: dim) { Drawn(title: title, side: width, dim: dim) }
            .frame(width: width * u, height: (title.isApp ? width : width * 1.5) * u)
            .clipShape(shape)
            .overlay { shape.strokeBorder(.white.opacity(0.16), lineWidth: 1) }
    }

}

/// Une jaquette sans image : ses initiales sur une des huit teintes, les mêmes
/// que dans les autres apps.
struct Drawn: View {
    let title: GameTitle
    let side: CGFloat
    var dim: PictureDim?

    var body: some View {
        if title.initials.isEmpty { KN.color(0x10151C) } else {
            let (a, b) = Self.hues[min(max(title.hue, 0), Self.hues.count - 1)]
            LinearGradient(colors: [KN.color(a), KN.color(b)], startPoint: .topLeading, endPoint: .bottomTrailing)
                .overlay { KNText(title.initials, .custom(side * 0.34, weight: 680, width: 112, leading: 1, tracking: -0.02), color: .white, maxLines: 1) }
                .saturation(1 - (dim?.gray ?? 0))
                .overlay { Color.black.opacity(1 - (dim?.brightness ?? 1)) }
                .accessibilityHidden(true)
        }
    }

    private static let hues: [(UInt32, UInt32)] = [(0x4A3FAE, 0x241D63), (0x1F6F96, 0x0F3A52), (0x1F7A63, 0x0E3F34), (0x5D7327, 0x2F3B12),
                                                   (0x94651A, 0x4C320B), (0x9A4727, 0x4F2112), (0x95335F, 0x4C1830), (0x4B5A66, 0x232C34)]
}

/// Une image du disque, lue et réduite hors du fil de l'interface, puis gardée.
struct RemotePicture<Missing: View>: View {
    @ViewBuilder let missing: () -> Missing
    let source: PictureSource?
    var dim: PictureDim?
    @State private var last: (key: String, image: CGImage?)?
    @Environment(\.knFrozen) private var frozen

    init(_ source: PictureSource?, dim: PictureDim? = nil, @ViewBuilder missing: @escaping () -> Missing) {
        self.source = source
        self.dim = dim
        self.missing = missing
    }

    var body: some View {
        let key = source.map { TitlePictures.key($0, dim) }
        Group {
            if let source, let key {
                // Déjà lue, ou (vitrine) lue sur-le-champ : l'image est là avant la photo.
                if let i = TitlePictures.kept(key) ?? (frozen != nil ? TitlePictures.read(source, dim) : nil) { picture(i) }
                else if let last, last.key == key, last.image == nil { missing() }
                // Une autre clarté (le survol) : l'image d'avant reste jusqu'à la suivante.
                else if let i = last?.image { picture(i) } else { KN.color(0x10151C) }
            } else { missing() }
        }
        .task(id: key) {
            guard let source, let key, TitlePictures.kept(key) == nil, frozen == nil else { return }
            let dim = dim
            let image = await Task.detached(priority: .userInitiated) { TitlePictures.read(source, dim) }.value
            if !Task.isCancelled { last = (key, image) }
        }
    }

    private func picture(_ i: CGImage) -> some View {
        Image(decorative: i, scale: 1).resizable().interpolation(.high).aspectRatio(contentMode: .fill)
    }
}

extension RemotePicture where Missing == Color {
    init(_ source: PictureSource?, dim: PictureDim? = nil) { self.init(source, dim: dim) { KN.color(0x10151C) } }
    init(url: URL?) { self.init(url.map(PictureSource.file)) }
}

enum PictureSource: @unchecked Sendable {
    case file(URL), data(Data), ready(CGImage)
}

/// `grayscale()` et `brightness()` des maquettes : l'ordinateur dort, ou son titre est survolé.
struct PictureDim: Sendable, Equatable {
    let gray, brightness: CGFloat
    static let asleep = PictureDim(gray: 0.75, brightness: 0.62)
    static let stirred = PictureDim(gray: 0.2, brightness: 0.86)
}

/// Les jaquettes lues, gardées en mémoire dans une limite : une bibliothèque
/// de mille titres n'y reste pas entière.
enum TitlePictures {
    private final class Kept { let image: CGImage; init(_ i: CGImage) { image = i } }
    nonisolated(unsafe) private static let cache: NSCache<NSString, Kept> = {
        let c = NSCache<NSString, Kept>()
        c.totalCostLimit = 128 << 20
        return c
    }()

    static func key(_ s: PictureSource, _ dim: PictureDim?) -> String {
        let name = switch s {
        case let .file(u): u.path
        case let .data(d): "données \(d.count) \(d.hashValue)"
        case let .ready(i): "image \(UInt(bitPattern: ObjectIdentifier(i)))"
        }
        return dim.map { "\(name)|\($0.gray)" } ?? name
    }

    static func kept(_ key: String) -> CGImage? { cache.object(forKey: key as NSString)?.image }

    /// 600 points de haut au plus : la Station n'en envoie pas de plus grande.
    nonisolated static func read(_ s: PictureSource, _ dim: PictureDim?) -> CGImage? {
        let plain: CGImage?
        switch s {
        case let .file(u): plain = CGImageSourceCreateWithURL(u as CFURL, nil).flatMap(first)
        case let .data(d): plain = CGImageSourceCreateWithData(d as CFData, nil).flatMap(first)
        case let .ready(i): plain = i
        }
        guard let plain else { return nil }
        let image = dim.map { KNPicture.dimmed(plain, gray: $0.gray, brightness: $0.brightness) } ?? plain
        // L'image de l'ordinateur a déjà sa place ailleurs : seule sa version ternie se garde.
        if case .ready = s, dim == nil { return image }
        cache.setObject(Kept(image), forKey: key(s, dim) as NSString, cost: image.bytesPerRow * image.height)
        return image
    }

    private static func first(_ s: CGImageSource) -> CGImage? {
        CGImageSourceCreateImageAtIndex(s, 0, [kCGImageSourceShouldCacheImmediately: true] as CFDictionary)
    }
}

/// Une place qui attend sa jaquette : elle respire doucement.
private struct Waiting: ViewModifier {
    let delay: Double
    @Environment(\.accessibilityReduceMotion) private var reduce
    @Environment(\.knFrozen) private var frozen
    @State private var start = Date.now
    func body(content: Content) -> some View {
        TimelineView(.animation(minimumInterval: 1 / 30, paused: reduce || frozen != nil)) { t in
            // 1,1 s de l'un à l'autre, aller et retour.
            let s = max(0, (frozen != nil ? 0.92 : t.date.timeIntervalSince(start)) - delay) / 1.1
            let leg = s.truncatingRemainder(dividingBy: 2), p = leg > 1 ? 2 - leg : leg
            content.opacity(reduce ? 1 : 1 - 0.58 * (p * p * (3 - 2 * p)))
        }
    }
}
