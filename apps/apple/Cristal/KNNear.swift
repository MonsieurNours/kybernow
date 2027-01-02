// Les appareils proches (docs/ecran-en-plus.md) : ce qu'une app montre quand un
// ordinateur demande cet appareil, quand la personne le propose elle-même comme
// écran, et pendant qu'il en est un. Mac, iPhone, iPad et Apple TV ; chaque app
// pose ces contenus dans sa fenêtre, sa feuille ou son dialogue.
//
//     KNNearRequest(request) { near.answer($0) }
//     KNUseAsDisplay(computers: …) { id, place in near.offer(id, place: place) }
//     KNAsDisplay(name: "Atelier", place: .right) { session.stop() }
//     NearEdge.place(.right, in: size)         // d'où vient le bloc

import KyberKit
import SwiftUI

extension Near {
    /// Un mot du cœur, avec ses noms ; « un écran de {computer} » devient « un écran d'Atelier ».
    static func word(_ key: String, _ values: [String: String]) -> String {
        values.reduce(word(key)) { s, v in
            let name = LanguageChoice.effective == "fr" && French.elides(v.value) ? s.replacingOccurrences(of: "de {\(v.key)}", with: "d’{\(v.key)}") : s
            return name.replacingOccurrences(of: "{\(v.key)}", with: v.value)
        }
    }
}

// MARK: - Le bloc vient du bord

/// L'appareil posé à droite : l'image entre par son bord gauche, celui qui
/// touche l'ordinateur. Le bloc s'y tient à cheval, puis s'ouvre comme à une
/// connexion ordinaire (docs/plongee.md) ; il se referme au même endroit.
enum NearEdge {
    static func place(_ side: NearPlace, in size: CGSize) -> CrystalBlock.Place { CrystalBlock.edge(right: side == .left, in: size) }
    /// Le temps pour le bloc d'aller de sa place au bord.
    static let slide = CrystalBlock.edgeMove
}

// MARK: - La place, dessinée

/// Les écrans de l'ordinateur, et cet appareil à côté : la place se voit avant de se lire.
struct KNNearDrawing: View {
    let place: NearPlace
    var here: String
    /// Hauteur, en points de la maquette.
    var height: CGFloat = 80
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        let s = height / 80 * u
        ZStack(alignment: .topLeading) {
            ForEach([CGFloat(86), 152], id: \.self) { x in
                RoundedRectangle(cornerRadius: 4 * s).fill(kn.text.opacity(0.06)).overlay { RoundedRectangle(cornerRadius: 4 * s).stroke(kn.muted, lineWidth: 1.6 * s) }
                    .frame(width: 62 * s, height: 40 * s).offset(x: x * s, y: 6 * s)
                foot(kn.muted, s).offset(x: (x + 18) * s, y: 46 * s)
            }
            VStack(spacing: 0) {
                screen(s)
                foot(kn.textSecond, s)
                KNText(here, .custom(14 * height / 80, weight: 600), color: kn.text, maxLines: 1).fixedSize().padding(.top, 5 * s)
            }
            .frame(width: 66 * s)
            .offset(x: (place == .right ? 222 : 8) * s, y: 6 * s)
            .animation(reduce ? nil : KN.Curves.out.animation(320), value: place)
        }
        .frame(width: 300 * s, height: height * 1.1 * u, alignment: .topLeading)
        .accessibilityHidden(true)
    }

    /// Cet appareil : une moitié de plâtre, une de cristal, et la coupe.
    private func screen(_ s: CGFloat) -> some View {
        Canvas { c, size in
            let r = CGRect(origin: .zero, size: size)
            c.clip(to: Path(roundedRect: r, cornerRadius: 4 * s))
            c.fill(Path(r), with: .color(kn.plaster))
            var half = Path()
            half.addLines([CGPoint(x: 65 * s, y: 0), CGPoint(x: size.width, y: 0), CGPoint(x: size.width, y: size.height), CGPoint(x: 20 * s, y: size.height)])
            #if os(tvOS)
            c.fill(half, with: .color(kn.fill))
            #else
            c.fill(half, with: .color(kn.accent))
            #endif
            var cut = Path()
            cut.move(to: CGPoint(x: 65 * s, y: 0)); cut.addLine(to: CGPoint(x: 20 * s, y: size.height))
            c.stroke(cut, with: .color(kn.beam), lineWidth: 1.6 * s)
        }
        .frame(width: 66 * s, height: 40 * s)
    }

    private func foot(_ color: Color, _ s: CGFloat) -> some View {
        Path { p in
            p.move(to: CGPoint(x: 13 * s, y: 0)); p.addLine(to: CGPoint(x: 13 * s, y: 9 * s))
            p.move(to: CGPoint(x: 0, y: 9 * s)); p.addLine(to: CGPoint(x: 26 * s, y: 9 * s))
        }
        .stroke(color, lineWidth: 1.6 * s).frame(width: 26 * s, height: 10 * s)
    }
}

