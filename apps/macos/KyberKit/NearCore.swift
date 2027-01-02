// Les appareils proches (docs/ecran-en-plus.md) : tant que l'app est au premier
// plan, elle se présente à ses ordinateurs et attend une demande : devenir un
// écran de plus, recevoir une session ou une fenêtre. Tout vient du cœur
// (`kybernow_core::near`) ; ici, sa forme en Swift et ce qu'une app montre.
// Mac, iPhone, iPad et Apple TV.
//
//   near.start(computers, hello)          l'app est au premier plan
//   near.stop()                           elle n'y est plus
//   near.request                          la demande à montrer
//   near.answer(.always)                  la réponse de la personne
//   near.look(true)                       la liste des appareils est à l'écran
//   near.ask(…), near.offer(…)            demander ; se proposer comme écran
//   near.onOpen                           ouvrir la session (`Params.near`) ; `opened.moves` : celle d'un autre appareil
//   near.sessions                         l'appareil en session sur chaque ordinateur, pour « Reprendre ici »
//   near.leaving                          l'appareil qui prend la suite de la session d'ici
//   near.onEnd                            l'ordinateur y a mis fin
//   near.onLeaving                        une session commence : l'écran va se retirer

import Combine
import Foundation
@_implementationOnly import CKyberNow

public enum NearWhat: String, Sendable { case screen, session, bring, live, window }
public enum NearPlace: String, Sendable, CaseIterable { case left, right }

/// Celui qui demande.
public struct NearWho: Equatable, Sendable, Hashable {
    public let id: String
    public let name: String
    /// Le code de l'appareil, quand son nom ne suffit pas à le reconnaître.
    public let code: String?

    init?(_ o: Any?) {
        guard let o = o as? [String: Any], let id = o["id"] as? String else { return nil }
        self.id = id
        name = o["name"] as? String ?? ""
        code = o["code"] as? String
    }
    var json: [String: Any] { ["id": id, "name": name].merging(code.map { ["code": $0] } ?? [:]) { a, _ in a } }
    public init(id: String, name: String, code: String? = nil) { (self.id, self.name, self.code) = (id, name, code) }
}

/// Un ordinateur à qui l'app se présente.
public struct NearComputer: Sendable {
    public let id: String
    public let name: String
    /// L'empreinte d'Admin : un accord ne vaut que pour elle.
    public let fingerprint: String
    public let console: ConsoleClient

    public init(id: String, name: String, fingerprint: String, console: ConsoleClient) {
        (self.id, self.name, self.fingerprint, self.console) = (id, name, fingerprint, console)
    }
}

/// Comment l'appareil se présente.
public struct NearHello: Equatable, Sendable {
    /// Son écran, en pixels ; nul : il ne peut pas en devenir un.
    public var screen: SessionEngine.Mode?
    public var hdr: Bool
    /// Ce qu'il sait recevoir maintenant ; rien pendant une session.
    public var can: [NearWhat]

    public init(screen: SessionEngine.Mode?, hdr: Bool = false, can: [NearWhat]) {
        (self.screen, self.hdr, self.can) = (screen, hdr, can)
    }
}

/// Une demande reçue, à montrer.
public struct NearRequest: Identifiable, Equatable, Sendable {
    public let id: String
    public let what: NearWhat
    public let place: NearPlace
    /// Nul : la personne devant l'ordinateur.
    public let from: NearWho?
    /// Un autre appareil veut devenir un écran pendant la session de celui-ci.
    public let adds: Bool
    public let computerID: String
    public let computer: String
    /// Sans réponse à cette heure, elle expire.
    public let until: Date
    /// La question, ce qui va se passer, qui demande.
    public let title: String
    public let text: String
    public let origin: String
    /// Ce qui s'arrêtera si la session passe ; une phrase par chose.
    public let stops: [String]

    public init(id: String, what: NearWhat, place: NearPlace, from: NearWho?, adds: Bool = false, computerID: String, computer: String, until: Date, stops: [String] = []) {
        self.stops = stops.isEmpty ? [] : (try? Near.call(nil, "stops", ["ask": Self.json(id, what, place, from, adds).merging(["stops": stops]) { a, _ in a }])) as? [String] ?? []
        (self.id, self.what, self.place, self.from, self.adds, self.computerID, self.computer, self.until) = (id, what, place, from, adds, computerID, computer, until)
        let ask = Self.json(id, what, place, from, adds)
        let words = (try? Near.call(nil, "words", ["ask": ask, "computer": computer])) as? [String] ?? []
        (title, text, origin) = (words.first ?? computer, words.count > 1 ? words[1] : "", words.count > 2 ? words[2] : "")
    }

    /// Accepter fait de cet appareil un écran.
    var opens: Bool { what == .screen && !adds }
    var json: [String: Any] { Self.json(id, what, place, from, adds) }
    private static func json(_ id: String, _ what: NearWhat, _ place: NearPlace, _ from: NearWho?, _ adds: Bool) -> [String: Any] {
        ["id": id, "what": what.rawValue, "place": place.rawValue, "from": from?.json ?? NSNull(), "adds": adds]
    }

    public static func == (a: Self, b: Self) -> Bool { a.id == b.id && a.computerID == b.computerID }
}

