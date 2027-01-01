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

    /// Un stick qui bouge tout seul : montré, mesuré, corrigé, réglé, puis remis comme avant.
    func testStickIsMeasuredAndFixed() {
        let app = launch(["-screen", "gamepads", "-demoStick", "16"])
        XCTAssertTrue(app.buttons["Corriger ce stick"].waitForExistence(timeout: 8))
        sleep(1)
        press(.right)
        at(app, "Corriger ce stick", "à droite de la liste")
        press(.select)
        XCTAssertTrue(app.buttons["Refaire la mesure"].waitForExistence(timeout: 8), "deux secondes, et le cercle est posé")
        sleep(1)
        at(app, "Terminé", "après la mesure")
        press(.up)
        at(app, "Taille du cercle", "la barre, au-dessus")
        let before = focused(app).value as? String ?? ""
        press(.right, 2)
        at(app, "Taille du cercle", "droite règle sans quitter la barre")
        XCTAssertNotEqual(focused(app).value as? String, before)
        press(.down)
        press(.right, 2)
        at(app, "Remettre comme avant", "le dernier bouton")
        press(.select)
        sleep(1)
        XCTAssertTrue(app.buttons["Régler les sticks"].exists, "retour à la liste")
        XCTAssertTrue(focused(app).exists, "le focus n'est pas perdu")
        press(.menu)
        XCTAssertTrue(app.buttons["Se connecter"].waitForExistence(timeout: 4))
    }

    /// Le stick poussé pendant le réglage : chaque bouton garde le focus qu'il a, « Stick droit » compris.
    func testPushedStickKeepsTheFocus() {
        let app = launch(["-screen", "gamepads", "-demoStick", "0", "-demoPush", "YES"])
        XCTAssertTrue(app.buttons["Régler les sticks"].waitForExistence(timeout: 8))
        sleep(1)
        for _ in 0 ..< 4 where focused(app).label != "Régler les sticks" { press(.down) }
        press(.select)
        sleep(1)
        // Une seconde sur trois, les autres boutons ne prennent pas le focus : on insiste.
        for (label, way) in [("Stick droit", XCUIRemote.Button.up), ("Stick gauche", .left), ("Taille du cercle", .down), ("Mesurer quand même", .down), ("Terminé", .left)] {
            for _ in 0 ..< 10 where focused(app).label != label { press(way) }
            for _ in 0 ..< 8 {
                XCTAssertTrue(focused(app).exists, "focus perdu sur « \(label) »")
                XCTAssertEqual(focused(app).label, label, "le stick ne change pas de bouton")
                usleep(500_000)
            }
        }
    }

    /// L'app quittée pendant une mesure, le stick penché : plus rien n'arrive, et aucun cercle ne se pose.
    func testLeavingTheAppMeasuresNothing() {
        let app = launch(["-screen", "gamepads", "-demoStick", "30"])
        XCTAssertTrue(app.buttons["Corriger ce stick"].waitForExistence(timeout: 8))
        sleep(1)
        press(.right)
        at(app, "Corriger ce stick", "à droite de la liste")
        remote.press(.select)
        remote.press(.home)
        sleep(3)
        app.activate()
        sleep(4)
        XCTAssertFalse(app.buttons["Refaire la mesure"].exists, "aucun cercle posé")
        XCTAssertTrue(app.staticTexts["Bougez le stick, puis lâchez-le"].exists, "la page attend que la manette parle")
        press(.menu)
        sleep(1)
        at(app, "Essayer toutes les touches", "Retour annule la mesure")
        press(.left)
        for _ in 0 ..< 4 where focused(app).label != "Régler les sticks" { press(.down) }
        press(.select)
        sleep(1)
        XCTAssertTrue(app.buttons["Mesurer quand même"].exists, "rien n'est réglé")
    }
}
