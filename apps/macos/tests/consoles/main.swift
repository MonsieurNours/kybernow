// Les consoles PlayStation face à une console simulée.
import Foundation

var failed = 0
func expect(_ ok: Bool, _ what: String) { print(ok ? "ok     " : "ÉCHEC  ", what); if !ok { failed += 1 } }
@MainActor func until(_ seconds: Double = 5, _ ok: () -> Bool) async -> Bool {
    let end = Date().addingTimeInterval(seconds)
    while Date() < end { if ok() { return true }; try? await Task.sleep(for: .milliseconds(10)) }
    return ok()
}

@MainActor func run() async {
    // Les préférences de cet essai seulement.
    let keys = ["playstationConsoles", "playstationAccounts", "playstationAddresses", "playstationStations"]
    keys.forEach { UserDefaults.standard.removeObject(forKey: $0) }
    defer { keys.forEach { UserDefaults.standard.removeObject(forKey: $0) } }
    let app = AppModel(), fake = FakeConsole.it

    @MainActor func made() -> (PlayStationStore, PlayStationConsole, HostStore) {
        keys.forEach { UserDefaults.standard.removeObject(forKey: $0) }
        let s = PlayStationStore(demo: false), hosts = HostStore()
        s.attach(hosts: hosts)
        let a = s.keep(accountID: "AAAAAAAAAAA=", name: "Camille").account
        let c = s.paired(.init(address: "192.168.1.20", hostID: "ABC", name: "PS5", model: "PS5", state: "ready", target: "ps5_1", runningApp: nil), registered: "{}", account: a.id)
        PlayStationSession.opened = []
        return (s, c, hosts)
    }

    // 1. « Reprendre la partie ».
    do {
        let (s, c, hosts) = made()
        let station = Host()
        hosts.hosts = [station]
        s.learn(station: station.id, consoles: [.init(hostID: "ABC")])
        fake.state = nil
        await s.searchOnce()
        hosts.status = [station.id: HostStatus(away: true)]
        expect(s.status(c) == .away, "hors de chez soi, la console se joint par la Station")
        s.resume(c, app: app)
        _ = await until { !PlayStationSession.opened.isEmpty }
        expect(PlayStationSession.opened.first?.remote != nil, "reprendre après une partie par le relais repasse par le relais")
        expect(PlayStationSession.opened.first?.address == "127.0.0.1:9999", "pas à l'adresse de la maison")
        PlayStationSession.opened.first?.close()
        PlayStationSession.opened = []
        s.resume(c, app: app, rests: true)
        _ = await until { !PlayStationSession.opened.isEmpty }
        expect(PlayStationSession.opened.first?.remote != nil, "de même si on l'avait mise en veille")
    }
    do {
        let (s, c, _) = made()
        fake.state = "ready"
        await s.searchOnce()
        s.resume(c, app: app)
        expect(PlayStationSession.opened.first?.address == "192.168.1.20" && PlayStationSession.opened.first?.remote == nil, "à la maison, droit à la console")
    }

    // 2. La dernière image.
    do {
        let (s, c, _) = made()
        var gone: [UUID] = []
        s.forgetPicture = { gone.append($0) }
        expect(s.keepsPicture(c.id), "gardée d'office")
        s.setKeepsPicture(false, for: c)
        expect(!s.keepsPicture(c.id) && gone == [c.id], "coupée : plus gardée, et celle d'avant s'efface")
        expect(!PlayStationStore(demo: false).keepsPicture(c.id), "le choix reste au lancement suivant")
        s.setKeepsPicture(true, for: c)
        gone = []
        s.remove(c)
        expect(gone == [c.id], "« Retirer cette console » efface son image")
        expect(!s.keepsPicture(c.id), "retirée pendant une partie : rien de nouveau n'est gardé")
        let (t, _, _) = made()
        t.forgetPicture = { gone.append($0) }
        gone = []
        t.removeAccount(t.accounts[0])
        expect(gone.count == 1, "retirer son dernier compte aussi")
    }

    // 5. La fenêtre fermée pendant le réveil.
    do {
        let (s, c, _) = made()
        fake.state = "standby"
        await s.searchOnce()
        s.wakeAndPlay(c, app: app)
        expect(await until { s.waking.contains(c.id) && !fake.wakes.isEmpty }, "le réveil part")
        PlayStationSession.opened.first?.close()
        expect(await until(1) { !s.waking.contains(c.id) }, "fenêtre fermée : le bouton de l'accueil revient tout de suite")
        let n = fake.searches
        try? await Task.sleep(for: .milliseconds(300))
        expect(fake.searches == n, "et plus personne n'interroge la console")
        PlayStationSession.opened = []
        s.wakeAndPlay(c, app: app)
        fake.state = "ready"
        expect(await until { PlayStationSession.opened.first?.address == "192.168.1.20" }, "un second essai la réveille et joue")
    }
}

Task { @MainActor in
    await run()
    if failed > 0 { print("\(failed) échec(s)") }
    exit(failed == 0 ? 0 : 1)
}
RunLoop.main.run()