/// Une demande faite par cet appareil.
public struct NearAsk: Identifiable, Equatable, Sendable {
    public enum Stage: String, Sendable { case waiting, accepted, open, passed, ended }
    public let id: String
    public let what: NearWhat
    public let to: String
    public let name: String
    public let place: NearPlace
    public let stage: Stage
    /// `refused`, `expired`, `gone`, `left`, `stopped`, `session`, `failed`, `cancelled`, `format`, `done`.
    public let end: String?
    let ticket: String?
    private let raw: String
    /// Le format de la session qui vient ; vide : la Station ne le dit pas.
    private let image: String

    init?(_ o: [String: Any]) {
        guard let id = o["id"] as? String, let what = (o["what"] as? String).flatMap(NearWhat.init) else { return nil }
        self.id = id
        self.what = what
        to = o["to"] as? String ?? ""
        name = o["to_name"] as? String ?? ""
        place = (o["place"] as? String).flatMap(NearPlace.init) ?? .right
        stage = (o["state"] as? String).flatMap(Stage.init) ?? .ended
        end = o["end"] as? String
        ticket = o["ticket"] as? String
        image = (o["image"] as? [String: Any]).flatMap { try? JSONSerialization.data(withJSONObject: $0) }.map { String(decoding: $0, as: UTF8.self) } ?? ""
        raw = end == nil ? "" : (try? JSONSerialization.data(withJSONObject: o)).map { String(decoding: $0, as: UTF8.self) } ?? ""
    }

    /// L'image de la session se lit ici ; sinon, rien ne s'ouvre.
    var readable: Bool {
        guard let image = try? JSONSerialization.jsonObject(with: Data(image.utf8)) else { return true }
        let mine: [String: Any] = ["id": id, "what": what.rawValue, "state": "accepted", "image": image]
        return (try? Near.call(nil, "reads", ["mine": mine, "capabilities": SessionEngine.capabilitiesJSON(.current)])) as? Bool ?? true
    }

    /// Ce qu'on en dit une fois finie ; nul si c'était voulu.
    public func ending(_ computer: String) -> String? {
        guard end != nil, let mine = try? JSONSerialization.jsonObject(with: Data(raw.utf8)) else { return nil }
        return (try? Near.call(nil, "end", ["mine": mine, "computer": computer])) as? String
    }
}

/// Un appareil prêt à recevoir.
public struct NearDevice: Identifiable, Equatable, Sendable {
    public let id: String
    public let name: String
    /// Le code de l'appareil, quand deux portent le même nom.
    public let code: String?
    public let kind: String
    public let can: [NearWhat]
    public let busy: Bool

    /// « iPad », ou « iPad (KQ7M-4XPA) ».
    public var label: String { code.map { "\(name) (\($0))" } ?? name }

    init?(_ o: [String: Any]) {
        guard let id = o["id"] as? String else { return nil }
        self.id = id
        name = o["name"] as? String ?? ""
        code = o["code"] as? String
        kind = o["kind"] as? String ?? "other"
        can = (o["can"] as? [String] ?? []).compactMap(NearWhat.init)
        busy = o["busy"] as? Bool ?? false
    }

    /// Pour la vitrine et les essais.
    public init(id: String, name: String, kind: String, can: [NearWhat] = [.screen, .session, .window], busy: Bool = false) {
        (self.id, self.name, self.code, self.kind, self.can, self.busy) = (id, name, nil, kind, can, busy)
    }
}

/// L'écran fait pour cet appareil : à donner à la session (`Params.near`).
/// Porte un secret : jamais dans un journal.
public struct NearOpened: Sendable, CustomStringConvertible {
    public let id: String
    public let computerID: String
    public let computer: String
    public let place: NearPlace
    public let mode: SessionEngine.Mode
    public let what: NearWhat
    let json: String
    /// La session d'un autre appareil vient ici ; `live` : la regarder ; sinon, celui-ci devient un écran.
    public var moves: Bool { what == .session || what == .bring }

    public var description: String { "NearOpened(\(id), \(mode.width) × \(mode.height))" }

    init?(_ o: [String: Any], computerID: String, name: String) {
        guard let id = o["near"] as? String, let d = o["display"] as? [String: Any],
              let data = try? JSONSerialization.data(withJSONObject: o) else { return nil }
        func n(_ k: String) -> Int { (d[k] as? NSNumber)?.intValue ?? 0 }
        self.id = id
        self.computerID = computerID
        computer = name
        what = (o["what"] as? String).flatMap(NearWhat.init) ?? .screen
        place = (o["place"] as? String).flatMap(NearPlace.init) ?? .right
        mode = SessionEngine.Mode(width: n("width"), height: n("height"), refresh: n("refresh"))
        json = String(decoding: data, as: UTF8.self)
    }
}

#if DEBUG
extension NearOpened {
    /// Démonstration : un écran sans Station.
    public init?(demo id: String, computer: String, name: String, place: NearPlace) {
        self.init(["near": id, "place": place.rawValue, "display": ["width": 1920, "height": 1080, "refresh": 60]], computerID: computer, name: name)
    }
}
#endif

public struct NearError: Error, Equatable, Sendable {
    public let message: String
    public let kind: String
}

/// Un accord gardé (« Toujours accepter », « Ne plus demander »), pour les réglages de l'app.
public struct NearConsent: Identifiable, Equatable, Sendable {
    public let computer: String
    public let computerName: String
    public let from: NearWho?
    /// `display`, `adds`, `receive`, `give`, `live`, `window`.
    public let use: String
    /// « Ne plus demander ».
    public var never = false
    /// L'accord chez la Station ; nul quand elle ne répond pas.
    var agreement: String?
    public var id: String { "\(computer)|\(from?.id ?? "")|\(use)" }
}

