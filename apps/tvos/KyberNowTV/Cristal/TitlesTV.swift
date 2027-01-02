// Les jeux et les apps de l'ordinateur choisi, à la télé : la rangée, qui
// avance pour garder entier celui qui a le focus, et « Tout voir ». OK ouvre ;
// OK maintenu met en favori. Un invité voit les titres, il ne les ouvre pas
// (docs/link-ui.md, « Jeux et apps à l'accueil »).

import KyberKit
import SwiftUI

struct TVTitleRow: View {
    let host: Host
    let shelf: TitleStore.Shelf
    @ObservedObject var titles: TitleStore
    let off: Bool
    let layout: TVLayout
    let app: AppModel
    let state: TVHomeState
    /// Où l'on remonte quand rien n'est juste au-dessus.
    let up: String
    let focus: FocusState<String?>.Binding
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    /// Prêté à quelqu'un : les titres se voient, sans s'ouvrir.
    private var lent: Bool { app.store.lends[host.id]?.isLent == true }
    private var opens: Bool { titles.opens(host.id) && !lent }

    var body: some View {
        switch shelf {
        case .reading: reading
        case .titles:
            let all = titles.ordered(host.id)
            if all.isEmpty { empty } else { row(all) }
        }
    }

    private func head(_ name: String) -> some View {
        KNText(name, .custom(32, weight: 620, width: 112, leading: 1.06, tracking: -0.018), maxLines: 1).fixedSize().accessibilityAddTraits(.isHeader)
    }

