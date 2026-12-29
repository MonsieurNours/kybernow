// « Tout voir » : tous les jeux et toutes les apps d'un ordinateur, avec une
// recherche et un filtre par origine. Naît du bouton de la rangée (maquettes :
// `.sf.tout` de `titres.css`). L'étoile met en favori ; un invité n'a ni l'une
// ni l'autre.

import SwiftUI

struct AllTitles: View {
    /// Le nom de l'ordinateur.
    let name: String
    let list: TitleList
    @Binding var search: TitleSearch
    let open: (GameTitle) -> Void
    let star: (GameTitle) -> Void
    let close: () -> Void
    @FocusState private var here: String?
    @Environment(\.knFrozen) private var frozen
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    static let size = CGSize(width: 1200, height: 716)
    private static let across = 8, gap: CGFloat = 18
    private static var side: CGFloat { (size.width - 56 - gap * CGFloat(across - 1)) / CGFloat(across) }

    var body: some View {
        let found = search.found(list)
        VStack(alignment: .leading, spacing: 0) {
            header(found.count).padding(.horizontal, 28 * u)
            if list.sources.count > 1 {
                KNChoice(label: Ecran.link("titles.source"), options: [.init(id: "", title: Ecran.link("titles.sources.tout"))] + list.sources.map { .init(id: $0.key, title: $0.text) }, selection: search.source) { search.source = $0 }
                    .fixedSize()
                    .padding(.top, 18 * u).padding(.horizontal, 28 * u)
                    .knItem()
            }
            ScrollViewReader { page in
                ScrollView(.vertical) {
                    if found.isEmpty { nothing } else { grid(found, page) }
                    if let note = list.note, search == TitleSearch() {
                        KNText(note, .body(), color: kn.muted).frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, 28 * u).padding(.bottom, 28 * u)
                    }
                }
                .scrollBounceBehavior(.basedOnSize)
            }
            .padding(.top, 18 * u)
        }
        .padding(.top, 24 * u)
        .frame(width: Self.size.width * u, height: Self.size.height * u, alignment: .top)
        .clipShape(KNCutShape(radius: KN.Radius.card * u, chamfer: 0))
        .knPanel()
        .onExitCommand(perform: close)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(verbatim: Ecran.link("titles.tout")))
        .accessibilityAddTraits(.isModal)
    }

    private func header(_ n: Int) -> some View {
        HStack(spacing: 18 * u) {
            VStack(alignment: .leading, spacing: 3 * u) {
                KNText(list.heading, .custom(28, weight: 640, width: 125, leading: 1.06, tracking: -0.02), maxLines: 1).accessibilityAddTraits(.isHeader)
                KNText("\(name) · \(n == 1 ? Ecran.link("titles.countOne") : Ecran.link("titles.count", ["x": n.formatted()]))", .body(), color: kn.muted, maxLines: 1)
            }
            .knItem()
            Spacer(minLength: 0)
            KNField(prompt: Ecran.link("titles.chercher"), text: $search.words, icon: .loupe, marked: frozen != nil, height: 46, starts: true).frame(width: 330 * u).knItem()
            KNPressable(action: close, radius: 9 * u) { s in
                KNIcon(.non, side: KNIcon.side(for: 16) * u, color: kn.textSecond)
                    .frame(width: 44 * u, height: 44 * u)
                    .background { RoundedRectangle(cornerRadius: 9 * u, style: .circular).fill(s.hover ? kn.text.opacity(KN.Mix.hover) : .clear) }
            }
            .accessibilityLabel(Text(verbatim: Ecran.link("start.common.close")))
            .knItem()
        }
    }

    private func grid(_ found: [GameTitle], _ page: ScrollViewProxy) -> some View {
        LazyVGrid(columns: Array(repeating: GridItem(.fixed(Self.side * u), spacing: Self.gap * u, alignment: .bottom), count: Self.across), alignment: .leading, spacing: Self.gap * u) {
            ForEach(found) { t in
                item(t).focused($here, equals: t.id).id(t.id)
            }
        }
        .padding(.top, 6 * u).padding(.bottom, 28 * u).padding(.horizontal, 28 * u)
        // Les flèches vont d'une jaquette à l'autre.
        .onMoveCommand { d in
            guard let i = found.firstIndex(where: { $0.id == here }) else { return }
            let j = i + [.left: -1, .right: 1, .up: -Self.across, .down: Self.across][d, default: 0]
            guard found.indices.contains(j) else { return }
            here = found[j].id
            page.scrollTo(found[j].id)
        }
    }

    private func item(_ t: GameTitle) -> some View {
        let favorite = list.favorites.contains(t.id)
        return KNPressable(action: { open(t) }, radius: 11 * u, focusGap: 4) { s in
            VStack(alignment: .leading, spacing: 0) {
                let radius = t.isApp ? 0.22 * Self.side : 9
                Cover(title: t, width: Self.side, radius: radius, hover: s.hover)
                    .knShadow(RoundedRectangle(cornerRadius: radius * u, style: .circular), KN.color(0x05070A, s.hover ? 0.42 : 0.32), blur: (s.hover ? 28 : 22) * u, y: (s.hover ? 14 : 8) * u)
                    .offset(y: s.hover ? -4 * u : 0)
                KNText(t.name, .custom(14.5, weight: 600, leading: 1.2), maxLines: 1).padding(.top, 9 * u).padding(.leading, 2 * u)
                KNText(t.source, .body(14), color: kn.muted, maxLines: 1).padding(.top, 1 * u).padding(.leading, 2 * u).padding(.trailing, 22 * u)
            }
            .frame(width: Self.side * u, alignment: .leading)
        }
        .modifier(Seen(only: !list.canLaunch))
        .accessibilityLabel(Text(verbatim: "\(t.name), \(t.source)"))
        .overlay(alignment: .bottomTrailing) {
            if list.canStar {
                KNPressable(action: { star(t) }, radius: 9 * u, focusGap: -8) { s in
                    KNIcon(.etoile, side: KNIcon.side(for: 15) * u, color: favorite ? kn.accent : s.hover ? kn.text : kn.muted, filled: favorite)
                        .frame(width: 44 * u, height: 44 * u)
                }
                .offset(x: 14 * u, y: 13 * u)
                .accessibilityLabel(Text(verbatim: Ecran.link(favorite ? "titles.retirer" : "titles.mettre", ["t": t.name])))
                .accessibilityAddTraits(favorite ? .isSelected : [])
            }
        }
    }

    private var nothing: some View {
        VStack(spacing: 16 * u) {
            KNText(Ecran.link("titles.aucun", ["q": search.words.trimmingCharacters(in: .whitespaces)]), .body(16, weight: 620))
            KNButton(Ecran.link("titles.effacer")) { search = TitleSearch() }.fixedSize()
        }
        .frame(maxWidth: .infinity)
        .padding(.top, 76 * u).padding(.bottom, 70 * u)
    }
}