public enum Near {
    /// Un texte du cœur : `nobody`, aucun appareil prêt.
    public static func word(_ key: String) -> String { (try? call(nil, "word", ["key": key])) as? String ?? key }

    @discardableResult
    static func call(_ console: OpaquePointer?, _ name: String, _ fields: [String: Any] = [:]) throws -> Any? {
        let data = try JSONSerialization.data(withJSONObject: fields.merging(["call": name]) { _, n in n })
        let answer = Core.take(kn_near(console, String(decoding: data, as: UTF8.self))) ?? "{}"
        let o = (try? JSONSerialization.jsonObject(with: Data(answer.utf8))) as? [String: Any] ?? [:]
        guard (o["code"] as? NSNumber)?.intValue == 0 else {
            throw NearError(message: o["error"] as? String ?? "", kind: o["kind"] as? String ?? "failed")
        }
        return o["value"].flatMap { $0 is NSNull ? nil : $0 }
    }

    static func json(_ hello: NearHello) -> String {
        var o: [String: Any] = ["device": ConsoleClient.thisDevice, "can": hello.can.map(\.rawValue)]
        if let m = hello.screen { o["screen"] = ["width": m.width, "height": m.height, "refresh": m.refresh, "hdr": hello.hdr] }
        return (try? JSONSerialization.data(withJSONObject: o)).map { String(decoding: $0, as: UTF8.self) } ?? "{}"
    }
}

/// L'attente du cœur ; se tait dès qu'elle est lâchée.
private final class NearWatch {
    private let raw: OpaquePointer

    /// Retenu par le cœur tant qu'il peut rappeler.
    private final class Box {
        let said: @Sendable (String, [String: Any]?) -> Void
        init(_ said: @escaping @Sendable (String, [String: Any]?) -> Void) { self.said = said }
    }

    init?(_ computers: [NearComputer], _ hello: NearHello, eye: Bool, said: @escaping @Sendable (String, [String: Any]?) -> Void) {
        let box = Unmanaged.passRetained(Box(said)).toOpaque()
        let made = Self.with(computers) { ids, consoles, count in
            kn_near_watch_start(ids, consoles, UInt(count), Near.json(hello), { userdata, computer, news in
                guard let userdata, let computer else { return }
                let o = news.flatMap { try? JSONSerialization.jsonObject(with: Data(String(cString: $0).utf8)) } as? [String: Any]
                Unmanaged<Box>.fromOpaque(userdata).takeUnretainedValue().said(String(cString: computer), o)
            }, box, { userdata in
                if let userdata { Unmanaged<Box>.fromOpaque(userdata).release() }
            })
        }
        guard let made else { return nil }
        raw = made
        if eye { kn_near_watch_shows_watchers(raw) }
    }

    deinit { kn_near_watch_free(raw) }

    func present(_ hello: NearHello) { kn_near_watch_present(raw, Near.json(hello)) }
    func look(_ on: Bool) { kn_near_watch_look(raw, on) }
    func computers(_ list: [NearComputer]) { Self.with(list) { kn_near_watch_computers(raw, $0, $1, UInt($2)) } }

    private static func with<T>(_ list: [NearComputer], _ body: (UnsafePointer<UnsafePointer<CChar>?>?, UnsafePointer<OpaquePointer?>?, Int) -> T) -> T {
        let ids = list.map { strdup($0.id) }
        defer { ids.forEach { free($0) } }
        // Les consoles du cœur sont partagées : l'attente garde la sienne.
        let consoles: [OpaquePointer?] = list.map { $0.console.withRaw { $0 } }
        return withExtendedLifetime(list) { body(ids.map { UnsafePointer($0) }, consoles, list.count) }
    }
}

/// L'écran en plus d'un ordinateur, vu d'une session ouverte sur lui.
public struct NearExtra: Equatable, Sendable {
    /// Son numéro chez Kyber.
    public let display: UInt32
    public let place: NearPlace
}

/// Où en est la session d'un autre appareil qui vient ici.
public enum Passage: Equatable, Sendable {
    case watching, taken
    /// Rien n'a changé là-bas ; pourquoi.
    case failed(String)
}

/// L'appareil en session sur un ordinateur, vu d'un autre.
public struct NearSession: Equatable, Sendable {
    /// Son numéro, pour lui demander quelque chose.
    public let id: String?
    /// Nul : il n'est pas permis de savoir lequel, seulement de demander.
    public let device: String?
    public let kind: String
    /// Déjà accepté : « Reprendre ici » ne pose pas de question.
    public let gives: Bool
    /// Il a accepté que cet appareil voie l'image d'ici ; ou on peut le lui demander.
    public let live: Bool
    public let sees: Bool

    init?(_ o: Any?) {
        guard let o = o as? [String: Any] else { return nil }
        id = o["id"] as? String
        (live, sees) = (o["live"] as? Bool ?? false, o["sees"] as? Bool ?? false)
        let name = o["name"] as? String ?? ""
        device = o["id"] is String && !name.isEmpty ? (o["code"] as? String).map { "\(name) (\($0))" } ?? name : nil
        kind = o["kind"] as? String ?? "other"
        gives = o["gives"] as? Bool ?? false
        if device == nil, o["can_ask"] as? Bool != true { return nil }
    }
    /// Pour la vitrine.
    public init(device: String?, kind: String = "laptop", gives: Bool = false, live: Bool = false, sees: Bool = false) { (id, self.device, self.kind, self.gives, self.live, self.sees) = (nil, device, kind, gives, live, sees) }
}

