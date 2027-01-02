// Une session passe d'un appareil à l'autre, à la télécommande (docs/envoyer.md) : la recevoir, la reprendre,
// l'envoyer, et la page d'un départ. Une démonstration : rien ne part, l'ordinateur est joué (`-demoPassage`).

import XCTest

final class PassageTests: XCTestCase {
    private let remote = XCUIRemote.shared

    private func launch(_ scene: String, _ args: [String] = []) -> XCUIApplication {
        let app = XCUIApplication()
        app.launchArguments = ["-demo", "YES", "-AppleLanguages", "(fr)", "-demoNearby", "YES", "-demoPassage", scene] + args
        app.launch()
        return app
    }
    private func element(_ app: XCUIApplication) -> XCUIElement { app.descendants(matching: .any).element(matching: NSPredicate(format: "hasFocus == true")) }
    private func focused(_ app: XCUIApplication) -> String { let f = element(app); return f.exists ? f.label : "aucun" }
    private func press(_ b: XCUIRemote.Button) { remote.press(b); usleep(450_000) }
    private func find(_ app: XCUIApplication, _ start: String) -> XCUIElement { app.descendants(matching: .any).matching(NSPredicate(format: "label BEGINSWITH %@", start)).firstMatch }
    private func text(_ app: XCUIApplication, _ start: String, _ wait: TimeInterval = 6) -> Bool { find(app, start).waitForExistence(timeout: wait) }
    private func reach(_ label: String, _ move: XCUIRemote.Button, _ app: XCUIApplication, _ limit: Int = 8) -> Bool {
        for _ in 0 ..< limit where !focused(app).hasPrefix(label) { press(move) }
        return focused(app).hasPrefix(label)
    }
    private func check(_ app: XCUIApplication, _ at: String, line: UInt = #line) {
        let f = element(app)
        guard f.exists else { return XCTFail("plus aucun focus : \(at)", line: line) }
        XCTAssertTrue(app.windows.firstMatch.frame.contains(f.frame), "\(f.label) sort de l'écran (\(at)) : \(f.frame)", line: line)
    }
    /// L'appui suit l'arrivée de moins d'une demi-seconde, sans rien attendre entre les deux.
    /// `after` : une fenêtre qui s'ouvre ne prend aucun appui tant qu'elle n'a pas le focus.
    private func pressAtOnce(_ app: XCUIApplication, _ start: String, _ wait: TimeInterval = 14, after: UInt32 = 0) {
        let e = find(app, start), limit = Date().addingTimeInterval(wait)
        while !e.exists, Date() < limit {}
        usleep(after)
        remote.press(.select)
    }
    /// Une connexion ordinaire, puis l'image seule (le simulateur ne lui donne pas la télécommande : le menu ne s'y ouvre pas).
    private func inSession(_ app: XCUIApplication, line: UInt = #line) {
        let step = find(app, "Premières images")
        XCTAssertTrue(step.waitForExistence(timeout: 10), "la connexion ordinaire", line: line)
        XCTAssertTrue(step.waitForNonExistence(timeout: 8), "l'image", line: line)
        sleep(2)
        for t in ["Se connecter", "Reprendre ici", "Réessayer", "La session continue sur", "Écran de droite"] { XCTAssertFalse(find(app, t).exists, t, line: line) }
        XCTAssertEqual(app.state, .runningForeground, line: line)
    }
    /// Le panneau « Continuer sur… », depuis le menu ouvert.
    private func continueOn(_ app: XCUIApplication, line: UInt = #line) {
        XCTAssertTrue(app.buttons["Reprendre"].waitForExistence(timeout: 12), line: line)
        sleep(1)
        for _ in 0 ..< 3 { press(.left) }
        press(.select)
        usleep(700_000)
        XCTAssertTrue(reach("Choisir", .up, app, 5), focused(app), line: line)
        press(.select)
        sleep(1)
    }

    /// Recevoir : la question dit ce qui s'arrêtera, « Accepter une fois » d'abord ; un appui déjà parti n'y répond pas.
    func testReceive() {
        for screen in [[], ["-screen", "app"]] {
            let app = launch("asked", screen)
            pressAtOnce(app, "Continuer la session ici", after: 320_000)
            sleep(1)
            XCTAssertTrue(text(app, "Continuer la session ici", 1), "l'appui en cours n'a rien accepté \(screen)")
            XCTAssertTrue(text(app, "Le partage en cours s’arrêtera", 1))
            XCTAssertTrue(text(app, "L’enregistrement en cours s’arrêtera", 1))
            XCTAssertEqual(focused(app), "Accepter une fois")
            check(app, "question")
            press(.select)
            inSession(app)
        }
    }

