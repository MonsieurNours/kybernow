import Foundation

enum ConsoleError: Error { case http(Int, String), network(String), certificateChanged }
struct Candidate: Equatable { var name: String, address: String, port: UInt16, expected: String? }
enum Fingerprint { static func same(_ a: String?, _ b: String?) -> Bool { a != nil && a == b } }

final class Fake {
    nonisolated(unsafe) static var at: [String: Fake] = [:]
    /// À qui une demande est partie, dans l'ordre.
    nonisolated(unsafe) static var asked: [String] = []
    var print = "AA", old = false, request: Error?, status: [ConsoleClient.PairState] = [.pending], polls = 0
}
struct ConsoleClient {
    enum PairState: Equatable { case pending, refused, expired, accepted(username: String, password: String) }
    enum PairAsk: Equatable { case ready(id: String, code: String, fingerprint: String), old(fingerprint: String) }
    let host: String, pinned: String?
    init(host: String, port: UInt16, username: String, password: String, fingerprint: String?) { (self.host, pinned) = (host, fingerprint) }
    var fingerprint: String? { Fake.at[host]?.print }
    func pairAsk(compared: Bool) async throws -> PairAsk {
        Fake.asked.append(host)
        guard let f = Fake.at[host] else { throw ConsoleError.network("") }
        if let e = f.request { throw e }
        if f.old, !(compared && pinned == f.print) { return .old(fingerprint: f.print) }
        return .ready(id: host, code: "482913", fingerprint: f.print)
    }
    func pairStatus(_ id: String) async throws -> PairState {
        guard let f = Fake.at[host] else { throw ConsoleError.network("") }
        f.polls += 1
        return f.status.count > 1 ? f.status.removeFirst() : f.status[0]
    }
}

var bad = 0
func check(_ ok: Bool, _ what: String) { if !ok { bad += 1; print("ÉCHEC : \(what)") } }
func pc(_ n: Int, _ expected: String? = "AA") -> Candidate { Candidate(name: "PC \(n)", address: "192.0.2.\(n)", port: 9443, expected: expected) }