    private func row(_ all: [GameTitle]) -> some View {
        let shown = Array(all.prefix(9))
        return VStack(alignment: .leading, spacing: 20 * u) {
            HStack(alignment: .firstTextBaseline, spacing: 26 * u) {
                head(Ecran.link(all.allSatisfy(\.isApp) ? "titles.apps" : "titles.mixte"))
                TVTitleNote(all: shown, state: state, rest: note)
            }
            .frame(height: 44 * u, alignment: .top)
            .padding(.leading, 110 * u)
            HStack(spacing: 26 * u) {
                ForEach(Array(shown.enumerated()), id: \.element.id) { i, t in
                    TVTitle(title: t, large: i == 0, resumes: opens && titles.resumes(host.id), favorite: titles.isFavorite(t, of: host.id), off: off || lent, focus: focus,
                            // Prêté, l'étoile reste là sans rien faire : sans elle, la jaquette changerait et perdrait le focus.
                            star: titles.opens(host.id) ? { if opens { titles.toggleFavorite(t, of: host.id) } } : nil) { if opens { titles.choose(t, host.id) } }
                }
                if !lent {
                    TVPress(id: "tout", focus: focus, action: { app.allTitles = host.id }) { on in
                        let r = RoundedRectangle(cornerRadius: 14 * u, style: .circular)
                        VStack(spacing: 14 * u) {
                            KNIcon(.apps, side: KNIcon.side(for: 26) * u, color: on ? KN.color(0x05070A) : kn.text)
                            KNText(Ecran.link("titles.tout"), .custom(26, weight: 600), color: on ? KN.color(0x05070A) : kn.text, maxLines: 1).environment(\.knTextShadowOff, on)
                        }
                        .frame(width: 192 * u, height: 288 * u)
                        .background { on ? r.fill(KN.color(0xE3EDF0)) : r.fill(kn.background.opacity(0.52)) }
                        .overlay { if !on { r.strokeBorder(kn.lineStrong, lineWidth: 2 * u) } }
                        .scaleEffect(on ? 1.075 : 1)
                        .animation(KN.Motion.tvFocus, value: on)
                    }
                    .accessibilityLabel(Text(verbatim: Ecran.link("titles.tout")))
                }
            }
            .frame(height: 288 * u)
            .padding(.horizontal, 110 * u)
            .fixedSize(horizontal: true, vertical: false)
            .modifier(TVRowShift(state: state, ids: shown.map { "ti-\($0.id)" } + (lent ? [] : ["tout"]), layout: layout))
            .frame(width: 1920, alignment: .leading)
            .focusSection()
            // Texte très agrandi : ce qui est au-dessus est sorti de l'écran, on y remonte quand même.
            .onMoveCommand { way in
                guard way == .up, let id = state.kept else { return }
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.12) { if focus.wrappedValue == id { focus.wrappedValue = up } }
            }
            .modifier(TVRowMemory(state: state, focus: focus, first: "ti-\(shown[0].id)"))
        }
        .accessibilityElement(children: .contain)
    }

    /// Ce que l'on sait de la rangée entière, quand aucun titre n'a le focus.
    private var note: String {
        if !titles.opens(host.id) { return Ecran.link("titles.inviteT", ["personne": host.name]) }
        if lent { return Ecran.link("titles.prete") }
        guard off, !app.store.unanswered.contains(host.id) else { return "" }
        if let p = titles.planned, p.host == host.id { return Ecran.link("titles.prevu", ["t": p.title.name, "n": host.name]) }
        return Ecran.link("titles.eteint")
    }

    private var reading: some View {
        VStack(alignment: .leading, spacing: 20 * u) {
            HStack(alignment: .firstTextBaseline, spacing: 26 * u) {
                head(Ecran.link("titles.mixte"))
                KNText(Ecran.link("titles.lecture", ["n": host.name]), .custom(27, weight: 450, leading: 1.06), color: kn.muted, maxLines: 1)
            }
            .frame(height: 44 * u, alignment: .top)
            HStack(spacing: 26 * u) {
                ForEach(0..<7, id: \.self) { i in
                    let r = RoundedRectangle(cornerRadius: 14 * u, style: .circular)
                    r.fill(kn.text.opacity(0.09)).overlay { r.strokeBorder(kn.line, lineWidth: 1) }
                        .frame(width: (i == 0 ? 512 : 192) * u, height: 288 * u)
                        .modifier(Waiting(delay: i % 3 == 2 ? 0.36 : i % 2 == 1 ? 0.18 : 0))
                }
            }
            .fixedSize()
            .accessibilityHidden(true)
        }
        .padding(.leading, 110 * u)
        .frame(width: 1920, alignment: .leading)
    }

    private var empty: some View {
        VStack(alignment: .leading, spacing: 0) {
            head(Ecran.link("titles.vide.0")).frame(height: 44 * u, alignment: .top)
            KNText(Ecran.link("titles.vide.1", ["n": host.name]), .body(28), color: kn.muted).padding(.top, 14 * u).padding(.bottom, 26 * u)
            TVItem(title: Ecran.link("titles.vide.2"), id: "apps", focus: focus) { app.openSettings(host) }
        }
        .padding(.leading, 110 * u)
        .focusSection()
    }
}

/// « Valrouge · Steam · Hier, 1 h 20 » pour celui qui a le focus.
private struct TVTitleNote: View {
    let all: [GameTitle]
    let state: TVHomeState
    let rest: String
    @Environment(\.kn) private var kn
    var body: some View {
        let on = all.first { "ti-\($0.id)" == state.title }
        let said = rest.isEmpty ? on.map { [$0.name, $0.source, $0.lastPlayed ?? Ecran.link("titles.jamais")].joined(separator: " · ") } ?? "" : rest
        KNText(said, .custom(27, weight: 450, leading: 1.06), color: kn.muted, maxLines: 1)
    }
}

/// La rangée avance : l'élément qui a le focus reste entier, avec un peu de ce qui suit.
private struct TVRowShift: ViewModifier {
    let state: TVHomeState
    let ids: [String]
    let layout: TVLayout
    @Environment(\.tvFocus) private var tv
    func body(content: Content) -> some View {
        content
            .offset(x: -state.shift * layout.unit)
            .animation(KN.Motion.tvFocus, value: state.shift)
            .onChange(of: state.title ?? (state.level == 1 ? state.kept : nil), initial: true) { _, id in
                guard let id, let i = ids.firstIndex(of: id) else { return }
                let w = layout.width, wide: CGFloat = i == 0 ? 512 : 192, x: CGFloat = i == 0 ? 110 : 648 + 218 * CGFloat(i - 1), a = state.shift
                var n = a
                if x - a < 40 { n = max(0, x - 120) } else if x + wide - a > w - 110 { n = x + wide - w + 230 }
                let whole = 220 + 512 + 218 * CGFloat(ids.count - 1)
                n = i == 0 ? 0 : min(n, max(0, whole - w + 110))
                if n != state.shift { state.shift = n }
            }
    }
}

