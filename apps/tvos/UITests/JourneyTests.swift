// Les premiers pas à la télécommande : ajouter un ordinateur, rejoindre, l'ordinateur
// d'un ami, le compte. Une démonstration : rien ne part sur le réseau.

import XCTest

final class JourneyTests: XCTestCase {
    private let remote = XCUIRemote.shared

    private func launch(_ args: [String]) -> XCUIApplication {
        let app = XCUIApplication()
        app.launchArguments = ["-demo", "YES", "-AppleLanguages", "(fr)"] + args
        app.launch()
        return app
    }
    private func focused(_ app: XCUIApplication) -> String {
        let f = app.descendants(matching: .any).element(matching: NSPredicate(format: "hasFocus == true"))
        return f.exists ? f.label : "aucun"
    }
    private func text(_ app: XCUIApplication, _ start: String, _ wait: TimeInterval = 6) -> Bool {
        app.descendants(matching: .any).matching(NSPredicate(format: "label BEGINSWITH %@", start)).firstMatch.waitForExistence(timeout: wait)
    }
    /// Une page s'ouvre sans prendre d'appui pendant une demi-seconde : on la laisse se poser.
    private func settle() { usleep(1_100_000) }
    private func press(_ b: XCUIRemote.Button) { remote.press(b); usleep(450_000) }
    @discardableResult
    private func reach(_ label: String, _ move: XCUIRemote.Button, _ app: XCUIApplication, _ limit: Int = 8) -> Bool {
        for _ in 0 ..< limit where !focused(app).hasPrefix(label) { press(move) }
        return focused(app).hasPrefix(label)
    }
    private func type(_ text: String, _ app: XCUIApplication) {
        press(.select)
        sleep(1)
        app.typeText(text)
        press(.menu)
        sleep(1)
    }

    /// On choisit l'ordinateur, lui seul est nommé ; « Annuler » rend la liste, Retour l'accueil.
    func testCodeGoesToTheChosenComputer() {
        let app = launch(["-screen", "add", "-demoNear", "YES"])
        XCTAssertTrue(text(app, "Ajouter un ordinateur"))
        settle()
        XCTAssertFalse(text(app, "Comparez ce code", 1), "aucun code avant un choix")
        XCTAssertEqual(focused(app), "PC du salon")
        press(.down)
        XCTAssertEqual(focused(app), "PC du bureau d'à côté")
        press(.select)
        XCTAssertTrue(text(app, "Comparez ce code"))
        settle()
        XCTAssertEqual(focused(app), "Annuler")
        XCTAssertTrue(text(app, "En attente de votre accord sur PC du bureau"))
        XCTAssertFalse(text(app, "En attente de votre accord sur PC du salon", 1), "un seul ordinateur est demandé")
        press(.select)
        XCTAssertTrue(text(app, "Ajouter un ordinateur"))
        settle()
        press(.menu)
        XCTAssertTrue(app.buttons["Se connecter"].waitForExistence(timeout: 5))
    }

    /// Sans le code : l'empreinte se compare, puis le mot de passe. Retour pendant la vérification : rien n'est ajouté.
    func testAbandonedAddAddsNothing() {
        let app = launch(["-screen", "add", "-demoNear", "YES"])
        XCTAssertTrue(text(app, "Ajouter un ordinateur"))
        settle()
        press(.select)
        XCTAssertTrue(text(app, "Comparez ce code"))
        settle()
        XCTAssertTrue(reach("Je ne suis pas devant", .right, app, 2), focused(app))
        press(.select)
        XCTAssertTrue(text(app, "Est-ce bien PC du salon"))
        XCTAssertFalse(app.buttons["Mot de passe"].exists, "aucun mot de passe avant la comparaison")
        sleep(2)
        XCTAssertEqual(focused(app), "Ce sont les mêmes")
        press(.select)
        XCTAssertTrue(text(app, "Votre accès à PC du salon"))
        settle()
        type("camille", app)
        XCTAssertTrue(reach("Mot de passe", .right, app, 2), focused(app))
        type("meridien", app)
        XCTAssertTrue(reach("Ajouter", .down, app, 2), focused(app))
        press(.select)
        press(.menu)
        XCTAssertTrue(text(app, "Ajouter un ordinateur"), "Retour rend la liste")
        // La vérification aurait fini : elle n'ajoute ni n'ouvre rien.
        sleep(4)
        XCTAssertFalse(text(app, "PC du salon est ajouté", 1))
        press(.menu)
        XCTAssertTrue(app.buttons["Se connecter"].waitForExistence(timeout: 5))
        XCTAssertFalse(text(app, "PC du salon est ajouté", 1))
    }