    /// Retour refuse, et rend le focus d'avant.
    func testRefuse() {
        let app = launch("asked")
        XCTAssertTrue(text(app, "Continuer la session ici", 12))
        sleep(1)
        press(.menu)
        XCTAssertTrue(find(app, "Continuer la session ici").waitForNonExistence(timeout: 3))
        sleep(1)
        XCTAssertEqual(focused(app), "Se connecter")
        XCTAssertEqual(app.state, .runningForeground)
    }

    /// Un autre appareil entre en session : « Reprendre ici » passe devant, avec le focus ; l'appui sur « Se connecter » déjà parti ne prend pas la main.
    func testBringHere() {
        let app = launch("late")
        XCTAssertTrue(text(app, "Se connecter", 10))
        pressAtOnce(app, "En session sur Mac de Léa")
        sleep(1)
        XCTAssertFalse(text(app, "Demande envoyée", 1), "rien n'est parti")
        XCTAssertEqual(focused(app), "Reprendre ici")
        XCTAssertTrue(app.buttons["Reprendre la main"].exists)
        check(app, "accueil")
        press(.right)
        XCTAssertEqual(focused(app), "Reprendre la main")
        press(.left)
        press(.select)
        XCTAssertTrue(text(app, "Demande envoyée à Mac de Léa"))
        sleep(1)
        XCTAssertEqual(focused(app), "Annuler")
        press(.select)
        sleep(1)
        XCTAssertEqual(focused(app), "Reprendre ici", "annulée, elle se redemande")
        press(.select)
        inSession(app)
    }

    /// Le focus posé ailleurs ne bouge pas quand « Reprendre ici » arrive.
    func testBringLeavesFocusAlone() {
        let app = launch("late")
        XCTAssertTrue(text(app, "Se connecter", 10))
        press(.right)
        XCTAssertEqual(focused(app), "Votre ordinateur")
        XCTAssertTrue(text(app, "En session sur Mac de Léa", 10))
        sleep(1)
        XCTAssertEqual(focused(app), "Votre ordinateur")
    }

    /// Refusée là-bas : cela se dit, et le focus reste sur « Reprendre ici ».
    func testBringRefused() {
        let app = launch("here", ["-demoAnswer", "no"])
        XCTAssertTrue(text(app, "En session sur Mac de Léa", 10))
        sleep(1)
        XCTAssertEqual(focused(app), "Reprendre ici")
        press(.select)
        XCTAssertTrue(text(app, "La demande a été refusée", 10))
        sleep(1)
        XCTAssertEqual(focused(app), "Reprendre ici")
    }

    /// Envoyer : le panneau, l'attente, l'avis avec « Annuler », puis la page du départ et « Reprendre ici », jusqu'au retour de la session.
    func testContinueOn() {
        let app = launch("menu", ["-screen", "menu"])
        continueOn(app)
        XCTAssertTrue(text(app, "Votre session passe sur un autre appareil"))
        XCTAssertFalse(app.buttons["À gauche"].exists, "pas de côté à choisir")
        XCTAssertEqual(focused(app), "Tablette de la cuisine")
        press(.select)
        XCTAssertTrue(text(app, "Demande envoyée à Tablette"))
        sleep(1)
        XCTAssertEqual(focused(app), "Annuler")
        press(.select)
        sleep(1)
        XCTAssertEqual(focused(app), "Tablette de la cuisine", "annulée, on choisit de nouveau")
        press(.select)
        XCTAssertTrue(text(app, "Tablette de la cuisine prend la suite", 10))
        sleep(1)
        XCTAssertFalse(app.buttons["Reprendre"].exists, "le menu s'est refermé : l'image, et l'avis")
        XCTAssertTrue(text(app, "La session continue sur Tablette de la cuisine", 12))
        sleep(1)
        XCTAssertEqual(focused(app), "Reprendre ici")
        press(.select)
        XCTAssertTrue(text(app, "Demande envoyée", 4))
        sleep(1)
        XCTAssertEqual(focused(app), "Annuler")
        inSession(app)
    }

    /// Refusée, ou personne à qui l'envoyer : cela se dit, et le focus garde une place.
    func testContinueRefusedOrAlone() {
        var app = launch("menu", ["-screen", "menu", "-demoAnswer", "no"])
        continueOn(app)
        press(.select)
        XCTAssertTrue(text(app, "La demande a été refusée", 10))
        sleep(1)
        XCTAssertEqual(focused(app), "Tablette de la cuisine")
        app = launch("alone", ["-screen", "menu"])
        continueOn(app)
        XCTAssertTrue(text(app, "Ouvrez KyberNow Link sur l’appareil où continuer"))
        XCTAssertEqual(focused(app), "Annuler")
        press(.select)
        sleep(1)
        XCTAssertFalse(text(app, "Ouvrez KyberNow Link sur", 1))
        check(app, "panneau de l'ordinateur")
    }

