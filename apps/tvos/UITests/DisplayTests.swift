// L'Apple TV comme écran de plus, à la télécommande : se proposer, accepter,
// arrêter ; et « Ajouter un écran », en session. Une démonstration : rien ne part.

import XCTest

final class DisplayTests: XCTestCase {
    private let remote = XCUIRemote.shared

    private func launch(_ args: [String]) -> XCUIApplication {
        let app = XCUIApplication()
        app.launchArguments = ["-demo", "YES", "-AppleLanguages", "(fr)"] + args
        app.launch()
        return app
    }
    private func element(_ app: XCUIApplication) -> XCUIElement { app.descendants(matching: .any).element(matching: NSPredicate(format: "hasFocus == true")) }
    private func focused(_ app: XCUIApplication) -> String { let f = element(app); return f.exists ? f.label : "aucun" }
    private func press(_ b: XCUIRemote.Button) { remote.press(b); usleep(450_000) }
    private func text(_ app: XCUIApplication, _ start: String, _ wait: TimeInterval = 6) -> Bool {
        app.descendants(matching: .any).matching(NSPredicate(format: "label BEGINSWITH %@", start)).firstMatch.waitForExistence(timeout: wait)
    }
    private func reach(_ label: String, _ move: XCUIRemote.Button, _ app: XCUIApplication, _ limit: Int = 8) -> Bool {
        for _ in 0 ..< limit where !focused(app).hasPrefix(label) { press(move) }
        return focused(app).hasPrefix(label)
    }
    private func check(_ app: XCUIApplication, _ at: String, line: UInt = #line) {
        let f = element(app)
        guard f.exists else { return XCTFail("plus aucun focus : \(at)", line: line) }
        XCTAssertTrue(app.windows.firstMatch.frame.contains(f.frame), "\(f.label) sort de l'écran (\(at)) : \(f.frame)", line: line)
    }

    /// « Écran », à l'accueil : l'ordinateur, le côté, puis cette télé devient l'écran ; « Arrêter » rend l'accueil, qui le dit.
    func testOfferThisTV() {
        let app = launch(["-demoNearby", "YES"])
        XCTAssertTrue(text(app, "Se connecter", 10))
        sleep(1)
        press(.up)
        XCTAssertTrue(reach("Utiliser cet appareil", .right, app) || reach("Utiliser cet appareil", .left, app), focused(app))
        press(.select)
        XCTAssertTrue(text(app, "Il s’ajoute aux écrans"))
        sleep(1)
        check(app, "fenêtre")
        press(.down)
        XCTAssertTrue(reach("À gauche", .left, app, 2), focused(app))
        press(.select)
        XCTAssertTrue(reach("Ajouter cet écran", .down, app, 2) || reach("Ajouter cet écran", .left, app, 2), focused(app))
        press(.select)
        XCTAssertTrue(text(app, "Écran de gauche de", 10))
        sleep(1)
        XCTAssertEqual(focused(app), "Arrêter")
        press(.select)
        XCTAssertTrue(text(app, "Cet appareil n’est plus un écran"))
        XCTAssertTrue(text(app, "Se connecter"))
        check(app, "accueil")
    }

    /// Sans ordinateur qui sache le faire, rien ne se montre.
    func testHiddenWithoutAComputer() {
        let app = launch([])
        XCTAssertTrue(text(app, "Se connecter", 10))
        XCTAssertFalse(text(app, "Utiliser cet appareil", 1))
    }

    /// Retour cache « Arrêter » sans rien arrêter ; une touche le remontre (le simulateur ne donne pas la télécommande
    /// à l'image seule : `-demoDisplayThen touch` la joue).
    func testBackHidesAndStopsNothing() {
        let app = launch(["-screen", "display", "-demoDisplayThen", "touch"])
        XCTAssertTrue(app.buttons["Arrêter"].waitForExistence(timeout: 12))
        press(.menu)
        sleep(1)
        XCTAssertFalse(app.buttons["Arrêter"].exists, "Retour cache")
        XCTAssertFalse(text(app, "Se connecter", 1), "toujours un écran")
        XCTAssertEqual(app.state, .runningForeground)
        XCTAssertTrue(app.buttons["Arrêter"].waitForExistence(timeout: 9), "une touche montre")
        sleep(1)
        XCTAssertEqual(focused(app), "Arrêter")
        press(.select)
        XCTAssertTrue(text(app, "Cet appareil n’est plus un écran"), "OK arrête")
        XCTAssertEqual(app.state, .runningForeground)
    }

