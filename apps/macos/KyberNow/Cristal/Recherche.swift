// ⌘K : un ordinateur, une console, un jeu, un réglage, une action (maquettes : `.sf.pal` de
// `titres.css`). À l'accueil seulement : pendant une session, ⌘K va à l'ordinateur. Tout au
// clavier ; rien ne part sur le réseau, tout ce qui se trouve ici est déjà dans l'app.

import AppKit
import KyberKit
import SwiftUI

private func S(_ key: String, _ v: [String: String] = [:]) -> String { Ecran.link("titles.search.\(key)", v) }

/// La recherche ouverte : ce qui est tapé, ce qui répond, la ligne choisie.
@MainActor
final class SearchDesk: ObservableObject {
    @Published var query = "" { didSet { if query != oldValue { look(typed: true) } } }
    @Published private(set) var sections: [FoundIndex.Section] = []
    @Published private(set) var at = 0
    /// La ligne choisie vient d'une nouvelle recherche : la liste repart du haut.
    private(set) var jumped = true
    /// La souris n'a pas bougé depuis : une ligne arrivée sous elle n'est pas choisie.
    private var mouse = NSEvent.mouseLocation
    private var index = FoundIndex([])
    private let defaults: UserDefaults
    private let pick: (Found) -> Void
    private let gate: ListGate
    private let say: @MainActor (String) -> Void
    private var turn = 0

    init(defaults: UserDefaults, gate: ListGate? = nil, say: @escaping @MainActor (String) -> Void = SessionController.announce, pick: @escaping (Found) -> Void) {
        (self.defaults, self.gate, self.say, self.pick) = (defaults, gate ?? ListGate(), say, pick)
    }

    var flat: [Found] { sections.flatMap(\.items) }
    var chosen: Found? { let l = flat; return l.indices.contains(at) ? l[at] : nil }
    var nothing: Bool { sections.isEmpty }
    private var recents: [String] { defaults.stringArray(forKey: FoundRecents.key) ?? [] }

    /// Ce que l'app connaît, à l'ouverture puis à chaque changement.
    func know(_ all: [Found]) {
        guard all != index.all else { return }
        index = FoundIndex(all)
        look(typed: false)
    }

    /// Une nouvelle recherche repart du haut ; des titres qui arrivent laissent le choix où il est.
    private func look(typed: Bool) {
        let kept = typed ? nil : chosen?.id
        sections = index.sections(query, recents: recents)
        let l = flat
        at = kept.flatMap { k in l.firstIndex { $0.id == k } } ?? 0
        jumped = true
        mouse = NSEvent.mouseLocation
        turn += 1
        gate.show(l.map(\.id))
        if typed, !query.trimmingCharacters(in: .whitespaces).isEmpty { say([count, chosen.map(Self.words)].compactMap { $0 }.joined(separator: ". ")) }
    }

    private var count: String {
        switch flat.count {
        case 0: S("rien", ["q": query.trimmingCharacters(in: .whitespaces)])
        case 1: S("countOne")
        case let n: S("count", ["x": "\(n)"])
        }
    }

    static func words(_ x: Found) -> String { [x.name, x.detail, x.verb].filter { !$0.isEmpty }.joined(separator: ", ") }

    func move(_ by: Int) {
        let n = flat.count
        guard n > 0 else { return }
        choose((at + by + n) % n)
        mouse = NSEvent.mouseLocation
        if let c = chosen { say(Self.words(c)) }
    }

    func hover(_ i: Int) { if NSEvent.mouseLocation != mouse, i != at { choose(i) } }

    private func choose(_ i: Int) { jumped = false; at = i; turn += 1 }

    /// Entrée, juste après avoir tapé : la demi-seconde passée, la même ligne s'ouvre. Juste
    /// après l'ouverture, c'est le deuxième appui sur « Rechercher » : rien.
    func enter() {
        let wait = gate.wait
        guard wait > 0 else { return open(at) }
        guard !query.isEmpty else { return }
        let mine = turn
        DispatchQueue.main.asyncAfter(deadline: .now() + wait) { [weak self] in if let self, turn == mine { open(at) } }
    }

