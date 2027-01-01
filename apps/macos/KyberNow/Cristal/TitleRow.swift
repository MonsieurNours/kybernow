// Les jeux et les apps de l'ordinateur choisi : celui que l'on reprend, puis
// les favoris, puis les plus récents (maquettes : `titres.css`, `link.js`).
// Un invité les voit sans pouvoir les ouvrir (`TitleList.canLaunch`).

import SwiftUI

#if os(macOS)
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
    /// Nulle : en lecture, ou aucun titre.
    let list: TitleList?
    let off: Bool
    /// Prêté à quelqu'un : la rangée reste, sans rien ouvrir.
    var away = false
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
            case .titles: if let list { row(list) } else { empty }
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
        let wide = l.resume == nil ? 0 : 1, places = 8 - 2 * wide, opens = l.canLaunch && !away, dim = off || away
        return VStack(alignment: .leading, spacing: 6 * u) {
            head(l.heading, note: note(l), all: !away && (!l.lent || l.others.count > places))
            // Une grande tuile et six jaquettes, l'espace partagé entre elles.
            ZStack(alignment: .topLeading) {
                if let r = l.resume { Resume(title: r, off: dim, picture: picture, says: opens) { act.open(r) } }
                ForEach(Array(l.others.prefix(places).enumerated()), id: \.element.id) { i, t in
                    CoverTile(title: t, favorite: l.favorites.contains(t.id), off: dim, canStar: l.canStar && !away) { act.open(t) } star: { act.star(t) }
                        .offset(x: wide == 1 ? Self.x(i, u) : (CGFloat(i) * (120 + (1200 - 8 * 120) / 7) * u * 2).rounded() / 2)
                }
            }
            .modifier(Seen(only: !opens))
        }
        .accessibilityElement(children: .contain)
    }

    /// Pourquoi rien ne s'ouvre d'ici, ou ce que fera l'ordinateur éteint.
    private func note(_ l: TitleList) -> String? {
        if !l.canLaunch { return Ecran.link("titles.inviteT", ["personne": name]) }
        if away { return Ecran.link("titles.prete") }
        return !off ? nil : planned.map { Ecran.link("titles.prevu", ["t": $0.name, "n": name]) } ?? Ecran.link("titles.eteint")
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
#endif

/// Le dernier titre ouvert, en large.
struct Resume: View {
    let title: GameTitle
    let off: Bool
    var width: CGFloat = 316
    var height: CGFloat = 180
    /// Sans la petite jaquette, et le texte plus petit (téléphone couché).
    var plain = false
    /// La dernière image de l'ordinateur, à défaut d'image large.
    var picture: CGImage?
    /// Faux : il se voit sans s'ouvrir, « Reprendre » n'y est pas.
    var says = true
    let open: () -> Void
    @Environment(\.knUnit) private var u

    var body: some View {
        KNPressable(action: open, radius: 11 * u, focusGap: 4) { s in
            let shape = RoundedRectangle(cornerRadius: 11 * u, style: .circular)
            ZStack(alignment: .bottomLeading) {
                let dim: (gray: CGFloat, brightness: CGFloat)? = off ? (s.hover ? (0.2, 0.86) : (0.75, 0.62)) : nil
                Group {
                    if title.art == nil, let picture { KNDimmedPicture(image: picture, dim: dim) } else { RemotePicture(url: title.art ?? (title.isApp ? nil : title.cover), dim: dim) }
                }
                .frame(width: width * u, height: height * u)
                    .scaleEffect(s.hover ? 1.03 : 1)
                LinearGradient(stops: [.init(color: KN.color(0x05070A, 0), location: 0.34), .init(color: KN.color(0x05070A, 0.86), location: 1)], startPoint: .top, endPoint: .bottom)
                HStack(alignment: .bottom, spacing: 14 * u) {
                    if !plain { Cover(title: title, width: 52, radius: title.isApp ? 12 : 5, off: off, hover: s.hover)
                        .overlay { RoundedRectangle(cornerRadius: (title.isApp ? 12 : 5) * u + 0.5, style: .circular).inset(by: -0.5).stroke(.white.opacity(0.2), lineWidth: 1) } }
                    VStack(alignment: .leading, spacing: 0) {
                        if says { KNText(Ecran.link("titles.reprendre"), .body(14, leading: 1.35), color: KN.color(0xDCE5E9), maxLines: 1) }
                        KNText(title.name, .custom(plain ? 17 : 20, weight: 660, width: 112, leading: 1.15, tracking: -0.015), color: .white, maxLines: 1)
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
            .frame(width: width * u, height: height * u)
            .knShadow(shape, KN.color(0x05070A, s.hover ? 0.42 : 0.32), blur: (s.hover ? 28 : 22) * u, y: (s.hover ? 14 : 8) * u)
            .offset(y: s.hover ? -3 * u : 0)
        }
        .accessibilityLabel(Text(verbatim: says ? "\(Ecran.link("titles.reprendre")), \(title.name)" : title.name))
    }
}

struct CoverTile: View {
    let title: GameTitle
    let favorite: Bool
    let off: Bool
    var width: CGFloat = 120
    var canStar = true
    let open: () -> Void
    let star: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        KNPressable(action: open, radius: 11 * u, focusGap: 4) { s in
            VStack(spacing: 10 * u) {
                Cover(title: title, width: width, radius: title.isApp ? 0.22 * width : 9, off: off, hover: s.hover)
                    .knShadow(RoundedRectangle(cornerRadius: (title.isApp ? 0.22 * width : 9) * u, style: .circular),
                              KN.color(0x05070A, s.hover ? 0.42 : 0.32), blur: (s.hover ? 28 : 22) * u, y: (s.hover ? 14 : 8) * u)
                    .offset(y: s.hover ? -4 * u : 0)
                if title.isApp { KNText(title.name, .custom(14.5, weight: 600, leading: 1.2), maxLines: 1).frame(width: width * u) }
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

/// Une jaquette : deux tiers pour un jeu, un carré pour une app.
struct Cover: View {
    let title: GameTitle
    let width: CGFloat
    let radius: CGFloat
    var off = false
    var hover = false
    @Environment(\.knUnit) private var u

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: radius * u, style: .circular)
        ZStack {
            if title.cover == nil, title.data == nil, !title.initials.isEmpty {
                DrawnCover(initials: title.initials, tint: title.tint, size: width * (title.isApp ? 0.4 : 0.34))
                    .grayscale(off && !hover ? 0.75 : 0).brightness(off && !hover ? -0.12 : 0)
            } else {
                RemotePicture(url: title.cover, data: title.data, dim: off ? (hover ? (0.2, 0.86) : (0.75, 0.62)) : nil)
            }
        }
            .frame(width: width * u, height: (title.isApp ? width : width * 1.5) * u)
            .clipShape(shape)
            .overlay { shape.strokeBorder(.white.opacity(0.16), lineWidth: 1) }
    }
}

/// Une jaquette sans image : ses initiales sur une teinte, la même pour ce
/// titre sur tous les appareils (docs/link-ui.md, « Jeux et apps à l'accueil »).
struct DrawnCover: View {
    let initials: String
    let tint: Int
    let size: CGFloat
    @Environment(\.knUnit) private var u

    /// Huit teintes sombres : le blanc y tient toujours 4,5 pour 1.
    static let tints: [(UInt32, UInt32)] = [
        (0x4A3FA8, 0x231C5E), (0x1F6F8B, 0x0D3242), (0x1E7A5A, 0x0C3527), (0x8A5A1B, 0x3D260A),
        (0x9A3B4F, 0x451824), (0x7A3C94, 0x351842), (0x3E5C8F, 0x1A2842), (0x5F6B2A, 0x292F10),
    ]

    var body: some View {
        let t = Self.tints[abs(tint) % Self.tints.count]
        LinearGradient(colors: [KN.color(t.0), KN.color(t.1)], startPoint: .topLeading, endPoint: .bottomTrailing)
            .overlay { KNText(initials, .custom(size, weight: 660, width: 112, leading: 1), color: .white, maxLines: 1) }
    }
}

/// Une image du disque, ou d'un prêt, gardée en mémoire une fois lue.
struct RemotePicture: View {
    let url: URL?
    var data: Data?
    /// Ternie : part de gris, clarté.
    var dim: (gray: CGFloat, brightness: CGFloat)?
    @State private var read: (key: String, image: CGImage)?

    private var key: String? { url?.path ?? data.map { "prêt \($0.count) \($0.hashValue)" } }

    var body: some View {
        let shown = key.flatMap { k in Self.cache.object(forKey: k as NSString) ?? (read?.key == k ? read?.image : nil) }
        ZStack {
            if let cg = shown { KNDimmedPicture(image: cg, dim: dim) } else { KN.color(0x10151C) }
        }
        .task(id: key) {
            guard let key, Self.cache.object(forKey: key as NSString) == nil, let i = await Self.load(url, data) else { return }
            Self.cache.setObject(i, forKey: key as NSString, cost: i.bytesPerRow * i.height)
            read = (key, i)
        }
    }

    /// Une bibliothèque de mille titres n'y reste pas entière.
    private static let cache: NSCache<NSString, CGImage> = {
        let c = NSCache<NSString, CGImage>()
        c.totalCostLimit = 128 << 20
        return c
    }()

    /// Lue et décodée hors du fil de l'interface : la rangée glisse sans à-coup.
    private static func load(_ url: URL?, _ data: Data?) async -> CGImage? {
        await Task.detached(priority: .userInitiated) {
            guard let s = url.flatMap({ CGImageSourceCreateWithURL($0 as CFURL, nil) }) ?? data.flatMap({ CGImageSourceCreateWithData($0 as CFData, nil) }) else { return nil }
            return CGImageSourceCreateImageAtIndex(s, 0, [kCGImageSourceShouldCacheImmediately: true] as CFDictionary)
        }.value
    }
}

/// Une place qui attend sa jaquette : elle respire doucement.
struct Waiting: ViewModifier {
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
