// Les réglages à la télécommande : chaque rubrique et chaque ligne se
// rejoignent, le focus reste entier à l'écran, Retour et gauche remontent d'un
// niveau et rendent la ligne d'où l'on est parti.

import XCTest

final class SettingsTests: XCTestCase {
    private let remote = XCUIRemote.shared

    private func launch(_ args: [String]) -> XCUIApplication {
        let app = XCUIApplication()
        app.launchArguments = ["-demo", "YES", "-AppleLanguages", "(fr)"] + args
        app.launch()
        return app
    }
    private func focused(_ app: XCUIApplication) -> XCUIElement { app.descendants(matching: .any).element(matching: NSPredicate(format: "hasFocus == true")) }
    private func press(_ b: XCUIRemote.Button, _ n: Int = 1) { for _ in 0 ..< n { remote.press(b); usleep(450_000) } }

    /// Le focus existe et tient dans la liste, à l'écran.
    @discardableResult
    private func check(_ app: XCUIApplication, _ at: String, line: UInt = #line) -> String {
        let f = focused(app)
        guard f.exists else { XCTFail("plus aucun focus : \(at)", line: line); return "" }
        let r = f.frame
        XCTAssertTrue(r.minX >= 0 && r.minY >= 0 && r.maxX <= 800 && r.maxY <= 1080, "\(f.label) sort de la liste (\(at)) : \(r)", line: line)
        return f.label
    }

    /// Du haut en bas d'une liste ; rend ce qu'on a vu.
    private func walk(_ app: XCUIApplication, _ at: String) -> [String] {
        var seen = [check(app, at)]
        for _ in 0 ..< 24 {
            press(.down)
            let l = check(app, at)
            if l == seen.last { break }
            seen.append(l)
        }
        return seen
    }

    private func open(_ app: XCUIApplication, _ label: String, line: UInt = #line) {
        for _ in 0 ..< 24 where focused(app).label != label { press(.up); if focused(app).label == label { break } }
        XCTAssertEqual(focused(app).label, label, line: line)
        press(.select)
        usleep(600_000)
    }

    /// Chaque rubrique de l'ordinateur, chacune de ses lignes, et retour à la rubrique.
    func testEveryComputerSection() {
        let app = launch(["-screen", "settings"])
        XCTAssertTrue(app.buttons["Commandes"].waitForExistence(timeout: 6))
        sleep(1)
        let sections = walk(app, "rubriques")
        for s in ["Image", "Son et caméra", "Commandes", "Connexion", "Écrans et son", "Veille et réveil", "Applications", "Invités", "Prêt", "Enregistrements", "Mise à jour", "Tour du bureau"] {
            XCTAssertTrue(sections.contains(s), "« \(s) » jamais atteinte : \(sections)")
        }
        for (s, expects) in [("Mise à jour", ["Redémarrer la Station"]), ("Commandes", ["Télécommande en souris", "Ordre des joueurs"]), ("Image", ["Profil", "Débit", "Définition", "Caler la télé sur la session"])] {
            for _ in 0 ..< 14 where focused(app).label != s { press(.up) }
            XCTAssertEqual(focused(app).label, s)
            press(.select)
            usleep(600_000)
            let rows = walk(app, s)
            for e in expects { XCTAssertTrue(rows.contains(e), "« \(e) » jamais atteint dans « \(s) » : \(rows)") }
            press(s == "Image" ? .menu : .left)
            usleep(600_000)
            XCTAssertEqual(check(app, "retour de \(s)"), s)
        }
        press(.menu)
        XCTAssertTrue(app.buttons["Se connecter"].waitForExistence(timeout: 4), "Retour, depuis les rubriques, rend l'accueil")
    }