    func open(_ i: Int) {
        let l = flat
        guard l.indices.contains(i) else { return }
        guard l[i].opens else { return say(l[i].detail) }
        gate.run {
            turn += 1
            defaults.set(FoundRecents.adding(l[i].id, to: recents), forKey: FoundRecents.key)
            pick(l[i])
        }
    }

    /// Fermée : une Entrée en attente n'ouvre plus rien.
    func leave() { turn += 1 }
}

struct SearchPanel: View {
    /// Nul pendant qu'elle se referme : elle garde ce qu'elle montre.
    let all: [Found]?
    @ObservedObject var desk: SearchDesk
    let picture: (Found) -> FoundPicture
    let close: () -> Void
    @FocusState private var typing: Bool
    @Namespace private var space
    @Environment(\.accessibilityReduceMotion) private var reduce
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    static let width: CGFloat = 660
    private static let row: CGFloat = 52, head: CGFloat = 39, most: CGFloat = 430

    var body: some View {
        VStack(spacing: 0) {
            field.knItem()
            kn.line.frame(height: 1)
            if desk.nothing { nothing } else { list }
            kn.line.frame(height: 1)
            legend.knItem()
        }
        .frame(width: Self.width * u)
        .clipShape(KNCutShape(radius: KN.Radius.card * u, chamfer: 0))
        .knPanel()
        .onExitCommand(perform: close)
        .onChange(of: all, initial: true) { _, l in if let l { desk.know(l) } }
        .onAppear { typing = true }
        // Ce qui vient de se fermer rend parfois le clavier à l'accueil, un instant après.
        .task {
            for _ in 0..<12 {
                do { try await Task.sleep(for: .milliseconds(50)) } catch { return }
                if !typing { typing = true }
            }
        }
        // Le champ qui reprend le clavier choisit tout son texte : la lettre suivante l'effacerait.
        .onChange(of: typing) { _, on in if on, !desk.query.isEmpty { DispatchQueue.main.async { editor?.moveToEndOfDocument(nil) } } }
        .onDisappear { desk.leave() }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(verbatim: S("nom")))
        .accessibilityAddTraits(.isModal)
    }

    private var field: some View {
        HStack(spacing: 14 * u) {
            KNIcon(.loupe, side: KNIcon.side(for: 19) * u, color: kn.muted)
            TextField("", text: $desk.query)
                .textFieldStyle(.plain).focused($typing).focusEffectDisabled()
                .font(Font(KNStyle.custom(19).scaled(u).font())).foregroundStyle(kn.text)
                .autocorrectionDisabled()
                .background(alignment: .leading) { if desk.query.isEmpty { KNText(S("champ"), .custom(19), color: kn.muted, maxLines: 1).accessibilityHidden(true) } }
                .onKeyPress(keys: [.upArrow, .downArrow], phases: [.down, .repeat]) { k in
                    guard !composing else { return .ignored }
                    desk.move(k.key == .downArrow ? 1 : -1)
                    return .handled
                }
                .onKeyPress(.escape) { guard !composing else { return .ignored }; close(); return .handled }
                // Rien d'autre ne prend le clavier ici : Tab ne part pas vers l'accueil, derrière.
                .onKeyPress(.tab) { .handled }
                .onSubmit { desk.enter(); typing = true }
                .accessibilityLabel(Text(verbatim: S("nom")))
                .accessibilityHint(Text(verbatim: S("champ")))
        }
        .padding(.horizontal, 22 * u)
        .frame(height: 64 * u)
        .contentShape(Rectangle())
        .onTapGesture { typing = true }
    }

    /// Un mot en cours de composition (japonais, accents) : les flèches et Échap sont à lui.
    private var composing: Bool { editor?.hasMarkedText() == true }
    private var editor: NSTextView? { NSApp.keyWindow?.firstResponder as? NSTextView }

    private var high: CGFloat { min(Self.most, 16 + desk.sections.reduce(0) { $0 + Self.head + CGFloat($1.items.count) * Self.row }) }

    private var list: some View {
        let first = desk.sections.reduce(into: [Int]()) { $0.append(($0.last ?? 0) + $1.items.count) }
        return ScrollViewReader { page in
            ScrollView(.vertical) {
                VStack(alignment: .leading, spacing: 0) {
                    Color.clear.frame(height: 6 * u).id("top")
                    ForEach(Array(desk.sections.enumerated()), id: \.element.group) { g, s in
                        KNText(S("groupes.\(s.group.rawValue)"), .custom(14, weight: 600), color: kn.muted, maxLines: 1)
                            .padding(.horizontal, 14 * u).padding(.bottom, 6 * u)
                            .frame(height: Self.head * u, alignment: .bottomLeading)
                            .accessibilityAddTraits(.isHeader)
                            .knItem()
                        ForEach(Array(s.items.enumerated()), id: \.element.id) { i, x in
                            row(x, (g == 0 ? 0 : first[g - 1]) + i).id(x.id).knItem()
                        }
                    }
                    Color.clear.frame(height: 10 * u)
                }
                .padding(.horizontal, 8 * u)
            }
            .scrollBounceBehavior(.basedOnSize)
            .onChange(of: desk.chosen?.id) { _, id in
                if desk.at == 0 { page.scrollTo("top", anchor: .top) } else if let id { page.scrollTo(id) }
            }
            .onChange(of: desk.query) { page.scrollTo("top", anchor: .top) }
        }
        .frame(height: high * u)
        .animation(reduce || desk.jumped ? nil : KN.Motion.markerCurve.animation(KN.Motion.markerDuration), value: desk.at)
    }

    private func row(_ x: Found, _ i: Int) -> some View {
        let on = i == desk.at
        // Le clavier reste au champ : une ligne se choisit aux flèches, jamais par Tab.
        return Button { desk.open(i) } label: { line(x, on) }
            .buttonStyle(Plain()).focusable(false)
            .onContinuousHover { if case .active = $0 { desk.hover(i) } }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(Text(verbatim: [x.name, x.detail].filter { !$0.isEmpty }.joined(separator: ", ")))
            .accessibilityHint(Text(verbatim: x.opens ? x.verb : ""))
            .accessibilityAddTraits((x.opens ? AccessibilityTraits.isButton : []).union(on ? .isSelected : []))
            .accessibilityAction { desk.open(i) }
    }

    /// Sans l'effet d'appui de macOS.
    private struct Plain: ButtonStyle { func makeBody(configuration: Configuration) -> some View { configuration.label } }

    private func line(_ x: Found, _ on: Bool) -> some View {
        HStack(spacing: 14 * u) {
            FoundMark(picture: picture(x)).frame(width: 40 * u)
            VStack(alignment: .leading, spacing: 0) {
                KNText(name(x), .custom(16, weight: 580, leading: 1.3), maxLines: 1, bold: 720, strong: kn.accent)
                if !x.detail.isEmpty { KNText(x.detail, .custom(14, leading: 1.3), color: kn.muted, maxLines: 1) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if on, x.opens {
                HStack(spacing: 10 * u) { KNText(x.verb, .custom(14.5), color: kn.textSecond, maxLines: 1); KNKey("↵") }.fixedSize()
            }
        }
        .padding(.horizontal, 14 * u)
        .frame(height: Self.row * u)
        .background {
            if on {
                let r = RoundedRectangle(cornerRadius: 10 * u, style: .circular)
                r.fill(kn.accent.opacity(0.13)).overlay { r.strokeBorder(kn.accent.opacity(0.46), lineWidth: 1) }.matchedGeometryEffect(id: "repere", in: space)
            }
        }
        .contentShape(Rectangle())
    }

    /// Un nom qui porte déjà une étoile se lit tel quel.
    private func name(_ x: Found) -> String { x.name.contains("*") ? x.name : FoundIndex.cut(x.name, desk.query).map { "\($0.0)*\($0.1)*\($0.2)" } ?? x.name }

    private var nothing: some View {
        VStack(spacing: 4 * u) {
            KNText(S("rien", ["q": desk.query.trimmingCharacters(in: .whitespaces)]), .body(16, weight: 620), align: .center)
            KNText(S("rienT"), .body(), color: kn.muted, align: .center)
        }
        .frame(maxWidth: .infinity)
        .padding(EdgeInsets(top: 46 * u, leading: 20 * u, bottom: 50 * u, trailing: 20 * u))
        .accessibilityElement(children: .combine)
    }

    private var legend: some View {
        HStack(spacing: 22 * u) {
            ForEach(Array([["↑", "↓"], ["↵"], ["Esc"]].enumerated()), id: \.offset) { i, keys in
                HStack(spacing: 7 * u) {
                    HStack(spacing: 4 * u) { ForEach(keys, id: \.self) { KNKey($0) } }
                    KNText(S("touches.\(i)"), .custom(14), color: kn.muted, maxLines: 1)
                }
            }
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 22 * u).padding(.vertical, 11 * u)
        .accessibilityHidden(true)
    }
}

/// L'image d'une réponse.
enum FoundPicture { case block(KN.Tint, alive: Bool), cover(GameTitle), icon(KN.Icon) }

private struct FoundMark: View {
    let picture: FoundPicture
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        switch picture {
        case let .block(tint, alive): CrystalBlockImage(shape: .block, tint: tint.block, alive: alive, side: 36 * u)
        case let .cover(t): Cover(title: t, width: t.isApp ? 34 : 28, radius: t.isApp ? 9 : 4)
        case let .icon(i): KNIcon(i, side: KNIcon.side(for: 17) * u, color: kn.textSecond)
        }
    }
}