/// Un appareil qui prend la suite de la session d'ici.
public struct NearLeaving: Equatable, Sendable {
    public let id: String
    /// « iPad », ou « iPad (Max, KQ7M-4XPA) » quand le nom ne suffit pas.
    public let name: String

    public init(id: String, name: String) { (self.id, self.name) = (id, name) }
    init?(_ o: [String: Any]) {
        guard let id = o["id"] as? String else { return nil }
        let more = [o["person"], o["code"]].compactMap { $0 as? String }.joined(separator: ", "), name = o["name"] as? String ?? ""
        self.init(id: id, name: more.isEmpty ? name : "\(name) (\(more))")
    }
}

/// Ce qu'une app montre des appareils proches. Un seul par app.
@MainActor
public final class NearCenter: ObservableObject {
    public enum Answer: String { case always, once, no, never }

    /// La demande à montrer ; une à la fois.
    @Published public private(set) var request: NearRequest?
    /// Les appareils prêts, par ordinateur ; à jour tant que `look` est vrai.
    @Published public private(set) var devices: [String: [NearDevice]] = [:]
    /// Les demandes de cet appareil, par ordinateur, la dernière à la fin.
    @Published public private(set) var asked: [String: [NearAsk]] = [:]
    /// L'écran en plus de chaque ordinateur, de qui qu'il vienne : une session y
    /// fait passer le pointeur (`SessionEngine.extraDisplay`).
    @Published public private(set) var extras: [String: NearExtra] = [:]
    /// Qui est en session sur chaque ordinateur ; absent : personne, ou rien à lui demander.
    @Published public private(set) var sessions: [String: NearSession] = [:]
    /// Ses vrais changements : réécrire la même valeur ne réveille personne, et la page qui relit l'état après un départ ne tourne pas en rond.
    public var sessionChanges: AnyPublisher<[String: NearSession], Never> { $sessions.dropFirst().removeDuplicates().eraseToAnyPublisher() }
    /// Qui prend la suite de la session d'ici, par ordinateur : elle reste ici jusqu'à sa première image.
    @Published public private(set) var leaving: [String: NearLeaving] = [:]
    /// Qui regarde la session d'ici, par ordinateur : « pas d'œil, pas d'image ».
    @Published public private(set) var watchers: [String: [NearLeaving]] = [:]
    /// L'écran de cet ordinateur se prépare.
    @Published public private(set) var opening: String?
    /// Son nom, gardé du départ : il peut sortir de la liste pendant l'attente.
    public private(set) var openingName = ""
    /// Pourquoi rien ne s'est ouvert, dans la langue de l'app.
    @Published public var problem: String?

    public var onOpen: ((NearOpened) -> Void)?
    /// Cet ordinateur (son identifiant) a mis fin à ce que l'appareil recevait.
    public var onEnd: ((String) -> Void)?
    /// Une demande de passer la session, faite ici, finit sans aboutir : l'ordinateur, et pourquoi.
    public var onEnding: ((String, String) -> Void)?
    /// Une session commence sur cet ordinateur : l'app le dit, puis se referme d'elle-même.
    public var onLeaving: ((String) -> Void)?
    /// « Toujours accepter » est arrivé à l'ordinateur : l'app le confirme.
    public var onKept: ((NearRequest) -> Void)?
    /// Ce que chaque Station garde, une fois lu (`loadAgreements`).
    @Published private var agreements: [String: [NearConsent]] = [:]

    private let defaults: UserDefaults
    private static let key = "near.consents"
    private var watch: NearWatch?
    private var computers: [String: NearComputer] = [:]
    private var looking = false
    /// Chaque demande a sa réponse une fois, même si l'ordinateur la redit.
    private var answered: Set<String> = []
    /// Chaque jeton sert une fois : ouvert, ou rendu.
    private var spent: Set<String> = []
    private var receiving: [String: Set<String>] = [:]
    private var warned: Set<String> = []
    private var passages: Set<String> = []
    private var pending: Set<String> = []

    /// L'app montre, en session, un œil et le nom de qui la regarde.
    public var showsWatchers = false
    /// Un écran qui se prépare : au-delà, si l'ordinateur s'est tu, on n'attend plus.
    public static var patience = Duration.seconds(60)
    /// Ce délai qui passe ; l'essai tient l'horloge lui-même.
    static var sleeps: (Duration) async -> Void = { try? await Task.sleep(for: $0) }
    /// Chaque préparation a son numéro : la réponse d'une préparation abandonnée n'ouvre rien.
    private var turn = 0
    /// Combien de fois l'app est partie : une session qui s'ouvrait pendant ce temps est rendue.
    private var departures = 0
    /// La demande que cette préparation attend ; nul tant que l'ordinateur ne l'a pas nommée.
    private var own: String?
    private var limit: Task<Void, Never>?
    private var late = false
    /// Les ordinateurs qui ne répondent plus.
    private var quiet: Set<String> = []
    private var expiry: Task<Void, Never>?

    public init(defaults: UserDefaults = .standard) { self.defaults = defaults }

    @discardableResult
    private func prepares(_ id: String, _ name: String, own ask: String? = nil) -> Int {
        // Une seule à la fois : celle d'avant s'arrête aussi chez son ordinateur.
        if opening != nil { abandon() }
        turn += 1
        (openingName, own, late) = (name, ask, false)
        opening = id
        let mine = turn
        limit = Task { [weak self] in
            await Self.sleeps(Self.patience)
            guard let self, !Task.isCancelled, self.turn == mine else { return }
            self.late = true
            self.lapse()
        }
        return mine
    }