    /// Sans geste, l'image reste seule ; une session qui commence sur l'ordinateur le dit, puis rend l'accueil.
    func testLeavesByItself() {
        var app = launch(["-screen", "display", "-demoDisplayThen", "leaving"])
        XCTAssertTrue(app.buttons["Arrêter"].waitForExistence(timeout: 12))
        XCTAssertTrue(app.buttons["Arrêter"].waitForNonExistence(timeout: 7), "« Arrêter » s'en va seul")
        XCTAssertTrue(text(app, "Cet appareil n’est plus un écran", 10))
        check(app, "accueil")
        app = launch(["-screen", "display", "-demoDisplayThen", "lost"])
        XCTAssertTrue(text(app, "Vos fenêtres gardent leur place", 16))
        sleep(1)
        XCTAssertEqual(focused(app), "Arrêter")
        press(.select)
        XCTAssertTrue(text(app, "Se connecter"))
    }

    /// Un ordinateur demande cet écran : sur l'accueil comme dans les réglages ; Retour refuse, et le focus revient.
    func testRequest() {
        for screen in [[], ["-screen", "app"]] {
            let app = launch(["-demoNearby", "YES", "-demoAsked", "YES"] + screen)
            XCTAssertTrue(text(app, "Cet appareil devient un écran de plus", 12), "\(screen)")
            sleep(1)
            XCTAssertEqual(focused(app), "Accepter une fois")
            XCTAssertTrue(reach("Refuser", .right, app, 3), focused(app))
            XCTAssertTrue(reach("Ne plus demander", .down, app, 2), focused(app))
            check(app, "demande")
            press(.menu)
            sleep(1)
            XCTAssertFalse(text(app, "Cet appareil devient un écran de plus", 1))
            check(app, "après le refus \(screen)")
        }
    }

    /// En session : « Ajouter un écran », l'appareil, la place ; Retour rend le panneau de l'ordinateur, puis la barre.
    func testAddADisplay() {
        let app = launch(["-screen", "menu", "-demoNearby", "YES"])
        XCTAssertTrue(app.buttons["Reprendre"].waitForExistence(timeout: 12))
        sleep(1)
        for _ in 0 ..< 3 { press(.left) }
        press(.select)
        usleep(700_000)
        XCTAssertTrue(reach("Ajouter un écran", .right, app, 4) || reach("Ajouter un écran", .up, app, 6) || reach("Ajouter un écran", .right, app, 4), focused(app))
        press(.select)
        XCTAssertTrue(text(app, "Sur quel appareil"))
        sleep(1)
        XCTAssertEqual(focused(app), "Tablette de la cuisine")
        for _ in 0 ..< 2 { press(.down); check(app, "ajouter") }
        press(.menu)
        sleep(1)
        XCTAssertFalse(text(app, "Sur quel appareil", 1), "Retour remonte d'un niveau")
        XCTAssertTrue(app.buttons["Ajouter un écran"].exists || text(app, "Ajouter un écran", 1))
        check(app, "panneau de l'ordinateur")
        XCTAssertTrue(app.buttons["Reprendre"].exists)
    }

    // MARK: Les règles (docs/refonte-0.90/APPLE-TV.md, « Un écran de plus »)

    /// 1. « Arrêter » arrive sous le doigt de quelqu'un qui appuie déjà : rien ne s'arrête.
    func testRule1PressInFlightDoesNotStop() {
        let app = launch(["-screen", "display", "-demoDisplayThen", "touch"])
        let stop = app.buttons["Arrêter"]
        XCTAssertTrue(stop.waitForExistence(timeout: 12))
        XCTAssertTrue(stop.waitForNonExistence(timeout: 7))
        // Sans attendre : l'appui suit l'arrivée du bandeau de moins d'une demi-seconde.
        let limit = Date().addingTimeInterval(12)
        while !stop.exists, Date() < limit {}
        remote.press(.select)
        sleep(1)
        XCTAssertFalse(text(app, "Cet appareil n’est plus un écran", 1), "l'appui déjà parti a tout arrêté")
        XCTAssertFalse(text(app, "Se connecter", 1))
    }

    /// 1. En session, la demande d'un autre appareil ne prend pas l'appui en cours ; elle se rejoint, et se refuse.
    func testRule1RequestDuringASession() {
        let app = launch(["-screen", "menu", "-demoNearby", "YES", "-demoAsked", "YES"])
        XCTAssertTrue(app.buttons["Reprendre"].waitForExistence(timeout: 12))
        XCTAssertTrue(app.buttons["Refuser"].waitForExistence(timeout: 8), "la demande se montre en avis")
        sleep(1)
        XCTAssertEqual(focused(app), "Reprendre", "le focus n'y va pas tout seul")
        XCTAssertTrue(reach("Refuser", .up, app, 3) || reach("Refuser", .left, app, 2), focused(app))
        press(.select)
        XCTAssertTrue(app.buttons["Refuser"].waitForNonExistence(timeout: 3))
        check(app, "après le refus")
    }

