// Parcours à la télécommande : ce qu'on fait sur l'Apple TV, appui par appui.

import XCTest

final class RemoteNavigationTests: XCTestCase {
    private let remote = XCUIRemote.shared

    private func launch(_ args: [String] = []) -> XCUIApplication {
        let app = XCUIApplication()
        // Libellés cherchés en français, quelle que soit la langue du simulateur.
        app.launchArguments = ["-demo", "YES", "-AppleLanguages", "(fr)"] + args
        app.launch()
        return app
    }

    /// Le bouton qui a le focus.
    private func focused(_ app: XCUIApplication) -> XCUIElement {
        app.descendants(matching: .any).element(matching: NSPredicate(format: "hasFocus == true"))
    }

    /// Appuie sur `move` jusqu'à ce que le focus soit sur `label` (au plus `limit` fois) :
    /// la rangée de l'accueil gagne des puces avec les versions (« Auto », HDR…).
    @discardableResult
    private func reach(_ label: String, by move: XCUIRemote.Button, limit: Int = 8, in app: XCUIApplication) -> Bool {
        for _ in 0..<limit {
            if focused(app).label == label { return true }
            remote.press(move)
            usleep(400_000)
        }
        return focused(app).label == label
    }

    /// De « Se connecter », à droite : « Votre ordinateur », ses réglages.
    func testSettingsReachableFromHome() {
        let app = launch()
        XCTAssertTrue(app.buttons["Votre ordinateur"].waitForExistence(timeout: 5))
        sleep(1)
        XCTAssertEqual(focused(app).label, "Se connecter", "le bouton principal a le focus à l'arrivée")
        XCTAssertTrue(reach("Votre ordinateur", by: .right, limit: 2, in: app), focused(app).label)
        remote.press(.select)
        XCTAssertTrue(app.staticTexts["Statistiques"].waitForExistence(timeout: 3))
    }

    /// L'accueil avec ses titres (`-demoTitles YES`) : le focus descend de
    /// l'ordinateur aux titres, puis aux autres ordinateurs ; il est toujours
    /// quelque part, entier à l'écran ; une rangée quittée puis retrouvée rend
    /// l'élément laissé ; Retour remonte à « Se connecter ».
    func testHomeFocusStaysOnScreen() {
        let app = launch(["-demoTitles", "YES"])
        XCTAssertTrue(app.buttons["Se connecter"].waitForExistence(timeout: 5))
        sleep(1)
        let screen = app.windows.firstMatch.frame
        var path: [String] = []
        func press(_ b: XCUIRemote.Button) {
            remote.press(b)
            usleep(500_000)
            let f = focused(app)
            XCTAssertTrue(f.exists, "focus perdu après \(path)")
            guard f.exists else { return }
            path.append(f.label)
            XCTAssertTrue(screen.contains(f.frame), "\(f.label) sort de l'écran : \(f.frame)")
        }
        XCTAssertTrue(reach("Reprendre, Valrouge", by: .down, limit: 3, in: app), "les titres sous les profils (\(focused(app).label))")
        for _ in 0..<3 { press(.right) }
        let left = focused(app).label
        press(.up)
        XCTAssertFalse(focused(app).label == left)
        press(.down)
        XCTAssertEqual(focused(app).label, left, "la rangée rend l'élément laissé")
        for _ in 0..<12 { press(.right) }
        XCTAssertEqual(focused(app).label, "Tout voir")
        for _ in 0..<14 { press(.left) }
        XCTAssertEqual(focused(app).label, "Reprendre, Valrouge")
        press(.down)
        XCTAssertFalse(focused(app).label.hasPrefix("Reprendre"), "les autres ordinateurs sous les titres (\(focused(app).label))")
        remote.press(.menu)
        sleep(1)
        XCTAssertEqual(focused(app).label, "Se connecter", "Retour remonte d'abord")
        press(.up)
        XCTAssertTrue(["Ajouter un ordinateur", "Rejoindre avec un code", "Réglages de l’app"].contains(focused(app).label), focused(app).label)
    }

    /// Descendre partout, remonter partout : le focus existe toujours, entier à
    /// l'écran ; revenue en haut, la page est exactement où elle était (sur une
    /// autre télé, elle restait remontée : le nom et les boutons coupés).
    private func walk(_ args: [String], start: String = "Se connecter", name: String? = "Tour du bureau", rows: Int, file: StaticString = #filePath, line: UInt = #line) {
        let app = launch(args), what = args.joined(separator: " ")
        XCTAssertTrue(app.buttons[start].waitForExistence(timeout: 8), what, file: file, line: line)
        sleep(1)
        let screen = app.windows.firstMatch.frame, button = app.buttons[start].frame, title = name.map { app.staticTexts[$0].firstMatch.frame }
        var path: [String] = []
        /// Faux : le focus n'a pas bougé.
        func press(_ b: XCUIRemote.Button) -> Bool {
            let was = focused(app), before = was.exists ? "\(was.label) \(was.frame)" : ""
            remote.press(b)
            usleep(450_000)
            let f = focused(app)
            guard f.exists else { XCTFail("\(what) : focus perdu après \(path)", file: file, line: line); return false }
            path.append(f.label)
            XCTAssertTrue(screen.contains(f.frame), "\(what) : \(f.label) coupé, \(f.frame)", file: file, line: line)
            return "\(f.label) \(f.frame)" != before
        }
        var down = 0
        while down < 10, press(.down) {
            down += 1
            // Chaque rangée d'un bout à l'autre.
            var n = 0
            while n < 14, press(.right) { n += 1 }
            while n > 0, press(.left) { n -= 1 }
        }
        XCTAssertGreaterThanOrEqual(down, rows, "\(what) : rangées atteintes \(path)", file: file, line: line)
        var up = 0
        while up < 12, press(.up) { up += 1 }
        XCTAssertGreaterThanOrEqual(up, down, "\(what) : tout remonter \(path)", file: file, line: line)
        XCTAssertEqual(app.buttons[start].frame.midY, button.midY, accuracy: 3, "\(what) : la page n'est pas redescendue", file: file, line: line)
        if let name, let title { XCTAssertEqual(app.staticTexts[name].firstMatch.frame.midY, title.midY, accuracy: 3, "\(what) : le nom reste coupé", file: file, line: line) }
        // Retour, tout en bas, remonte la page avant de quitter.
        var low = 0
        while low < 12, press(.down) { low += 1 }
        remote.press(.menu)
        sleep(1)
        XCTAssertEqual(focused(app).label, start, "\(what) : Retour remonte d'abord", file: file, line: line)
        XCTAssertEqual(app.buttons[start].frame.midY, button.midY, accuracy: 6, "\(what) : Retour remonte la page", file: file, line: line)
        app.terminate()
    }