    /// « Ils sont différents » arrête tout, et revient à la liste.
    func testDifferentPrintStops() {
        let app = launch(["-screen", "add", "-demoNear", "YES"])
        XCTAssertTrue(text(app, "Ajouter un ordinateur"))
        settle()
        press(.select)
        XCTAssertTrue(text(app, "Comparez ce code"))
        settle()
        reach("Je ne suis pas devant", .right, app, 2)
        press(.select)
        XCTAssertTrue(text(app, "Est-ce bien PC du salon"))
        sleep(2)
        XCTAssertTrue(reach("Ils sont différents", .right, app, 2), focused(app))
        press(.select)
        XCTAssertTrue(text(app, "N’allez pas plus loin") || text(app, "N'allez pas plus loin"), "la page dit de s'arrêter")
        settle()
        XCTAssertEqual(focused(app), "Revenir à la liste")
    }

    /// L'adresse : le clavier fermé, la page reste ; rien ne répond, elle le dit ; une autre adresse mène à la comparaison.
    func testAddressSurvivesKeyboard() {
        let app = launch(["-screen", "add"])
        XCTAssertTrue(text(app, "Ajouter un ordinateur"))
        settle()
        XCTAssertTrue(reach("Entrer une adresse", .down, app, 3), focused(app))
        press(.select)
        XCTAssertTrue(text(app, "Entrez l’adresse"))
        settle()
        type("192.0.2.9", app)
        XCTAssertTrue(text(app, "Entrez l’adresse", 1), "la page reste après le clavier")
        XCTAssertTrue(reach("Continuer", .down, app, 2), focused(app))
        press(.select)
        XCTAssertTrue(text(app, "Rien ne répond à cette adresse"))
        XCTAssertNotEqual(focused(app), "aucun", "le focus n'est jamais perdu")
        press(.menu)
        XCTAssertTrue(text(app, "Ajouter un ordinateur"))
    }

    /// Le code d'une invitation : l'empreinte d'abord, le mot de passe ensuite, puis l'ordinateur arrive.
    func testInvitationComparesBeforeThePassword() {
        let app = launch(["-screen", "join", "-demoInvite", "YES", "-demoPrint", "YES"])
        XCTAssertTrue(app.buttons["1"].waitForExistence(timeout: 6))
        settle()
        for _ in 0 ..< 6 { press(.select) }
        sleep(1)
        XCTAssertEqual(focused(app), "Rejoindre")
        press(.select)
        XCTAssertTrue(text(app, "Est-ce bien PC du salon"))
        XCTAssertFalse(text(app, "Ajouter PC du salon", 1), "aucun mot de passe avant la comparaison")
        settle()
        XCTAssertEqual(focused(app), "Ce sont les mêmes")
        press(.select)
        XCTAssertTrue(text(app, "Ajouter PC du salon"))
        settle()
        type("K7MQ P2XA 9FZ3", app)
        XCTAssertTrue(reach("Afficher", .right, app, 2), focused(app))
        press(.select)
        XCTAssertEqual(focused(app), "Masquer")
        press(.left)
        XCTAssertTrue(reach("Ajouter l", .down, app, 2), focused(app))
        press(.select)
        XCTAssertTrue(text(app, "PC du salon est ajouté"))
    }

    /// Une invitation refermée à la comparaison n'ajoute rien.
    func testInvitationCancelled() {
        let app = launch(["-screen", "join", "-demoInvite", "YES", "-demoPrint", "YES"])
        XCTAssertTrue(app.buttons["1"].waitForExistence(timeout: 6))
        settle()
        for _ in 0 ..< 6 { press(.select) }
        sleep(1)
        press(.select)
        XCTAssertTrue(text(app, "Est-ce bien PC du salon"))
        settle()
        press(.menu)
        sleep(1)
        XCTAssertFalse(text(app, "Est-ce bien PC du salon", 1))
        XCTAssertTrue(text(app, "Rejoindre avec un code"), "on reste où l'on était")
        XCTAssertNotEqual(focused(app), "aucun")
    }