    /// Un choix se prend, se montre sur sa ligne, et le focus y revient.
    func testChoiceAndDial() {
        let app = launch(["-screen", "settings"])
        XCTAssertTrue(app.buttons["Commandes"].waitForExistence(timeout: 6))
        sleep(1)
        press(.right)
        usleep(600_000)
        XCTAssertEqual(check(app, "Image"), "Profil", "droite ouvre la rubrique, sur sa première ligne")
        for _ in 0 ..< 12 where focused(app).label != "Quand une image se perd" { press(.down) }
        XCTAssertEqual(focused(app).value as? String, "Rapide")
        press(.select)
        usleep(600_000)
        XCTAssertEqual(check(app, "choix"), "Rapide", "le choix pris a le focus")
        press(.down)
        press(.select)
        sleep(1)
        XCTAssertEqual(check(app, "après le choix"), "Quand une image se perd")
        XCTAssertEqual(focused(app).value as? String, "Fiable")
        for _ in 0 ..< 4 where focused(app).label != "Débit" { press(.up) }
        let before = focused(app).value as? String
        press(.select)
        usleep(600_000)
        press(.right, 2)
        XCTAssertEqual(check(app, "débit"), "Débit", "gauche et droite règlent, sans quitter la valeur")
        press(.select)
        sleep(1)
        XCTAssertEqual(check(app, "après le débit"), "Débit")
        XCTAssertNotEqual(focused(app).value as? String, before)
        // Réglé à la main : la valeur du profil se reprend.
        press(.select)
        usleep(600_000)
        press(.down)
        let again = check(app, "reprendre")
        XCTAssertTrue(again.hasPrefix("Reprendre"))
        press(.select)
        sleep(1)
        let after = focused(app).value as? String ?? ""
        XCTAssertTrue(!after.isEmpty && again.contains(after), "« \(again) » a donné « \(after) »")
    }

    /// Le profil Auto se teste sur place, et ses réglages sont pris à la fin ; Retour l'arrête.
    func testAutoProfileTestsInPlace() {
        let app = launch(["-screen", "settings"])
        XCTAssertTrue(app.buttons["Commandes"].waitForExistence(timeout: 6))
        sleep(1)
        press(.right)
        usleep(600_000)
        press(.select)
        usleep(600_000)
        for _ in 0 ..< 4 where focused(app).label != "Auto" { press(.down) }
        press(.select)
        sleep(1)
        press(.menu)
        sleep(1)
        XCTAssertEqual(check(app, "test arrêté"), "Profil")
        XCTAssertEqual(focused(app).value as? String, "Jeu", "arrêté, rien ne change")
        press(.select)
        usleep(600_000)
        for _ in 0 ..< 4 where focused(app).label != "Auto" { press(.down) }
        press(.select)
        XCTAssertTrue(app.buttons["Appliquer"].waitForExistence(timeout: 40), "les réglages proposés, sur leur page")
        sleep(1)
        XCTAssertEqual(focused(app).label, "Appliquer")
        // Rien n'a changé tant qu'on n'applique pas.
        press(.menu)
        sleep(1)
        XCTAssertEqual(check(app, "proposition refusée"), "Auto")
        press(.menu)
        sleep(1)
        XCTAssertEqual(focused(app).value as? String, "Jeu", "refusée, rien ne change")
        press(.select)
        usleep(700_000)
        for _ in 0 ..< 4 where focused(app).label != "Auto" { press(.down) }
        press(.select)
        XCTAssertTrue(app.buttons["Appliquer"].waitForExistence(timeout: 40))
        sleep(1)
        press(.select)
        sleep(2)
        XCTAssertEqual(check(app, "test fini"), "Profil")
        XCTAssertEqual(focused(app).value as? String, "Auto")
    }

    /// Un test raté se recommence sur place, et rien n'est resté bloqué en le quittant.
    func testFailedAutoTestCanBeRetried() {
        let app = launch(["-screen", "settings", "-demoAutoFails", "YES"])
        XCTAssertTrue(app.buttons["Commandes"].waitForExistence(timeout: 6))
        sleep(1)
        press(.right)
        usleep(700_000)
        press(.select)
        usleep(700_000)
        for _ in 0 ..< 4 where focused(app).label != "Auto" { press(.down) }
        press(.select)
        XCTAssertTrue(app.buttons["Réessayer"].waitForExistence(timeout: 20))
        sleep(1)
        press(.select)
        sleep(3)
        XCTAssertTrue(app.buttons["Réessayer"].waitForExistence(timeout: 20), "« Réessayer » relance le test")
        press(.menu)
        sleep(1)
        XCTAssertEqual(check(app, "échec quitté"), "Auto")
        for _ in 0 ..< 4 where focused(app).label != "Bureau" { press(.up) }
        press(.select)
        sleep(1)
        XCTAssertEqual(focused(app).value as? String, "Bureau", "on choisit encore un profil")
    }