    func testHomeWalkWithTitles() { walk(["-demoTitles", "YES"], rows: 3) }
    func testHomeWalkWithoutTitles() { walk([], rows: 2) }
    func testHomeWalkOneComputer() { walk(["-demoOne", "YES", "-demoTitles", "YES"], rows: 2) }
    func testHomeWalkOneComputerAlone() { walk(["-demoOne", "YES"], rows: 1) }
    func testHomeWalkWithBanner() { walk(["-demoTitles", "YES", "-demoStation", "update"], rows: 4) }
    func testHomeWalkOffline() { walk(["-demoTitles", "YES", "-demoState", "offline"], start: "Réveiller", rows: 3) }
    func testHomeWalkWithConsoles() { walk(["-demoTitles", "YES", "-demoPlayStation", "YES"], rows: 3) }

    /// Une fenêtre ouverte garde toutes les touches : toutes les directions, et
    /// OK sur son bouton ; dessous, l'accueil n'a pas bougé (ni focus, ni place,
    /// ni profil), et le focus revient d'où l'on venait.
    private func holdsEverything(_ args: [String], from: String, moves: [XCUIRemote.Button], window: String,
                                 file: StaticString = #filePath, line: UInt = #line) {
        let app = launch(args)
        XCTAssertTrue(app.buttons["Se connecter"].waitForExistence(timeout: 8), window, file: file, line: line)
        sleep(1)
        let place = app.buttons["Se connecter"].frame, profile = app.buttons["Jeu"].isSelected
        for m in moves { remote.press(m); usleep(450_000) }
        XCTAssertEqual(focused(app).label, from, file: file, line: line)
        remote.press(.select)
        let mark = app.descendants(matching: .any)[window].firstMatch
        XCTAssertTrue(mark.waitForExistence(timeout: 5), "\(window) ne s'ouvre pas", file: file, line: line)
        sleep(1)
        let screen = app.windows.firstMatch.frame
        for b: XCUIRemote.Button in [.up, .up, .left, .left, .down, .down, .down, .right, .right, .up, .left] {
            remote.press(b)
            usleep(350_000)
            let f = focused(app)
            XCTAssertTrue(f.exists, "\(window) : focus perdu", file: file, line: line)
            guard f.exists else { continue }
            XCTAssertFalse(["Se connecter", "Votre ordinateur", "Bureau", "Rejoindre avec un code"].contains(f.label), "\(window) : le focus est passé dessous (\(f.label))", file: file, line: line)
            XCTAssertTrue(screen.contains(f.frame), "\(window) : \(f.label) coupé", file: file, line: line)
        }
        XCTAssertTrue(mark.exists, "\(window) reste ouverte", file: file, line: line)
        remote.press(.menu)
        sleep(2)
        XCTAssertFalse(mark.exists, "\(window) se ferme", file: file, line: line)
        XCTAssertEqual(focused(app).label, from, "le focus revient d'où l'on venait", file: file, line: line)
        XCTAssertEqual(app.buttons["Se connecter"].frame.midY, place.midY, accuracy: 6, "l'accueil n'a pas bougé", file: file, line: line)
        XCTAssertEqual(app.buttons["Jeu"].isSelected, profile, "le profil n'a pas changé", file: file, line: line)
        app.terminate()
    }

    /// Le menu du compte : ouvert du bandeau du haut, il rend le focus au bouton du compte.
    func testAccountMenuHoldsEverything() {
        holdsEverything(["-demoAccount", "YES"], from: "Camille", moves: [.up, .right, .right, .right, .right], window: "Changer de compte")
    }

    /// Son premier choix, qui a le focus, ne change rien au compte.
    func testAccountMenuOpensOnManage() {
        let app = launch(["-demoAccount", "YES"])
        XCTAssertTrue(app.buttons["Camille"].waitForExistence(timeout: 8))
        sleep(1)
        remote.press(.up)
        usleep(500_000)
        XCTAssertTrue(reach("Camille", by: .right, limit: 5, in: app), focused(app).label)
        remote.press(.select)
        XCTAssertTrue(app.buttons["Gérer le compte"].waitForExistence(timeout: 5))
        sleep(1)
        XCTAssertEqual(focused(app).label, "Gérer le compte")
    }

    /// Un double appui sur « Se connecter » ne connecte puis n'annule pas : le second ne compte pas.
    func testDoublePressDoesNotCancel() {
        let app = launch()
        XCTAssertTrue(app.buttons["Se connecter"].waitForExistence(timeout: 8))
        sleep(1)
        remote.press(.select)
        remote.press(.select)
        sleep(2)
        XCTAssertFalse(app.buttons["Votre ordinateur"].exists, "le second appui a rendu l'accueil")
    }

    /// Un double appui sur « Tout voir » n'ouvre pas le premier titre.
    func testDoublePressOnAllTitles() {
        let app = launch(["-demoTitles", "YES"])
        XCTAssertTrue(app.buttons["Se connecter"].waitForExistence(timeout: 8))
        sleep(1)
        XCTAssertTrue(reach("Reprendre, Valrouge", by: .down, limit: 3, in: app))
        XCTAssertTrue(reach("Tout voir", by: .right, limit: 12, in: app))
        remote.press(.select)
        remote.press(.select)
        sleep(3)
        XCTAssertTrue(app.buttons["Tout"].exists, "la fenêtre est toujours là")
        XCTAssertTrue(focused(app).label.hasPrefix("Valrouge"), focused(app).label)
    }

