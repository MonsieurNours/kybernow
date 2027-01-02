// L'attente d'un écran de plus (KyberKit/NearCore.swift), par les vrais chemins : l'appel `ask`, puis les nouvelles.
import Combine
import Foundation

let station = Station.shared
var failed = 0
func check(_ ok: Bool, _ what: String) { print(ok ? "ok      \(what)" : "ÉCHEC   \(what)"); if !ok { failed += 1 } }

/// L'horloge de l'attente : les 60 secondes passent quand l'essai le dit, jamais d'elles-mêmes.
@MainActor enum Hand {
    private static var waiting: [CheckedContinuation<Void, Never>] = []
    static func take() { NearCenter.sleeps = { _ in await withCheckedContinuation { waiting.append($0) } } }
    static func passes() { let all = waiting; waiting = []; all.forEach { $0.resume() } }
}

/// Des réglages en mémoire : rien ne s'écrit sur ce Mac.
final class Kept: UserDefaults {
    private var all: [String: Any] = [:]
    override func string(forKey key: String) -> String? { all[key] as? String }
    override func set(_ value: Any?, forKey key: String) { all[key] = value }
}

@MainActor final class Bench {
    let near: NearCenter
    var opened: [String] = []
    let pc = NearComputer(id: "a", name: "Atelier", fingerprint: "AA", console: ConsoleClient())
    /// Un second ordinateur.
    let salon = NearComputer(id: "b", name: "Salon", fingerprint: "BB", console: ConsoleClient())

    init() {
        Hand.passes()
        station.reset()
        station.replies("open", ["near": "n1", "place": "left", "display": ["width": 1920, "height": 1080, "refresh": 60]])
        near = NearCenter(defaults: Kept())
        near.onOpen = { [weak self] in self?.opened.append($0.id) }
        start()
    }
    func start(_ list: [NearComputer]? = nil) { near.start(list ?? [pc], NearHello(screen: .init(width: 1920, height: 1080, refresh: 60), can: [.screen])) }
    func until(_ ok: () -> Bool) async -> Bool {
        for _ in 0 ..< 300 { if ok() { return true }; try? await Task.sleep(for: .milliseconds(5)) }
        return ok()
    }
    /// Le temps que tout ce qui est parti soit arrivé.
    /// Chaque appel passe par la file de son ordinateur, puis par le fil principal : on y passe derrière lui.
    /// Une réponse retenue bloque sa file : là seulement, un instant d'attente.
    func rest() async {
        if station.holds { try? await Task.sleep(for: .milliseconds(80)); return }
        for _ in 0 ..< 8 {
            for c in [pc.console, salon.console] { _ = try? await c.call { _ in 0 } }
            await withCheckedContinuation { c in DispatchQueue.main.async { c.resume() } }
        }
    }
    /// Le délai est passé.
    func sixty() async { Hand.passes(); await rest() }
    func says(_ news: [String: Any]?) async { station.says("a", news); await rest() }
    /// La télé se propose pendant la session d'un iPad : il doit répondre.
    func waits() async {
        station.replies("ask", mine("q1", "waiting"))
        near.offer("a", place: .left)
        _ = await until { station.heard.contains("ask") }
        await rest()
        await says(["asked": [mine("q1", "waiting")]])
    }
}
/// Comme la Station : `to` est l'appareil qui doit répondre, jamais vide.
func mine(_ id: String, _ state: String, ticket: String? = nil, end: String? = nil, what: String = "screen") -> [String: Any] {
    var o: [String: Any] = ["id": id, "what": what, "to": "k", "to_name": "iPad", "state": state, "place": "left"]
    o["ticket"] = ticket
    o["end"] = end
    return o
}
func asks(_ id: String) -> [String: Any] { ["ask": ["id": id, "what": "screen", "place": "left", "from": ["id": "k", "name": "iPad"], "expires_in": 60]] }
func count(_ call: String) -> Int { station.heard.filter { $0 == call }.count }