/// Changer de rangée ramène à l'élément que l'on y avait laissé.
private struct TVRowMemory: ViewModifier {
    let state: TVHomeState
    let focus: FocusState<String?>.Binding
    let first: String
    func body(content: Content) -> some View { content.defaultFocus(focus, state.kept ?? first, priority: .userInitiated) }
}

/// Un titre : une jaquette ; le premier, en large, se reprend.
struct TVTitle: View {
    let title: GameTitle
    var large = false
    var resumes = true
    let favorite: Bool
    let off: Bool
    var width: CGFloat = 192
    /// Dans « Tout voir » : son nom dessous.
    var named = false
    let focus: FocusState<String?>.Binding
    /// nil : un invité ne met rien en favori.
    var star: (() -> Void)?
    let open: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    init(title: GameTitle, large: Bool = false, resumes: Bool = true, favorite: Bool, off: Bool, width: CGFloat = 192, named: Bool = false,
         focus: FocusState<String?>.Binding, star: (() -> Void)?, open: @escaping () -> Void) {
        (self.title, self.large, self.resumes, self.favorite, self.off) = (title, large, resumes, favorite, off)
        (self.width, self.named, self.focus, self.star, self.open) = (width, named, focus, star, open)
    }

    var body: some View {
        TVPress(id: "ti-\(title.id)", focus: focus, hold: star, action: open) { on in
            VStack(alignment: .leading, spacing: 16 * u) {
                Group { if large { resume(on) } else { cover(on) } }
                    .overlay(alignment: title.id == "potager" || title.id == "cita" ? .bottomTrailing : .topTrailing) { if favorite, !large { badge } }
                if named { KNText(title.name, .custom(24, weight: 550), maxLines: 1).frame(width: width * u, alignment: .leading) }
            }
            .scaleEffect(on ? (large ? 1.05 : 1.075) : 1)
            .animation(KN.Motion.tvFocus, value: on)
        }
        .accessibilityLabel(Text(verbatim: [large && resumes ? Ecran.link("titles.reprendre") : nil, title.name, favorite ? Ecran.link("titles.favori") : nil].compactMap { $0 }.joined(separator: ", ")))
        .modifier(TVFront(id: "ti-\(title.id)"))
        .modifier(TVStarAction(name: Ecran.link(favorite ? "titles.retirer" : "titles.mettre", ["t": title.name]), star: star))
    }

    private var radius: CGFloat { title.isApp && !large ? 0.22 * width : 14 }

    private func cover(_ on: Bool) -> some View {
        Cover(title: title, width: width, radius: radius, off: off && !on)
            .modifier(TVHalo(on: on, radius: radius * u))
    }

    private var badge: some View {
        KNIcon(.etoile, side: KNIcon.side(for: 20) * u, color: .white, filled: true)
            .frame(width: 38 * u, height: 38 * u)
            .background { RoundedRectangle(cornerRadius: 9 * u, style: .circular).fill(KN.color(0x05070A, 0.66)) }
            .padding(10 * u)
    }

