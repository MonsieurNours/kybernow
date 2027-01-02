// « Ajouter un écran » et « Continuer sur… », dans le panneau de l'ordinateur
// d'une session : à quel appareil le demander, puis où en est la demande
// (docs/ecran-en-plus.md, docs/envoyer.md).

import KyberKit
import SwiftUI

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.session(key, values) }

struct AddDisplayFacts {
    struct Device: Identifiable { let id: String; let name: String; let icon: KN.Icon; var busy = false }
    var computer: String
    var devices: [Device]
    /// La session y passe ; sinon, il devient un écran.
    var continues = false
    var place = NearPlace.right
    /// La demande en attente.
    var waiting: Device?
    /// Pourquoi la dernière n'a pas abouti.
    var problem: String?

    /// L'icône d'un appareil, d'après ce qu'il dit être.
    static func icon(_ kind: String) -> KN.Icon {
        switch kind { case "tablet": .tablet; case "phone": .phone; case "tv": .tv; default: .laptop }
    }
}

enum AddDisplayAction { case ask(String), place(NearPlace), cancel, back }

// Celui de l'Apple TV, lu de loin, est dans Cristal/EcranEnPlusTV.swift.
#if !os(tvOS)
struct AddDisplayPanel: View {
    let facts: AddDisplayFacts
    var maxHeight: CGFloat = 722
    let close: () -> Void
    let act: (AddDisplayAction) -> Void
    @Environment(\.kn) private var kn

    var body: some View {
        SessionPanel(title: t(facts.continues ? "continueOn.continueOn" : "displays.addADisplay"), maxHeight: maxHeight, close: close) {
            VStack(alignment: .leading, spacing: 0) {
                if let w = facts.waiting { waiting(w) } else { choice }
            }
            .animation(.linear(duration: 0.18), value: facts.waiting?.id)
        }
    }

    @ViewBuilder private var choice: some View {
        KNText(facts.continues ? Near.word("continue_help") : t("addDisplay.anotherDeviceBecomesADisplay", ["n": facts.computer]), .custom(14.4, leading: 1.4), color: SessionInk.quiet).knPiece()
        if !facts.continues {
            PanelRow(name: t("common.itsPlace")) {
                PanelChoice(label: t("common.itsPlace"), options: [.init(id: NearPlace.left, title: t("side.left")), .init(id: .right, title: t("side.right"))], selection: facts.place) { act(.place($0)) }.fixedSize()
            }
            .padding(.top, 9)
        }
        KNText(t("addDisplay.whichDevice"), .part).padding(.top, 12).knPiece().accessibilityAddTraits(.isHeader)
        if let problem = facts.problem {
            KNText(problem, .custom(13.8, leading: 1.4), color: kn.warn).padding(.top, 6).knPiece()
        }
        if facts.devices.isEmpty {
            KNText(Near.word(facts.continues ? "nobody_session" : "nobody"), .custom(13.8, leading: 1.4), color: SessionInk.quiet).padding(.top, 7).knPiece()
        } else {
            VStack(spacing: 0) { ForEach(facts.devices) { row($0).knPiece() } }.padding(.top, 5)
        }
        PanelButton(title: t("addDisplay.cancel"), kind: .bare) { act(.back) }.padding(.top, 9).padding(.leading, -12)
    }

    private func row(_ d: AddDisplayFacts.Device) -> some View {
        KNPressable(action: { act(.ask(d.id)) }, radius: 7, focusGap: -2) { s in
            HStack(spacing: 13.5) {
                KNIcon(d.icon, side: 24, color: kn.textSecond)
                KNText(d.name, .custom(15, weight: 600, leading: 1.25), color: d.busy ? SessionInk.quiet : kn.text, maxLines: 1)
                Spacer(minLength: 0)
                if d.busy { KNText(Near.word("busy"), .custom(13.8), color: SessionInk.quiet, maxLines: 1).fixedSize() } else { KNIcon(.suite, side: 16, color: SessionInk.quiet) }
            }
            .padding(.horizontal, 9).frame(maxWidth: .infinity, minHeight: 52)
            .background(s.hover ? SessionInk.soft : .clear, in: RoundedRectangle(cornerRadius: 7))
        }
        .disabled(d.busy)
        .accessibilityLabel(Text(verbatim: d.busy ? "\(d.name), \(Near.word("busy"))" : d.name))
    }

    private func waiting(_ d: AddDisplayFacts.Device) -> some View {
        VStack(spacing: 6) {
            KNIcon(d.icon, side: 40, color: kn.text, weight: 1.2).padding(.bottom, 6)
            KNText(t("addDisplay.requestSentTo", ["n": d.name]), .custom(16.5, weight: 620, leading: 1.3), align: .center)
            KNText(t("addDisplay.acceptItOnThatDevice"), .custom(14.1, leading: 1.4), color: SessionInk.quiet, align: .center)
            PanelButton(title: t("addDisplay.cancel")) { act(.cancel) }.padding(.top, 12)
        }
        .frame(maxWidth: .infinity).padding(.vertical, 21)
        .accessibilityElement(children: .contain)
    }
}
#endif