    /// Avec un compte d'ami : trois champs, la comparaison, puis son ordinateur à l'accueil.
    func testFriendAccount() {
        let app = launch(["-screen", "add", "-demoPrint", "YES"])
        XCTAssertTrue(text(app, "Ajouter un ordinateur"))
        settle()
        XCTAssertTrue(reach("Avec un compte d", .down, app, 6), focused(app))
        press(.select)
        XCTAssertTrue(text(app, "Adresse de l"))
        settle()
        type("192.0.2.24", app)
        XCTAssertTrue(reach("Identifiant", .down, app, 2), focused(app))
        type("sam", app)
        XCTAssertEqual(focused(app), "Identifiant", "le clavier fermé, le focus reste au champ où l'on écrivait")
        XCTAssertTrue(reach("Mot de passe", .right, app, 2), focused(app))
        type("meridien", app)
        XCTAssertTrue(reach("Ajouter", .down, app, 2), focused(app))
        press(.select)
        if !text(app, "Est-ce bien 192.0.2.24") { press(.select) }
        XCTAssertTrue(text(app, "Est-ce bien 192.0.2.24"))
        settle()
        XCTAssertEqual(focused(app), "Ce sont les mêmes")
        press(.select)
        XCTAssertTrue(text(app, "Ordinateur de Matthieu"), "il est choisi à l'accueil")
        settle()
        XCTAssertEqual(focused(app), "Emprunter")
    }

    /// Le lien d'un ami : « Annuler » n'ajoute rien, « Ajouter » le met à l'accueil.
    func testFriendLink() {
        for adds in [false, true] {
            let app = launch(["-screen", "invite"])
            XCTAssertTrue(app.buttons["Annuler"].waitForExistence(timeout: 6))
            settle()
            XCTAssertEqual(focused(app), "Ajouter")
            if !adds { press(.right); XCTAssertEqual(focused(app), "Annuler") }
            press(.select)
            sleep(2)
            XCTAssertEqual(text(app, "Ordinateur de", 2), adds)
            XCTAssertNotEqual(focused(app), "aucun")
        }
    }

    /// L'ordinateur d'un ami se retire de son propre écran, avec une question ; verrouillé, il garde un bouton pour le focus.
    func testFriendComputerCanBeRemoved() {
        let app = launch(["-demoBorrowed", "locked"])
        XCTAssertTrue(text(app, "Ordinateur de Matthieu"))
        settle()
        XCTAssertEqual(focused(app), "Réessayer")
        press(.right)
        XCTAssertEqual(focused(app), "Retirer cet ordinateur")
        press(.menu)
        XCTAssertEqual(focused(app), "Réessayer", "Retour remonte au premier bouton")
        press(.right)
        press(.select)
        XCTAssertTrue(app.buttons["Annuler"].waitForExistence(timeout: 4))
    }

    /// Le compte, par un code : « Un autre relais » et retour, sans perdre le focus.
    func testAccountCodeAndRelay() {
        let app = launch(["-screen", "add"])
        XCTAssertTrue(text(app, "Ajouter un ordinateur"))
        settle()
        XCTAssertTrue(reach("Connecter un compte", .down, app, 4), focused(app))
        press(.select)
        XCTAssertTrue(text(app, "Connecter un compte KyberNow"))
        settle()
        XCTAssertEqual(focused(app), "Continuer sans compte")
        press(.right)
        press(.select)
        XCTAssertTrue(text(app, "Un autre relais"))
        settle()
        XCTAssertEqual(focused(app), "Adresse du relais")
        press(.menu)
        sleep(1)
        XCTAssertNotEqual(focused(app), "aucun")
    }

