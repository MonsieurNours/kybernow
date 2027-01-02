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