    /// « Tout voir » a le focus, et l'ordinateur est prêté : le focus passe au titre d'à côté, rien ne s'ouvre, et il y reste quand l'ordinateur revient.
    func testLoanWhileAllTitlesHasFocus() {
        let app = launch(["-demoTitles", "YES", "-demoLentAfter", "25", "-demoLentUntil", "50"])
        XCTAssertTrue(app.buttons["Se connecter"].waitForExistence(timeout: 8))
        sleep(1)
        XCTAssertTrue(reach("Reprendre, Valrouge", by: .down, limit: 3, in: app))
        XCTAssertTrue(reach("Tout voir", by: .right, limit: 12, in: app))
        XCTAssertTrue(app.buttons["Tout voir"].waitForNonExistence(timeout: 30), "prêté : « Tout voir » s'en va")
        sleep(3)
        let near = focused(app).label
        XCTAssertTrue(near.hasPrefix("La Veilleuse"), near)
        remote.press(.select)
        remote.press(.select, forDuration: 1.2)
        sleep(1)
        XCTAssertEqual(focused(app).label, near, "ni session, ni favori")
        remote.press(.up)
        sleep(1)
        XCTAssertTrue(focused(app).exists, "focus perdu vers le haut")
        XCTAssertFalse(focused(app).label == near)
        remote.press(.down)
        sleep(1)
        XCTAssertEqual(focused(app).label, near, "la rangée rend le titre laissé")
        XCTAssertTrue(app.buttons["Tout voir"].waitForExistence(timeout: 30), "rendu : « Tout voir » revient")
        sleep(1)
        XCTAssertEqual(focused(app).label, near, "le titre garde le focus")
    }