    /// 2. L'app en arrière-plan : l'écran en cours s'arrête, et ce qui se préparait ne s'ouvre pas.
    func testRule2BackgroundStops() {
        var app = launch(["-screen", "display"])
        XCTAssertTrue(app.buttons["Arrêter"].waitForExistence(timeout: 12))
        remote.press(.home)
        sleep(4)
        app.activate()
        XCTAssertTrue(text(app, "Se connecter", 8), "l'accueil, plus l'écran")
        check(app, "retour au premier plan")
        app = waiting(["-demoWait", "8"])
        remote.press(.home)
        sleep(3)
        app.activate()
        sleep(8)
        XCTAssertFalse(app.buttons["Arrêter"].exists, "rien ne s'ouvre après un passage en arrière-plan")
        XCTAssertTrue(text(app, "Se connecter"))
    }

    /// 3. « Toujours accepter » se confirme, avec le nom de l'ordinateur.
    func testRule3AlwaysIsConfirmed() {
        let app = launch(["-demoNearby", "YES", "-demoAsked", "YES"])
        XCTAssertTrue(text(app, "Cet appareil devient un écran de plus", 12))
        sleep(1)
        XCTAssertTrue(reach("Toujours accepter", .right, app, 2), focused(app))
        press(.select)
        let said = app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS 'Les prochaines demandes de' AND label CONTAINS 'seront acceptées'")).firstMatch
        XCTAssertTrue(said.waitForExistence(timeout: 4))
    }

    /// Se propose, et attend l'ordinateur.
    private func waiting(_ args: [String]) -> XCUIApplication {
        let app = launch(["-demoNearby", "YES"] + args)
        XCTAssertTrue(text(app, "Se connecter", 10))
        sleep(1)
        press(.up)
        XCTAssertTrue(reach("Utiliser cet appareil", .right, app) || reach("Utiliser cet appareil", .left, app), focused(app))
        press(.select)
        XCTAssertTrue(text(app, "Il s’ajoute aux écrans"))
        sleep(1)
        XCTAssertTrue(reach("Ajouter cet écran", .down, app, 3) || reach("Ajouter cet écran", .left, app, 2), focused(app))
        press(.select)
        XCTAssertTrue(text(app, "Préparation de l’écran"), "l'attente se voit")
        return app
    }

    /// 4. L'attente s'annule, et la réponse tardive n'ouvre rien ; sans réponse, elle s'arrête d'elle-même et le dit.
    func testRule4WaitingCanBeLeftAndEnds() {
        var app = waiting(["-demoWait", "7"])
        sleep(1)
        XCTAssertEqual(focused(app), "Annuler")
        press(.select)
        XCTAssertTrue(text(app, "Se connecter"))
        sleep(8)
        XCTAssertFalse(app.buttons["Arrêter"].exists, "la réponse tardive a ouvert l'écran")
        check(app, "accueil")
        app = waiting(["-demoWait", "60", "-demoPatience", "5"])
        XCTAssertTrue(text(app, "Personne n’a répondu à temps", 9))
        XCTAssertFalse(text(app, "Préparation de l’écran", 1))
        check(app, "accueil après l'attente")
    }

    /// 5. Rien ne part à l'ordinateur avant la première image, ni pendant qu'une session commence.
    func testRule5InputsAreHeld() {
        let app = launch(["-screen", "display", "-demoDisplayThen", "leaving", "-demoSlowImage", "6"])
        XCTAssertTrue(app.descendants(matching: .any)["entrées retenues"].waitForExistence(timeout: 4), "avant l'image")
        XCTAssertTrue(app.descendants(matching: .any)["entrées ouvertes"].waitForExistence(timeout: 8), "l'image est là")
        XCTAssertTrue(app.descendants(matching: .any)["entrées retenues"].waitForExistence(timeout: 12), "l'écran se retire")
    }

    /// 5. La première image arrive quand l'écran se retire déjà : les commandes restent retenues.
    func testRule5LatePictureGivesNothingBack() {
        let app = launch(["-screen", "display", "-demoDisplayThen", "leaving", "-demoSlowImage", "9.2"])
        XCTAssertTrue(app.descendants(matching: .any)["entrées retenues"].waitForExistence(timeout: 4), "avant l'image")
        // L'écran se retire à 9 s, l'image arrive juste après, et tout se ferme 1,1 s plus tard : on regarde sans pause.
        let open = app.descendants(matching: .any)["entrées ouvertes"], limit = Date().addingTimeInterval(13)
        var seen = false
        while !seen, Date() < limit { seen = open.exists }
        XCTAssertFalse(seen, "l'image trop tardive a rendu les commandes")
        XCTAssertTrue(text(app, "Se connecter", 4))
    }