// MARK: - Ce que l'app connaît, et ce que fait un choix

extension AppModel {
    /// Tout ce qui peut répondre, dans l'ordre de l'accueil. `current` : l'ordinateur dont on cherche les réglages.
    func searchable(_ current: Host?) -> [Found] {
        let wake = Ecran.link("titles.reveiller"), hosts = store.ordered
        var out: [Found] = hosts.map { h in
            let s = store.status[h.id]
            return Found(group: .ordis, act: .computer(h.id), name: h.name, detail: "\(LinkText.status(s?.online, away: s?.away == true)) · \(homeListName(homeList(h)))",
                         verb: !answers(h) ? S("aller") : s?.online == false ? wake : store.watchOnly(h) ? Share.watchWord(.action) : S("connecter"), words: s?.info?.os ?? h.os ?? "")
        }
        out += playstation.consoles.map { c in Found(group: .ordis, act: .console(c.id), name: c.name, detail: playstation.status(c).text, verb: S("jouer"), words: "playstation console") }
        for h in hosts {
            guard let l = titles.list(h.id) else { continue }
            let lent = store.lends[h.id]?.isLent == true, off = store.status[h.id]?.online == false
            out += l.titles.map { t in
                // Il se voit sans s'ouvrir, avec la raison écrite sous la rangée de l'accueil.
                let why = !l.canLaunch ? Ecran.link("titles.inviteT", ["personne": h.name]) : lent ? "\(h.name) · \(Ecran.link("titles.prete"))" : nil
                return Found(group: .titres, act: .title(h.id, t.id), name: t.name, detail: why ?? (t.isApp ? h.name : "\(h.name) · \(t.source)"), verb: why != nil ? "" : off ? wake : S("lancer"),
                             words: "\(h.name) \(t.source)", opens: why == nil)
            }
        }
        func setting(_ app: Bool, _ section: String, _ title: String, _ about: String, _ row: String) -> Found? {
            guard let name = Ecran.known("settings", "setting.\(row).label") else { return nil }
            return Found(group: .reglages, act: .setting(app: app, section: section, row: row), name: name.replacingOccurrences(of: "{version}", with: "").trimmingCharacters(in: .whitespaces), detail: "\(about) · \(title)", verb: S("regler"),
                         words: "\(Ecran.known("settings", "searchWords.\(row)") ?? "") \(title)")
        }
        if let h = current {
            out += (RgSection.device + RgSection.computer).flatMap { s in s.lines.filter { Self.hasSetting($0, h) }.compactMap { setting(false, s.rawValue, rg("section.\(s.rawValue).title"), h.name, $0) } }
        }
        var desk = AppDesk()
        desk.updates = !AppSpace.isTrial
        desk.hdr = HomeScreen.screenHDR ? "" : nil
        for s in RgAppSection.allCases { out += s.lines.filter(desk.shows).compactMap { setting(true, s.rawValue, desk.t("section.\(s.rawValue).title"), S("app"), $0) } }
        for a in Found.Action.allCases where a != .ecran || Available.extraDisplay && !near.computers.isEmpty {
            out.append(Found(group: .actions, act: .action(a), name: Ecran.link(a.title), verb: S("aller"), words: S("mots.\(a.rawValue)")))
        }
        return out
    }