// L'Apple TV a ses propres fenêtres, à la télécommande (Cristal/EcranEnPlusTV.swift).
#if !os(tvOS)

// MARK: - Une demande reçue

struct KNNearRequest: View {
    let request: NearRequest
    /// Au téléphone, les boutons l'un sous l'autre.
    var stacked = false
    let answer: (NearCenter.Answer) -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    /// Un appui déjà parti quand la demande apparaît ne l'accepte pas.
    @State private var ready = false

    private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.link("titles.request.\(key)", values) }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Group {
                if request.what == .screen { KNNearDrawing(place: request.place, here: Ecran.link("titles.useAsDisplay.ici")) } else { passing }
            }
            .padding(.bottom, 16 * u).knItem()
            KNText(request.title, .title(26), wrap: .balance).accessibilityAddTraits(.isHeader).knItem()
            KNText(request.text, .body(), color: kn.textSecond).padding(.top, 10 * u).knItem()
            KNText(request.origin, .body(), color: kn.muted).padding(.top, 4 * u).knItem()
            buttons.disabled(!ready).padding(.top, 26 * u).knItem()
            foot.padding(.top, 18 * u).knItem()
        }
        .task(id: request.id) {
            ready = false
            try? await Task.sleep(for: .milliseconds(500))
            ready = !Task.isCancelled
        }
    }

    /// L'image qui passe d'un appareil à l'autre.
    private var passing: some View {
        HStack(spacing: 14 * u) {
            KNMiniBlock(side: 72 * u)
            Rectangle().fill(kn.beam).frame(width: 70 * u, height: 2).shadow(color: kn.sheath, radius: 4)
            KNIcon(.ecran, side: 62 * u, weight: 1.1)
        }
        .frame(height: 76 * u).accessibilityHidden(true)
    }

    @ViewBuilder private var buttons: some View {
        if stacked {
            VStack(spacing: 10 * u) {
                KNButton(t("toujours"), kind: .primary, size: .large, wide: true) { answer(.always) }
                KNButton(t("une"), size: .large, wide: true) { answer(.once) }
                KNButton(t("non"), kind: .bare, wide: true) { answer(.no) }
            }
        } else {
            HStack(spacing: 10 * u) {
                KNButton(t("toujours"), kind: .primary, size: .large, padding: 20, fontSize: 16) { answer(.always) }.keyboardShortcut(.defaultAction).fixedSize()
                KNButton(t("une"), size: .large, padding: 20, fontSize: 16) { answer(.once) }.fixedSize()
                Spacer(minLength: 0)
                KNButton(t("non"), kind: .bare) { answer(.no) }.keyboardShortcut(.cancelAction).fixedSize()
            }
        }
    }

    private var foot: some View {
        VStack(alignment: .leading, spacing: 4 * u) {
            KNText(t("toujoursT", ["n": request.computer]), .body(14.5), color: kn.muted)
            KNPressable(action: { answer(.never) }, radius: 4) { s in
                KNText(Near.word("never"), .body(14.5), color: s.hover ? kn.text : kn.textSecond).padding(.vertical, 4 * u)
                    .overlay(alignment: .bottom) { (s.hover ? kn.text : kn.muted).frame(height: 1).padding(.bottom, 3 * u) }
            }
            .disabled(!ready)
            // Seul le nombre change.
            TimelineView(.periodic(from: .now, by: 1)) { now in
                let left = max(0, Int(request.until.timeIntervalSince(now.date).rounded(.up)))
                KNText(t("delai", ["s": "\(left)"]), .body(14.5), color: kn.muted)
            }
            .accessibilityHidden(true)
        }
        .padding(.top, 14 * u)
        .overlay(alignment: .top) { kn.line.frame(height: 1) }
    }
}