    /// Dans les réglages, la demande attend la fin d'une saisie et celle du test Auto.
    func testRequestWaitsInSettings() {
        func asked(_ app: XCUIApplication, _ wait: TimeInterval) -> Bool { text(app, "Cet appareil devient un écran de plus", wait) }
        var app = launch(["-screen", "settings", "-demoProblem", "password", "-demoNearby", "YES", "-demoAskedTwice", "26"])
        sleep(3)
        // La dernière rubrique : ce que l'on sait de l'ordinateur.
        for _ in 0 ..< 12 { remote.press(.down); usleep(200_000) }
        press(.select)
        sleep(1)
        XCTAssertTrue(reach("Nouveau mot de passe", .down, app, 5), focused(app))
        press(.select)
        XCTAssertTrue(text(app, "Mot de passe refusé", 3))
        XCTAssertFalse(asked(app, 30), "la demande a couvert le mot de passe")
        press(.menu)
        XCTAssertTrue(asked(app, 4), "puis elle se montre")
        XCTAssertEqual(focused(app), "Accepter une fois")
        press(.menu)
        check(app, "réglages, après le mot de passe")

        app = launch(["-screen", "app", "-demoAutoTest", "running", "-demoNearby", "YES", "-demoAskedTwice", "6"])
        XCTAssertFalse(asked(app, 11), "la demande a couvert le test Auto")
        press(.menu)
        XCTAssertTrue(asked(app, 5), "puis elle se montre")
        press(.menu)
        check(app, "réglages, après le test")
    }

    /// 6. Une demande en remplace une autre : l'appui en cours ne répond pas à la nouvelle.
    func testRule6AnswerIsForItsRequest() {
        let app = launch(["-demoNearby", "YES", "-demoAskedTwice", "9", "-demoAsked", "YES"])
        XCTAssertTrue(text(app, "Cet appareil devient un écran de plus, à droite", 12))
        sleep(1)
        XCTAssertTrue(reach("Refuser", .right, app, 3), focused(app))
        let second = app.descendants(matching: .any).matching(NSPredicate(format: "label BEGINSWITH 'Cet appareil devient un écran de plus, à gauche'")).firstMatch
        // Sans attendre : l'appui suit l'arrivée de moins d'une demi-seconde.
        let limit = Date().addingTimeInterval(12)
        while !second.exists, Date() < limit {}
        remote.press(.select)
        sleep(1)
        XCTAssertTrue(second.exists, "la seconde demande attend toujours sa réponse")
        XCTAssertEqual(focused(app), "Accepter une fois", "et son focus est le sien")
        press(.menu)
        XCTAssertTrue(second.waitForNonExistence(timeout: 3))
    }

    /// 7. Vingt appareils acceptés se parcourent et se retirent ; retirer l'ordinateur les efface.
    func testRule7AcceptedDevices() {
        var app = launch(["-demoNearby", "YES", "-demoAccepted", "20", "-screen", "app"])
        XCTAssertTrue(app.buttons["Cette télé"].waitForExistence(timeout: 8))
        sleep(1)
        XCTAssertTrue(reach("Cette télé", .down, app, 5), focused(app))
        press(.select)
        sleep(1)
        XCTAssertTrue(reach("Appareil 20", .down, app, 30), focused(app))
        check(app, "le vingtième")
        press(.select)
        sleep(1)
        XCTAssertTrue(app.buttons["Annuler"].exists)
        XCTAssertTrue([.up, .down, .left, .right].contains { reach("Retirer", $0, app, 2) }, focused(app))
        press(.select)
        sleep(1)
        XCTAssertFalse(app.buttons["Appareil 20"].exists)
        check(app, "après le retrait")
        app = launch(["-demoNearby", "YES", "-demoAccepted", "20", "-demoForget", "YES", "-screen", "app"])
        XCTAssertTrue(app.buttons["Cette télé"].waitForExistence(timeout: 8))
        sleep(4)
        XCTAssertTrue(reach("Cette télé", .down, app, 5), focused(app))
        press(.select)
        sleep(1)
        XCTAssertFalse(text(app, "Appareil ", 1), "l'ordinateur retiré emporte ses accords")
    }

    /// Le texte le plus grand, en français et en anglais : tout tient.
    func testLargestText() {
        let size = ["-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityXXXL"]
        for (i, args) in [["-demoNearby", "YES", "-demoAsked", "YES"], ["-screen", "display"]].enumerated() {
            for language in ["(fr)", "(en)"] {
                let app = launch(args + size + ["-AppleLanguages", language])
                sleep(i == 0 ? 7 : 4)
                check(app, "\(args) \(language)")
                for t in app.staticTexts.allElementsBoundByIndex where t.exists && t.isHittable { XCTAssertTrue(t.frame.maxX <= 1925 && t.frame.maxY <= 1085, "« \(t.label) » déborde : \(t.frame)") }
            }
        }
    }
}