    /// « Gérer votre compte » : le focus sur un bouton qui demande confirmation ; « Fermer » et Retour reviennent à l'accueil.
    func testManageAccount() {
        for closes in [XCUIRemote.Button.menu, .select] {
            let app = launch(["-demoAccount", "YES"])
            XCTAssertTrue(app.buttons["Camille"].waitForExistence(timeout: 8))
            settle()
            press(.up)
            reach("Camille", .right, app, 6)
            press(.select)
            XCTAssertTrue(app.buttons["Gérer le compte"].waitForExistence(timeout: 5))
            sleep(1)
            press(.select)
            XCTAssertTrue(text(app, "Gérer votre compte"))
            settle()
            XCTAssertEqual(focused(app), "Se déconnecter du compte")
            if closes == .select { press(.right); XCTAssertEqual(focused(app), "Fermer") }
            press(closes)
            XCTAssertTrue(app.buttons["Se connecter"].waitForExistence(timeout: 5))
            sleep(1)
            XCTAssertNotEqual(focused(app), "aucun")
        }
    }

    /// La bienvenue : trois pages, Retour revient d'une page ; « Passer » la referme.
    func testWelcome() {
        let app = launch(["-demoWelcome", "1"])
        XCTAssertTrue(text(app, "Votre ordinateur, sur tous vos appareils"))
        settle()
        XCTAssertEqual(focused(app), "Continuer")
        press(.select)
        XCTAssertTrue(text(app, "Avec un compte"))
        settle()
        XCTAssertEqual(focused(app), "Continuer sans compte")
        press(.select)
        XCTAssertTrue(text(app, "Ajoutez votre ordinateur"))
        settle()
        XCTAssertTrue(focused(app).hasPrefix("Un ami vous a donné un code"), focused(app))
        press(.down)
        XCTAssertTrue(focused(app).hasPrefix("La Station"), focused(app))
        press(.select)
        XCTAssertTrue(text(app, "www.kybernow.app"))
        settle()
        press(.menu)
        XCTAssertTrue(text(app, "Ajoutez votre ordinateur"))
        settle()
        press(.menu)
        XCTAssertTrue(text(app, "Avec un compte"), "Retour revient d'une page")
        settle()
        press(.up)
        XCTAssertTrue(reach("Passer", .up, app, 3), focused(app))
        press(.select)
        sleep(2)
        XCTAssertFalse(text(app, "Avec un compte", 1))
        XCTAssertNotEqual(focused(app), "aucun")
    }

    /// Textes au plus grand, en français et en anglais : chaque page tient dans l'écran, et tout s'y rejoint.
    func testLargestText() {
        let size = ["-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityXXXL"]
        let pages: [[String]] = [["-screen", "add", "-demoNear", "YES"], ["-screen", "join"], ["-demoWelcome", "1"], ["-demoWelcome", "3"], ["-demoPlayStation", "YES", "-screen", "consolePair"],
                                 ["-screen", "borrow-waiting"], ["-screen", "connecting"]]
        for (i, page) in pages.enumerated() {
            let app = launch(page + size + (i % 2 == 0 ? [] : ["-AppleLanguages", "(en)"]))
            sleep(3)
            for b: XCUIRemote.Button in [.down, .down, .right, .down, .up, .left] {
                let f = app.descendants(matching: .any).element(matching: NSPredicate(format: "hasFocus == true"))
                XCTAssertTrue(f.exists, "plus aucun focus : \(page)")
                if f.exists { XCTAssertTrue(app.windows.firstMatch.frame.contains(f.frame), "\(f.label) sort de l'écran (\(page)) : \(f.frame)") }
                press(b)
            }
            for t in app.staticTexts.allElementsBoundByIndex where t.exists && t.frame.minY > 0 && t.frame.maxY < 1080 {
                XCTAssertLessThanOrEqual(t.frame.maxX, 1925, "« \(t.label) » déborde à droite (\(page))")
            }
        }
    }

    /// Retour remonte d'un niveau sur chaque page, celles qui n'en montrent pas le bouton comprises : il ne quitte jamais l'app.
    func testBackNeverLeavesTheApp() {
        for (page, title, next) in [("joinWaiting", "Votre demande", "Rejoindre avec un code"), ("joinDeclined", "Votre demande", "Rejoindre avec un code"), ("joinSilent", "Personne", "Rejoindre avec un code"),
                                    ("connected", "", "Se connecter"), ("askAccess", "Ce relais", "Un autre relais"), ("waitingAccess", "Demande envoyée", "Un autre relais"),
                                    ("accessRefused", "", "Un autre relais"), ("accessGranted", "Accès accordé", "Se connecter")] {
            let app = launch(["-screen", "journey", "-demoPage", page])
            if !title.isEmpty { XCTAssertTrue(text(app, title), page) }
            sleep(2)
            press(.menu)
            sleep(1)
            XCTAssertEqual(app.state, .runningForeground, "Retour quitte l'app : \(page)")
            XCTAssertTrue(text(app, next), "\(page) → \(next)")
            XCTAssertNotEqual(focused(app), "aucun", page)
        }
    }