// MARK: - Une seule fenêtre

/// Se proposer, répondre, puis attendre l'écran : la même fenêtre change de contenu (NearRules.swift).
struct KNNearPages: View {
    @ObservedObject var near: NearDesk
    let page: NearPage?
    /// Un second appui sur « Ajouter » ou « Accepter » n'annule pas l'attente qui prend leur place.
    let gate: ListGate
    var chosen: String?
    var stacked = false
    /// Le nom d'un ordinateur.
    let name: (String) -> String
    /// Ce qu'elle montrait garde ses mots pendant qu'elle se referme.
    @State private var last: NearPage?
    @State private var asked: NearRequest?

    var body: some View {
        Group {
            switch page ?? last {
            case .offer?:
                // Seulement ceux qui peuvent, maintenant : les autres ne feraient qu'allonger la liste.
                KNUseAsDisplay(computers: near.computers.map { .init(id: $0.id.uuidString, name: $0.name, tint: $0.crystal) }, chosen: chosen, stacked: stacked) { id, place in
                    near.offering = false
                    near.propose(id, place)
                } cancel: { near.offering = false }
            case .asked?:
                // La réponse porte le numéro de ce qu'on lit : elle ne vaut pas pour la demande qui l'aurait remplacée.
                if let r = near.center.request ?? asked { KNNearRequest(request: r, stacked: stacked) { near.answer($0, for: r.id) }.id(r.id) }
            case let .waits(id)?: KNNearWaiting(name: name(id), stacked: stacked) { near.close(page, gate) }
            case nil: EmptyView()
            }
        }
        .onChange(of: page, initial: true) { _, p in
            if let p { last = p }
            gate.show(["\(String(describing: p))"])
        }
        .onChange(of: near.center.request, initial: true) { _, r in if let r { asked = r } }
    }
}

/// L'ordinateur prépare l'écran : on le voit, et l'on peut renoncer.
struct KNNearWaiting: View {
    let name: String
    var stacked = false
    let cancel: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            KNText(name, .title(26), wrap: .balance).accessibilityAddTraits(.isHeader).knItem()
            HStack(spacing: 11 * u) {
                KNDot(state: .waiting)
                KNText(Ecran.link("connection.steps.display.text"), .body(), color: kn.textSecond)
            }
            .accessibilityElement(children: .combine).padding(.top, 14 * u).knItem()
            KNButton(Ecran.link("titles.useAsDisplay.annuler"), size: .large, wide: stacked, action: cancel).keyboardShortcut(.cancelAction)
                .fixedSize(horizontal: !stacked, vertical: false).padding(.top, 26 * u).knItem()
        }
    }
}

extension NearDesk {
    /// Échap, un appui à côté, « Annuler ».
    func close(_ page: NearPage?, _ gate: ListGate) {
        switch page {
        case .offer: offering = false
        case let .asked(id): answer(.no, for: id)
        case .waits: gate.run { center.abandon() }
        case nil: break
        }
    }