    /// Un double appui ouvre la rubrique, et s'arrête là.
    func testDoublePressOnlyOpens() {
        let app = launch(["-screen", "settings"])
        XCTAssertTrue(app.buttons["Commandes"].waitForExistence(timeout: 6))
        sleep(1)
        for s in ["Commandes", "Prêt"] {
            for _ in 0 ..< 12 where focused(app).label != s { press(.down) }
            XCTAssertEqual(focused(app).label, s)
            press(.select)
            sleep(1)
            let row = focused(app).label, before = focused(app).value as? String
            press(.left)
            sleep(1)
            XCTAssertEqual(focused(app).label, s)
            remote.press(.select)
            remote.press(.select)
            sleep(1)
            XCTAssertEqual(check(app, "double appui sur \(s)"), row, "la rubrique s'ouvre, et rien d'autre")
            XCTAssertEqual(focused(app).value as? String, before, "sa première ligne n'a pas bougé")
            press(.left)
            sleep(1)
        }
        press(.left)
        sleep(1)
        XCTAssertTrue(app.buttons["Commandes"].exists, "« gauche » ne ferme pas la page")
    }

    /// Hors ligne : ses rubriques sont fermées, et l'on peut le réveiller de là.
    func testOfflineComputer() {
        let app = launch(["-screen", "settings", "-demoState", "offline"])
        XCTAssertTrue(app.buttons["Veille et réveil"].waitForExistence(timeout: 6))
        sleep(1)
        for _ in 0 ..< 8 where focused(app).label != "Veille et réveil" { press(.down) }
        press(.select)
        usleep(600_000)
        XCTAssertTrue(["Réveiller", "Retour"].contains(check(app, "fermée")))
        for _ in 0 ..< 3 where focused(app).label != "Retour" { press(.down) }
        press(.select)
        usleep(600_000)
        XCTAssertEqual(check(app, "retour"), "Veille et réveil")
    }

    /// Les réglages de l'app, et le journal : rien ne part sans « Afficher le QR code ».
    func testAppSettings() {
        let app = launch(["-screen", "app"])
        XCTAssertTrue(app.buttons["Général"].waitForExistence(timeout: 6))
        sleep(1)
        let sections = walk(app, "rubriques")
        XCTAssertEqual(sections, ["Comptes", "Général", "Cette télé", "Raccourcis", "À propos"])
        for _ in 0 ..< 5 where focused(app).label != "Cette télé" { press(.up) }
        press(.select)
        usleep(600_000)
        for _ in 0 ..< 6 where focused(app).label != "Envoyer le journal" { press(.down) }
        press(.select)
        usleep(600_000)
        XCTAssertEqual(check(app, "journal"), "Afficher le QR code")
        press(.select)
        sleep(1)
        XCTAssertEqual(check(app, "sans relais"), "Réessayer")
        press(.menu)
        usleep(600_000)
        XCTAssertEqual(check(app, "retour du journal"), "Envoyer le journal")
        press(.menu)
        usleep(600_000)
        XCTAssertEqual(check(app, "rubriques"), "Cette télé")
        press(.menu)
        XCTAssertTrue(app.buttons["Se connecter"].waitForExistence(timeout: 4))
    }

    /// Le texte le plus grand : tout se rejoint encore.
    func testLargestText() {
        let app = launch(["-screen", "settings", "-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityXXXL"])
        XCTAssertTrue(app.buttons["Commandes"].waitForExistence(timeout: 6))
        sleep(1)
        press(.select)
        usleep(600_000)
        let rows = walk(app, "Image, grand texte")
        XCTAssertTrue(rows.contains("Caler la télé sur la session"), "\(rows)")
    }
}
