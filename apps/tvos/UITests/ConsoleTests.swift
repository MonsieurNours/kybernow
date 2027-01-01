// Une partie sur une console et ses réglages, à la télécommande, et le départ de
// l'app. Une démonstration : rien ne part sur le réseau.

import XCTest

final class ConsoleTests: XCTestCase {
    private let remote = XCUIRemote.shared

    private func launch(_ screen: String?, _ more: [String] = []) -> XCUIApplication {
        let app = XCUIApplication()
        app.launchArguments = ["-demo", "YES", "-AppleLanguages", "(fr)"] + (screen.map { ["-demoPlayStation", "YES", "-screen", $0] } ?? []) + more
        app.launch()
        return app
    }
    private func element(_ app: XCUIApplication) -> XCUIElement { app.descendants(matching: .any).element(matching: NSPredicate(format: "hasFocus == true")) }
    private func focused(_ app: XCUIApplication) -> String { let f = element(app); return f.exists ? f.label : "aucun" }
    private func press(_ b: XCUIRemote.Button) { remote.press(b); usleep(450_000) }
    private func text(_ app: XCUIApplication, _ start: String, _ wait: TimeInterval = 6) -> Bool {
        app.descendants(matching: .any).matching(NSPredicate(format: "label BEGINSWITH %@", start)).firstMatch.waitForExistence(timeout: wait)
    }
    private func reach(_ label: String, _ move: XCUIRemote.Button, _ app: XCUIApplication, _ limit: Int = 9) -> Bool {
        for _ in 0 ..< limit where !focused(app).hasPrefix(label) { press(move) }
        usleep(600_000)
        return focused(app).hasPrefix(label)
    }
    /// Le focus existe et tient dans l'écran.
    private func check(_ app: XCUIApplication, _ at: String, line: UInt = #line) {
        let f = element(app)
        guard f.exists else { return XCTFail("plus aucun focus : \(at)", line: line) }
        XCTAssertTrue(app.windows.firstMatch.frame.contains(f.frame), "\(f.label) sort de l'écran (\(at)) : \(f.frame)", line: line)
    }
    private func opened(_ app: XCUIApplication) {
        XCTAssertTrue(app.buttons["Reprendre"].waitForExistence(timeout: 12), "la barre ne s'est pas ouverte")
        sleep(1)
        XCTAssertEqual(focused(app), "Reprendre")
    }

    /// La barre : chaque panneau s'ouvre, tout s'y rejoint, Retour remonte d'un niveau puis rend la partie.
    func testBarAndPanels() {
        let app = launch("consoleMenu")
        opened(app)
        for label in ["Image", "Son", "Commandes"] {
            XCTAssertTrue(reach(label, .right, app), "« \(label) » introuvable (\(focused(app)))")
            check(app, label)
            press(.select)
            usleep(600_000)
            XCTAssertLessThan(element(app).frame.maxY, 830, "\(label) : on entre dans le panneau")
            // Tout en bas, on revient sur sa commande ; on remonte, et Retour la rend aussi.
            for _ in 0 ..< 12 where element(app).frame.maxY < 830 { press(.down); check(app, label) }
            XCTAssertTrue(focused(app).hasPrefix(label), focused(app))
            press(.up)
            usleep(600_000)
            XCTAssertLessThan(element(app).frame.maxY, 830)
            press(.menu)
            usleep(600_000)
            XCTAssertTrue(focused(app).hasPrefix(label), "Retour rend la commande (\(focused(app)))")
        }
        XCTAssertTrue(reach("Mettre en veille", .right, app))
        XCTAssertTrue(reach("Se déconnecter", .right, app))
        XCTAssertFalse(app.buttons["Partager"].exists, "une console ne se partage pas")
        XCTAssertTrue(reach("Statistiques", .left, app), focused(app))
        press(.menu)
        sleep(1)
        XCTAssertFalse(app.buttons["Reprendre"].exists, "Retour ferme le menu")
    }

