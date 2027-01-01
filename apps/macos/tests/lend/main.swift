import Foundation

@MainActor var failed = 0
@MainActor func check(_ what: String, _ ok: Bool) { print(ok ? "ok     " : "ÉCHEC  ", what); if !ok { failed += 1 } }
@MainActor func until(_ ok: @MainActor () -> Bool) async -> Bool {
    for _ in 0 ..< 200 { if ok() { return true }; try? await Task.sleep(for: .milliseconds(10)) }
    return false
}

@MainActor func trials() async {
    UserDefaults.standard.setVolatileDomain(["borrowed": Data()], forName: UserDefaults.argumentDomain)
    BorrowedStore.probe = { host, _ in Station.at[host].map { $0.probes += 1; return $0.print } }

    // L'empreinte d'abord, le mot de passe ensuite.
    do {
        let s = Station(), store = BorrowedStore()
        Station.at = ["10.0.0.1": s]
        // Le lien d'un prêt se vérifie comme les autres.
        let given = try! store.keep(LendInvite(host: "10.0.0.1", port: 9443, fingerprint: "AA", login: "sam"))
        check("un lien ne prouve rien : son empreinte n'est pas retenue", store.computer(given.id)?.invite.fingerprint == nil && store.computer(given.id)?.invite.claimed == "AA")
        store.updatePassword("bon", remember: true, for: given)
        await store.refresh(store.computer(given.id)!)
        let blocked = await store.check("bon", login: "sam", remember: true, for: given)
        check("sans comparaison, aucun mot de passe ne part", blocked != nil && s.passwords.isEmpty)
        check("celle vue d'ici est à comparer", await store.proof(of: store.computer(given.id)!.invite) == .compare("AA"))
        s.print = "ZZ"
        check("une autre que celle du lien arrête tout", await store.proof(of: store.computer(given.id)!.invite) == .changed)
        s.print = "AA"
        store.compared(given, "AA")
        let routed = LendInvite(json: #"{"host":"10.0.0.9","port":9443,"login":"sam","route":{"server":"s","station":"a","admin_fp":"AA"}}"#)!.with(fingerprint: "BB")
        check("comparée, elle vaut aussi par le relais", routed.json.contains("\"admin_fp\":\"BB\"") && routed.fingerprint == "BB")
        check("comparée, elle est la bonne", await store.proof(of: store.computer(given.id)!.invite) == .sure && store.computer(given.id)?.invite.fingerprint == "AA")
        store.remove(given)
        let scanned = try! store.keep(LendInvite(host: "10.0.0.1", port: 9443, fingerprint: "AA", login: "sam"), scanned: true)
        check("un QR code lu dans l'app garde son chemin", store.computer(scanned.id)?.invite.fingerprint == "AA")
        store.remove(scanned)
        s.passwords = []
        let i = LendInvite(host: "10.0.0.1", port: 9443, fingerprint: "AA", login: "sam")
        let c = try! await store.add(invite: i, password: "bon", remember: true)
        check("ajouté : l'empreinte comparée est retenue", store.computer(c.id)?.invite.fingerprint == "AA" && s.passwords == ["bon"])
        // Ses apps : à une Station reconnue seulement, le mot de passe part avec la demande.
        let apps = await store.titles(c.id)
        check("disponible : ses apps se demandent", (apps == HomeTitles(ids: ["app-1"])) == (store.states[c.id]?.canBorrow == true) && LendTarget.titlesAsked == (apps == nil ? 0 : 1))
        // Un autre ordinateur prend cette adresse.
        s.print = "ZZ"
        await store.refresh(store.computer(c.id)!)
        let asked = LendTarget.titlesAsked, none = await store.titles(c.id)
        check("une autre empreinte : ses apps ne se demandent plus", none == nil && LendTarget.titlesAsked == asked)
        check("une autre empreinte à la même adresse ne reçoit jamais le mot de passe", s.passwords == ["bon"])
        if case .refused? = store.states[c.id] { check("et la carte le dit", true) } else { check("et la carte le dit", false) }
        check("ce n'est pas un mot de passe à retaper, mais un ordinateur à retirer", !store.needsPassword.contains(c.id) && store.changed.contains(c.id))
        check("« Emprunter » n'est plus proposé dans son menu", !store.states[c.id]!.answersBorrow(c, changed: store.changed.contains(c.id)))

        let link = LendInvite(host: "10.0.0.1", port: 9443, fingerprint: "ZZ", login: "sam")
        do { _ = try store.keep(link); check("un lien ne change pas une empreinte connue", false) } catch { check("un lien ne change pas une empreinte connue", error as? LendError == .certificateChanged) }
        do { _ = try await store.add(invite: link, password: "bon", remember: true); check("ni par un ajout", false) } catch { check("ni par un ajout", true) }
        check("rien n'est parti, rien n'a bougé", store.computers.count == 1 && store.computers[0].invite.fingerprint == "AA" && s.passwords == ["bon"])
        s.print = "AA"
        let bare = try! store.keep(LendInvite(host: "10.0.0.1", port: 9443, fingerprint: nil, login: "sam"))
        check("un lien sans empreinte garde la nôtre", bare.id == c.id && store.computers[0].invite.fingerprint == "AA")
        let moved = try! store.keep(LendInvite(host: "10.0.0.7", port: 9443, fingerprint: "AA", login: "sam"))
        check("la même Station à une autre adresse : le même ordinateur", moved.id == c.id && store.computers.count == 1 && store.computers[0].invite.host == "10.0.0.7")
    }

    // Une Station muette ne reçoit rien ; gardée d'avant sans empreinte, elle se compare avant le mot de passe.
    do {
        let store = BorrowedStore()
        Station.at = [:]
        let c = try! await store.add(invite: LendInvite(host: "10.0.0.2", port: 9443, fingerprint: nil, login: "sam"), password: "bon", remember: true)
        check("éteinte : ajoutée, « Hors ligne »", store.states[c.id] == .offline && store.computers.count == 1)
        let s = Station()
        Station.at = ["10.0.0.2": s]
        await store.refresh(c)
        check("rallumée : rien ne part sans comparer", s.passwords.isEmpty && store.computers[0].invite.fingerprint == nil)
        check("son empreinte est à comparer", await store.proof(of: c.invite) == .compare("AA"))
        store.compared(c, "AA")
        await store.refresh(store.computers[0])
        check("comparée : le mot de passe part, à elle seule", s.passwords == ["bon"])
        let web = LendInvite(json: #"{"host":"10.0.0.9","port":9443,"login":"sam","route":{"admin_fp":"BB"}}"#)!
        let w = try! store.keep(web)
        check("hors de portée, par le relais : celle qu'il exigera se compare aussi", store.computer(w.id)?.invite.fingerprint == nil)
        check("et rien d'autre", await store.proof(of: store.computer(w.id)!.invite) == .compare("BB"))
    }

    // L'hôte a changé le mot de passe.
    do {
        let s = Station(), store = BorrowedStore()
        Station.at = ["10.0.0.3": s]
        let c = try! await store.add(invite: LendInvite(host: "10.0.0.3", port: 9443, fingerprint: "AA", login: "sam"), password: "bon", remember: true)
        s.password = "neuf"
        await store.refresh(c)
        check("mot de passe refusé : il sera redemandé", store.needsPassword.contains(c.id))
        check("« Emprunter » répond encore, pour le redonner", store.states[c.id]!.answersBorrow(c, changed: store.changed.contains(c.id)))
        check("pas encore de réponse, empreinte connue : il attend", !BorrowedState.checking.answersBorrow(c, changed: false))
        await store.refresh(c); await store.refresh(c)
        check("l'ancien ne repart pas à chaque relecture", s.passwords == ["bon", "bon"])
        let why = await store.check("faux", login: "sam", remember: true, for: c)
        check("un faux est refusé sans être gardé", why != nil && store.needsPassword.contains(c.id) && store.password(for: c) == "bon")
        let ok = await store.check("neuf", login: "sam", remember: true, for: c)
        check("le bon est gardé, « Emprunter » repart", ok == nil && !store.needsPassword.contains(c.id) && store.password(for: c) == "neuf")
    }

    // La durée proposée dans Admin, tant que personne n'a choisi.
    do {
        let console = ConsoleClient(), m = LendHostModel(console: console) { .available }
        await m.load()
        check("une Station qui ne propose rien : deux heures", m.duration == .twoHours)
        console.view.proposed = 14400
        await m.load()
        check("la durée proposée par Admin", m.duration == .fourHours)
        console.view.proposed = 0
        await m.load()
        check("sans fin, si Admin le propose", m.duration == .untilTakenBack)
        m.duration = .oneHour
        await m.load()
        check("un choix fait ici ne bouge plus", m.duration == .oneHour)
    }

    // La réponse de l'hôte.
    do {
        let console = ConsoleClient(), m = LendHostModel(console: console) { .available }
        console.refuses = true
        let r = LendRequest(id: "1")
        check("une réponse pas partie dit pourquoi", await m.answer(r, accept: true) != nil)
        (console.refuses, console.slow) = (false, .milliseconds(120))
        let making = Task { await m.createCode() }
        await Task.yield(); try? await Task.sleep(for: .milliseconds(20))
        let why = await m.answer(r, accept: true)
        await making.value
        check("pendant un autre appel, elle attend son tour", why == nil && console.answered == [true])
        m.heartbeat(LendView(code: LendCodeView(code: "1", link: "l", web: "local", relay: .connecting)))
        check("code neuf : le lien attend le relais", m.linkToCopy == nil)
        m.heartbeat(LendView(code: LendCodeView(code: "1", link: "l", web: "https://relais", relay: .joined)))
        check("la vue suivante donne le lien qui marche de loin", m.linkToCopy == "https://relais")
    }

    // La session de l'hôte finit : un prêt, ou un autre appareil ?
    do {
        let ami = LendView(state: .lent, borrower: LendBorrower(name: "Sam"))
        check("rien en vue : un autre appareil", !LendRules.expected(LendView(), accepted: false) && !LendRules.expected(nil, accepted: false))
        check("accordé dans Admin, la demande était là", LendRules.expected(LendView(requests: [LendRequest(id: "1")]), accepted: false))
        check("un créneau commence", LendRules.expected(LendView(notice: LendNotice(reason: .slotStart, at: Date())), accepted: false))
        var asked = 0
        let late = await LendRules.lent(expected: true, every: .milliseconds(5)) { asked += 1; return asked < 4 ? LendView() : ami }
        check("la Station met un moment à le dire : on redemande", late?.isLent == true && asked == 4)
        asked = 0
        let none = await LendRules.lent(expected: false, every: .milliseconds(5)) { asked += 1; return LendView() }
        check("sans prêt attendu, une seule question", none == nil && asked == 1)
        asked = 0
        let known = await LendRules.lent(expected: false) { asked += 1; return ami }
        check("prêté sans qu'on s'y attende : vu quand même", known != nil && asked == 1)
    }

    // Connexion perdue pendant un emprunt.
    do {
        let w = LoanWatch()
        var asked = 0, over = 0
        w.start(every: .milliseconds(5), ask: { asked += 1; return asked == 1 ? nil : asked < 4 }, over: { over += 1 })
        check("une réponse manquée ne finit rien, un prêt fini si", await until { over == 1 } && asked == 4)
        (asked, over) = (0, 0)
        w.start(every: .milliseconds(20), stays: 0.1, ask: { asked += 1; return nil }, over: { over += 1 })
        check("venu par un code : le quart d'heure décide", await until { over == 1 } && asked > 1)
        (asked, over) = (0, 0)
        w.start(every: .milliseconds(5), ask: { asked += 1; return true }, over: { over += 1 })
        w.stop()
        try? await Task.sleep(for: .milliseconds(40))
        check("fenêtre fermée : plus rien n'est demandé", over == 0 && asked <= 1)
        let now = Date()
        check("préavis lu à une minute, puis à quinze secondes", LendRules.reminders(now.addingTimeInterval(120), now: now).map(\.left) == [60, 15] && LendRules.reminders(now.addingTimeInterval(40), now: now).map(\.left) == [15])
    }

    // « Vous êtes toujours là ? »
    do {
        check("à l'écran : sur l'image", IdleRules.place(visible: true, seen: true, other: false) == .image)
        check("à l'écran mais pas d'image : rien n'est confirmé", IdleRules.place(visible: true, seen: false, other: true) == .nowhere)
        check("derrière une autre session : au-dessus d'elle", IdleRules.place(visible: false, seen: true, other: true) == .other)
        check("app cachée : le système", IdleRules.place(visible: false, seen: false, other: false) == .system)
        let now = Date()
        check("le décompte se recale", IdleShown(IdleNotice(id: 1, endsIn: 90, visible: true), now: now).ends == now.addingTimeInterval(90))
        check("une vidéo s'enregistre : pas de décompte", IdleShown(IdleNotice(id: 1, endsIn: nil, visible: true)).ends == nil)
    }
    exit(failed == 0 ? 0 : 1)
}

Task { @MainActor in await trials() }
RunLoop.main.run()