    /// Les réglages que cet ordinateur n'a pas, pour ce qu'on en sait sans ouvrir sa page (`ComputerDesk.shows`).
    private static func hasSetting(_ row: String, _ h: Host) -> Bool {
        switch row {
        case "clavauto": false
        case "cmd": !h.isMac
        case "gamma", "steam": !h.isMac && (h.os ?? "Windows").contains("Windows")
        case "agrandir", "nettete": Available.sharpUpscale
        case "directe": Available.directPath
        default: true
        }
    }

    /// Un choix s'y connecte ou le réveille. Prêté, ou avec un problème à régler : on le montre,
    /// et ses propres boutons disent quoi faire.
    func answers(_ h: Host) -> Bool {
        sessions.session(for: h.id) != nil || store.lends[h.id]?.isLent != true && store.status[h.id]?.problem == nil && !store.waking.contains(h.id) && store.stationTasks[h.id]?.working != true
    }

    func searchPicture(_ x: Found) -> FoundPicture {
        switch x.act {
        case let .computer(id): .block(store.host(id)?.crystal ?? .spectre, alive: store.status[id]?.online != false)
        case .console: .icon(.pad)
        case let .title(id, t): titles.list(id)?.titles.first { $0.id == t }.map { .cover($0) } ?? .icon(.apps)
        case .setting: .icon(.reglages)
        case let .action(a): .icon(a.icon)
        }
    }