    /// « Ajouter cet écran ».
    func propose(_ id: String, _ place: NearPlace) {
        #if DEBUG
        // Démonstration, `-demoWait 6` : l'ordinateur met ce temps à préparer l'écran.
        if demo, let h = computers.first(where: { $0.id.uuidString == id }), let o = NearOpened(demo: "1", computer: id, name: h.name, place: place) {
            return center.pose(opening: o, after: UserDefaults.standard.double(forKey: "demoWait"))
        }
        #endif
        center.offer(id, place: place)
    }
}

extension NearRequest {
    /// « Toujours accepter » est arrivé à l'ordinateur : avec son nom, et celui de l'appareil qui demandait.
    var kept: String { Ecran.link("titles.request.acquis", ["n": NearRules.asker(computer: computer, device: from?.name)]) }
}

// MARK: - « Utiliser cet appareil comme écran »

struct KNUseAsDisplay: View {
    struct Computer: Identifiable {
        let id: String
        let name: String
        var tint: KN.Tint = .spectre
        var online = true
    }
    let computers: [Computer]
    var chosen: String?
    var stacked = false
    let go: (String, NearPlace) -> Void
    let cancel: () -> Void
    @State private var picked: String?
    @AppStorage("near.place") private var side = NearPlace.right.rawValue
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private func t(_ key: String) -> String { Ecran.link("titles.useAsDisplay.\(key)") }
    private var place: NearPlace { NearPlace(rawValue: side) ?? .right }
    private var current: String? {
        let on = computers.filter(\.online).map(\.id)
        return [picked, chosen].compactMap { $0 }.first { on.contains($0) } ?? on.first
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            KNText(t("titre"), .title(26), wrap: .balance).accessibilityAddTraits(.isHeader).knItem()
            KNText(t("texte"), .body(), color: kn.textSecond).padding(.top, 10 * u).knItem()
            KNText(t("ordi"), .custom(15, weight: 600), color: kn.textSecond).padding(.top, 22 * u).padding(.bottom, 8 * u).knItem()
            VStack(spacing: 6 * u) { ForEach(computers) { row($0).knItem() } }
                .accessibilityElement(children: .contain).accessibilityLabel(Text(verbatim: t("ordi")))
            let sides = KNChoice(label: t("place"), options: [.init(id: NearPlace.left, title: t("cotes.0")), .init(id: .right, title: t("cotes.1"))], selection: place) { side = $0.rawValue }
            Group {
                if stacked {
                    VStack(spacing: 14 * u) { KNNearDrawing(place: place, here: t("ici")); sides }.frame(maxWidth: .infinity)
                } else {
                    HStack(spacing: 26 * u) { KNNearDrawing(place: place, here: t("ici"), height: 66); sides }
                }
            }
            .padding(.top, 22 * u).knItem()
            let add = KNButton(t("add"), kind: .primary, size: .large, wide: stacked) { if let current { go(current, place) } }.disabled(current == nil).keyboardShortcut(.defaultAction)
            let no = KNButton(t("annuler"), size: .large, wide: stacked, action: cancel).keyboardShortcut(.cancelAction)
            Group {
                if stacked { VStack(spacing: 10 * u) { add; no } } else { HStack(spacing: 10 * u) { add; no }.fixedSize() }
            }
            .padding(.top, 26 * u).knItem()
        }
    }

    private func row(_ c: Computer) -> some View {
        let on = c.id == current
        return KNPressable(action: { picked = c.id }) { s in
            HStack(spacing: 14 * u) {
                KNMiniBlock(side: 42 * u, alive: c.online).knTheme(c.tint)
                VStack(alignment: .leading, spacing: 0) {
                    KNText(c.name, .strong(), color: c.online ? kn.text : kn.muted, maxLines: 1)
                    KNText(Ecran.link("home.states.\(c.online ? "online" : "offline")"), .body(14.5), color: kn.muted, maxLines: 1)
                }
                Spacer(minLength: 0)
            }
            .padding(EdgeInsets(top: 6 * u, leading: 10 * u, bottom: 6 * u, trailing: 14 * u))
            .frame(maxWidth: .infinity, minHeight: 58 * u, alignment: .leading)
            .background {
                let r = RoundedRectangle(cornerRadius: 12 * u, style: .circular)
                r.fill(on ? kn.accent.opacity(0.12) : s.hover ? kn.text.opacity(0.04) : .clear)
                    .overlay { r.strokeBorder(on ? kn.accent : kn.line, lineWidth: on ? 2 : 1) }
            }
        }
        .disabled(!c.online)
        .accessibilityLabel(Text(verbatim: c.name))
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

// MARK: - Pendant que l'appareil est un écran

/// L'image seule. Un mot et « Arrêter » reviennent au moindre geste, puis
/// s'effacent ; ils restent tant que le pointeur est dessus.
struct KNAsDisplay: View {
    let name: String
    let place: NearPlace
    /// Augmente à chaque geste de la personne sur cet appareil.
    var stirred = 0
    /// Une session commence sur l'ordinateur : l'écran l'annonce, puis se retire.
    var leaving = false
    /// Sous l'encoche ou la barre du système.
    var top: CGFloat = 22
    /// Où elle se tient, dans la fenêtre : ses clics ne vont pas à l'ordinateur ; vide quand elle est effacée.
    var rect: (CGRect) -> Void = { _ in }
    let stop: () -> Void
    @State private var shown = true
    @State private var hovered = false
    @State private var frame = CGRect.zero
    @State private var rest: Task<Void, Never>?
    /// Un appui déjà parti quand « Arrêter » apparaît n'arrête rien.
    @State private var gate = ListGate()
    @Environment(\.knUnit) private var u

    var body: some View {
        KNSurface(shown: shown || leaving, radius: 14) {
            // Sur une ligne si elle tient, sinon la phrase passe à la suivante.
            ViewThatFits(in: .horizontal) { line(one: true); line(one: false) }
            .padding(EdgeInsets(top: 7 * u, leading: 20 * u, bottom: 7 * u, trailing: (leaving ? 20 : 7) * u))
            .frame(minHeight: 54 * u)
            .background(KN.color(0x0E141A), in: RoundedRectangle(cornerRadius: 14 * u))
            .overlay { RoundedRectangle(cornerRadius: 14 * u).strokeBorder(KN.color(0x2B3742), lineWidth: 1) }
        }
        .environment(\.colorScheme, .dark)
        .knTheme(.spectre, alwaysDark: true)
        .onHover { hovered = $0; if !$0 { wait() } }
        .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { frame = $0; rect(shown ? $0 : .zero) }
        .onChange(of: shown, initial: true) { _, on in
            rect(on ? frame : .zero)
            gate.show(on ? ["stop"] : [])
        }
        .padding(.top, top).padding(.horizontal, 12)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .onChange(of: stirred, initial: true) { _, _ in shown = true; wait() }
        // Le lecteur d'écran garde le bouton, même effacé à l'œil.
        .accessibilityAction(named: Text(verbatim: Ecran.link("titles.useAsDisplay.stop")), stop)
    }

    private func line(one: Bool) -> some View {
        let text = leaving ? Near.word("leaving") : Ecran.link("titles.useAsDisplay.shown.\(place == .left ? 0 : 1)", ["n": name])
        return HStack(spacing: (one ? 20 : 12) * u) {
            HStack(spacing: 11 * u) {
                KNDot(state: .on)
                KNText(text, .custom(16, weight: 550, leading: 1.25), color: KN.color(0xE3EDF0), maxLines: one ? 1 : 2).fixedSize(horizontal: one, vertical: false)
            }
            if !leaving { KNButton(Ecran.link("titles.useAsDisplay.stop")) { gate.run(stop) }.fixedSize() }
        }
    }

    private func wait() {
        rest?.cancel()
        rest = Task {
            try? await Task.sleep(for: .milliseconds(4200))
            if !Task.isCancelled, !hovered { shown = false }
        }
    }
}
#endif