    /// Le temps est passé, et l'ordinateur ne parle plus, ou ne connaît pas la demande (redémarré entre-temps, il l'a
    /// oubliée). S'il la dit encore, un autre appareil réfléchit : la Station dira la fin.
    private func lapse() {
        guard late, let id = opening else { return }
        let silent = watch == nil || computers[id] == nil || quiet.contains(id)
        let known = own.map { a in spent.contains(a) || asked[id]?.contains { $0.id == a } == true } ?? false
        guard silent || !known else { return }
        let name = openingName
        abandon()
        problem = Near.word("expired").replacingOccurrences(of: "{device}", with: name)
    }

    /// La préparation est finie : ouverte, refusée ou ratée.
    private func settled() {
        turn += 1
        limit?.cancel()
        (own, late) = (nil, false)
        opening = nil
        if later != nil { Task { resume() } }
    }

    /// Un autre ordinateur demande, et son accord est gardé ; mais la personne attend déjà un écran : il passe après.
    private var later: NearRequest?
    private func resume() {
        guard opening == nil, let r = later else { return }
        later = nil
        // L'écran attendu s'est ouvert : l'autre n'aura pas l'appareil, même s'il redit sa demande.
        if taken { answered.insert(r.id) }
        guard !taken, r.until > Date(), let computer = computers[r.computerID] else { return }
        agrees(r, computer)
    }

    /// L'appareil est déjà un écran.
    private var taken: Bool { receiving.values.contains { !$0.isEmpty } }

    /// Un accord gardé répond pour la personne.
    private func agrees(_ r: NearRequest, _ computer: NearComputer) {
        answered.insert(r.id)
        // Avant la réponse : son jeton peut arriver le premier.
        if r.opens { prepares(computer.id, computer.name, own: r.id) }
        Task { await reply(r, computer, .always) }
    }

    /// « Annuler », l'app en arrière-plan : ce qui se préparait ne s'ouvrira pas, et l'ordinateur le sait.
    /// `all` : plus personne n'est là, l'ordinateur qui passait après attendra aussi.
    public func abandon(all: Bool = false) {
        if all { (later, departures) = (nil, departures + 1) }
        let (computer, ask) = (opening, own)
        settled()
        // Sans numéro encore, `send` la rend à sa réponse.
        if let computer, let ask { giveBack(computer, ask) }
    }

    /// L'app s'en va (arrière-plan, appareil verrouillé) : rien de ce qui arrive ensuite ne s'ouvre, une session non plus.
    public func leave() {
        departures += 1
        abandon()
        stop()
    }

    private func giveBack(_ computer: String, _ ask: String) {
        guard computers[computer] != nil else { return }
        spent.insert(ask)
        end(computer, ask)
    }

    // MARK: Au premier plan

    /// À chaque retour au premier plan, et quand les ordinateurs ou l'appareil changent.
    public func start(_ list: [NearComputer], _ hello: NearHello) {
        // En démonstration, seulement pour la Station d'essai déclarée (`NearDesk` ne donne qu'elle).
        guard RealNetwork.allowed || RealNetwork.trial != nil else { return }
        defer { lapse() }
        let known = computers
        computers = Dictionary(list.map { ($0.id, $0) }) { a, _ in a }
        guard let watch else {
            watch = NearWatch(list, hello, eye: showsWatchers) { [weak self] computer, news in
                // Décodé sur le fil du cœur ; les règles, sur celui de l'interface.
                nonisolated(unsafe) let news = news
                DispatchQueue.main.async { MainActor.assumeIsolated { self?.heard(computer, news) } }
            }
            if looking { watch?.look(true) }
            return
        }
        if known.mapValues({ ObjectIdentifier($0.console) }) != computers.mapValues({ ObjectIdentifier($0.console) }) { watch.computers(list) }
        watch.present(hello)
    }

    /// Plus personne à écouter. Ce que l'appareil reçoit continue ; ce qui se prépare attend encore : une lecture
    /// ratée ne l'annule pas (`abandon`).
    public func stop() {
        defer { lapse() }
        watch = nil
        (request, later) = (nil, nil)
        (devices, sessions) = (posed, [:])
    }

    public func look(_ on: Bool) {
        looking = on
        watch?.look(on)
        if !on { devices = posed }
    }