Task { @MainActor in
    func settle() async { try? await Task.sleep(for: .milliseconds(60)) }
    @MainActor func fresh() -> PairOne {
        Fake.asked = []
        Fake.at = Dictionary(uniqueKeysWithValues: (1 ... 3).map { ("192.0.2.\($0)", Fake()) })
        let p = PairOne(); p.pace = .milliseconds(5); return p
    }

    var p = fresh()
    await settle()
    check(Fake.asked.isEmpty && p.step == .choosing, "rien ne part avant un choix")
    p.ask(pc(2)); await settle()
    check(Fake.asked == ["192.0.2.2"], "trois ordinateurs trouvés, un seul reçoit le code : \(Fake.asked)")
    check(p.step == .waiting && p.code.count == 6, "on attend sa réponse")

    // Un autre choix : le premier n'est plus interrogé.
    p.ask(pc(3)); await settle()
    let polls = Fake.at["192.0.2.2"]!.polls
    await settle()
    check(Fake.at["192.0.2.2"]!.polls == polls && Fake.asked == ["192.0.2.2", "192.0.2.3"], "l'ancienne demande n'est plus suivie")

    for (state, step) in [(ConsoleClient.PairState.refused, PairOne.Step.declined), (.expired, .expired)] {
        p = fresh(); Fake.at["192.0.2.1"]!.status = [.pending, state]
        p.ask(pc(1)); await settle()
        let code = p.code
        await settle()
        check(p.step == step && Fake.asked.count == 1 && p.code == code, "\(state) : dit, et rien ne repart seul")
        p.again(); await settle()
        check(Fake.asked.count == 2, "« Demander un nouveau code » en envoie un autre")
    }

    p = fresh(); Fake.at["192.0.2.1"]!.request = ConsoleError.http(429, ""); p.ask(pc(1)); await settle()
    check(p.step == .refused(.tooMany), "trop de demandes")
    p = fresh(); Fake.at["192.0.2.1"]!.request = ConsoleError.http(404, ""); p.ask(pc(1)); await settle()
    check(p.step == .refused(.noCodes), "une Station qui ne connaît pas les codes")
    p = fresh(); Fake.at = [:]; p.ask(pc(1)); await settle()
    check(p.step == .refused(.silent), "rien ne répond")

    var got: [String] = []
    p = fresh(); p.accepted = { c, u, w, f in got = [c.address, u, w, f ?? ""] }
    Fake.at["192.0.2.1"]!.status = [.accepted(username: "u", password: "w")]
    p.ask(pc(1)); await settle()
    check(got == ["192.0.2.1", "u", "w", "AA"], "accepté : \(got)")
    got = []; p = fresh(); p.accepted = { c, _, _, _ in got = [c.address] }
    Fake.at["192.0.2.1"]!.status = [.accepted(username: "u", password: "w")]
    p.ask(pc(1, "BB")); await settle()
    check(got.isEmpty && p.step == .wrong, "une autre empreinte que celle annoncée : rien n'est gardé")
    // Une Station d'avant la 0.90 : ses quatre groupes se comparent, puis son code.
    p = fresh(); Fake.at["192.0.2.1"]!.old = true; p.ask(pc(1)); await settle()
    check(p.step == .compare("AA") && p.code.isEmpty, "d'avant la 0.90 : on compare, aucun code")
    p.same(); await settle()
    check(p.step == .waiting && p.code == "482913", "identiques : son code")
    p.again(); await settle()
    check(p.step == .waiting && p.code == "482913", "un nouveau code ne fait pas comparer deux fois")
    p.ask(pc(1)); await settle()
    p.different()
    check(p.step == .wrong && p.code.isEmpty, "différents : on s'arrête")
    // Retour pendant l'accord : la réponse tardive n'ajoute rien.
    p = fresh(); p.pace = .milliseconds(40); p.accepted = { c, _, _, _ in got = [c.address] }
    Fake.at["192.0.2.1"]!.status = [.accepted(username: "u", password: "w")]
    p.ask(pc(1)); p.back(); await settle(); await settle()
    check(got.isEmpty && p.step == .choosing, "Retour : plus rien n'est attendu")
    p = fresh(); p.asks = false; p.ask(pc(1)); await settle()
    check(Fake.asked.isEmpty && p.step == .waiting, "démonstration : personne n'est interrogé")

    // Choisi, puis Retour pendant la recherche de son adresse : trouvée après, elle ne demande rien.
    p = fresh()
    p.choose("PC 1") { try? await Task.sleep(for: .milliseconds(20)); return pc(1) }
    check(p.resolving == "PC 1", "la recherche se voit")
    p.back()
    check(p.resolving == nil && p.step == .choosing, "Retour arrête la recherche, sur la liste")
    await settle(); await settle()
    check(Fake.asked.isEmpty && p.step == .choosing, "l'adresse trouvée trop tard ne demande rien : \(Fake.asked)")
    // Un autre choix pendant la recherche : lui seul est interrogé. Introuvable : on reste sur la liste.
    p.choose("PC 1") { try? await Task.sleep(for: .milliseconds(20)); return pc(1) }
    p.choose("PC 2") { pc(2) }
    await settle(); await settle()
    check(Fake.asked == ["192.0.2.2"] && p.resolving == nil, "un autre choix : \(Fake.asked)")
    p = fresh(); p.choose("PC 3") { nil }; await settle()
    check(p.resolving == nil && p.step == .choosing && Fake.asked.isEmpty, "adresse introuvable")

    print(bad == 0 ? "pair-one : tout passe" : "\(bad) échec(s)")
    exit(bad == 0 ? 0 : 1)
}
RunLoop.main.run()