/// Les mots que les catalogues d'écrans n'ont pas : ils viennent du cœur.
enum NearText {
    /// L'ordinateur est verrouillé : pas de nouvel écran.
    static func locked(_ computer: String) -> String { Near.word("locked", ["computer": computer]) }
    static func lost(_ computer: String) -> String { Near.word("lost_text", ["computer": computer]) }
}

/// Ce que l'appareil en session apprend des autres, sans que l'image soit couverte.
enum NearNotice {
    /// Une demande à cet ordinateur : c'est à qui s'en sert d'y répondre.
    static func asks(_ r: NearRequest, answer: @escaping (NearCenter.Answer) -> Void) -> NoticeFacts {
        if r.what == .bring || r.what == .live {
            func q(_ k: String) -> String { Ecran.link("titles.request.\(k)") }
            return NoticeFacts(id: "near." + r.id, icon: .suite, title: r.title, text: ([r.text] + r.stops).joined(separator: " "), actions: [
                NoticeAction("no", t("common.decline")) { answer(.no) }, NoticeAction("always", q("toujours")) { answer(.always) }, NoticeAction("once", q("une"), primary: true) { answer(.once) },
            ])
        }
        return NoticeFacts(id: "near." + r.id, icon: r.what == .screen ? .ecranplus : .suite, title: r.title, text: r.text,
                    actions: [NoticeAction("no", t("common.decline")) { answer(.no) }, NoticeAction("yes", t("common.accept"), primary: true) { answer(.once) }], paired: true)
    }
    /// La session passe à un autre appareil : elle reste ici jusqu'à sa première image.
    static func moves(to device: String, cancel: @escaping () -> Void) -> NoticeFacts {
        NoticeFacts(id: "near.moves", icon: .suite, title: Near.word("moves_title", ["device": device]), text: Near.word("moves_text"), actions: [NoticeAction("cancel", t("addDisplay.cancel"), run: cancel)])
    }
    /// Un appareil accepté regarde l'image depuis son accueil.
    static func watches(_ device: String, stop: @escaping () -> Void) -> NoticeFacts {
        NoticeFacts(id: "near.watches", icon: .oeil, text: Near.word("watches", ["device": device]), actions: [NoticeAction("stop", Near.word("watches_stop"), run: stop)])
    }
}

extension SessionProblem {
    /// La session a glissé vers un autre appareil ; elle se reprend ici d'un
    /// geste. `gone` : il ne répond plus, il n'y a personne à qui demander.
    static func moved(_ name: String, to device: String, gone: Bool = false, back: @escaping () -> Void, home: HomeAction) -> SessionProblem {
        ended(name, sentence: t("continueOn.theSessionContinuesOn", ["n": device]), lead: Near.word("moved_text", ["computer": name]),
              actions: [HomeAction(id: "back", title: gone ? t("openElsewhere.takeBackControl") : Near.word("bring"), kind: .primary, run: back), home])
    }

    /// Elle n'est pas venue : rien n'a changé là-bas, et elle peut encore se prendre autrement.
    static func notPassed(_ name: String, why: String, again: @escaping () -> Void, home: HomeAction) -> SessionProblem {
        ended(name, sentence: Near.word("on_hold"), lead: why, actions: [HomeAction(id: "again", title: t("openElsewhere.takeBackControl"), kind: .primary, run: again), home])
    }
}

@MainActor
extension HomeHero {
    /// Un autre appareil est en session sur cet ordinateur : le reprendre ici
    /// sans rien fermer, ou prendre la main comme avant.
    mutating func elsewhere(_ s: NearSession, center: NearCenter) {
        let computer = id.uuidString
        if let mine = center.bringing(computer) ?? center.looking(computer) {
            // La Station ne nomme l'autre qu'une fois d'accord ; s'il est à soi, l'accueil le connaît déjà.
            let device = mine.name.isEmpty ? s.device : mine.name
            detail = .line(device.map { t("addDisplay.requestSentTo", ["n": $0]) } ?? Near.word("bring_sent"))
            actions = [HomeAction(id: "stopbring", title: t("addDisplay.cancel"), kind: .primary) { center.end(computer, mine.id) }] + actions.filter { $0.id == "settings" }
            return
        }
        #if os(tvOS)
        let live = false, able = false
        #else
        let look = NearDesk.shared?.live
        let live = look?.host == id, able = look?.able(id) == true
        #endif
        if let device = s.device { detail = .line(Near.word(live ? "live_line" : "on", ["device": device])) }
        // La première fois, l'autre appareil dit s'il veut bien être regardé.
        let watch = s.sees && !s.live && !live && able ? s.id.map { device in HomeAction(id: "watch", title: Near.word("watch_live")) { center.ask(computer, to: device, .live) } } : nil
        actions = [HomeAction(id: "bring", title: Near.word("bring"), kind: .primary) { center.bring(computer) }, watch].compactMap { $0 } + actions.map { a in
            guard a.id == "connect" else { return a }
            return HomeAction(id: a.id, title: t("openElsewhere.takeBackControl"), enabled: a.enabled, help: a.help, run: a.run)
        }
    }
}

