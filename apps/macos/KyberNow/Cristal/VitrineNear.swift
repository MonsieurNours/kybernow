#if DEBUG
// La vitrine des appareils proches (docs/ecran-en-plus.md, docs/envoyer.md) : les
// vraies vues, avec les noms des maquettes. KYBERNOW_VITRINE=near.…, jamais livrée.
//
// `near.ouverture.droite` et `.gauche` se filment : KYBERNOW_VITRINE_FILM=<dossier>
// y écrit une image tous les trentièmes de seconde, l'heure tenue à la main.

import KyberKit
import SwiftUI

/// L'instant d'un film, en ms.
@MainActor
final class VitrineTime: ObservableObject {
    static let shared = VitrineTime()
    @Published var now = 0.0
    var end = 0.0
}

@MainActor
enum VitrineNear {
    static func scene(_ id: String, _ app: AppModel, _ d: VitrineData) -> VitrineScene? {
        let name = d.name("main"), tablet = d.device("tablet"), other = d.device("laptop")
        var parts = id.split(separator: ".").dropFirst().map(String.init)
        let left = parts.last == "gauche"
        if left || parts.last == "droite" { parts.removeLast() }
        let place: NearPlace = left ? .left : .right
        func home() -> VitrineScene { VitrineScene(view: AnyView(HomeView())) }
        func stage(_ p: SessionProblem) -> VitrineScene { VitrineScenes.lendStage(.problem(p), d) }
        func session(_ change: (inout VitrineSession) -> Void) -> VitrineScene {
            var s = VitrineSession(picture: d.picture("main"))
            change(&s)
            return VitrineScene(view: AnyView(s))
        }
        func notice(_ n: NoticeFacts) -> VitrineScene { session { $0.notice = AnyView(SessionNotice(icon: n.icon, title: n.title, text: n.text, actions: n.actions)) } }
        func panel(_ change: (inout AddDisplayFacts) -> Void) -> VitrineScene {
            var f = AddDisplayFacts(computer: name, devices: [.init(id: "1", name: tablet, icon: .tablet), .init(id: "2", name: d.device("tv"), icon: .tv), .init(id: "3", name: d.device("phone"), icon: .phone, busy: true)])
            change(&f)
            return session {
                $0.facts = VitrineSessions.bar(name)
                $0.open = .computer
                $0.panel = AnyView(AddDisplayPanel(facts: f, close: {}) { _ in })
            }
        }
        switch parts.joined(separator: ".") {
        case "demande":
            app.near.center.show(request: NearRequest(id: "1", what: .screen, place: place, from: nil, computerID: d.id("main").uuidString, computer: name, until: Date().addingTimeInterval(41.5)))
            return home()
        case "proposer": app.near.offering = true; return home()
        case "ecran": return VitrineScene(view: AnyView(ZStack {
            VitrineSession(picture: d.picture("montage"))
            KNAsDisplay(name: name, place: place) {}
        }))
        case "ecran.retire": return VitrineScene(view: AnyView(ZStack {
            VitrineSession(picture: d.picture("montage"))
            KNAsDisplay(name: name, place: place, leaving: true) {}
        }))
        case "perdu": return session {
            $0.picture = d.picture("montage")
            $0.cut = true
            $0.dialog = AnyView(SessionDialog(title: Ecran.session("connectionLost.theConnectionDropped"), text: NearText.lost(name), status: Ecran.session("connectionLost.reconnecting"),
                                              actions: [NoticeAction("leave", Ecran.link("titles.useAsDisplay.stop")) {}]))
        }
        case "fin": app.show(Ecran.link("titles.useAsDisplay.fin", ["n": name])); return home()
        case "verrouille": app.show(NearText.locked(name), warning: true); return home()
        case "ajouter": return panel { _ in }
        case "ajouter.vide": return panel { $0.devices = [] }
        case "ajouter.attente": return panel { $0.waiting = $0.devices[0] }
        case "ajouter.refus": return panel { $0.problem = Near.word("refused", ["device": tablet]) }
        case "session.demande": return notice(NearNotice.asks(NearRequest(id: "1", what: .screen, place: .right, from: .init(id: "2", name: d.device("phone"), code: "KQ7M-4XPA"), adds: true, computerID: "1", computer: name, until: Date())) { _ in })
        case "continuer": return panel { $0.continues = true }
        case "continuer.vide": return panel { $0.continues = true; $0.devices = [] }
        case "continuer.attente": return panel { $0.continues = true; $0.waiting = $0.devices[0] }
        case "session.reprendre": return notice(NearNotice.asks(NearRequest(id: "1", what: .bring, place: .right, from: .init(id: "2", name: tablet), computerID: "1", computer: name, until: Date())) { _ in })
        case "session.reprendre.partage": return notice(NearNotice.asks(NearRequest(id: "1", what: .bring, place: .right, from: .init(id: "2", name: tablet), computerID: "1", computer: name, until: Date(), stops: ["share", "recording"])) { _ in })
        case "session.pas.passee": return stage(.notPassed(name, why: Near.word("take_failed_here", ["computer": name, "from": other]), again: {}, home: SessionProblem.backHome(true) {}))
        case "recevoir":
            app.near.center.show(request: NearRequest(id: "1", what: .session, place: .right, from: .init(id: "2", name: other), computerID: d.id("main").uuidString, computer: name, until: Date().addingTimeInterval(41.5), stops: ["share"]))
            return home()
        case "accueil": app.near.center.show(sessions: [d.id("main").uuidString: NearSession(device: other)]); return home()
        case "session.suite": return notice(NearNotice.moves(to: tablet) {})
        case "session.regarde": return notice(NearNotice.watches(tablet) {})
        case "session.ailleurs": return stage(.moved(name, to: tablet, back: {}, home: SessionProblem.backHome(true) {}))
        case "direct": app.near.center.show(sessions: [d.id("main").uuidString: NearSession(device: other, sees: true)]); return home()
        case "reglages": return VitrineReglages.accepted([
            .init(id: "1", name: name, detail: Near.word("accepted_here"), icon: .displays),
            .init(id: "2", name: other, detail: Near.word("accepted_from", ["computer": name]), icon: .laptop),
        ])
        case "ouverture":
            VitrineTime.shared.end = VitrineEdge.end
            return VitrineScene(view: AnyView(VitrineEdge(place: place, name: name, picture: d.picture("main"))), wait: 300)
        default: return nil
        }
    }
}

