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
//   near.onOpen                           ouvrir la session (`Params.near`)
//   near.onEnd                            l'ordinateur y a mis fin
//   near.onLeaving                        une session commence : l'écran va se retirer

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

    public init(id: String, what: NearWhat, place: NearPlace, from: NearWho?, adds: Bool = false, computerID: String, computer: String, until: Date) {
        (self.id, self.what, self.place, self.from, self.adds, self.computerID, self.computer, self.until) = (id, what, place, from, adds, computerID, computer, until)
        let ask = Self.json(id, what, place, from, adds)
        let words = (try? Near.call(nil, "words", ["ask": ask, "computer": computer])) as? [String] ?? []
        (title, text, origin) = (words.first ?? computer, words.count > 1 ? words[1] : "", words.count > 2 ? words[2] : "")
    }

    var json: [String: Any] { Self.json(id, what, place, from, adds) }
    private static func json(_ id: String, _ what: NearWhat, _ place: NearPlace, _ from: NearWho?, _ adds: Bool) -> [String: Any] {
        ["id": id, "what": what.rawValue, "place": place.rawValue, "from": from?.json ?? NSNull(), "adds": adds]
    }

    public static func == (a: Self, b: Self) -> Bool { a.id == b.id && a.computerID == b.computerID }
}

/// Une demande faite par cet appareil.
public struct NearAsk: Identifiable, Equatable, Sendable {
    public enum Stage: String, Sendable { case waiting, accepted, open, ended }
    public let id: String
    public let what: NearWhat
    public let to: String
    public let name: String
    public let place: NearPlace
    public let stage: Stage
    /// `refused`, `expired`, `gone`, `left`, `stopped`, `session`, `failed`, `cancelled`.
    public let end: String?
    let ticket: String?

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
    }

    /// Ce qu'on en dit une fois finie ; nul si c'était voulu.
    public var ending: String? {
        guard let end else { return nil }
        return (try? Near.call(nil, "end", ["end": end, "device": name])) as? String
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
    let json: String

    public var description: String { "NearOpened(\(id), \(mode.width) × \(mode.height))" }

    init?(_ o: [String: Any], computerID: String, name: String) {
        guard let id = o["near"] as? String, let d = o["display"] as? [String: Any],
              let data = try? JSONSerialization.data(withJSONObject: o) else { return nil }
        func n(_ k: String) -> Int { (d[k] as? NSNumber)?.intValue ?? 0 }
        self.id = id
        self.computerID = computerID
        computer = name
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

    init?(_ computers: [NearComputer], _ hello: NearHello, said: @escaping @Sendable (String, [String: Any]?) -> Void) {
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
    /// L'écran de cet ordinateur se prépare.
    @Published public private(set) var opening: String?
    /// Pourquoi rien ne s'est ouvert, dans la langue de l'app.
    @Published public var problem: String?

    public var onOpen: ((NearOpened) -> Void)?
    /// Cet ordinateur (son identifiant) a mis fin à ce que l'appareil recevait.
    public var onEnd: ((String) -> Void)?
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
    private var receiving: [String: Set<String>] = [:]
    private var warned: Set<String> = []

    /// Un écran qui se prépare : au-delà, l'ordinateur a disparu.
    public static var patience = Duration.seconds(60)
    /// Chaque préparation a son numéro : la réponse d'une préparation abandonnée n'ouvre rien.
    private var turn = 0
    private var limit: Task<Void, Never>?
    private var expiry: Task<Void, Never>?

    public init(defaults: UserDefaults = .standard) { self.defaults = defaults }

    @discardableResult
    private func prepares(_ id: String, _ name: String) -> Int {
        turn += 1
        opening = id
        limit?.cancel()
        let mine = turn
        limit = Task { [weak self] in
            try? await Task.sleep(for: Self.patience)
            guard let self, !Task.isCancelled, self.turn == mine else { return }
            self.abandon()
            self.problem = Near.word("expired").replacingOccurrences(of: "{device}", with: name)
        }
        return mine
    }

    /// « Annuler », la liste des ordinateurs qui s'en va, l'app en arrière-plan : ce qui se préparait ne s'ouvrira pas.
    public func abandon() {
        turn += 1
        limit?.cancel()
        opening = nil
    }

    // MARK: Au premier plan

    /// À chaque retour au premier plan, et quand les ordinateurs ou l'appareil changent.
    public func start(_ list: [NearComputer], _ hello: NearHello) {
        guard RealNetwork.allowed else { return }
        let known = computers
        computers = Dictionary(list.map { ($0.id, $0) }) { a, _ in a }
        guard let watch else {
            watch = NearWatch(list, hello) { [weak self] computer, news in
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

    /// L'app n'est plus au premier plan. Ce que l'appareil reçoit continue.
    public func stop() {
        abandon()
        watch = nil
        request = nil
        devices = posed
    }

    public func look(_ on: Bool) {
        looking = on
        watch?.look(on)
        if !on { devices = posed }
    }

    private func heard(_ id: String, _ news: [String: Any]?) {
        guard watch != nil, let computer = computers[id] else { return }
        let ask = news?["ask"] as? [String: Any]
        devices[id] = (news?["devices"] as? [[String: Any]])?.compactMap(NearDevice.init) ?? (news == nil ? nil : devices[id])
        // Un ordinateur qui se tait un instant ne fait pas disparaître ce qui est en cours.
        if let news {
            asked[id] = (news["asked"] as? [[String: Any]] ?? []).compactMap(NearAsk.init)
            let extra = news["extra"] as? [String: Any]
            let seen = (extra?["display"] as? NSNumber).map { NearExtra(display: $0.uint32Value, place: (extra?["place"] as? String).flatMap(NearPlace.init) ?? .right) }
            if extras[id] != seen { extras[id] = seen }
            let now = Set(news["receiving"] as? [String] ?? [])
            if let gone = receiving[id], !gone.isEmpty, gone.isDisjoint(with: now) { onEnd?(id) }
            receiving[id] = now
            let leaving = Set(news["leaving"] as? [String] ?? []).intersection(now)
            if !leaving.isSubset(of: warned) { warned.formUnion(leaving); onLeaving?(id) }
        }
        if let ask, let key = ask["id"] as? String, !answered.contains(key), let what = (ask["what"] as? String).flatMap(NearWhat.init) {
            let left = (ask["expires_in"] as? NSNumber)?.doubleValue ?? 60
            let r = NearRequest(id: key, what: what, place: (ask["place"] as? String).flatMap(NearPlace.init) ?? .right,
                                from: NearWho(ask["from"]), adds: ask["adds"] as? Bool ?? false, computerID: id, computer: computer.name, until: Date().addingTimeInterval(left))
            if covers(computer, ask) {
                answered.insert(key)
                Task { await reply(r, computer, .always) }
            } else if request == nil || request?.computerID == id {
                request = r
                expires(r)
            }
        } else if request?.computerID == id {
            request = nil
        }
        // « Reprendre ici » accepté là-bas : le jeton arrive à celui qui demande.
        if let ready = asked[id]?.first(where: { $0.stage == .accepted && $0.ticket != nil && !answered.contains($0.id) }) {
            answered.insert(ready.id)
            Task { await open(ready, computer) }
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
        #if DEBUG
        // Démonstration : la demande s'en va, rien ne part.
        if !RealNetwork.allowed {
            let r = request
            request = nil
            if answer == .always, let r { onKept?(r) }
            return
        }
        #endif
        guard let r = request, let computer = computers[r.computerID] else { return }
        request = nil
        answered.insert(r.id)
        if answer == .always { consents = (try? Near.call(nil, "give", subject(computer, r.json))) as? String ?? consents }
        // Oui : l'écran se prépare, et cela se voit.
        if answer == .always || answer == .once, !r.adds, r.what == .screen { prepares(computer.id, computer.name) }
        Task { await reply(r, computer, answer, asked: true) }
    }

    /// `asked` : la personne vient de répondre ; faux, un accord gardé l'a fait pour elle.
    private func reply(_ r: NearRequest, _ computer: NearComputer, _ answer: Answer, asked: Bool = false) async {
        let yes = answer == .always || answer == .once, mineTurn = turn
        do {
            let mine = try await computer.console.call { console -> NearAsk? in
                (try Near.call(console, "answer", ["ask": r.id, "reply": answer.rawValue]) as? [String: Any]).flatMap(NearAsk.init)
            }
            if answer == .always, asked { onKept?(r) }
            // Rendre sa session n'ouvre rien ici.
            if let mine, yes, mine.ticket != nil {
                // Abandonné pendant la réponse : rien ne s'ouvre, et l'ordinateur le sait.
                if !r.adds, turn != mineTurn { return end(computer.id, mine.id) }
                await open(mine, computer)
            } else if yes, !r.adds, turn == mineTurn { abandon() }
        } catch { if yes, turn == mineTurn { said(error) } }
    }

    // MARK: Demander

    /// Demande à un appareil ; `window` : la fenêtre à envoyer.
    public func ask(_ computer: String, to device: String, _ what: NearWhat, place: NearPlace = .right, window: String? = nil) {
        send(computer, ["to": device, "what": what.rawValue, "place": place.rawValue].merging(window.map { ["window": $0] } ?? [:]) { a, _ in a })
    }

    /// « Utiliser cet appareil comme écran » : rien à accepter.
    public func offer(_ computer: String, place: NearPlace) {
        send(computer, ["what": NearWhat.screen.rawValue, "place": place.rawValue])
    }

    private func send(_ id: String, _ fields: [String: String]) {
        guard let computer = computers[id] else { return }
        problem = nil
        let offers = fields["to"] == nil
        if offers { prepares(id, computer.name) }
        let mineTurn = turn
        Task {
            do {
                let mine = try await computer.console.call { console -> NearAsk? in
                    (try Near.call(console, "ask", fields) as? [String: Any]).flatMap(NearAsk.init)
                }
                if offers, turn != mineTurn {
                    if let mine { answered.insert(mine.id); end(id, mine.id) }
                    return
                }
                guard let mine else { return }
                if mine.ticket != nil, answered.insert(mine.id).inserted { await open(mine, computer) }
            } catch { if !offers || turn == mineTurn { said(error) } }
        }
    }

    /// Annuler sa demande, retirer l'écran, ou s'arrêter.
    public func end(_ computer: String, _ ask: String) {
        guard let computer = computers[computer] else { return }
        receiving[computer.id]?.remove(ask)
        Task { try? await computer.console.call { _ = try Near.call($0, "stop", ["ask": ask]) } }
    }

    private func open(_ mine: NearAsk, _ computer: NearComputer) async {
        guard let ticket = mine.ticket else { return }
        let (id, name) = (computer.id, computer.name)
        let mineTurn = opening == id ? turn : prepares(id, name)
        do {
            let opened = try await computer.console.call { console -> NearOpened? in
                (try Near.call(console, "open", ["ticket": ticket]) as? [String: Any]).flatMap { NearOpened($0, computerID: id, name: name) }
            }
            guard turn == mineTurn else {
                if let opened { end(id, opened.id) }
                return
            }
            abandon()
            if let opened {
                receiving[id, default: []].insert(opened.id)
                onOpen?(opened)
            }
        } catch { if turn == mineTurn { said(error) } }
    }

    private func said(_ error: Error) {
        abandon()
        problem = (error as? NearError)?.message ?? error.localizedDescription
    }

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
        let read = Set(agreements.keys.compactMap { computers[$0]?.fingerprint })
        let kept = (o?["given"] as? [[String: Any]] ?? []).compactMap { c in
            (c["computer"] as? String).map { NearConsent(computer: $0, computerName: c["computer_name"] as? String ?? "", from: NearWho(c["from"]), use: c["use"] as? String ?? "display") }
        }
        return agreements.sorted { $0.key < $1.key }.flatMap(\.value) + kept.filter { !read.contains($0.computer) }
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
    }

    // MARK: Vitrine

    #if DEBUG
    public func show(request: NearRequest? = nil, devices: [String: [NearDevice]] = [:]) { (self.request, self.devices, posed) = (request, devices, devices) }
    /// Les appareils d'une démonstration : aucun ordinateur ne les redit.
    private var posed: [String: [NearDevice]] = [:]
    /// Une préparation jouée : l'écran arrive après ce délai, comme d'un ordinateur.
    public func pose(opening opened: NearOpened, after: Double) {
        let mine = prepares(opened.computerID, opened.computer)
        Task {
            try? await Task.sleep(for: .seconds(after))
            guard turn == mine else { return }
            abandon()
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
