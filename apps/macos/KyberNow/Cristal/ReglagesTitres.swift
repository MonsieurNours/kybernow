// « Applications », suite : les jeux et les apps que l'accueil montre
// (docs/titres.md). Tout vient de la Station, pour tous les appareils ; un favori
// est le même que sur l'accueil.

import KyberKit
import SwiftUI

struct RgTitles: Equatable {
    struct Item: Identifiable, Equatable { var title: GameTitle, initials: String, favourite: Bool, shown: Bool; var id: String { title.id } }
    var show: Bool
    /// Aucun, les favoris, ceux de l'accueil.
    var guests: Int
    var list: [Item]
    /// Ce que la liste ne montre pas, et pourquoi.
    var notes: [String] = []
    /// Vitrine : la liste entière d'emblée.
    var opened = false
}

extension RgTitles {
    /// Le nom court d'un magasin, assez pour le reconnaître ici.
    static let stores = ["steam": "Steam", "epic": "Epic", "gog": "GOG", "ubisoft": "Ubisoft"]
    init(_ s: TitlesSettings) {
        self.init(show: s.show, guests: TitlesGuests.allCases.firstIndex(of: s.guests) ?? 0, list: s.titles.map { t in
            Item(title: GameTitle(id: t.id, name: t.name, origin: t.source, source: Self.stores[t.source] ?? t.sourceText, isApp: !t.game, cover: t.image, art: nil), initials: t.initials, favourite: t.favourite, shown: t.shown)
        }, notes: s.notes)
    }
}

#if !os(tvOS)
struct RgTitlesRows: View {
    let desk: ComputerDesk
    @Environment(\.rgPhone) private var phone
    let titles: RgTitles
    @State private var filter: String?
    @State private var more: Bool?
    private var all: Bool { more ?? titles.opened }
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    /// Combien avant « Voir les {x} titres ».
    private var few: Int { phone ? 5 : 8 }

    var body: some View {
        let on = titles.show
        var found = desk.row("catalogue", catalogue)
        found.stack = true
        found.off = !on
        var guests = desk.choice("titresinv", titles.guests) { desk.act(.titlesGuests($0)) }
        guests.off = !on
        var lent = desk.row("titrespret", KNButton(rg("button.titrespret.label"), size: .small) { desk.act(.open(.pret)) }, help: rg("setting.titrespret.help", ["a": allowed]))
        lent.off = !on
        return RgList(rows: [desk.toggle("titres", on) { desk.act(.titlesShow($0)) }, found, guests, lent])
            .padding(.top, 1).overlay(alignment: .top) { kn.lineStrong.frame(height: 1) }.padding(.top, 18 * u)
    }

    private var allowed: String {
        let apps = desk.json.list("lend.apps").compactMap { $0.text("name") } + (desk.json.bool("lend.steam") == true && desk.isWindows ? ["Steam"] : [])
        return apps.isEmpty ? rg("value.titresinv.0") : apps.joined(separator: ", ")
    }

    private var sources: [(key: String, name: String)] {
        var out: [(String, String)] = []
        for i in titles.list where !out.contains(where: { $0.0 == i.title.origin }) { out.append((i.title.origin, i.title.isApp ? rg("titles.apps") : i.title.source)) }
        // Les magasins d'abord, dans l'ordre des maquettes ; les apps en dernier.
        let order = ["steam", "epic", "gog", "ubisoft"]
        return out.sorted { (order.firstIndex(of: $0.0) ?? ($0.0 == "app" ? 99 : 50)) < (order.firstIndex(of: $1.0) ?? ($1.0 == "app" ? 99 : 50)) }
    }

