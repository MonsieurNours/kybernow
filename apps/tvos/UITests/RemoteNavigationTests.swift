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

    /// De « Se connecter », à droite après les profils et les puces : les réglages de l'ordinateur.
    func testSettingsReachableFromHome() {
        let app = launch()
        let label = "Réglages de Tour du bureau"
        XCTAssertTrue(app.buttons[label].waitForExistence(timeout: 5))
        sleep(1)
        reach(label, by: .right, in: app)
        XCTAssertEqual(focused(app).label, label)
        remote.press(.select)
        XCTAssertTrue(app.staticTexts["Statistiques"].waitForExistence(timeout: 3))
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
        XCTAssertTrue(app.buttons["Réglages de l'app"].waitForExistence(timeout: 3))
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
        XCTAssertTrue(app.buttons["Adresse"].waitForExistence(timeout: 5) || app.staticTexts["Adresse"].waitForExistence(timeout: 1))
        sleep(1)
        for _ in 0..<3 { remote.press(.down) }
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

    /// L'accueil, rangée la plus longue (« Regarder » en plus) : aucune pastille sur deux lignes.
    func testHomeRowStaysOnOneLine() {
        let app = launch(["-demoWatch", "YES", "-hdrScreen", "YES"])
        XCTAssertTrue(app.buttons["Bureau"].waitForExistence(timeout: 5))
        for label in ["Jeu", "Bureau", "Max", "Auto", "Regarder"] {
            let text = app.buttons[label]
            XCTAssertTrue(text.exists, label)
            // Le cadre est celui du texte (la pastille choisie : le sien, 64 points).
            XCTAssertLessThanOrEqual(text.frame.height, 66, label)
            if label != "Jeu", label != "Regarder" { XCTAssertLessThan(text.frame.height, 32, "\(label) sur deux lignes") }
        }
        let label = "Réglages de Tour du bureau"
        XCTAssertLessThanOrEqual(app.buttons[label].frame.maxX, 1920 - 96)
        sleep(1)
        XCTAssertTrue(reach(label, by: .right, limit: 10, in: app))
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
