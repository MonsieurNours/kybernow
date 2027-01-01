import Foundation

@MainActor var failed = 0
@MainActor func check(_ what: String, _ ok: Bool) { print(ok ? "ok     " : "ÉCHEC  ", what); if !ok { failed += 1 } }

@MainActor func until(_ ok: @MainActor () -> Bool) async -> Bool {
    for _ in 0 ..< 200 { if ok() { return true }; try? await Task.sleep(for: .milliseconds(10)) }
    return false
}

@MainActor func start() -> (AppModel, JourneyModel) {
    let app = AppModel(), j = JourneyModel()
    j.app = app
    (Fake.at, Fake.asked) = ([:], [])
    return (app, j)
}
let a = Candidate(name: "A", address: "10.0.0.1", port: 9443, expected: nil), b = Candidate(name: "B", address: "10.0.0.2", port: 9443, expected: "BB")

@MainActor func trials() async {
    JourneyModel.pace = .milliseconds(20)

    // La porte : rien ne part dans la demi-seconde d'un changement.
    var now = 100.0, went = 0
    let gate = ListGate { now }
    gate.show(["liste"]); gate.run { went += 1 }
    check("la page vient d'arriver : le clic ne compte pas", went == 0)
    now += 0.6; gate.run { went += 1 }
    check("une demi-seconde après, il compte", went == 1)
    gate.show(["liste", "salon"]); now += 0.4; gate.run { went += 1 }
    check("un ordinateur vient d'apparaître : le clic ne compte pas", went == 1)
    gate.show(["liste", "salon"]); now += 0.2; gate.run { went += 1 }
    check("la même liste, redite, ne referme pas la porte", went == 2)

    // Déjà là, même empreinte : un nouvel accès, pas un second ordinateur.
    do {
        let (app, j) = start()
        var old = Host(name: "Salon", address: "10.0.0.9", consolePort: 9443, username: "ancien")
        old.consoleFingerprint = "AA"
        app.store.add(old, password: "ancien")
        let pc = Fake(); pc.status = [.pending, .accepted(username: "neuf", password: "secret")]
        Fake.at[a.address] = pc
        j.choose(a)
        UISounds.shared.played = []
        check("accepté par code", await until { j.page == .added })
        check("Clé, une fois : on attendait", UISounds.shared.played == [.key])
        check("il n'est pas ajouté deux fois", app.store.hosts.count == 1)
        check("il garde son nom, prend le nouvel accès", app.store.hosts[0].name == "Salon" && app.store.hosts[0].username == "neuf" && app.store.hosts[0].address == a.address && app.store.passwords[old.id] == "secret")
        check("c'est lui qui est choisi", app.selectedID == old.id && j.added == old.id)
    }

    // Un lien ouvert pendant un autre ajout.
    do {
        let (app, j) = start()
        let first = Fake(); first.status = [.pending]
        let second = Fake(); second.print = "BB"; second.delay = .milliseconds(60)
        Fake.at = [a.address: first, b.address: second]
        j.choose(a)
        _ = await until { Fake.asked == [a.address] }
        (j.username, j.password) = ("compte de A", "secret de A")
        j.open(b)
        check("la page est neuve : l'adresse du lien, et rien ne part encore", j.page == .address && j.address == b.address && !j.busy)
        check("ni code ni identifiant de l'autre", j.code.isEmpty && j.username.isEmpty && j.password.isEmpty)
        first.status = [.accepted(username: "a", password: "a")]
        try? await Task.sleep(for: .milliseconds(150))
        check("l'accord donné à l'autre n'y change rien, et le lien attend", j.page == .address && app.store.hosts.isEmpty)
        j.openAddress()
        check("son empreinte ne vaut pas confiance : on compare", await until { j.page == .check } && j.seen == "BB")
        j.open(Candidate(name: "C", address: "10.0.0.3", port: 9443, expected: nil))
        j.openAddress()
        check("rien ne répond : dit sur place", await until { j.error == "start.address.nothingAnswersAtThisAddress" } && j.page == .address)
        j.join(ShareJoinLink())
        let share = j.share!
        j.open(b)
        check("une demande à rejoindre s'arrête", share.stopped && j.share == nil)
        j.open(LendInvite())
        check("un lien de prêt aussi arrête l'ajout", j.page == nil && j.lent != nil && !j.busy)
    }

    // Un lien, même avec la bonne empreinte, ne mène jamais au mot de passe ; un QR code lu ici, si.
    do {
        let (_, j) = start()
        let pc = Fake(); pc.print = "BB"
        Fake.at = [b.address: pc]
        LinkKind.next = b
        j.pasteLink(); j.open(link: "kybernow://…")
        check("collé : la page d'adresse, remplie", j.page == .address && j.address == b.address && !j.busy)
        j.openAddress()
        check("puis on compare, sans passer par le mot de passe", await until { j.page == .check })
        j.add(); j.open(link: "kybernow://…", seen: true)
        check("QR code lu devant l'ordinateur : son identifiant", await until { j.page == .credentials })
        LinkKind.next = Candidate(name: "B", address: b.address, port: 9443, expected: "ZZ")
        j.add(); j.open(link: "kybernow://…", seen: true)
        check("QR code d'un autre ordinateur : on s'arrête", await until { j.page == .wrong })
        LinkKind.next = nil
    }

    // Trouvé sur le réseau, ajouté par mot de passe : l'empreinte annoncée se compare aussi, une fois.
    do {
        let (_, j) = start()
        let pc = Fake(); pc.print = "BB"
        Fake.at = [b.address: pc]
        j.choose(b); j.notThere()
        check("annoncé sur le réseau : on compare avant l'identifiant", await until { j.page == .check && j.seen == "BB" })
        j.same()
        check("identiques : l'identifiant", j.page == .credentials)
        pc.print = "ZZ"
        j.choose(b); j.notThere()
        check("une autre que celle annoncée : on s'arrête", await until { j.page == .wrong })
    }

    // Une demande expirée ne repart pas seule.
    do {
        let (_, j) = start()
        let pc = Fake(); pc.status = [.pending, .expired]
        Fake.at[a.address] = pc
        j.choose(a)
        UISounds.shared.played = []
        check("expirée : c'est dit", await until { j.page == .expired })
        check("Accroc, une fois", UISounds.shared.played == [.snag])
        try? await Task.sleep(for: .milliseconds(100))
        check("une seule demande est partie", Fake.asked.count == 1)
        pc.status = [.pending]
        j.ask()
        check("« Demander un nouveau code » en envoie une", await until { Fake.asked.count == 2 } && j.page == .compare)
    }

    // Chaque refus a sa raison.
    for (what, error, said) in [("trop de demandes", ConsoleError.http(429, "x") as Error?, PairText.tooMany),
                                ("rien ne répond", ConsoleError.network("x"), "start.address.nothingAnswersAtThisAddress")] {
        let (app, j) = start()
        let pc = Fake(); pc.request = error
        Fake.at[a.address] = pc
        j.choose(a)
        check("\(what) : sa raison, sur la liste", await until { app.notices == [said] } && j.page == .list)
    }
    check("la Station refuse : ce qu'elle dit", { if case .said = PairRefusal(ConsoleError.http(400, "non")) { true } else { false } }())
    check("certificat changé : ce n'est pas « rien ne répond »", PairRefusal(ConsoleError.certificateChanged) != .silent)
    do {
        let (_, j) = start()
        let none = Fake(); none.request = ConsoleError.http(404, "")
        Fake.at[a.address] = none
        j.choose(a)
        check("sans codes : l'empreinte, puis l'identifiant", await until { j.page == .check && j.seen == "AA" })
        j.same()
        check("identiques : l'identifiant", j.page == .credentials)
        let (app, k) = start()
        let off = Fake(); off.statusError = ConsoleError.network("")
        Fake.at[a.address] = off
        k.choose(a)
        check("éteint pendant l'attente : c'est dit", await until { k.page == .list } && app.notices == ["start.address.nothingAnswersAtThisAddress"])
    }

    // Le code vient de l'ordinateur ; une Station d'avant la 0.90 fait d'abord comparer son empreinte.
    do {
        let (_, j) = start()
        let new = Fake(); new.delay = .milliseconds(30)
        Fake.at[a.address] = new
        j.choose(a)
        check("six cases vides d'ici là", j.page == .compare && !j.code.contains(where: \.isNumber) && j.code.count == 7)
        check("puis le code calculé avec lui", await until { j.code == "482 913" })
        let old = Fake(); old.old = true; old.status = [.pending, .expired]
        Fake.at[a.address] = old
        j.choose(a)
        check("d'avant la 0.90 : on compare, aucun code", await until { j.page == .check && j.seen == "AA" } && !j.code.contains(where: \.isNumber))
        j.same()
        check("identiques : son code", await until { j.code == "482 913" } && j.page == .compare)
        _ = await until { j.page == .expired }
        j.ask()
        check("un nouveau code ne fait pas comparer deux fois", await until { j.code == "482 913" } && j.page == .compare)
        j.choose(a)
        check("choisi de nouveau : on compare", await until { j.page == .check })
        j.different()
        check("différents : on s'arrête", j.page == .wrong)
        let other = Fake(); other.print = "ZZ"
        Fake.at[b.address] = other
        j.choose(b)
        check("une autre empreinte que celle annoncée : aucun code", await until { j.page == .wrong } && !j.code.contains(where: \.isNumber))
    }

    // « Annuler » la connexion au compte.
    do {
        let turn = SignInTurn()
        var closed = 0
        let one = turn.begin()!
        turn.opened(one) { closed += 1 }
        check("une seule connexion à la fois", turn.begin() == nil)
        check("« Annuler » ferme la page du relais et libère la place", turn.cancel() && closed == 1 && !turn.busy)
        let two = turn.begin()
        check("une autre peut partir tout de suite", two != nil)
        check("la réponse de l'annulée ne compte plus", !turn.end(one) && turn.busy)
        check("celle de l'autre compte", turn.end(two!) && !turn.busy)
        let (app, j) = start()
        j.signIn()
        check("la page attend le compte", j.page == .signingIn && app.accounts.signInBusy)
        j.cancelSignIn()
        check("« Annuler » ramène d'où l'on vient", j.page == nil && !app.accounts.signInBusy)
        j.signIn(); j.open(b)
        check("un lien pendant la connexion l'abandonne", j.page == .address && !app.accounts.signInBusy)
    }
    // Une réponse qui tarde (mot de passe vérifié, ordinateur d'un ami) n'ouvre rien après un retour en arrière.
    do {
        let asked = AskTurn()
        var opened = 0
        func verify(_ slow: Duration) {
            let mine = asked.ask()
            Task { try? await Task.sleep(for: slow); if asked.current(mine) { opened += 1 } }
        }
        verify(.milliseconds(40)); asked.leave()
        try? await Task.sleep(for: .milliseconds(120))
        check("revenu en arrière pendant la vérification : rien ne s'ouvre", opened == 0)
        verify(.milliseconds(80)); asked.leave(); verify(.milliseconds(20))
        try? await Task.sleep(for: .milliseconds(200))
        check("redemandé : seule la dernière réponse compte", opened == 1)
        verify(.milliseconds(10))
        try? await Task.sleep(for: .milliseconds(80))
        check("resté sur la page : elle s'ouvre", opened == 2)
    }
    exit(failed == 0 ? 0 : 1)
}

Task { @MainActor in await trials() }
RunLoop.main.run()