    private func resume(_ on: Bool) -> some View {
        let r = RoundedRectangle(cornerRadius: 14 * u, style: .circular)
        return ZStack(alignment: .bottomLeading) {
            RemotePicture(url: title.art ?? (title.isApp ? nil : title.cover), dim: off ? (0.75, 0.62) : nil).frame(width: 512 * u, height: 288 * u)
            LinearGradient(stops: [.init(color: KN.color(0x05070A, 0), location: 0.34), .init(color: KN.color(0x05070A, 0.86), location: 1)], startPoint: .top, endPoint: .bottom)
            Cover(title: title, width: 82, radius: title.isApp ? 18 : 8, off: off)
                .overlay { RoundedRectangle(cornerRadius: (title.isApp ? 18 : 8) * u + 0.5, style: .circular).inset(by: -0.5).stroke(.white.opacity(0.2), lineWidth: 1) }
                .padding(.leading, 24 * u).padding(.bottom, 24 * u)
            VStack(alignment: .leading, spacing: 0) {
                if resumes { KNText(Ecran.link("titles.reprendre"), .custom(24, weight: 450, leading: 1.35), color: KN.color(0xDCE5E9), maxLines: 1) }
                KNText(title.name, .custom(34, weight: 660, width: 112, leading: 1.15, tracking: -0.015), color: .white, maxLines: 1)
                KNText(title.lastPlayed ?? title.source, .custom(24, weight: 450, leading: 1.35), color: KN.color(0xDCE5E9), maxLines: 1)
            }
            .frame(maxWidth: 364 * u, alignment: .leading)
            .shadow(color: KN.color(0x05070A, 0.6), radius: 4 * u, y: u)
            .environment(\.knTextShadowOff, true)
            .padding(.leading, 128 * u).padding(.bottom, 22 * u)
        }
        .frame(width: 512 * u, height: 288 * u)
        .clipShape(r)
        .modifier(TVHalo(on: on, radius: 14 * u, shadow: false))
    }
}

/// Le contour du titre qui a le focus : un trait sombre, un trait clair, son ombre.
private struct TVHalo: ViewModifier {
    let on: Bool
    let radius: CGFloat
    var shadow = true
    @Environment(\.knUnit) private var u
    func body(content: Content) -> some View {
        let r = RoundedRectangle(cornerRadius: radius, style: .circular)
        content
            .background {
                if on {
                    ZStack {
                        // L'ombre est celle de la jaquette, pas de son contour.
                        r.fill(.black).shadow(color: KN.color(0x05070A, 0.6), radius: 25 * u, y: 22 * u)
                        r.inset(by: -10 * u).fill(KN.color(0xE3EDF0))
                        r.inset(by: -5 * u).fill(KN.color(0x05070A))
                    }
                } else if shadow {
                    r.fill(.black).shadow(color: KN.color(0x05070A, 0.32), radius: 11 * u, y: 8 * u)
                }
            }
    }
}

private struct TVStarAction: ViewModifier {
    let name: String
    let star: (() -> Void)?
    func body(content: Content) -> some View {
        if let star { content.accessibilityAction(named: Text(verbatim: name), star) } else { content }
    }
}

// MARK: - Tout voir

struct TVAllTitles: View {
    let host: Host
    @ObservedObject var titles: TitleStore
    let app: AppModel
    let layout: TVLayout
    @State private var source = ""
    @State private var query = ""
    @State private var tv = TVFocus()
    @State private var position = ScrollPosition()
    @FocusState private var focus: String?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private var all: [GameTitle] { titles.ordered(host.id) }
    private var sources: [(id: String, name: String)] {
        var out: [(String, String)] = []
        for t in all where !out.contains(where: { $0.0 == t.origin }) { out.append((t.origin, t.source)) }
        // Les magasins toujours dans le même ordre ; les apps à la fin.
        let order = ["steam", "epic", "gog", "ubisoft", "app"]
        return out.sorted { (order.firstIndex(of: $0.0) ?? 4) < (order.firstIndex(of: $1.0) ?? 4) }
    }
    private var found: [GameTitle] {
        func flat(_ s: String) -> String { s.folding(options: [.caseInsensitive, .diacriticInsensitive], locale: .current) }
        let q = flat(query.trimmingCharacters(in: .whitespaces))
        return all.filter { (source.isEmpty || $0.origin == source) && (q.isEmpty || flat("\($0.name) \($0.source)").contains(q)) }
    }

