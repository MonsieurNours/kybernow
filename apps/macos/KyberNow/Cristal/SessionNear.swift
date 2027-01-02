// « Ajouter un écran », dans le panneau de l'ordinateur d'une session : à quel
// appareil le demander, de quel côté, puis où en est la demande.

import KyberKit
import SwiftUI

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.session(key, values) }

struct AddDisplayFacts {
    struct Device: Identifiable { let id: String; let name: String; let icon: KN.Icon; var busy = false }
    var computer: String
    var devices: [Device]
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
        SessionPanel(title: t("displays.addADisplay"), maxHeight: maxHeight, close: close) {
            VStack(alignment: .leading, spacing: 0) {
                if let w = facts.waiting { waiting(w) } else { choice }
            }
            .animation(.linear(duration: 0.18), value: facts.waiting?.id)
        }
    }

    @ViewBuilder private var choice: some View {
        KNText(t("addDisplay.anotherDeviceBecomesADisplay", ["n": facts.computer]), .custom(14.4, leading: 1.4), color: SessionInk.quiet).knPiece()
        PanelRow(name: t("common.itsPlace")) {
            PanelChoice(label: t("common.itsPlace"), options: [.init(id: NearPlace.left, title: t("side.left")), .init(id: .right, title: t("side.right"))], selection: facts.place) { act(.place($0)) }.fixedSize()
        }
        .padding(.top, 9)
        KNText(t("addDisplay.whichDevice"), .part).padding(.top, 12).knPiece().accessibilityAddTraits(.isHeader)
        if let problem = facts.problem {
            KNText(problem, .custom(13.8, leading: 1.4), color: kn.warn).padding(.top, 6).knPiece()
        }
        if facts.devices.isEmpty {
            KNText(NearText.nobody, .custom(13.8, leading: 1.4), color: SessionInk.quiet).padding(.top, 7).knPiece()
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
    static var nobody: String { Near.word("nobody") }
    /// L'ordinateur est verrouillé : pas de nouvel écran.
    static func locked(_ computer: String) -> String { Near.word("locked", ["computer": computer]) }
    static func lost(_ computer: String) -> String { Near.word("lost_text", ["computer": computer]) }
}

/// Ce que l'appareil en session apprend des autres, sans que l'image soit couverte.
enum NearNotice {
    /// Une demande à cet ordinateur : c'est à qui s'en sert d'y répondre.
    static func asks(_ r: NearRequest, answer: @escaping (Bool) -> Void) -> NoticeFacts {
        NoticeFacts(id: "near." + r.id, icon: r.what == .screen ? .ecranplus : .suite, title: r.title, text: r.text,
                    actions: [NoticeAction("no", t("common.decline")) { answer(false) }, NoticeAction("yes", t("common.accept"), primary: true) { answer(true) }], paired: true)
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
    /// La session a glissé vers un autre appareil ; elle se reprend ici d'un geste.
    static func moved(_ name: String, to device: String, back: @escaping () -> Void, home: HomeAction) -> SessionProblem {
        ended(name, sentence: t("continueOn.theSessionContinuesOn", ["n": device]), lead: Near.word("moved_text", ["computer": name]),
              actions: [HomeAction(id: "back", title: Near.word("bring"), kind: .primary, run: back), home])
    }
}

extension HomeHero {
    /// La session tourne sur un autre appareil : son image en direct, et la reprendre.
    mutating func live(on device: String, bring: @escaping () -> Void) {
        detail = .line(Near.word("live_line", ["device": device]))
        profile = nil
        actions = [HomeAction(id: "bring", title: Near.word("bring"), kind: .primary, run: bring)] + actions.filter { $0.id == "settings" }
    }
}

// MARK: - Dans une session

extension SessionController {
    private var desk: NearDesk? { NearDesk.shared }
    private var computerID: String { host.id.uuidString }

    /// « Ajouter un écran » a sa place : cet ordinateur sait le faire.
    var canAddDisplay: Bool { !isVisitor && desk?.able(host, during: true) == true }

    /// Un autre appareil demande quelque chose à l'ordinateur de cette session.
    var nearNotice: NoticeFacts? {
        guard !isVisitor, let r = desk?.center.request, r.computerID == computerID else { return nil }
        return NearNotice.asks(r) { [weak self] yes in self?.desk?.answer(yes ? .once : .no, for: r.id) }
    }

    /// L'écran en plus de cette session, ou la demande en cours.
    var addedDisplay: NearAsk? { desk?.center.asked[computerID]?.last { $0.what == .screen && $0.stage != .ended } }

    var addDisplayFacts: AddDisplayFacts {
        let center = desk?.center, mine = center?.asked[computerID]?.last { $0.what == .screen }
        let devices = (center?.devices[computerID] ?? []).filter { $0.can.contains(.screen) }.map {
            AddDisplayFacts.Device(id: $0.id, name: $0.label, icon: AddDisplayFacts.icon($0.kind), busy: $0.busy)
        }
        var facts = AddDisplayFacts(computer: host.name, devices: devices, place: addPlace)
        if let mine, mine.stage == .waiting || mine.stage == .accepted {
            facts.waiting = devices.first { $0.id == mine.to } ?? .init(id: mine.to, name: mine.name, icon: .ecran)
        } else if let mine, asking { facts.problem = mine.ending }
        return facts
    }

    func change(_ a: AddDisplayAction) {
        guard let center = desk?.center else { return }
        switch a {
        case let .place(p): addPlace = p
        case let .ask(id): asking = true; center.ask(computerID, to: id, .screen, place: addPlace)
        case .cancel: if let mine = addedDisplay { center.end(computerID, mine.id) }; asking = false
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

    func setAddingDisplay(_ on: Bool) {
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