@MainActor func all() async {
    var b = Bench()
    await b.waits()
    check(b.near.opening == "a" && b.near.openingName == "Atelier", "l'attente se montre, avec le nom de l'ordinateur")
    for _ in 0 ..< 2 { await b.says(["asked": [mine("q1", "accepted", ticket: "t1")]]) }
    check(b.opened == ["n1"] && count("open t1") == 1 && b.near.opening == nil && count("stop q1") == 0, "l'autre appareil accepte : l'écran s'ouvre, une fois")

    b = Bench()
    await b.waits()
    b.near.abandon()
    await b.rest()
    check(b.near.opening == nil && count("stop q1") == 1, "annulée, la demande s'arrête aussi chez l'ordinateur")
    await b.says(["asked": [mine("q1", "accepted", ticket: "t1")]])
    check(b.opened.isEmpty && count("open t1") == 0 && b.near.opening == nil, "acceptée après l'annulation : rien ne s'ouvre")

    b = Bench()
    station.hold("ask", true)
    station.replies("ask", mine("q1", "accepted", ticket: "t1"))
    b.near.offer("a", place: .left)
    await b.rest()
    b.near.abandon()
    station.hold("ask", false)
    await b.rest()
    check(b.opened.isEmpty && count("open t1") == 0 && count("stop q1") == 1, "annulée avant la réponse : le jeton est rendu")

    b = Bench()
    await b.waits()
    b.near.abandon()
    b.near.stop()
    b.start()
    await b.says(["asked": [mine("q1", "accepted", ticket: "t1")]])
    check(b.opened.isEmpty && count("open t1") == 0 && count("stop q1") == 1, "passée en arrière-plan puis revenue : rien ne s'ouvre")
    await b.says(["asked": [mine("q0", "accepted", ticket: "t0")]])
    check(b.opened.isEmpty && count("stop q0") == 1, "le jeton d'une demande que l'app n'attend plus est rendu")

    b = Bench()
    await b.waits()
    await b.says(["asked": [mine("q1", "ended", end: "refused")]])
    check(b.near.opening == nil && b.near.problem == "refused iPad", "refusée : l'attente cesse et le dit (\(b.near.problem ?? "rien"))")
    b.near.problem = nil
    await b.says(["asked": [mine("q1", "ended", end: "refused")]])
    check(b.near.problem == nil, "une seule fois")

    b = Bench()
    station.replies("ask", mine("q1", "ended", end: "refused"))
    b.near.offer("a", place: .left)
    await b.rest()
    check(b.near.opening == nil && b.near.problem == "refused iPad", "refusée d'emblée : pareil")

    b = Bench()
    station.hold("ask", true)
    station.replies("ask", mine("q1", "waiting"))
    b.near.offer("a", place: .left)
    await b.rest()
    await b.says(["asked": [mine("q1", "accepted", ticket: "t1")]])
    check(count("stop q1") == 0 && b.near.opening == "a", "le jeton avant la réponse : il attend")
    station.hold("ask", false)
    await b.rest()
    check(b.opened == ["n1"] && count("open t1") == 1, "puis il sert")

    b = Bench()
    await b.waits()
    b.near.abandon()
    station.replies("ask", mine("q2", "waiting"))
    b.near.offer("a", place: .left)
    await b.rest()
    await b.says(["asked": [mine("q1", "accepted", ticket: "t1"), mine("q2", "waiting")]])
    check(b.opened.isEmpty && b.near.opening == "a" && count("open t1") == 0, "le jeton d'avant n'ouvre pas la demande d'après")
    await b.says(["asked": [mine("q2", "accepted", ticket: "t2")]])
    check(b.opened == ["n1"] && count("open t2") == 1, "elle s'ouvre avec le sien")

    b = Bench()
    await b.waits()
    b.near.stop()
    check(b.near.opening == "a" && count("stop q1") == 0, "une lecture ratée n'annule rien")
    b.start()
    await b.says(["asked": [mine("q1", "accepted", ticket: "t1")]])
    check(b.opened == ["n1"], "l'ordinateur revient : l'écran s'ouvre")

    b = Bench()
    await b.waits()
    await b.says(nil)
    check(b.near.opening == "a", "l'ordinateur se tait un instant : l'attente continue jusqu'à son délai")
    b = Bench()
    await b.waits()
    await b.sixty()
    check(b.near.opening == "a" && b.near.problem == nil, "l'ordinateur parle encore : l'attente continue")
    await b.says(nil)
    check(b.near.opening == nil && b.near.problem == "expired Atelier" && count("stop q1") == 1, "il se tait : l'attente s'arrête, et le dit")

    b = Bench()
    await b.waits()
    await b.says(nil)
    await b.says(["asked": []])
    check(b.near.opening == "a" && b.near.problem == nil, "l'ordinateur redémarre : l'attente continue jusqu'à son délai")
    await b.sixty()
    check(b.near.opening == nil && b.near.problem == "expired Atelier", "redémarré, il a oublié la demande : l'attente s'arrête, et le dit")
    b = Bench()
    await b.waits()
    await b.sixty()
    await b.says(["asked": []])
    check(b.near.opening == nil && b.near.problem == "expired Atelier", "pareil s'il l'oublie après le délai")

    // Deux ordinateurs ; « Salon » a un accord gardé.
    func two() async {
        b = Bench()
        b.start([b.pc, b.salon])
        station.replies("answer", mine("r0", "ended", end: "stopped"))
        station.says("b", asks("r0")); await b.rest()
        b.near.answer(.always, for: "r0"); await b.rest()
        b.near.problem = nil
        await b.waits()
        station.replies("answer", mine("r1", "accepted", ticket: "t9"))
        station.says("b", asks("r1")); await b.rest()
    }
    await two()
    check(b.near.opening == "a" && count("stop q1") == 0 && count("answer r1") == 0, "un accord gardé d'un autre ordinateur ne coupe pas l'écran attendu")
    await b.says(["asked": [mine("q1", "accepted", ticket: "t1")]])
    check(b.opened == ["n1"] && count("open t1") == 1 && count("answer r1") == 0, "l'écran attendu s'ouvre, l'autre n'aura pas l'appareil")
    station.says("b", asks("r1")); await b.rest()
    check(count("answer r1") == 0 && b.near.opening == nil && b.opened == ["n1"], "il redit sa demande : rien ne part")
    station.says("b", asks("r2")); await b.rest()
    check(count("answer r2") == 0 && b.near.opening == nil, "une nouvelle demande pendant l'écran non plus")
    await two()
    await b.says(["asked": [mine("q1", "accepted", ticket: "t1")]])
    await b.says(["receiving": []])
    station.says("b", asks("r1")); await b.rest()
    check(count("answer r1") == 0 && b.near.opening == nil, "l'écran fini, la vieille demande n'ouvre rien")
    await two()
    b.near.abandon()
    await b.rest()
    check(count("stop q1") == 1 && count("answer r1") == 1 && count("open t9") == 1, "annulé, c'est au tour de l'autre ordinateur")
    await two()
    b.near.abandon(all: true)
    await b.rest()
    check(b.near.opening == nil && count("answer r1") == 0, "l'appareil s'endort : personne ne passe")
    await two()
    station.says("b", [:]); await b.rest()
    b.near.abandon()
    await b.rest()
    check(b.near.opening == nil && count("answer r1") == 0, "l'autre ordinateur a renoncé entre-temps : rien ne s'ouvre")

    b = Bench()
    station.hold("answer", true)
    station.replies("answer", mine("r1", "accepted", ticket: "t1"))
    await b.says(asks("r1"))
    b.near.answer(.always, for: "r1")
    await b.says(["asked": [mine("r1", "accepted", ticket: "t1")]])
    station.hold("answer", false)
    await b.rest()
    check(b.opened == ["n1"] && count("open t1") == 1 && count("stop r1") == 0, "demande acceptée, jeton avant la réponse : ouverte une fois")
    b.opened = []
    station.hold("answer", true)
    station.replies("answer", mine("r2", "accepted", ticket: "t2"))
    await b.says(asks("r2"))
    await b.says(["asked": [mine("r2", "accepted", ticket: "t2")]])
    station.hold("answer", false)
    await b.rest()
    check(b.near.request == nil && b.opened == ["n1"] && count("open t2") == 1 && count("stop r2") == 0, "pareil avec un accord gardé")

    b = Bench()
    station.replies("answer", mine("r1", "waiting"))
    await b.says(asks("r1"))
    b.near.answer(.once, for: "r1")
    await b.rest()
    check(b.near.opening == "a", "un autre appareil doit encore accepter : l'attente continue")
    await b.says(["asked": [mine("r1", "accepted", ticket: "t1")]])
    check(b.opened == ["n1"], "il accepte : l'écran s'ouvre")

    b = Bench()
    await b.says(["asked": [mine("s1", "accepted", ticket: "t1", what: "bring")]])
    check(b.opened == ["n1"] && count("stop s1") == 0, "« Reprendre ici » accepté là-bas s'ouvre seul")
    check(b.near.opening == nil, "et ne se fait pas passer pour un écran qui se prépare")

    // La même, du bouton jusqu'à l'image : elle n'est pas un écran que l'on prépare, et rien ne l'arrête.
    b = Bench()
    var asked = mine("s1", "waiting", what: "bring")
    (asked["to"], asked["to_name"]) = ("", "")
    station.replies("ask", asked)
    station.replies("open", ["near": "n1", "what": "bring", "display": ["width": 1920, "height": 1080, "refresh": 60]])
    b.near.bring("a")
    await b.rest()
    check(b.near.opening == nil && count("ask") == 1, "« Reprendre ici » ne montre pas un écran qui se prépare")
    await b.says(["asked": [asked]])
    for _ in 0 ..< 2 { await b.says(["asked": [mine("s1", "accepted", ticket: "t1", what: "bring")]]) }
    await b.sixty()
    check(b.opened == ["n1"] && count("open t1") == 1 && !station.heard.contains { $0.hasPrefix("stop") }, "elle s'ouvre, et rien ne l'arrête : \(station.heard)")

    // Refusée avant la première nouvelle : cela se dit quand même, une fois.
    b = Bench()
    var ends: [String] = []
    b.near.onEnding = { _, text in ends.append(text) }
    station.replies("ask", asked)
    b.near.bring("a")
    await b.rest()
    for _ in 0 ..< 2 { await b.says(["asked": [mine("s1", "ended", end: "refused", what: "bring")]]) }
    check(ends.count == 1, "un refus très rapide se dit, une fois : \(ends)")

    // Déjà acceptée là-bas : le jeton vient avec la réponse.
    b = Bench()
    station.replies("ask", mine("s1", "accepted", ticket: "t1", what: "bring"))
    b.near.bring("a")
    await b.rest()
    check(b.opened == ["n1"] && !station.heard.contains { $0.hasPrefix("stop") }, "accord gardé : elle s'ouvre tout de suite")

    // L'app passe en arrière-plan pendant l'ouverture : rien ne s'ouvre, et l'ordinateur le sait.
    b = Bench()
    station.hold("open", true)
    station.replies("ask", mine("s1", "accepted", ticket: "t1", what: "bring"))
    b.near.bring("a")
    await b.rest()
    b.near.leave()
    station.hold("open", false)
    await b.rest()
    check(b.opened.isEmpty && count("stop n1") == 1, "partie pendant l'ouverture : rien ne s'ouvre")

    // Partie plus tôt, avant même la réponse de l'ordinateur : pareil, et la demande est rendue.
    b = Bench()
    station.hold("ask", true)
    station.replies("ask", mine("s1", "accepted", ticket: "t1", what: "bring"))
    b.near.bring("a")
    await b.rest()
    b.near.leave()
    station.hold("ask", false)
    await b.rest()
    check(b.opened.isEmpty && count("open t1") == 0 && count("stop s1") == 1, "partie avant la réponse : rien ne s'ouvre non plus")

    // La page du départ relit l'état à chaque changement. Plus aucun ordinateur : elle le fait une fois, pas sans fin.
    b = Bench()
    await b.says(["session": ["id": "k", "name": "iPad"]])
    check(b.near.sessions["a"] != nil, "un autre appareil est en session")
    var reads = 0
    let page = b.near.sessionChanges.receive(on: DispatchQueue.main).sink { [near = b.near] _ in
        reads += 1
        if reads < 20 { DispatchQueue.main.async { MainActor.assumeIsolated { near.stop() } } }
    }
    b.near.stop()
    for _ in 0 ..< 5 { await b.rest() }
    page.cancel()
    check(reads == 1, "la page du départ ne tourne pas en rond : \(reads)")

    // « Voir en direct », demandé par la personne : on attend, et un refus se dit. Demandé par l'app : rien ne se dit.
    for quiet in [false, true] {
        b = Bench()
        var said: [String] = []
        b.near.onEnding = { _, text in said.append(text) }
        station.replies("ask", mine("v1", "waiting", what: "live"))
        b.near.ask("a", to: "k", .live, quiet: quiet)
        await b.rest()
        await b.says(["asked": [mine("v1", "waiting", what: "live")]])
        check((b.near.looking("a") != nil) == !quiet, quiet ? "l'app redemande l'image : l'accueil n'en dit rien" : "« Voir en direct » : l'accueil dit qu'il attend")
        await b.says(["asked": [mine("v1", "ended", end: "refused", what: "live")]])
        check(said.count == (quiet ? 0 : 1) && b.near.problem == nil, quiet ? "refusée, rien ne s'affiche" : "refusée, cela se dit : \(said)")
    }

    // Deux « iPad » regardent : on les distingue.
    b = Bench()
    await b.says(["watched": [["id": "1", "what": "live", "name": "iPad", "code": "KQ7M-4XPA"], ["id": "2", "what": "live", "name": "iPad", "person": "Max", "code": "AAAA-BBBB"], ["id": "3", "what": "live", "name": "Télé"]]])
    check(b.near.watchers["a"]?.map(\.name) == ["iPad (KQ7M-4XPA)", "iPad (Max, AAAA-BBBB)", "Télé"], "l'œil nomme chacun : \(b.near.watchers["a"]?.map(\.name) ?? [])")

    // Une session qui arrive pendant qu'un écran se prépare : elle prend la place, et l'écran est rendu.
    b = Bench()
    await b.waits()
    await b.says(["asked": [mine("q1", "waiting"), mine("s1", "accepted", ticket: "t2", what: "bring")]])
    check(b.opened == ["n1"] && b.near.opening == nil && count("stop q1") == 1, "la session passe devant l'écran attendu")

    // Son image ne se lit pas ici : rien ne s'ouvre, l'ordinateur le sait, et la personne aussi.
    b = Bench()
    var said: [String] = []
    b.near.onEnding = { _, text in said.append(text) }
    var far = mine("s1", "accepted", ticket: "t1", what: "bring")
    far["image"] = ["codec": "av1", "yuv444": false, "hdr": false]
    for _ in 0 ..< 2 { await b.says(["asked": [far]]) }
    await b.says(["asked": [mine("s1", "ended", end: "format", what: "bring")]])
    check(b.opened.isEmpty && count("open t1") == 0 && count("unreadable s1") == 1 && said.count == 1, "un format illisible ne s'ouvre pas, et se dit une fois : \(said)")

    b = Bench()
    station.replies("answer", mine("r1", "ended", end: "stopped"))
    station.replies("agreements", [["id": "g1", "use": "display", "given": true, "other": ["id": "k", "name": "iPad"]]])
    await b.says(asks("r1"))
    b.near.answer(.always, for: "r1")
    b.near.loadAgreements()
    await b.rest()
    check(b.near.accepted.map(\.agreement) == ["g1"], "l'accord que garde la Station")
    b.start([NearComputer(id: "b", name: "Salon", fingerprint: "BB", console: ConsoleClient())])
    check(b.near.accepted.count == 1 && b.near.accepted[0].agreement == nil, "l'ordinateur s'éteint : celui que garde l'app")
    if let c = b.near.accepted.first { b.near.revoke(c) }
    check(b.near.accepted.isEmpty, "« Retirer » l'efface")
    b = Bench()
    station.replies("agreements", [["id": "g1", "use": "display", "given": true, "other": ["id": "k", "name": "iPad"]]])
    b.near.loadAgreements()
    await b.rest()
    b.near.forget(fingerprint: "AA")
    check(b.near.accepted.isEmpty, "l'ordinateur retiré de l'app emporte ses accords")
}

Hand.take()
await all()
print(failed == 0 ? "Tout est bon." : "\(failed) échec(s)")
exit(failed == 0 ? 0 : 1)