    var body: some View {
        let shown = found
        ZStack(alignment: .topLeading) {
            KN.color(0x05070A, 0.62).ignoresSafeArea()
            VStack(alignment: .leading, spacing: 0) {
                HStack {
                    VStack(alignment: .leading, spacing: 0) {
                        KNText(Ecran.link(all.allSatisfy(\.isApp) ? "titles.apps" : "titles.mixte"), .title(50, leading: 1.06), maxLines: 1).accessibilityAddTraits(.isHeader)
                        KNText("\(host.name) · \(Ecran.link(shown.count == 1 ? "titles.countOne" : "titles.count", ["x": "\(shown.count)"]))", .body(28), color: kn.muted, maxLines: 1).padding(.top, 3 * u)
                    }
                    Spacer(minLength: 40 * u)
                    search
                }
                .focusSection()
                if sources.count > 1 {
                    HStack(spacing: 6 * u) {
                        TVItem(title: Ecran.link("titles.sources.tout"), id: "src-", focus: $focus, look: .choice(on: source.isEmpty), accented: true) { source = "" }
                        ForEach(sources, id: \.id) { s in
                            TVItem(title: s.name, id: "src-\(s.id)", focus: $focus, look: .choice(on: source == s.id), accented: true) { source = s.id }
                        }
                    }
                    .padding(.top, 22 * u)
                    .focusSection()
                }
                if shown.isEmpty { none } else { grid(shown) }
            }
            .padding(.horizontal, 56 * u).padding(.top, 44 * u)
            .frame(width: 1920 - 140 * u, height: 1080 - 98 * u, alignment: .topLeading)
            .background { RoundedRectangle(cornerRadius: 28 * u, style: .circular).fill(kn.surface).overlay { RoundedRectangle(cornerRadius: 28 * u, style: .circular).strokeBorder(kn.line, lineWidth: 1) } }
            .overlay(alignment: .bottomTrailing) {
                TVLegend(entries: [TVLegend.back] + (titles.opens(host.id) ? [TVLegend.hold] : [])).padding(.trailing, 86 * u).padding(.bottom, 30 * u)
            }
            .padding(.leading, 70 * u).padding(.top, 54 * u)
        }
        .frame(width: 1920, height: 1080, alignment: .topLeading)
        .ignoresSafeArea()
        .environment(\.tvFocus, tv)
        .defaultFocus($focus, "ti-\(all.first?.id ?? "")")
        .tvKeepsFocus($focus, shown.first.map { "ti-\($0.id)" } ?? "efface", takes: false)
        .onExitCommand { app.allTitles = nil }
        // Le second appui d'un double appui sur « Tout voir » n'ouvre pas un titre.
        .onAppear { tv.settles() }
        #if DEBUG
        .onAppear {
            guard TVVitrine.on else { return }
            (source, query) = (TVVitrineState.source, TVVitrineState.query)
            tv.shown = app.vitrineWindowFocus ?? "ti-\(all.first?.id ?? "")"
        }
        // La grille n'a sa hauteur qu'une fois posée.
        .task {
            guard TVVitrine.on, TVVitrineState.list > 0 else { return }
            try? await Task.sleep(for: .milliseconds(250))
            position.scrollTo(y: TVVitrineState.list)
        }
        #endif
    }

    private var search: some View {
        TVField(prompt: Ecran.link("titles.chercher"), text: $query, id: "q", focus: $focus, icon: .loupe, width: 520, height: 76, size: 27)
    }

    private var none: some View {
        VStack(spacing: 16 * u) {
            KNText(Ecran.link("titles.aucun", ["q": query.trimmingCharacters(in: .whitespaces)]), .custom(28, weight: 620), align: .center)
            TVItem(title: Ecran.link("titles.effacer"), id: "efface", focus: $focus) { (query, source) = ("", "") }
        }
        .frame(maxWidth: .infinity)
        .padding(.top, 104 * u)
        .focusSection()
    }