    private func heard(_ id: String, _ news: [String: Any]?) {
        guard watch != nil, let computer = computers[id] else { return }
        if news == nil { quiet.insert(id); lapse() } else { quiet.remove(id) }
        let ask = news?["ask"] as? [String: Any]
        devices[id] = (news?["devices"] as? [[String: Any]])?.compactMap(NearDevice.init) ?? (news == nil ? nil : devices[id])
        // Un ordinateur qui se tait un instant ne fait pas disparaître ce qui est en cours.
        if let news {
            asked[id] = (news["asked"] as? [[String: Any]] ?? []).compactMap(NearAsk.init)
            let extra = news["extra"] as? [String: Any]
            let seen = (extra?["display"] as? NSNumber).map { NearExtra(display: $0.uint32Value, place: (extra?["place"] as? String).flatMap(NearPlace.init) ?? .right) }
            if extras[id] != seen { extras[id] = seen }
            let there = NearSession(news["session"])
            if sessions[id] != there { sessions[id] = there }
            let watched = (news["watched"] as? [[String: Any]] ?? []).compactMap { w in
                NearLeaving(w).map { (live: w["what"] as? String == "live", who: $0) }
            }
            let next = watched.first { !$0.live }?.who, eyes = watched.filter(\.live).map(\.who)
            if watchers[id] ?? [] != eyes { watchers[id] = eyes }
            if leaving[id] != next { leaving[id] = next }
            let now = Set(news["receiving"] as? [String] ?? [])
            if let gone = receiving[id], !gone.isEmpty, gone.isDisjoint(with: now) { onEnd?(id) }
            receiving[id] = now.subtracting(passages)
            let leaving = Set(news["leaving"] as? [String] ?? []).intersection(now)
            if !leaving.isSubset(of: warned) { warned.formUnion(leaving); onLeaving?(id) }
        }
        for mine in asked[id] ?? [] where mine.what == .session || mine.what == .bring || mine.what == .live {
            // Un regard n'attend une réponse que si la personne l'a demandé (`send`) ; sa fin ordinaire ne se dit pas.
            if mine.stage != .ended { if mine.what != .live { pending.insert(mine.id) } }
            else if pending.remove(mine.id) != nil, mine.what != .live || ["refused", "expired", "gone"].contains(mine.end), let text = mine.ending(computer.name) { onEnding?(id, text) }
        }
        if let ask, let key = ask["id"] as? String, !answered.contains(key), let what = (ask["what"] as? String).flatMap(NearWhat.init) {
            let left = (ask["expires_in"] as? NSNumber)?.doubleValue ?? 60
            let r = NearRequest(id: key, what: what, place: (ask["place"] as? String).flatMap(NearPlace.init) ?? .right,
                                from: NearWho(ask["from"]), adds: ask["adds"] as? Bool ?? false, computerID: id, computer: computer.name, until: Date().addingTimeInterval(left),
                                stops: ask["stops"] as? [String] ?? [])
            if covers(computer, ask) {
                if r.opens, taken { answered.insert(key) } else if r.opens, opening != nil { later = r } else { agrees(r, computer) }
            } else if request == nil || request?.computerID == id {
                request = r
                expires(r)
            }
        } else if request?.computerID == id {
            request = nil
        }
        // Retirée là-bas pendant qu'elle attendait.
        if news != nil, let l = later, l.computerID == id, ask?["id"] as? String != l.id { later = nil }
        if news != nil { heed(computer); lapse() }
    }

    /// Les demandes de cet appareil, telles que l'ordinateur les dit : un jeton ouvre ou se rend, une fin se dit.
    private func heed(_ computer: NearComputer) {
        for a in asked[computer.id] ?? [] {
            let mine = opening == computer.id && own == a.id
            if a.ticket != nil {
                // L'ordinateur n'a pas encore nommé la demande que l'on attend : sa réponse dira si c'est elle.
                if a.what == .screen, opening == computer.id, own == nil { continue }
                // Un écran ne s'ouvre que si on l'attend toujours. « Reprendre ici » accepté là-bas, lui, arrive seul.
                if a.what != .screen || mine { open(a, computer) } else if !spent.contains(a.id) { giveBack(computer.id, a.id) }
            } else if mine, a.stage == .ended {
                settled()
                if let t = a.ending(computer.name) { problem = t }
            }
        }
    }

    /// Sans réponse à l'heure dite, la demande s'en va, même si l'ordinateur ne parle plus.
    private func expires(_ r: NearRequest) {
        expiry?.cancel()
        expiry = Task { [weak self] in
            try? await Task.sleep(for: .seconds(max(0, r.until.timeIntervalSinceNow) + 1))
            if let self, !Task.isCancelled, self.request == r { self.request = nil }
        }
    }

    // MARK: Répondre

    /// `id` : la demande à laquelle la personne répond ; une autre l'a remplacée, la réponse n'est pas pour elle.
    public func answer(_ answer: Answer, for id: String? = nil) {
        guard id == nil || id == request?.id else { return }
        guard let r = request else { return }
        request = nil
        // L'ordinateur n'est plus là, ou c'est une démonstration : la demande s'en va, rien ne part.
        guard let computer = computers[r.computerID] else {
            #if DEBUG
            if answer == .always { onKept?(r) }
            #endif
            return
        }
        answered.insert(r.id)
        if answer == .always { consents = (try? Near.call(nil, "give", subject(computer, r.json))) as? String ?? consents }
        // Oui : l'écran se prépare, et cela se voit.
        if answer == .always || answer == .once, r.opens { prepares(computer.id, computer.name, own: r.id) }
        Task { await reply(r, computer, answer, asked: true) }
    }

    /// `asked` : la personne vient de répondre ; faux, un accord gardé l'a fait pour elle.
    private func reply(_ r: NearRequest, _ computer: NearComputer, _ answer: Answer, asked: Bool = false) async {
        let yes = answer == .always || answer == .once, mineTurn = turn, here = departures
        do {
            let mine = try await computer.console.call { console -> NearAsk? in
                (try Near.call(console, "answer", ["ask": r.id, "reply": answer.rawValue]) as? [String: Any]).flatMap(NearAsk.init)
            }
            if answer == .always, asked { onKept?(r) }
            // Rendre sa session n'ouvre rien ici.
            guard let mine, yes, !r.adds else { return }
            if r.opens { return named(mine, computer, mineTurn) }
            guard mine.ticket != nil else { return }
            open(mine, computer, since: here)
        } catch {
            guard yes else { return }
            if !r.opens { tells(error) } else if turn == mineTurn { said(error) }
        }
    }