// MARK: - Dans une session

extension SessionController {
    private var desk: NearDesk? { NearDesk.shared }
    private var computerID: String { host.id.uuidString }

    /// « Ajouter un écran » a sa place : cet ordinateur sait le faire.
    var canAddDisplay: Bool { !isVisitor && desk?.able(host, during: true) == true }

    /// « Continuer sur… » de même ; une session à plusieurs écrans ne passe pas encore.
    var canContinue: Bool { NearWhat.offered.contains(.session) && !isVisitor && desk?.able(host, .session, during: true) == true }

    /// Qui la regarde de son accueil.
    var nearWatchers: [NearLeaving] { isVisitor ? [] : desk?.center.watchers[computerID] ?? [] }
    /// « iPad », « iPad, Télé » : à côté de l'œil.
    var watcherNames: String? { nearWatchers.isEmpty ? nil : nearWatchers.map(\.name).joined(separator: ", ") }
    func stopWatcher(_ id: String) { desk?.center.end(computerID, id) }

    /// Un autre appareil demande quelque chose à l'ordinateur de cette session, ou en prend la suite.
    var nearNotice: NoticeFacts? {
        guard !isVisitor, let center = desk?.center else { return nil }
        if let next = center.leaving[computerID] { return NearNotice.moves(to: next.name) { [weak self] in center.end(self?.computerID ?? "", next.id) } }
        guard let r = center.request, r.computerID == computerID else { return nil }
        return NearNotice.asks(r) { [weak self] in self?.desk?.answer($0, for: r.id) }
    }

    /// La page qui suit un départ : « La session continue sur iPad ».
    func movedPage(_ to: NearWho, again: @escaping () -> Void, close: @escaping () -> Void, home: HomeAction) -> SessionProblem {
        let center = desk?.center, id = computerID
        // Il ne reste que cette page : l'appareil peut de nouveau recevoir, et le dit avant d'être sollicité.
        DispatchQueue.main.async { [weak desk] in desk?.refresh() }
        // Passée ensuite à un troisième appareil : la page suit, s'il a un nom ici.
        let there = center?.sessions[id]
        return .moved(host.name, to: there?.device ?? to.name, gone: there == nil, back: {
            guard let center, center.sessions[id] != nil else { return again() }
            // La réponse vient de là-bas : l'accueil la montre.
            close()
            center.bring(id)
        }, home: home)
    }

    /// L'écran en plus de cette session, ou la demande en cours.
    var addedDisplay: NearAsk? { desk?.center.asked[computerID]?.last { $0.what == .screen && $0.stage != .ended } }

    var addDisplayFacts: AddDisplayFacts {
        let what = continuing ? NearWhat.session : .screen
        let center = desk?.center, mine = center?.asked[computerID]?.last { $0.what == what }
        let devices = (center?.devices[computerID] ?? []).filter { $0.can.contains(what) }.map {
            AddDisplayFacts.Device(id: $0.id, name: $0.label, icon: AddDisplayFacts.icon($0.kind), busy: $0.busy)
        }
        var facts = AddDisplayFacts(computer: host.name, devices: devices, continues: continuing, place: addPlace)
        if let mine, mine.stage == .waiting || mine.stage == .accepted {
            facts.waiting = devices.first { $0.id == mine.to } ?? .init(id: mine.to, name: mine.name, icon: .ecran)
        } else if asking { facts.problem = mine?.ending(host.name) ?? center?.problem }
        return facts
    }

    func change(_ a: AddDisplayAction) {
        guard let center = desk?.center else { return }
        switch a {
        case let .place(p): addPlace = p
        case let .ask(id): asking = true; center.ask(computerID, to: id, continuing ? .session : .screen, place: addPlace)
        case .cancel:
            let waiting = continuing ? center.asked[computerID]?.last { $0.what == .session && $0.stage != .ended } : addedDisplay
            if let waiting { center.end(computerID, waiting.id) }
            asking = false
        case .back: setAddingDisplay(false)
        }
    }

    /// Un geste sur l'image : au plus une fois par demi-seconde.
    func stir() {
        let now = ProcessInfo.processInfo.systemUptime
        guard now - lastStir > 0.5 else { return }
        lastStir = now
        stirred += 1
    }

    func setAddingDisplay(_ on: Bool, continuing: Bool = false) {
        self.continuing = on && continuing
        addingDisplay = on
        asking = false
        desk?.center.look(on)
    }

    func removeAddedDisplay() {
        guard let mine = addedDisplay else { return }
        desk?.center.end(computerID, mine.id)
        nearHint(t("displays.isNoLongerADisplay", ["n": mine.name]))
    }
}