    private func grid(_ shown: [GameTitle]) -> some View {
        // Huit colonnes, 28 points entre elles.
        let side = (layout.width - 140 - 112 - 7 * 28) / 8
        return ScrollView(.vertical) {
            LazyVGrid(columns: Array(repeating: GridItem(.fixed(side * u), spacing: 28 * u, alignment: .topLeading), count: 8), alignment: .leading, spacing: 26 * u) {
                ForEach(shown) { t in
                    TVTitle(title: t, favorite: titles.isFavorite(t, of: host.id), off: false, width: side, named: true, focus: $focus,
                            star: titles.opens(host.id) ? { titles.toggleFavorite(t, of: host.id) } : nil) { titles.choose(t, host.id) }
                }
            }
            .padding(.horizontal, 56 * u).padding(.vertical, 24 * u)
            if let note = titles.note(host.id) { KNText(note, .body(24), color: kn.muted).padding(.horizontal, 56 * u) }
        }
        .scrollIndicators(.hidden)
        // Une dernière ligne plus courte : bas mène à son dernier titre, même sans rien juste dessous.
        .onMoveCommand { way in
            guard way == .down, let i = shown.firstIndex(where: { "ti-\($0.id)" == focus }), i / 8 < (shown.count - 1) / 8 else { return }
            let from = focus
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.12) { if focus == from { focus = "ti-\(shown[min(shown.count - 1, i + 8)].id)" } }
        }
        .scrollPosition($position)
        .padding(.horizontal, -56 * u).padding(.top, 10 * u).padding(.bottom, 78 * u)
        .focusSection()
    }
}

/// Un champ de la télé : OK ouvre le clavier du système.
struct TVField: View {
    let prompt: String
    @Binding var text: String
    let id: String
    let focus: FocusState<String?>.Binding
    var icon: KN.Icon?
    var width: CGFloat = 720
    var height: CGFloat = 92
    var size: CGFloat = 31
    /// Son fond ; posé sur l'image, il la laisse passer un peu.
    var ground: Color?
    var mono = false
    var secure = false
    var bad = false
    /// Dans une fenêtre : sa marge, et sa largeur dessinée quand un bouton tient dedans, à droite.
    var side: CGFloat = 30
    var shell: CGFloat?
    var submit: () -> Void = {}
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.tvFocus) private var page
    @FocusState private var mine: Bool

    var body: some View {
        let r = RoundedRectangle(cornerRadius: 14 * u, style: .circular), on = page.shown.map { $0 == id } ?? mine
        ZStack(alignment: .leading) {
            // Le champ du système a son propre dessin clair : il est là pour le focus et le clavier, invisible.
            Group { if secure { SecureField(prompt, text: $text) } else { TextField(prompt, text: $text) } }
                .focused($mine)
                .focused(focus, equals: id)
                .onSubmit(submit)
                .colorMultiply(.black)
                .opacity(0.011)
            HStack(spacing: 0) {
                if let icon { KNIcon(icon, side: KNIcon.side(for: size) * u, color: kn.muted).frame(width: 48 * u, alignment: .leading).padding(.leading, 24 * u) }
                KNText(text.isEmpty ? prompt : secure ? String(repeating: "•", count: text.count) : text, .custom(size, tracking: mono ? -0.03 : 0, mono: mono), color: text.isEmpty ? kn.muted : kn.text, maxLines: 1)
                    .padding(.leading, icon == nil ? side * u : 0)
            }
            .allowsHitTesting(false)
            .accessibilityHidden(true)
        }
        .frame(width: width * u, height: height * u, alignment: .leading)
        .background(alignment: .leading) { r.fill(ground ?? kn.band).overlay { r.strokeBorder(bad ? kn.bad : kn.lineStrong, lineWidth: bad ? 2 : 1) }.frame(width: (shell ?? width) * u) }
        .overlay(alignment: .leading) { if on { RoundedRectangle(cornerRadius: 22 * u, style: .circular).strokeBorder(KN.color(0xE3EDF0), lineWidth: 4 * u).padding(-8 * u).frame(width: (shell ?? width) * u) } }
        .clipShape(TVFieldClip(width: (shell ?? width) * u, more: 10 * u))
        .onChange(of: mine) { _, on in page.moved(id, on) }
    }
}

/// Le champ, son anneau de foyer compris.
private struct TVFieldClip: Shape {
    let width: CGFloat
    let more: CGFloat
    func path(in r: CGRect) -> Path { Path(CGRect(x: r.minX - more, y: r.minY - more, width: width + 2 * more, height: r.height + 2 * more)) }
}