    /// Prêté pendant que « Tout voir » est ouvert : il se ferme, et ne revient pas tout seul.
    func testLoanClosesAllTitles() {
        let app = launch(["-demoTitles", "YES", "-demoLentAfter", "25", "-demoLentUntil", "40"])
        XCTAssertTrue(app.buttons["Se connecter"].waitForExistence(timeout: 8))
        sleep(1)
        XCTAssertTrue(reach("Reprendre, Valrouge", by: .down, limit: 3, in: app))
        XCTAssertTrue(reach("Tout voir", by: .right, limit: 12, in: app))
        remote.press(.select)
        XCTAssertTrue(app.buttons["Tout"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.buttons["Tout"].waitForNonExistence(timeout: 30), "prêté : la fenêtre se ferme")
        sleep(4)
        XCTAssertTrue(focused(app).exists, "le focus revient à l'accueil")
        XCTAssertTrue(app.buttons["Tout voir"].waitForExistence(timeout: 30))
        sleep(1)
        XCTAssertFalse(app.buttons["Tout"].exists, "rendu : elle ne se rouvre pas")
    }

    /// Une Station réinstallée : le focus reste sur « Ne pas me connecter » pendant qu'on lit.
    func testReinstalledStaysOnTheSafeButton() {
        let app = launch(["-demoProblem", "certificate"])
        XCTAssertTrue(reachFix(app), focused(app).label)
        remote.press(.select)
        XCTAssertTrue(app.buttons["Ne pas me connecter"].waitForExistence(timeout: 5))
        sleep(1)
        XCTAssertEqual(focused(app).label, "Ne pas me connecter")
        sleep(4)
        XCTAssertEqual(focused(app).label, "Ne pas me connecter", "le focus a sauté pendant la lecture")
        remote.press(.menu)
        XCTAssertTrue(app.buttons["Votre ordinateur"].waitForExistence(timeout: 5))
    }

    /// Le bouton du problème, à côté de sa phrase : juste au-dessus de « Se connecter ».
    private func reachFix(_ app: XCUIApplication) -> Bool {
        guard app.buttons["Votre ordinateur"].waitForExistence(timeout: 8) else { return false }
        sleep(1)
        remote.press(.up)
        usleep(500_000)
        return ["Comparer avant et maintenant", "Entrer le mot de passe"].contains(focused(app).label)
    }

    /// Retour pendant la vérification du mot de passe : l'accueil, et aucune session ensuite.
    func testBackWhileCheckingThePassword() {
        let app = launch(["-demoProblem", "password", "-demoPassword", "essai"])
        XCTAssertTrue(reachFix(app), focused(app).label)
        remote.press(.select)
        XCTAssertTrue(app.staticTexts["Nouveau mot de passe"].waitForExistence(timeout: 5))
        sleep(1)
        // Sous le champ, le bouton de droite est le plus proche ; « Se connecter » est à sa gauche.
        remote.press(.down)
        usleep(500_000)
        XCTAssertTrue(reach("Se connecter", by: .left, limit: 3, in: app), focused(app).label)
        remote.press(.select)
        usleep(500_000)
        remote.press(.menu)
        XCTAssertTrue(app.buttons["Votre ordinateur"].waitForExistence(timeout: 5), "Retour rend l'accueil")
        sleep(5)
        XCTAssertTrue(app.buttons["Votre ordinateur"].exists, "la session s'est ouverte quand même")
    }

    /// Pendant la recherche, le bouton principal est éteint : il garde le focus, OK n'y fait rien, et Retour marche toujours.
    func testDimmedMainButtonKeepsFocus() {
        let app = launch(["-demoState", "offline", "-demoNoWake", "YES"])
        XCTAssertTrue(app.buttons["Réessayer"].waitForExistence(timeout: 8))
        sleep(1)
        XCTAssertEqual(focused(app).label, "Réessayer")
        remote.press(.select)
        sleep(1)
        let dimmed = focused(app).label
        XCTAssertFalse(app.buttons["Réessayer"].exists, "la recherche a commencé")
        XCTAssertFalse(["", "Votre ordinateur", "Ajouter un ordinateur"].contains(dimmed), "le focus a quitté le bouton éteint (\(dimmed))")
        remote.press(.select)
        usleep(400_000)
        XCTAssertEqual(focused(app).label, dimmed, "OK n'y fait rien")
        XCTAssertTrue(app.buttons["Réessayer"].waitForExistence(timeout: 6))
        sleep(1)
        // Rien n'a répondu, et aucun compte : « Hors de chez vous ? » s'ouvre. Retour la ferme.
        if focused(app).label != "Réessayer" {
            remote.press(.menu)
            sleep(2)
        }
        XCTAssertEqual(focused(app).label, "Réessayer", "rallumé, il a toujours le focus")
        remote.press(.right)
        usleep(500_000)
        XCTAssertEqual(focused(app).label, "Votre ordinateur")
        remote.press(.menu)
        sleep(1)
        XCTAssertEqual(focused(app).label, "Réessayer", "Retour y revient")
        remote.press(.menu)
        XCTAssertTrue(app.wait(for: .runningBackground, timeout: 6) || app.state != .runningForeground, "Retour, de là, quitte l'app")
    }

    /// Le lien du Top Shelf : « Tout voir » se referme, rien ne reste devant la connexion.
    func testTopShelfLinkClosesWindows() {
        let app = launch(["-demoTitles", "YES", "-demoOpenAfter", "12"])
        XCTAssertTrue(app.buttons["Se connecter"].waitForExistence(timeout: 8))
        sleep(1)
        XCTAssertTrue(reach("Reprendre, Valrouge", by: .down, limit: 3, in: app))
        XCTAssertTrue(reach("Tout voir", by: .right, limit: 12, in: app))
        remote.press(.select)
        XCTAssertTrue(app.buttons["Tout"].waitForExistence(timeout: 4))
        XCTAssertTrue(app.buttons["Tout"].waitForNonExistence(timeout: 14), "la fenêtre est restée devant")
        sleep(1)
        XCTAssertFalse(app.buttons["Votre ordinateur"].exists, "la connexion est à l'écran")
        XCTAssertTrue(focused(app).exists, "et elle a le focus")
    }

    /// Ajouter par code : on choisit l'ordinateur, lui seul est nommé ; « Annuler » rend la liste.
    func testCodeGoesToTheChosenComputer() {
        let app = launch(["-screen", "add", "-addMethod", "2"])
        XCTAssertTrue(app.staticTexts["Choisissez l'ordinateur"].waitForExistence(timeout: 6))
        sleep(1)
        XCTAssertFalse(app.staticTexts["Acceptez ce code sur l'ordinateur"].exists, "aucun code avant un choix")
        remote.press(.right)
        usleep(500_000)
        remote.press(.select)
        XCTAssertTrue(app.staticTexts["Acceptez ce code sur l'ordinateur"].waitForExistence(timeout: 5))
        sleep(1)
        XCTAssertEqual(focused(app).label, "Annuler")
        let first = app.staticTexts["En attente de votre accord sur PC du salon…"].exists, second = app.staticTexts["En attente de votre accord sur PC du bureau d'à côté…"].exists
        XCTAssertTrue(first != second, "un seul ordinateur est demandé")
        remote.press(.select)
        XCTAssertTrue(app.staticTexts["Choisissez l'ordinateur"].waitForExistence(timeout: 4))
    }

    /// Retour quitte l'app depuis le bouton principal, à l'arrivée comme après s'être promené.
    func testBackQuitsFromTheMainButton() {
        for wander in [false, true] {
            let app = launch(["-demoTitles", "YES"])
            XCTAssertTrue(app.buttons["Se connecter"].waitForExistence(timeout: 8))
            sleep(1)
            if wander {
                for b: XCUIRemote.Button in [.down, .down, .right, .down] { remote.press(b); usleep(450_000) }
                remote.press(.menu)
                sleep(1)
                XCTAssertEqual(focused(app).label, "Se connecter", "Retour remonte d'abord")
                remote.press(.right)
                usleep(450_000)
                remote.press(.menu)
                sleep(1)
                XCTAssertEqual(focused(app).label, "Se connecter")
            }
            remote.press(.menu)
            XCTAssertTrue(app.wait(for: .runningBackground, timeout: 6) || app.state != .runningForeground, wander ? "après une promenade" : "à l'arrivée")
            app.terminate()
        }
    }

    /// Retirer un ordinateur : OK maintenu sur sa tuile, puis la question ; « Annuler » le garde et rend le focus à la tuile.
    func testRemovalAsksFirst() {
        let app = launch()
        XCTAssertTrue(app.buttons["Se connecter"].waitForExistence(timeout: 8))
        sleep(1)
        let tile = "Mac mini du studio, En ligne"
        XCTAssertTrue(reach(tile, by: .down, limit: 4, in: app), focused(app).label)
        remote.press(.select, forDuration: 1.2)
        let remove = app.descendants(matching: .any).matching(NSPredicate(format: "label BEGINSWITH %@", "Retirer")).firstMatch
        XCTAssertTrue(remove.waitForExistence(timeout: 4), "OK maintenu ouvre ce que l'on peut faire de l'ordinateur")
        // La dernière ligne du menu du système, dont le focus n'a pas de nom.
        for _ in 0..<4 { remote.press(.down); usleep(400_000) }
        remote.press(.select)
        XCTAssertTrue(app.buttons["Annuler"].waitForExistence(timeout: 5), "la question est posée")
        sleep(1)
        XCTAssertEqual(focused(app).label, "Annuler", "la question s'ouvre sur « Annuler », jamais sur l'action")
        remote.press(.select)
        sleep(2)
        XCTAssertFalse(app.buttons["Annuler"].exists)
        XCTAssertEqual(focused(app).label, tile, "l'ordinateur est toujours là, et garde le focus")
    }

    /// L'avis des Stations : le bouton principal a le focus, toutes les touches restent dans l'avis, Retour rend l'accueil.
    func testStationNoticeHoldsEverything() {
        let app = launch(["-demoStationNotice", "YES"])
        let later = app.buttons["Plus tard"]
        XCTAssertTrue(later.waitForExistence(timeout: 8), "l'avis ne s'ouvre pas")
        sleep(2)
        let screen = app.windows.firstMatch.frame
        XCTAssertEqual(focused(app).label, "Tout mettre à jour", "le bouton principal a le focus")
        var seen: Set<String> = [focused(app).label]
        for b: XCUIRemote.Button in [.up, .up, .left, .down, .down, .down, .right, .right, .up] {
            remote.press(b)
            usleep(350_000)
            let f = focused(app)
            XCTAssertTrue(f.exists, "focus perdu")
            guard f.exists else { continue }
            seen.insert(f.label)
            XCTAssertFalse(["Se connecter", "Votre ordinateur", "Bureau", "Ajouter un ordinateur"].contains(f.label), "le focus est passé dessous (\(f.label))")
            XCTAssertTrue(screen.contains(f.frame), "\(f.label) coupé")
        }
        XCTAssertEqual(seen, ["Mettre à jour", "Tout mettre à jour", "Plus tard"], "chaque bouton s'atteint")
        remote.press(.menu)
        sleep(2)
        XCTAssertFalse(later.exists)
        XCTAssertEqual(focused(app).label, "Se connecter")
    }

    /// « Annuler » dans la question du bandeau : OK y répond, et l'accueil n'a rien reçu.
    func testUpdateQuestionAnswers() {
        let app = launch(["-demoStation", "update", "-stationInSession", "YES"])
        XCTAssertTrue(app.buttons["Se connecter"].waitForExistence(timeout: 8))
        sleep(1)
        XCTAssertTrue(reach("Mettre à jour", by: .down, limit: 4, in: app), focused(app).label)
        remote.press(.select)
        XCTAssertTrue(app.buttons["Mettre à jour quand même"].waitForExistence(timeout: 5))
        sleep(1)
        XCTAssertEqual(focused(app).label, "Annuler", "la question s'ouvre sur « Annuler », jamais sur l'action")
        remote.press(.select)
        sleep(2)
        XCTAssertFalse(app.buttons["Mettre à jour quand même"].exists, "OK répond dans la question")
        XCTAssertTrue(app.buttons["Votre ordinateur"].exists, "rien ne s'est ouvert dessous")
        XCTAssertEqual(focused(app).label, "Mettre à jour")
    }

    /// « Tout voir », d'un bout à l'autre : chaque titre entier, le clavier et les sources à portée, OK répond sur une source.
    func testAllTitlesWalk() {
        let app = launch(["-demoTitles", "YES"])
        XCTAssertTrue(app.buttons["Se connecter"].waitForExistence(timeout: 8))
        sleep(1)
        XCTAssertTrue(reach("Reprendre, Valrouge", by: .down, limit: 3, in: app))
        XCTAssertTrue(reach("Tout voir", by: .right, limit: 12, in: app))
        remote.press(.select)
        sleep(2)
        let screen = app.windows.firstMatch.frame.insetBy(dx: 60, dy: 40)
        var seen: Set<String> = []
        func step(_ b: XCUIRemote.Button) {
            remote.press(b)
            usleep(450_000)
            let f = focused(app)
            XCTAssertTrue(f.exists, "focus perdu après \(seen)")
            guard f.exists else { return }
            seen.insert(f.label)
            XCTAssertTrue(screen.contains(f.frame), "\(f.label) coupé, \(f.frame)")
        }
        seen.insert(focused(app).label)
        for _ in 0..<8 { step(.right) }
        step(.down)
        for _ in 0..<8 { step(.left) }
        for title in ["Valrouge", "Cap Mistral", "Quinconce", "Col de Minuit", "La Veilleuse", "Navigateur"] {
            XCTAssertTrue(seen.contains { $0.hasPrefix(title) }, "\(title) n'est pas atteint : \(seen)")
        }
        XCTAssertTrue(reach("Tout", by: .up, limit: 4, in: app), focused(app).label)
        step(.right)
        let source = focused(app).label
        remote.press(.select)
        sleep(1)
        XCTAssertEqual(focused(app).label, source, "la source choisie garde le focus")
        XCTAssertTrue(app.buttons[source].isSelected)
        remote.press(.menu)
        sleep(1)
        XCTAssertEqual(focused(app).label, "Tout voir")
    }

    /// Texte agrandi au plus : le même parcours, rien de coupé ni de perdu.
    func testHomeWalkLargeText() {
        walk(["-demoTitles", "YES", "-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityXXXL"], rows: 3)
    }

    // MARK: Une fin de session ne ramène jamais à l'accueil sans rien dire (`-demoEnd`)

    /// La page d'une fin : son titre, son bouton principal sous le focus, toutes les touches chez elle, et Retour à l'accueil.
    private func endPage(_ args: [String], title: String, main: String, file: StaticString = #filePath, line: UInt = #line) {
        let app = launch(args)
        let said = app.staticTexts.matching(NSPredicate(format: "label CONTAINS %@", title)).firstMatch
        XCTAssertTrue(said.waitForExistence(timeout: 15), "\(title) n'est pas dit", file: file, line: line)
        sleep(2)
        XCTAssertEqual(focused(app).label, main, "le bouton principal a le focus", file: file, line: line)
        let screen = app.windows.firstMatch.frame
        for b: XCUIRemote.Button in [.right, .right, .up, .down, .left, .left] {
            remote.press(b)
            usleep(350_000)
            let f = focused(app)
            XCTAssertTrue(f.exists, "focus perdu", file: file, line: line)
            if f.exists { XCTAssertTrue(screen.contains(f.frame), "\(f.label) coupé", file: file, line: line) }
        }
        XCTAssertTrue(said.exists, file: file, line: line)
        remote.press(.menu)
        XCTAssertTrue(app.buttons["Votre ordinateur"].waitForExistence(timeout: 6), "Retour rend l'accueil", file: file, line: line)
        sleep(2)
        XCTAssertEqual(focused(app).label, "Se connecter", file: file, line: line)
        app.terminate()
    }

    func testEndSaysItsReason() { endPage(["-screen", "passage", "-demoEnd", "reason"], title: "Panne pour essai", main: "Reprendre") }
    func testEndRefusedByRelay() { endPage(["-screen", "passage", "-demoEnd", "relay"], title: "L’accès hors de chez vous est coupé", main: "Revenir à l’accueil") }
    func testEndElsewhere() { endPage(["-screen", "passage", "-demoEnd", "none"], title: "Un autre appareil a pris la main", main: "Reprendre") }

    /// Rendu par la personne elle-même : l'accueil, sans page. Un invité coupé sans raison : l'accueil, et un avis.
    func testEndGoesHome() {
        var app = launch(["-screen", "passage", "-demoEnd", "returned"])
        XCTAssertTrue(app.buttons["Votre ordinateur"].waitForExistence(timeout: 15))
        sleep(1)
        XCTAssertFalse(app.staticTexts["La session s’est arrêtée"].exists)
        XCTAssertEqual(focused(app).label, "Se connecter")
        app.terminate()
        app = launch(["-screen", "guest", "-demoRole", "player", "-demoEnd", "none"])
        XCTAssertTrue(app.staticTexts["La session s’est arrêtée"].waitForExistence(timeout: 15), "l'invité sait pourquoi il est revenu")
        XCTAssertTrue(app.buttons["Votre ordinateur"].waitForExistence(timeout: 5))
    }

    func testAllTitlesHoldsEverything() {
        let app = launch(["-demoTitles", "YES"])
        XCTAssertTrue(app.buttons["Se connecter"].waitForExistence(timeout: 8))
        sleep(1)
        let place = app.buttons["Se connecter"].frame
        XCTAssertTrue(reach("Reprendre, Valrouge", by: .down, limit: 3, in: app))
        XCTAssertTrue(reach("Tout voir", by: .right, limit: 12, in: app))
        remote.press(.select)
        sleep(2)
        let screen = app.windows.firstMatch.frame
        for b: XCUIRemote.Button in [.up, .right, .right, .down, .down, .down, .left, .left, .left, .up, .up, .up, .up] {
            remote.press(b)
            usleep(400_000)
            let f = focused(app)
            XCTAssertTrue(f.exists, "focus perdu")
            guard f.exists else { continue }
            XCTAssertFalse(["Se connecter", "Votre ordinateur", "Bureau", "Ajouter un ordinateur"].contains(f.label), "le focus est passé dessous (\(f.label))")
            XCTAssertTrue(screen.contains(f.frame), "\(f.label) coupé, \(f.frame)")
        }
        remote.press(.menu)
        sleep(1)
        XCTAssertEqual(focused(app).label, "Tout voir")
        remote.press(.menu)
        sleep(1)
        XCTAssertEqual(focused(app).label, "Se connecter")
        XCTAssertEqual(app.buttons["Se connecter"].frame.midY, place.midY, accuracy: 6)
    }

    /// Test Auto, choisi depuis l'accueil : « Réglages proposés » remplace les étapes pendant qu'on appuie.
    func testAutoTestHoldsEverything() { holdsEverything([], from: "Auto", moves: [.down, .right, .right, .right], window: "Annuler") }
    /// « {appareil} est connecté », après « Mettre à jour » du bandeau.
    func testUpdateQuestionHoldsEverything() {
        holdsEverything(["-demoStation", "update", "-stationInSession", "YES"], from: "Mettre à jour", moves: [.down, .down], window: "Mettre à jour quand même")
    }

    /// Test Auto (`-demoAutoTest done`) : quand « Réglages proposés » remplace
    /// les étapes, « Appliquer » a le focus et répond ; l'accueil reprend le sien.
    func testAutoTestEndsOnApply() {
        let app = launch(["-demoAutoTest", "done"])
        XCTAssertTrue(app.buttons["Appliquer"].waitForExistence(timeout: 40))
        sleep(2)
        XCTAssertEqual(focused(app).label, "Appliquer", "le bouton principal a le focus après le changement de page")
        remote.press(.select)
        XCTAssertTrue(app.buttons["Votre ordinateur"].waitForExistence(timeout: 5))
        sleep(2)
        XCTAssertFalse(app.buttons["Appliquer"].exists, "« Appliquer » répond")
        XCTAssertEqual(focused(app).label, "Se connecter", "l'accueil n'est jamais sans focus")
    }

    /// Réveiller remplace les boutons de l'accueil : le focus passe au nouveau, et revient.
    func testWakingKeepsFocus() {
        let app = launch(["-demoState", "offline"])
        XCTAssertTrue(app.buttons["Réveiller"].waitForExistence(timeout: 5))
        sleep(1)
        remote.press(.select)
        XCTAssertTrue(app.buttons["Ne plus attendre"].waitForExistence(timeout: 5))
        sleep(1)
        XCTAssertEqual(focused(app).label, "Ne plus attendre")
        remote.press(.select)
        sleep(1)
        XCTAssertEqual(focused(app).label, "Réveiller")
    }

    /// OK maintenu sur un titre le met en favori, sans l'ouvrir ; « Tout voir » s'ouvre et Retour le ferme.
    func testHoldMakesAFavourite() {
        let app = launch(["-demoTitles", "YES"])
        XCTAssertTrue(app.buttons["Se connecter"].waitForExistence(timeout: 5))
        sleep(1)
        XCTAssertTrue(reach("Reprendre, Valrouge", by: .down, limit: 3, in: app), focused(app).label)
        remote.press(.right)
        usleep(500_000)
        XCTAssertEqual(focused(app).label, "Cap Mistral")
        remote.press(.select, forDuration: 0.9)
        XCTAssertTrue(app.staticTexts["Cap Mistral est dans vos favoris"].waitForExistence(timeout: 3))
        XCTAssertTrue(app.buttons["Votre ordinateur"].exists, "OK maintenu n'ouvre pas le titre")
        XCTAssertTrue(reach("Tout voir", by: .right, limit: 12, in: app))
        remote.press(.select)
        sleep(2)
        XCTAssertTrue(focused(app).label.hasPrefix("Valrouge"), focused(app).label)
        remote.press(.menu)
        sleep(1)
        XCTAssertEqual(focused(app).label, "Tout voir", "le focus revient d'où l'on vient")
    }

    /// Pendant la connexion (`-screen connecting`) : « Annuler » a le focus, Retour annule et rend l'accueil.
    func testConnectionCanBeCancelled() {
        let app = launch(["-screen", "connecting"])
        XCTAssertTrue(app.buttons["Annuler"].waitForExistence(timeout: 5))
        sleep(2)
        XCTAssertEqual(focused(app).label, "Annuler")
        XCTAssertTrue(app.staticTexts["Premières images"].exists, "les étapes à venir se lisent déjà")
        remote.press(.menu)
        XCTAssertTrue(app.buttons["Votre ordinateur"].waitForExistence(timeout: 5))
        sleep(1)
        XCTAssertEqual(focused(app).label, "Se connecter")
    }

    /// Réglages de l'ordinateur : de chaque rubrique, du bas de la liste
    /// (Station, Statistiques) comme du haut, la droite entre dans le panneau
    /// par sa première ligne, même si ses lignes sont plus haut ; la gauche,
    /// puis Retour, ramènent à la même rubrique.
    func testBottomSectionsReachTheirPanel() {
        let cases = [
            ("station", "Station", "Redémarrer la Station"), ("statistics", "Statistiques", "Système"),
            ("network", "Réseau", "Rapide"), ("controls", "Commandes", "Télécommande en souris"),
            ("sound", "Son", "Auto"), ("picture", "Image", "Comme cet écran"),
        ]
        for (section, title, row) in cases {
            let app = launch(["-screen", "settings", "-section", section])
            XCTAssertTrue(app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", title)).firstMatch.waitForExistence(timeout: 5))
            sleep(1)
            XCTAssertTrue(focused(app).label.hasPrefix(title), "focus de départ sur la rubrique \(title) : \(focused(app).label)")
            remote.press(.right)
            sleep(1)
            XCTAssertTrue(focused(app).label.hasPrefix(row), "\(title), droite : le focus doit entrer dans le panneau (\(focused(app).label))")
            remote.press(.left)
            sleep(1)
            XCTAssertTrue(focused(app).label.hasPrefix(title), "\(title), gauche : retour à la rubrique (\(focused(app).label))")
            remote.press(.right)
            sleep(1)
            remote.press(.menu)
            sleep(1)
            XCTAssertTrue(focused(app).label.hasPrefix(title), "\(title), Retour depuis le panneau : retour à la rubrique (\(focused(app).label))")
            app.terminate()
        }
    }

    /// Réglages de l'app : la droite ne quitte pas la liste (la carte « Cette
    /// Apple TV » n'a rien à choisir), et Retour ramène à l'accueil.
    func testAppSettingsKeepFocusInTheList() {
        let app = launch(["-screen", "app"])
        XCTAssertTrue(app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", "Synchroniser avec iCloud")).firstMatch.waitForExistence(timeout: 5))
        sleep(1)
        XCTAssertTrue(focused(app).label.hasPrefix("Synchroniser avec iCloud"), focused(app).label)
        for _ in 0..<2 { remote.press(.down) }
        sleep(1)
        XCTAssertTrue(focused(app).label.hasPrefix("Tester les manettes"), focused(app).label)
        remote.press(.right)
        sleep(1)
        XCTAssertTrue(focused(app).label.hasPrefix("Tester les manettes"), focused(app).label)
        remote.press(.menu)
        XCTAssertTrue(app.buttons["Réglages de l’app"].waitForExistence(timeout: 3))
    }

    /// « Rejoindre avec un code » sur un code d'invitation (`-demoInvite YES`,
    /// sans Station) : « Ajouter PC du salon », le mot de passe (masqué) au
    /// clavier de l'écran, « Afficher » à sa droite, le bas jusqu'à « Ajouter
    /// l'ordinateur » ; l'ordinateur arrive
    /// sur l'accueil avec l'avis « PC du salon est ajouté. ».
    func testInvitationCodeAddsTheComputer() {
        let app = launch(["-screen", "join", "-demoInvite", "YES"])
        XCTAssertTrue(app.buttons["1"].waitForExistence(timeout: 5))
        sleep(1)
        // Six fois « 1 » sur le pavé : le focus passe ensuite à « Rejoindre ».
        for _ in 0..<6 { remote.press(.select) }
        sleep(1)
        XCTAssertEqual(focused(app).label, "Rejoindre")
        remote.press(.select)
        XCTAssertTrue(app.staticTexts["Ajouter PC du salon"].waitForExistence(timeout: 5))
        sleep(1)
        remote.press(.select)
        sleep(1)
        app.typeText("K7MQ P2XA 9FZ3")
        remote.press(.menu)
        sleep(1)
        XCTAssertTrue(app.staticTexts["Ajouter PC du salon"].exists, "le clavier fermé, l'écran de l'invitation doit rester")
        // Le mot de passe est masqué : « Afficher », à droite du champ, le montre (puis « Masquer »).
        remote.press(.right)
        sleep(1)
        XCTAssertEqual(focused(app).label, "Afficher")
        remote.press(.select)
        sleep(1)
        XCTAssertEqual(focused(app).label, "Masquer")
        remote.press(.left)
        sleep(1)
        remote.press(.down)
        sleep(1)
        XCTAssertEqual(focused(app).label, "Ajouter l'ordinateur")
        remote.press(.select)
        XCTAssertTrue(app.staticTexts["PC du salon est ajouté."].waitForExistence(timeout: 5))
    }

    /// Volet « Adresse » : taper l'adresse au clavier de l'écran ne ramène pas au premier volet.
    func testAddressFormSurvivesKeyboard() {
        let app = launch(["-screen", "add"])
        XCTAssertTrue(app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", "Adresse")).firstMatch.waitForExistence(timeout: 8))
        sleep(1)
        // Un appui peut se perdre quand la machine est chargée : on regarde où l'on est.
        for _ in 0..<6 where !focused(app).label.hasPrefix("Adresse") { remote.press(.down); usleep(400_000) }
        XCTAssertTrue(focused(app).label.hasPrefix("Adresse"), focused(app).label)
        remote.press(.select)
        XCTAssertTrue(app.staticTexts["Son adresse et son port"].waitForExistence(timeout: 3))
        remote.press(.right)
        remote.press(.select)
        sleep(1)
        app.typeText("10.8.0.12")
        remote.press(.menu)
        sleep(1)
        XCTAssertTrue(app.staticTexts["Son adresse et son port"].exists, "le volet Adresse doit rester affiché après le clavier")
    }

    /// Menu de session (`-screen menu`) : le panneau « Son » garde le focus,
    /// et Retour ne ferme que lui ; le menu reste ouvert, le focus revient à
    /// la ligne « Son » (avant, Retour fermait tout le menu).
    /// L'aide du panneau « Son », telle que l'écran la montre : espace fine
    /// insécable avant « : » (valeur française du catalogue, docs/i18n.md).
    private let soundHelp = "Changer de sortie\u{202F}: AirPods, HomePod, téléviseur"

    func testSoundPanelBackClosesOnlyThePanel() {
        let app = launch(["-screen", "menu"])
        XCTAssertTrue(app.staticTexts["Reprendre"].waitForExistence(timeout: 8))
        sleep(1)
        // « Son » : la première ligne de « Image et son », la deuxième rubrique.
        XCTAssertTrue(reachRow("Son", columns: 2, in: app), "ligne « Son » introuvable à la télécommande (\(focused(app).label))")
        remote.press(.select)
        XCTAssertTrue(app.staticTexts[soundHelp].waitForExistence(timeout: 3))
        sleep(1)
        XCTAssertEqual(focused(app).label, "Fermer", "le focus doit entrer dans le panneau")
        remote.press(.menu)
        sleep(1)
        XCTAssertFalse(app.staticTexts[soundHelp].exists, "Retour ferme le panneau")
        XCTAssertTrue(app.staticTexts["Reprendre"].exists, "le menu reste ouvert")
        XCTAssertTrue(focused(app).label.hasPrefix("Son"), "le focus revient à la ligne « Son » (\(focused(app).label))")
    }

    /// De « Reprendre » : `columns` fois à droite (la rubrique), puis en haut et
    /// en bas jusqu'à la ligne dont le libellé commence par `label`.
    private func reachRow(_ label: String, columns: Int, in app: XCUIApplication) -> Bool {
        for _ in 0..<columns {
            remote.press(.right)
            usleep(400_000)
        }
        for move in Array(repeating: XCUIRemote.Button.up, count: 4) + Array(repeating: .down, count: 5) {
            if focused(app).label.hasPrefix(label) { return true }
            // Au-dessus des rubriques, les puces : on redescend.
            remote.press(move)
            usleep(400_000)
        }
        return focused(app).label.hasPrefix(label)
    }

    /// Menu de session avec tout ce qu'il peut montrer (`-demoMenu all`) :
    /// chaque ligne et chaque puce se rejoint à la télécommande, et tient
    /// entière à l'écran (avant, les dernières tuiles en sortaient).
    func testEveryMenuItemIsReachableAndOnScreen() {
        let app = launch(["-screen", "menu", "-hdrScreen", "YES", "-demoMenu", "all", "-demoLendInfo", "on", "-demoPyroWave", "wifi"])
        XCTAssertTrue(app.staticTexts["Reprendre"].waitForExistence(timeout: 8))
        sleep(2)
        let expected = ["Reprendre", "Raccourcis", "Se déconnecter", "Manettes", "Pavé en souris", "Manette en souris", "Taper du texte",
                        "Son", "Caméra", "HDR", "Partager", "Prêter l'ordinateur", "Enregistrer", "PyroWave en Wi-Fi", "Autre réseau", "Remettre"]
        let screen = app.windows.firstMatch.frame
        var seen = Set<String>()
        func note() {
            let f = focused(app)
            guard f.exists else { return }
            for e in expected where f.label.hasPrefix(e) { seen.insert(e) }
            XCTAssertTrue(screen.contains(f.frame), "\(f.label) sort de l'écran : \(f.frame)")
        }
        var path: [String] = []
        func go(_ moves: [XCUIRemote.Button]) {
            for m in moves {
                remote.press(m)
                usleep(350_000)
                note()
                path.append(String(focused(app).label.prefix(12)))
            }
        }
        note()
        // La colonne de gauche (« Reprendre », « Raccourcis », « Se déconnecter »),
        // puis chaque rubrique de haut en bas, puis les puces.
        go([.down, .down, .up, .up])
        for column in 1...3 {
            go(Array(repeating: .right, count: column) + [.down, .down, .down, .up, .up, .up, .up])
            // Au-dessus, les puces ; de là, retour à la colonne de gauche.
            go([.left, .left, .left, .down, .left, .left, .left])
        }
        XCTAssertEqual(Set(expected).subtracting(seen), [], "pas atteints à la télécommande : \(path)")
    }

    /// « Raccourcis » (colonne de gauche, sous « Reprendre ») : la liste à
    /// l'écran entier, le focus de ligne en ligne ; Retour la ferme et rend
    /// le focus à la ligne, le menu reste ouvert.
    func testShortcutsListOpensAndBackGivesFocusBack() {
        let app = launch(["-screen", "menu"])
        XCTAssertTrue(app.staticTexts["Reprendre"].waitForExistence(timeout: 8))
        sleep(1)
        remote.press(.down)
        usleep(400_000)
        XCTAssertTrue(focused(app).label.hasPrefix("Raccourcis"), "« Raccourcis » sous « Reprendre » (\(focused(app).label))")
        remote.press(.select)
        XCTAssertTrue(app.staticTexts["Télécommande"].waitForExistence(timeout: 3) || app.staticTexts["TÉLÉCOMMANDE"].waitForExistence(timeout: 1),
                      "la liste montre la rubrique « Télécommande »")
        let first = focused(app).frame
        for _ in 0..<6 {
            remote.press(.down)
            usleep(300_000)
        }
        XCTAssertNotEqual(focused(app).frame, first, "le focus descend de ligne en ligne")
        XCTAssertTrue(app.windows.firstMatch.frame.contains(focused(app).frame), "la ligne prise reste à l'écran : \(focused(app).frame)")
        remote.press(.menu)
        sleep(1)
        XCTAssertTrue(app.staticTexts["Reprendre"].exists, "le menu reste ouvert")
        XCTAssertTrue(focused(app).label.hasPrefix("Raccourcis"), "le focus revient à la ligne (\(focused(app).label))")
    }

    /// Le panneau du partage, fermé, rend le focus à sa ligne.
    func testSharePanelGivesFocusBack() {
        let app = launch(["-screen", "menu"])
        XCTAssertTrue(app.staticTexts["Reprendre"].waitForExistence(timeout: 8))
        sleep(1)
        XCTAssertTrue(reachRow("Partager", columns: 3, in: app), "ligne « Partager » introuvable (\(focused(app).label))")
        remote.press(.select)
        sleep(2)
        remote.press(.menu)
        sleep(1)
        XCTAssertTrue(app.staticTexts["Reprendre"].exists, "le menu reste ouvert")
        XCTAssertTrue(focused(app).label.hasPrefix("Partager"), "le focus revient à la ligne (\(focused(app).label))")
    }

    /// L'accueil, rangée la plus longue (« Regarder » en plus) : chaque bouton entier, sur une ligne.
    func testHomeRowStaysOnOneLine() {
        let app = launch(["-demoWatch", "YES", "-hdrScreen", "YES"])
        XCTAssertTrue(app.buttons["Bureau"].waitForExistence(timeout: 5))
        for label in ["Jeu", "Bureau", "Max", "Auto", "Regarder", "Votre ordinateur"] {
            let button = app.buttons[label]
            XCTAssertTrue(button.exists, label)
            XCTAssertLessThanOrEqual(button.frame.height, 90, label)
            XCTAssertLessThanOrEqual(button.frame.maxX, 1920 - 86, label)
        }
        sleep(1)
        XCTAssertTrue(reach("Regarder", by: .right, limit: 4, in: app), focused(app).label)
    }

    /// Menu de session : le panneau « Taper du texte » s'ouvre sur son champ,
    /// et Retour ne ferme que lui (focus rendu à la ligne).
    func testTypingPanelBackClosesOnlyThePanel() {
        let app = launch(["-screen", "menu"])
        XCTAssertTrue(app.staticTexts["Reprendre"].waitForExistence(timeout: 8))
        sleep(1)
        XCTAssertTrue(reachRow("Taper du texte", columns: 1, in: app), "ligne « Taper du texte » introuvable à la télécommande (\(focused(app).label))")
        remote.press(.select)
        XCTAssertTrue(app.staticTexts["Le texte part tel quel, à l'endroit où se trouve le curseur sur l'ordinateur."].waitForExistence(timeout: 3))
        sleep(1)
        remote.press(.menu)
        sleep(1)
        XCTAssertFalse(app.staticTexts["Le texte part tel quel, à l'endroit où se trouve le curseur sur l'ordinateur."].exists, "Retour ferme le panneau")
        XCTAssertTrue(app.staticTexts["Reprendre"].exists, "le menu reste ouvert")
        XCTAssertTrue(focused(app).label.hasPrefix("Taper du texte"), "le focus revient à la ligne (\(focused(app).label))")
    }
}