    /// Ce que fait un choix. `account` ouvre le menu du compte, à l'accueil.
    func choose(_ x: Found, account: () -> Void) {
        func show(_ id: UUID) { lendBack = nil; selectedID = id; homePage = .home }
        switch x.act {
        case let .computer(id):
            guard let h = store.host(id) else { return }
            show(id)
            guard answers(h) else { return }
            if store.status[id]?.online != false { connect(h) } else if store.canWake(h) { store.wake(h) } else { Task { await store.retry(h) } }
        case let .console(id):
            guard let c = playstation.console(id) else { return }
            show(id)
            let main = ConsoleFacts(c, store: playstation, app: self, hdrScreen: false).main
            #if DEBUG
            if let trialOpens { return trialOpens("console \(c.name) : \(main.id)") }
            #endif
            if main.enabled { main.run() }
        case let .title(id, t):
            guard let h = store.host(id), let title = titles.list(id)?.titles.first(where: { $0.id == t }) else { return }
            show(id)
            open(title, on: h)
        case let .setting(true, _, row): openAppSettings(row: row)
        case let .setting(false, section, row):
            let hosts = store.ordered
            if let h = hosts.first(where: { $0.id == selectedID }) ?? hosts.first { openSettings(h, section: RgSection(rawValue: section), row: row) }
        case .action(.installer): add()
        case .action(.rejoindre): join()
        case .action(.ecran): homePage = .home; near.offering = true
        case .action(.reglagesapp): openAppSettings()
        case .action(.compte): if accounts.accounts.isEmpty { journey.signIn() } else { homePage = .home; account() }
        }
    }
}

private extension Found.Action {
    var title: String { switch self { case .installer: "home.add"; case .rejoindre: "home.join"; case .ecran: "titles.useAsDisplay.menu"; case .reglagesapp: "home.settings"; case .compte: "home.accountMenu.switch" } }
    var icon: KN.Icon { switch self { case .installer: .plus; case .rejoindre: .code; case .ecran: .ecranplus; case .reglagesapp: .reglages; case .compte: .accounts } }
}
