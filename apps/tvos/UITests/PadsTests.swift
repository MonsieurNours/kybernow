// Les manettes, leur essai et le réglage du HDR, à la télécommande : tout se
// rejoint, rien ne perd le focus, et Retour remonte d'un niveau à la fois.

import XCTest

final class PadsTests: XCTestCase {
    private let remote = XCUIRemote.shared

    private func launch(_ args: [String]) -> XCUIApplication {
        let app = XCUIApplication()
        app.launchArguments = ["-demo", "YES", "-AppleLanguages", "(fr)"] + args
        app.launch()
        return app
    }
    private func focused(_ app: XCUIApplication) -> XCUIElement { app.descendants(matching: .any).element(matching: NSPredicate(format: "hasFocus == true")) }
    private func press(_ b: XCUIRemote.Button, _ n: Int = 1) { for _ in 0 ..< n { remote.press(b); usleep(500_000) } }
    private func at(_ app: XCUIApplication, _ label: String, _ why: String, line: UInt = #line) {
        let f = focused(app)
        guard f.exists else { return XCTFail("plus aucun focus : \(why)", line: line) }
        XCTAssertTrue(f.label.hasPrefix(label), "\(why) : « \(f.label) » au lieu de « \(label) »", line: line)
        XCTAssertTrue(f.frame.minX >= 0 && f.frame.minY >= 0 && f.frame.maxX <= 1920 && f.frame.maxY <= 1080, "\(f.label) sort de l'écran : \(f.frame)", line: line)
    }

    func testPads() {
        let app = launch(["-screen", "gamepads", "-hdrScreen", "YES"])
        XCTAssertTrue(app.buttons["Essayer toutes les touches"].waitForExistence(timeout: 6))
        sleep(1)
        at(app, "J1", "la première manette")
        press(.down)
        at(app, "J2", "la seconde")
        press(.select)
        press(.right)
        at(app, "Essayer toutes les touches", "à droite")
        press(.right)
        at(app, "Faire vibrer", "la vibration")
        press(.select)
        press(.right)
        at(app, "Réglage du HDR", "le réglage du HDR")
        press(.left, 3)
        at(app, "J2", "« gauche » revient à la manette choisie")
        press(.right)
        at(app, "Essayer toutes les touches", "et l'on y retourne")
        press(.select)
        XCTAssertTrue(app.staticTexts["En essai, les touches ne pilotent plus l’app."].waitForExistence(timeout: 4) || app.descendants(matching: .any)["En essai, les touches ne pilotent plus l’app."].exists)
        press(.menu)
        at(app, "Essayer toutes les touches", "Retour finit l'essai")
        press(.menu)
        XCTAssertTrue(app.buttons["Se connecter"].waitForExistence(timeout: 4), "Retour ferme la page")
    }

    func testNoPad() {
        let app = launch(["-screen", "gamepads", "-demoPads", "0"])
        XCTAssertTrue(app.descendants(matching: .any)["Aucune manette"].waitForExistence(timeout: 6))
        sleep(1)
        press(.menu)
        XCTAssertTrue(app.buttons["Se connecter"].waitForExistence(timeout: 4), "Retour marche sans rien à choisir")
    }

    func testCalibration() {
        let app = launch(["-screen", "hdrCalibration", "-hdrScreen", "YES"])
        sleep(3)
        at(app, "Les lumières les plus vives", "la première valeur")
        let before = focused(app).value as? String
        press(.right, 2)
        at(app, "Les lumières les plus vives", "droite règle sans quitter la valeur")
        XCTAssertNotEqual(focused(app).value as? String, before)
        press(.select)
        sleep(1)
        at(app, "Tout l’écran en pleine lumière", "OK passe à la suite")
        press(.menu)
        sleep(1)
        at(app, "Les lumières les plus vives", "Retour revient d'une étape")
        press(.down)
        at(app, "Suivant", "les boutons, dessous")
        press(.select)
        for next in ["Le noir", "Le blanc des fenêtres"] { sleep(1); press(.select); sleep(1); at(app, next, "l'étape suivante") }
        press(.select)
        sleep(1)
        at(app, "Terminer", "c'est réglé")
        press(.right)
        at(app, "Recommencer", "recommencer")
        press(.right)
        at(app, "Revenir au réglage automatique", "l'automatique")
        press(.select)
        XCTAssertTrue(app.buttons["Raccourcis"].waitForExistence(timeout: 4), "les réglages de l'app reviennent")
    }
}