    /// Les raccourcis, puis les réglages, depuis le menu : Retour rend le bouton d'où l'on vient.
    func testPagesGiveTheFocusBack() {
        let app = launch("consoleMenu")
        opened(app)
        XCTAssertTrue(reach("Commandes", .right, app))
        press(.select)
        usleep(600_000)
        for _ in 0 ..< 4 where !focused(app).hasPrefix("Réglages de la console") { press(.down) }
        press(.up)
        XCTAssertTrue(reach("Raccourcis", .left, app, 2), focused(app))
        press(.select)
        XCTAssertTrue(text(app, "Raccourcis clavier") || text(app, "Raccourcis", 1))
        sleep(1)
        check(app, "raccourcis")
        press(.menu)
        sleep(1)
        XCTAssertTrue(focused(app).hasPrefix("Raccourcis"), focused(app))
        XCTAssertTrue(reach("Réglages de la console", .down, app), focused(app))
        press(.select)
        sleep(2)
        XCTAssertEqual(focused(app), "Image")
        press(.menu)
        sleep(2)
        XCTAssertTrue(focused(app).hasPrefix("Réglages de la console"), focused(app))
    }

    /// Une connexion qui s'annule, une qui échoue, une partie arrêtée : toujours un bouton, et l'accueil au bout.
    func testLeavingBeforeAndAfterThePicture() {
        var app = launch("consoleConnecting")
        XCTAssertTrue(text(app, "Annuler"))
        sleep(1)
        XCTAssertEqual(focused(app), "Annuler")
        press(.select)
        sleep(2)
        XCTAssertFalse(app.buttons["Annuler"].exists)
        check(app, "accueil après « Annuler »")
        app = launch("consoleFailed")
        XCTAssertTrue(text(app, "Réessayer"))
        sleep(1)
        XCTAssertEqual(focused(app), "Réessayer")
        press(.menu)
        sleep(2)
        check(app, "accueil après un échec")
        app = launch("consoleStopped")
        XCTAssertTrue(text(app, "La partie s’est arrêtée", 12) || text(app, "La partie s'est arrêtée", 1))
        sleep(1)
        XCTAssertEqual(focused(app), "Réessayer")
        press(.left)
        XCTAssertEqual(focused(app), "Fermer")
        press(.select)
        sleep(3)
        check(app, "accueil après la fin")
        XCTAssertNotEqual(focused(app), "Fermer")
    }

    /// Les réglages : chaque rubrique se parcourt, un choix se prend, et retirer pose une question.
    func testSettings() {
        let app = launch("consoleSettings")
        XCTAssertTrue(text(app, "Manette"))
        sleep(1)
        XCTAssertEqual(focused(app), "Image")
        press(.select)
        sleep(1)
        for _ in 0 ..< 8 { check(app, "Image"); press(.down) }
        XCTAssertTrue(reach("Images par seconde", .up, app), focused(app))
        press(.select)
        sleep(1)
        press(.down)
        press(.select)
        sleep(1)
        XCTAssertEqual(focused(app), "Images par seconde", "un choix pris rend la ligne")
        XCTAssertEqual((element(app).value as? String)?.hasPrefix("30"), true, "le choix est pris")
        press(.menu)
        sleep(1)
        XCTAssertTrue(reach("Console", .down, app), focused(app))
        press(.select)
        sleep(1)
        XCTAssertTrue(reach("Retirer", .down, app), focused(app))
        press(.select)
        sleep(1)
        XCTAssertTrue(text(app, "Retirer"))
        check(app, "question")
        press(.menu)
        sleep(1)
        XCTAssertTrue(focused(app).hasPrefix("Retirer"), focused(app))
        press(.menu)
        press(.menu)
        sleep(2)
        check(app, "accueil")
    }

    /// Textes agrandis au plus grand : la barre, un panneau et les réglages tiennent dans l'écran.
    func testLargestText() {
        let size = ["-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityXXXL"]
        var app = launch("consoleMenu", size)
        opened(app)
        XCTAssertTrue(reach("Commandes", .right, app))
        press(.select)
        for _ in 0 ..< 6 { press(.down); check(app, "Commandes") }
        app = launch("consoleSettings", size)
        XCTAssertTrue(text(app, "Manette"))
        sleep(1)
        press(.select)
        for _ in 0 ..< 7 { check(app, "réglages"); press(.down) }
    }

    /// Au départ, l'accueil prend le focus dès qu'il se voit ; depuis le Top Shelf, la connexion s'annule.
    func testStartUp() {
        var app = launch(nil)
        XCTAssertTrue(text(app, "Se connecter", 10))
        usleep(900_000)
        XCTAssertTrue(focused(app).hasPrefix("Se connecter"), focused(app))
        app = launch("connecting")
        XCTAssertTrue(text(app, "Annuler"))
        sleep(1)
        XCTAssertEqual(focused(app), "Annuler")
        press(.menu)
        sleep(2)
        check(app, "accueil")
        XCTAssertNotEqual(focused(app), "Annuler")
    }
}