    /// L'ordinateur répond à la préparation `mineTurn`, et nomme la demande.
    private func named(_ mine: NearAsk?, _ computer: NearComputer, _ mineTurn: Int) {
        guard turn == mineTurn else {
            // Abandonnée pendant la réponse : rien ne s'ouvre, et l'ordinateur le sait.
            if let mine, !spent.contains(mine.id) { giveBack(computer.id, mine.id) }
            return
        }
        guard let mine else { return settled() }
        own = mine.id
        if mine.ticket != nil { return open(mine, computer) }
        // Quelqu'un d'autre est en session : il répond d'abord, et le jeton arrive avec les nouvelles, ou y est déjà.
        if mine.stage == .waiting { return heed(computer) }
        settled()
        if let t = mine.ending(computer.name) { problem = t }
    }

    // MARK: Demander

    /// Demande à un appareil ; `window` : la fenêtre à envoyer.
    public func ask(_ computer: String, to device: String, _ what: NearWhat, place: NearPlace = .right, window: String? = nil, quiet: Bool = false) {
        send(computer, ["to": device, "what": what.rawValue, "place": place.rawValue].merging(window.map { ["window": $0] } ?? [:]) { a, _ in a }, quiet: quiet)
    }

    /// « Reprendre ici » : à l'appareil en session, quel qu'il soit.
    public func bring(_ computer: String) { send(computer, ["what": NearWhat.bring.rawValue]) }

    /// La demande de « Reprendre ici », tant qu'on attend la réponse.
    public func bringing(_ computer: String) -> NearAsk? { asked[computer]?.last { $0.what == .bring && ($0.stage == .waiting || $0.stage == .accepted) } }

    /// « Voir en direct », que la personne vient de demander, tant qu'on attend la réponse.
    public func looking(_ computer: String) -> NearAsk? { asked[computer]?.last { $0.what == .live && $0.stage == .waiting && pending.contains($0.id) } }

    /// « Utiliser cet appareil comme écran » : rien à accepter.
    public func offer(_ computer: String, place: NearPlace) {
        send(computer, ["what": NearWhat.screen.rawValue, "place": place.rawValue])
    }

    private func send(_ id: String, _ fields: [String: String], quiet: Bool = false) {
        guard let computer = computers[id] else { return }
        if !quiet { problem = nil }
        // « Reprendre ici » n'a pas de `to` non plus : ce n'est pas un écran que l'on prépare.
        let offers = fields["to"] == nil && fields["what"] == NearWhat.screen.rawValue
        if offers { prepares(id, computer.name) }
        let mineTurn = turn, here = departures
        Task {
            do {
                let mine = try await computer.console.call { console -> NearAsk? in
                    (try Near.call(console, "ask", fields) as? [String: Any]).flatMap(NearAsk.init)
                }
                if offers { return named(mine, computer, mineTurn) }
                // Connue dès la réponse : un refus arrivé avant toute nouvelle se dit aussi.
                if let mine, mine.what == .session || mine.what == .bring || mine.what == .live && !quiet, mine.stage != .ended { pending.insert(mine.id) }
                if let mine, mine.ticket != nil { open(mine, computer, since: here) }
            } catch { if !offers { if !quiet { tells(error) } } else if turn == mineTurn { said(error) } }
        }
    }

    /// Annuler sa demande, retirer l'écran, ou s'arrêter.
    public func end(_ computer: String, _ ask: String) {
        guard let computer = computers[computer] else { return }
        receiving[computer.id]?.remove(ask)
        Task { try? await computer.console.call { _ = try Near.call($0, "stop", ["ask": ask]) } }
    }

    /// `since` : les départs comptés au geste de la personne ; l'app partie depuis, une session ne s'ouvre pas.
    private func open(_ mine: NearAsk, _ computer: NearComputer, since: Int? = nil) {
        guard let ticket = mine.ticket, spent.insert(mine.id).inserted else { return }
        let (id, name) = (computer.id, computer.name)
        if mine.what != .screen { return follow(mine, ticket, computer, since: since ?? departures) }
        if opening != id { prepares(id, name) }
        own = mine.id
        let mineTurn = turn
        Task {
            do {
                let opened = try await computer.console.call { console -> NearOpened? in
                    (try Near.call(console, "open", ["ticket": ticket]) as? [String: Any]).flatMap { NearOpened($0, computerID: id, name: name) }
                }
                guard turn == mineTurn else {
                    if let opened { end(id, opened.id) }
                    return
                }
                settled()
                if let opened {
                    receiving[id, default: []].insert(opened.id)
                    onOpen?(opened)
                }
            } catch { if turn == mineTurn { said(error) } }
        }
    }

    /// La session d'un autre appareil vient ici : rien ne se prépare, l'image arrive. Un écran attendu n'a plus de place.
    private func follow(_ mine: NearAsk, _ ticket: String, _ computer: NearComputer, since here: Int) {
        let (id, name, ask) = (computer.id, computer.name, mine.id)
        guard departures == here else { return giveBack(id, ask) }
        // Regarder ne prend pas l'accueil : un échec laisse la dernière image, sans rien dire.
        let live = mine.what == .live
        guard mine.readable else {
            pending.remove(ask)
            Task { try? await computer.console.call { _ = try Near.call($0, "unreadable", ["ask": ask]) } }
            if !live { onEnding?(id, Near.word("take_format")) }
            return
        }
        Task {
            do {
                let opened = try await computer.console.call { console -> NearOpened? in
                    (try Near.call(console, "open", ["ticket": ticket]) as? [String: Any]).flatMap { NearOpened($0, computerID: id, name: name) }
                }
                guard let opened else { return }
                guard departures == here else { return end(id, opened.id) }
                if opening != nil, !live { abandon(all: true) }
                // Il finit de lui-même, et la session reste : ce n'est pas un écran qui se retire.
                passages.insert(opened.id)
                onOpen?(opened)
            } catch { if !live { tells(error) } }
        }
    }