    /// L'autre appareil ne répond plus : « Reprendre la main » au même endroit ; un appui déjà parti ne change pas de sens.
    func testMovedThenGone() {
        let app = launch("moved", ["-screen", "passage", "-demoThen", "gone"])
        XCTAssertTrue(text(app, "La session continue sur Mac de Léa", 14))
        sleep(1)
        XCTAssertEqual(focused(app), "Reprendre ici")
        check(app, "page du départ")
        pressAtOnce(app, "Reprendre la main")
        sleep(1)
        XCTAssertTrue(text(app, "La session continue sur Mac de Léa", 1), "l'appui en cours n'a rien repris")
        XCTAssertEqual(focused(app), "Reprendre la main")
        press(.menu)
        XCTAssertTrue(text(app, "Se connecter"))
        XCTAssertEqual(app.state, .runningForeground)
    }

    /// Sur la page d'un départ, l'appareil reçoit de nouveau : la question s'y pose, et la page retrouve le focus.
    func testAskedAfterLeaving() {
        for yes in [false, true] {
            let app = launch("moved", ["-screen", "passage", "-demoThen", "asked"])
            XCTAssertTrue(text(app, "La session continue sur Mac de Léa", 14))
            XCTAssertTrue(text(app, "Continuer la session ici", 10))
            sleep(1)
            XCTAssertEqual(focused(app), "Accepter une fois")
            press(yes ? .select : .menu)
            if yes { inSession(app) } else {
                sleep(1)
                XCTAssertEqual(focused(app), "Reprendre ici")
                check(app, "page du départ")
            }
        }
    }

    /// En session, la demande est un avis : elle ne prend ni le focus ni l'image ; les trois réponses s'atteignent par le menu.
    func testAskedInSession() {
        let app = launch("bring", ["-screen", "menu"])
        XCTAssertTrue(text(app, "Continuer la session sur Mac de Léa", 14))
        sleep(1)
        XCTAssertEqual(focused(app), "Reprendre", "le focus n'a pas bougé")
        press(.up)
        for b in ["Refuser", "Toujours accepter", "Accepter une fois"] { XCTAssertTrue(app.buttons[b].exists, b) }
        XCTAssertTrue(reach("Accepter une fois", .right, app, 3), focused(app))
        check(app, "avis")
        press(.select)
        XCTAssertTrue(text(app, "Mac de Léa prend la suite"))
        sleep(1)
        XCTAssertEqual(focused(app), "Reprendre", "l'avis répondu rend le focus")
        XCTAssertTrue(reach("Annuler", .up, app, 1), "l'avis s'atteint : \(focused(app))")
        XCTAssertTrue(text(app, "La session continue sur Mac de Léa", 12))
        sleep(1)
        XCTAssertEqual(focused(app), "Reprendre ici")
    }

    /// Elle n'est pas venue : la page dit pourquoi, et l'on peut prendre la main.
    func testNotPassed() {
        let app = launch("failed", ["-screen", "connecting"])
        XCTAssertTrue(text(app, "La session n’est pas passée ici", 12))
        XCTAssertTrue(text(app, "L’image de", 1))
        sleep(1)
        XCTAssertEqual(focused(app), "Reprendre la main")
        press(.menu)
        XCTAssertTrue(text(app, "Se connecter"))
    }

    /// Le texte le plus grand, en français et en anglais : tout tient.
    func testLargestText() {
        let size = ["-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityXXXL"]
        for (scene, args) in [("asked", []), ("here", []), ("here", ["-demoTitles", "YES"]), ("moved", ["-screen", "passage"]), ("bring", ["-screen", "menu"])] as [(String, [String])] {
            for language in ["(fr)", "(en)"] {
                let app = launch(scene, args + size + ["-AppleLanguages", language])
                sleep(9)
                check(app, "\(scene) \(language)")
                for b in ["Reprendre la main", "Votre ordinateur", "Take back control", "Your computer"] where app.buttons[b].exists { XCTAssertTrue(app.buttons[b].frame.maxY <= 1000, "\(b) sort de l'écran (\(language)) : \(app.buttons[b].frame)") }
                for t in app.staticTexts.allElementsBoundByIndex where t.exists && t.isHittable { XCTAssertTrue(t.frame.maxX <= 1925 && t.frame.maxY <= 1085, "« \(t.label) » déborde (\(scene) \(language)) : \(t.frame)") }
            }
        }
    }
}
