import Foundation

@MainActor func browsing(_ d: Discovery) -> Bool {
    guard let b = Mirror(reflecting: d).children.first(where: { $0.label == "browser" }) else { fatalError("Discovery n'a plus de « browser » : essai à revoir") }
    return Mirror(reflecting: b.value).children.first != nil
}

MainActor.assumeIsolated {
    var failed = 0
    func check(_ what: String, _ ok: Bool) { print(ok ? "ok     " : "ÉCHEC  ", what); if !ok { failed += 1 } }

    UserDefaults.standard.setVolatileDomain(["demo": "NO"], forName: UserDefaults.argumentDomain)
    check("sans démonstration, la recherche est permise", RealNetwork.allowed)

    UserDefaults.standard.setVolatileDomain(["demo": "YES"], forName: UserDefaults.argumentDomain)
    check("en démonstration, elle ne l'est pas", !RealNetwork.allowed)
    let d = Discovery()
    d.start()
    check("en démonstration, start() ne lance aucune recherche", !browsing(d))
    d.stop()
    exit(failed == 0 ? 0 : 1)
}