    /// L'empreinte arrive pendant que l'on insiste sur le bouton éteint : rien n'est validé sans l'avoir vue.
    func testPrintIsNotAcceptedUnread() {
        let app = launch(["-screen", "add", "-demoNear", "YES"])
        XCTAssertTrue(text(app, "Ajouter un ordinateur"))
        settle()
        press(.select)
        XCTAssertTrue(text(app, "Comparez ce code"))
        settle()
        XCTAssertTrue(reach("Je ne suis pas devant", .right, app, 2), focused(app))
        // L'empreinte d'essai arrive 0,7 s après ; une demi-seconde de plus sans rien prendre.
        let from = Date()
        var pressed: [Double] = []
        while Date().timeIntervalSince(from) < 1.05 { remote.press(.select); pressed.append(Date().timeIntervalSince(from)) }
        XCTAssertTrue(pressed.contains { $0 > 0.75 }, "aucun appui après l'arrivée de l'empreinte : \(pressed)")
        sleep(1)
        XCTAssertTrue(text(app, "Est-ce bien PC du salon"), "\(pressed)")
        XCTAssertFalse(text(app, "Vos accès", 1) || text(app, "Mot de passe", 1), "validée sans être comparée : \(pressed)")
        XCTAssertEqual(focused(app), "Ce sont les mêmes")
        press(.select)
        XCTAssertTrue(text(app, "Mot de passe"), "comparée, elle se valide")
    }

    /// Bienvenue, page 3 : un ordinateur qui se montre tard se range en tête, le focus reste où il est.
    func testLateComputerLeavesTheFocus() {
        let app = launch(["-demoWelcome", "3", "-demoLate", "7"])
        XCTAssertTrue(text(app, "Ajoutez votre ordinateur"))
        settle()
        let before = focused(app)
        XCTAssertTrue(before.hasPrefix("Un ami vous a donné un code"), before)
        XCTAssertTrue(app.buttons["PC du salon"].waitForExistence(timeout: 12))
        sleep(1)
        XCTAssertEqual(focused(app), before)
        press(.select)
        XCTAssertTrue(text(app, "Rejoindre avec un code"), "OK fait ce qui était visé")
        XCTAssertFalse(text(app, "Comparez ce code", 1), "aucune demande n'est partie")
    }

    /// Le dernier chiffre envoie le focus sur « Rejoindre », ou « Associer » : un appui de trop n'envoie rien.
    func testLastDigitDoesNotSend() {
        let app = launch(["-screen", "join", "-demoInvite", "YES"])
        XCTAssertTrue(text(app, "Rejoindre avec un code"))
        settle()
        for _ in 0 ..< 5 { press(.select) }
        remote.press(.select)
        remote.press(.select)
        sleep(3)
        XCTAssertEqual(focused(app), "Rejoindre")
        XCTAssertFalse(text(app, "Ajouter PC", 1), "le code est parti tout seul")
        press(.select)
        XCTAssertTrue(text(app, "Ajouter PC"), "voulu, il part")
    }

    /// Cinq ordinateurs, au texte normal puis au plus grand : la liste défile, tout se rejoint sans sortir de l'écran.
    func testLongListScrolls() {
        for size in [[], ["-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityXXXL"]] {
            let app = launch(["-screen", "add", "-demoNear", "YES", "-demoMany", "YES"] + size)
            XCTAssertTrue(text(app, "Ajouter un ordinateur"))
            settle()
            XCTAssertEqual(focused(app), "PC du salon")
            for label in ["PC du bureau", "Mac de l", "PC du grenier", "PC de la chambre", "Entrer une adresse", "Connecter un compte", "Rejoindre", "Avec un compte d", "Ajouter une console"] {
                press(.down)
                XCTAssertTrue(focused(app).hasPrefix(label), "\(label) attendu, \(focused(app))")
                let f = app.descendants(matching: .any).element(matching: NSPredicate(format: "hasFocus == true")).frame
                XCTAssertTrue(f.minY >= 0 && f.maxY <= 1080, "\(label) sort de l'écran : \(f)")
            }
            press(.select)
            XCTAssertTrue(text(app, "Comptes et consoles"))
        }
    }