/// L'appareil devient un écran, sert un instant, puis s'arrête : le vrai bloc, à l'heure du film.
private struct VitrineEdge: View {
    let place: NearPlace
    let name: String
    let picture: CGImage?
    @ObservedObject private var time = VitrineTime.shared
    @State private var block = CrystalBlock(place: HomeLayout(size: HomeLayout.reference, kind: .alone).block)
    @State private var done = 0
    @Environment(\.colorScheme) private var scheme

    /// Au bord, l'étape de la connexion, la première image, l'arrêt, la fin.
    private static let leaves = 500.0, first = leaves + NearEdge.slide, stops = first + 690 + 1500
    static let end = stops + 640 + 360 + 500

    var body: some View {
        let at = NearEdge.place(place, in: HomeLayout.reference)
        let inside = time.now > Self.first + 690 && time.now < Self.stops
        ZStack {
            CrystalBlockSurface(block)
            if inside { KNAsDisplay(name: name, place: place) {} }
        }
        .onAppear {
            block.setDark(scheme == .dark)
            block.setPicture(picture)
            // La vraie image prendrait la place de la surface ; ici, elle est celle du bloc.
            block.scrub(to: 0)

        }
        .onChange(of: time.now) { _, now in
            let steps: [(Double, () -> Void)] = [
                (Self.leaves, { block.move(to: at, ms: NearEdge.slide); block.beam(1, ms: NearEdge.slide) }),
                (Self.first, { block.open() }),
                (Self.stops, { block.close(to: at) }),
            ]
            while done < steps.count, steps[done].0 <= now {
                block.scrub(to: steps[done].0)
                steps[done].1()
                done += 1
            }
            block.scrub(to: now)
        }
    }
}
#endif