    private func said(_ error: Error) {
        settled()
        tells(error)
    }

    private func tells(_ error: Error) { problem = (error as? NearError)?.message ?? error.localizedDescription }

    // MARK: Accords

    private var consents: String {
        get { defaults.string(forKey: Self.key) ?? "" }
        set { defaults.set(newValue, forKey: Self.key); objectWillChange.send() }
    }

    private func subject(_ c: NearComputer, _ ask: [String: Any]) -> [String: Any] {
        ["consents": consents, "computer": c.fingerprint, "computer_name": c.name, "ask": ask]
    }

    private func covers(_ c: NearComputer, _ ask: [String: Any]) -> Bool {
        (try? Near.call(nil, "covers", subject(c, ask))) as? Bool ?? false
    }

    /// Pour « Appareils acceptés », dans les réglages de l'app : ce que garde
    /// chaque Station qui répond, et ce que l'app garde pour les autres.
    public var accepted: [NearConsent] {
        let o = (try? JSONSerialization.jsonObject(with: Data(consents.utf8))) as? [String: Any]
        // Un ordinateur éteint n'est plus lu : ce que l'app garde pour lui, et que « Retirer » efface ici.
        let here = watch == nil ? [:] : agreements.filter { computers[$0.key] != nil }
        let read = Set(here.keys.compactMap { computers[$0]?.fingerprint })
        let kept = (o?["given"] as? [[String: Any]] ?? []).compactMap { c in
            (c["computer"] as? String).map { NearConsent(computer: $0, computerName: c["computer_name"] as? String ?? "", from: NearWho(c["from"]), use: c["use"] as? String ?? "display") }
        }
        return here.sorted { $0.key < $1.key }.flatMap(\.value) + kept.filter { !read.contains($0.computer) }
    }

    /// Les réglages s'ouvrent : relire ce que gardent les Stations.
    public func loadAgreements() { for c in computers.values { Task { await load(c) } } }

    private func load(_ c: NearComputer) async {
        guard let list = try? await c.console.call({ try Near.call($0, "agreements") as? [[String: Any]] }) else { return }
        agreements[c.id] = list.filter { $0["given"] as? Bool == true }.compactMap { a in
            guard let id = a["id"] as? String, let use = a["use"] as? String else { return nil }
            return NearConsent(computer: c.fingerprint, computerName: c.name, from: NearWho(a["other"]), use: use, never: a["never"] as? Bool ?? false, agreement: id)
        }
    }

    /// Des deux côtés : l'app l'oublie, la Station arrête ce qu'il permettait.
    public func revoke(_ c: NearConsent) {
        consents = (try? Near.call(nil, "revoke", ["consents": consents, "computer": c.computer, "from": c.from?.json ?? NSNull(), "use": c.use])) as? String ?? consents
        guard let agreement = c.agreement, let computer = computers.values.first(where: { $0.fingerprint == c.computer }) else { return }
        agreements[computer.id]?.removeAll { $0.id == c.id }
        Task {
            do { try await computer.console.call { _ = try Near.call($0, "drop", ["agreement": agreement]) } } catch { said(error) }
            await load(computer)
        }
    }

    /// L'ordinateur est retiré de l'app.
    public func forget(fingerprint: String) {
        consents = (try? Near.call(nil, "forget", ["consents": consents, "computer": fingerprint])) as? String ?? consents
        for (id, c) in computers where c.fingerprint == fingerprint { agreements[id] = nil }
    }

    // MARK: Vitrine

    #if DEBUG
    public func show(request: NearRequest? = nil, devices: [String: [NearDevice]] = [:], sessions: [String: NearSession] = [:]) { (self.request, self.devices, posed, self.sessions) = (request, devices, devices, sessions) }
    /// Les appareils d'une démonstration : aucun ordinateur ne les redit.
    private var posed: [String: [NearDevice]] = [:]
    /// Une préparation jouée : l'écran arrive après ce délai, comme d'un ordinateur.
    public func pose(opening opened: NearOpened, after: Double) {
        let mine = prepares(opened.computerID, opened.computer)
        Task {
            try? await Task.sleep(for: .seconds(after))
            guard turn == mine else { return }
            settled()
            onOpen?(opened)
        }
    }
    /// Des accords gardés ici, comme ceux d'un ordinateur éteint.
    public func pose(accepted n: Int, computer: String, fingerprint: String) {
        consents = ""
        for i in 0 ..< n {
            let ask: [String: Any] = ["id": "\(i)", "what": "screen", "place": "right", "adds": false, "from": ["id": "appareil \(i)", "name": "Appareil \(i + 1)"]]
            consents = (try? Near.call(nil, "give", ["consents": consents, "computer": fingerprint, "computer_name": computer, "ask": ask])) as? String ?? consents
        }
    }
    #else
    private let posed: [String: [NearDevice]] = [:]
    #endif
}