    private var catalogue: some View {
        let list = titles.list.filter { filter == nil || $0.title.origin == filter }, shown = all ? list : Array(list.prefix(few))
        return VStack(alignment: .leading, spacing: 0) {
            RgControls(spacing: 6) {
                chip(rg("titles.tous"), titles.list.count, nil)
                ForEach(sources, id: \.key) { s in chip(s.name, titles.list.filter { $0.title.origin == s.key }.count, s.key) }
            }
            .padding(.top, 4 * u).padding(.bottom, 8 * u)
            .accessibilityElement(children: .contain).accessibilityLabel(Text(verbatim: rg("titles.filtre")))
            if phone {
                VStack(spacing: 0) { ForEach(Array(shown.enumerated()), id: \.element.title.id) { i, t in line(t, first: i == 0) } }
            } else { Grid(alignment: .topLeading, horizontalSpacing: 32 * u, verticalSpacing: 0) {
                ForEach(Array(stride(from: 0, to: shown.count, by: 2)), id: \.self) { i in
                    GridRow { line(shown[i], first: i == 0); if i + 1 < shown.count { line(shown[i + 1], first: i == 0) } else { Color.clear.frame(height: 1) } }
                }
            } }
            if list.count > few {
                KNPressable(action: { more = !all }) { _ in KNText(all ? rg("titles.moins") : rg("titles.tout", ["x": "\(list.count)"]), .custom(16, weight: 600), color: kn.accent).frame(minHeight: 44 * u) }
                    .fixedSize().accessibilityLabel(Text(verbatim: all ? rg("titles.moins") : rg("titles.tout", ["x": "\(list.count)"])))
            }
            KNText(rg("titles.compte", ["x": "\(titles.list.filter(\.shown).count)", "y": "\(titles.list.count)"]), .custom(14.5, leading: 1.35), color: kn.muted).padding(.top, 6 * u)
            ForEach(titles.notes, id: \.self) { KNText($0, .custom(14.5, leading: 1.35), color: kn.muted).padding(.top, 4 * u) }
        }
    }

    private func chip(_ name: String, _ n: Int, _ key: String?) -> some View {
        let on = filter == key
        return KNPressable(action: { filter = key; more = false }, radius: 8 * u) { s in
            HStack(spacing: 8 * u) {
                KNText(name, .custom(14.5, weight: 560), color: on ? kn.text : kn.textSecond, maxLines: 1)
                KNText("\(n)", .custom(12.5, leading: 1, mono: true), color: kn.muted, maxLines: 1)
            }
            .fixedSize().padding(.horizontal, 14 * u).frame(minHeight: 44 * u)
            .background { let r = RoundedRectangle(cornerRadius: 8 * u, style: .circular); r.fill(on ? kn.accent.opacity(0.11) : s.hover ? kn.surface : .clear).overlay { r.strokeBorder(on ? kn.accent : kn.line, lineWidth: on ? 1.6 * u : 1) } }
        }
        .accessibilityLabel(Text(verbatim: "\(name), \(n)")).accessibilityAddTraits(on ? .isSelected : [])
    }

    private func line(_ i: RgTitles.Item, first: Bool) -> some View {
        let t = i.title
        return HStack(spacing: 2 * u) {
            Group {
                if t.cover != nil { Cover(title: t, width: 34, radius: t.isApp ? 8 : 5) } else {
                    KNText(i.initials, .custom(13, weight: 640), maxLines: 1).frame(width: 34 * u, height: (t.isApp ? 34 : 51) * u).background(kn.relief, in: RoundedRectangle(cornerRadius: 5 * u, style: .circular))
                }
            }
            .opacity(i.shown ? 1 : 0.45).accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 0) {
                KNText(t.name, .custom(15.5, weight: i.shown ? 620 : 500, leading: 1.25), color: i.shown ? kn.text : kn.muted, maxLines: 1)
                KNText((t.isApp ? rg("titles.app") : t.source) + (i.shown ? "" : " · " + rg("titles.cache")), .custom(14), color: kn.muted, maxLines: 1)
            }
            .padding(.leading, 12 * u).frame(maxWidth: .infinity, alignment: .leading)
            RgIconButton(icon: .etoile, label: rg("titles.fav", ["a": t.name]), color: i.favourite ? kn.accent : nil, filled: i.favourite) { desk.act(.titleFavourite(t.id, !i.favourite)) }
                .accessibilityAddTraits(i.favourite ? .isSelected : [])
            RgIconButton(icon: i.shown ? .oeil : .oeilnon, label: rg("titles.montre", ["a": t.name])) { desk.act(.titleShown(t.id, !i.shown)) }
                .accessibilityAddTraits(i.shown ? .isSelected : [])
        }
        .padding(.top, first ? 1 : 0).frame(minHeight: 61 * u).padding(.bottom, 1)
        .overlay(alignment: .bottom) { kn.line.frame(height: 1) }.overlay(alignment: .top) { if first { kn.line.frame(height: 1) } }
        .accessibilityElement(children: .contain)
    }
}
#endif