    /// Retour pendant la comparaison rend le formulaire, rempli. « Ajouter une console » depuis la bienvenue ouvre bien sa page.
    func testFriendFormIsKeptAndConsoleFromWelcome() {
        var app = launch(["-screen", "add", "-demoPrint", "YES"])
        XCTAssertTrue(text(app, "Ajouter un ordinateur"))
        settle()
        XCTAssertTrue(reach("Avec un compte d", .down, app, 6), focused(app))
        press(.select)
        XCTAssertTrue(text(app, "Adresse de l"))
        settle()
        type("192.0.2.24", app)
        XCTAssertTrue(reach("Identifiant", .down, app, 2), focused(app))
        type("sam", app)
        XCTAssertTrue(reach("Mot de passe", .right, app, 2), focused(app))
        type("meridien", app)
        XCTAssertTrue(reach("Ajouter", .down, app, 2), focused(app))
        press(.select)
        if !text(app, "Est-ce bien 192.0.2.24") { press(.select) }
        XCTAssertTrue(text(app, "Est-ce bien 192.0.2.24"))
        settle()
        press(.menu)
        XCTAssertTrue(text(app, "Adresse de l"), "Retour rend le formulaire")
        settle()
        XCTAssertNotEqual(focused(app), "aucun")
        XCTAssertTrue(reach("Ajouter", .down, app, 4), focused(app))
        press(.select)
        XCTAssertTrue(text(app, "Est-ce bien 192.0.2.24"), "rien n'est à retaper")

        app = launch(["-demoWelcome", "3", "-demoLate", "1"])
        XCTAssertTrue(app.buttons["PC du salon"].waitForExistence(timeout: 8))
        settle()
        XCTAssertTrue(reach("PC du salon", .up, app, 3), focused(app))
        press(.select)
        XCTAssertTrue(text(app, "Comparez ce code"))
        settle()
        press(.select)
        XCTAssertTrue(text(app, "Ajouter un ordinateur"))
        settle()
        XCTAssertTrue(reach("Ajouter une console", .down, app, 9), focused(app))
        press(.select)
        XCTAssertTrue(text(app, "Comptes et consoles"))
        sleep(2)
        XCTAssertTrue(text(app, "Comptes et consoles", 1), "la bienvenue ne la recouvre pas")
        XCTAssertNotEqual(focused(app), "aucun")
    }

    /// Associer une console : le code au pavé, le focus va à « Associer » au huitième chiffre ; Retour ferme.
    func testConsoleCode() {
        let app = launch(["-demoPlayStation", "YES", "-screen", "consolePair"])
        XCTAssertTrue(text(app, "Saisissez le code affiché par la console"))
        settle()
        XCTAssertEqual(focused(app), "1")
        for _ in 0 ..< 8 { press(.select) }
        sleep(1)
        XCTAssertEqual(focused(app), "Associer")
        press(.menu)
        sleep(1)
        XCTAssertFalse(text(app, "Saisissez le code affiché par la console", 1))
        XCTAssertNotEqual(focused(app), "aucun")
    }

    /// Les comptes et les consoles, depuis la liste des ajouts : renommer, retirer avec une question, envoyer, et retour.
    func testConsoleAccounts() {
        let app = launch(["-demoPlayStation", "YES", "-screen", "add"])
        XCTAssertTrue(text(app, "Ajouter un ordinateur"))
        settle()
        XCTAssertTrue(reach("Ajouter une console", .down, app, 8), focused(app))
        press(.select)
        XCTAssertTrue(text(app, "Comptes et consoles"))
        settle()
        press(.select)
        XCTAssertTrue(app.buttons["Renommer"].waitForExistence(timeout: 4))
        press(.menu)
        sleep(1)
        XCTAssertTrue(reach("Envoyer à un appareil", .down, app, 8), focused(app))
        press(.menu)
        sleep(1)
        XCTAssertFalse(text(app, "Comptes et consoles", 1))
        XCTAssertNotEqual(focused(app), "aucun")
    }
}
