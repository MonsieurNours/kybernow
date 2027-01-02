// La barre de session et ses panneaux, à la télécommande : chaque commande se
// rejoint, le panneau suit le focus, Retour remonte d'un niveau, et le focus
// n'est jamais perdu ni hors de l'écran.

import XCTest

final class SessionMenuTests: XCTestCase {
    private let remote = XCUIRemote.shared

    private func launch(_ args: [String], opened: Bool = true) -> XCUIApplication {
        let app = XCUIApplication()
        app.launchArguments = ["-demo", "YES", "-AppleLanguages", "(fr)"] + args
        app.launch()
        if opened {
            XCTAssertTrue(app.buttons["Reprendre"].waitForExistence(timeout: 12), "la barre ne s'est pas ouverte")
            sleep(1)
            XCTAssertEqual(focused(app).label, "Reprendre", "la barre s'ouvre sur « Reprendre »")
        }
        return app
    }

    private func focused(_ app: XCUIApplication) -> XCUIElement {
        app.descendants(matching: .any).element(matching: NSPredicate(format: "hasFocus == true"))
    }

    private func press(_ b: XCUIRemote.Button, _ n: Int = 1) {
        for _ in 0 ..< n { remote.press(b); usleep(450_000) }
    }

    /// Le focus existe et tient dans l'écran.
    @discardableResult
    private func check(_ app: XCUIApplication, _ at: String, line: UInt = #line) -> String {
        let f = focused(app)
        guard f.exists else { XCTFail("plus aucun focus : \(at)", line: line); return "" }
        XCTAssertTrue(app.windows.firstMatch.frame.contains(f.frame), "\(f.label) sort de l'écran (\(at)) : \(f.frame)", line: line)
        return f.label
    }

    /// Dans la barre, jusqu'à la commande dont le libellé commence ainsi.
    private func go(_ label: String, _ move: XCUIRemote.Button = .right, in app: XCUIApplication, line: UInt = #line) {
        for _ in 0 ..< 9 {
            if focused(app).label.hasPrefix(label) { usleep(500_000); return }
            press(move)
        }
        XCTFail("« \(label) » introuvable (\(focused(app).label))", line: line)
    }

    private var bar: CGFloat { 830 }
    private func inPanel(_ app: XCUIApplication) -> Bool { let f = focused(app); return f.exists && f.frame.maxY < bar }

    // MARK: La barre

    /// D'un bout à l'autre : le panneau de chaque commande s'ouvre, le focus reste dans la barre.
    func testBarOpensEachPanel() {
        let app = launch(["-screen", "menu"])
        for (label, title) in [("Image", "Image et qualité"), ("Son", "Son et caméra"), ("Commandes", "Commandes"), ("Partager", "Partager Tour du bureau")] {
            go(label, in: app)
            XCTAssertTrue(app.staticTexts[title].waitForExistence(timeout: 3) || app.otherElements[title].exists, "le panneau « \(title) » suit le focus")
            XCTAssertTrue(check(app, label).hasPrefix(label))
        }
        go("Se déconnecter", in: app)
        usleep(700_000)
        XCTAssertFalse(app.staticTexts["Partager Tour du bureau"].exists, "sur « Se déconnecter », aucun panneau")
        go("Statistiques", .left, in: app)
        go("Tour du bureau", .left, in: app)
        press(.left, 2)
        XCTAssertTrue(check(app, "au bout à gauche").hasPrefix("Tour du bureau"))
    }

    /// OK entre dans le panneau ; Retour en sort, puis ferme la barre.
    func testBackGoesUpOneLevel() {
        let app = launch(["-screen", "menu"])
        go("Son", in: app)
        press(.select)
        sleep(1)
        XCTAssertTrue(inPanel(app), "OK entre dans le panneau (\(focused(app).label))")
        press(.menu)
        sleep(1)
        XCTAssertTrue(check(app, "après Retour").hasPrefix("Son"), focused(app).label)
        XCTAssertFalse(app.staticTexts["Son et caméra"].exists, "Retour ferme le panneau")
        press(.menu)
        sleep(1)
        XCTAssertFalse(app.buttons["Reprendre"].exists, "Retour ferme la barre")
        // La rouvrir passe par le lecteur de manettes, muet sans vraie session : pas essayé ici.
        XCTAssertEqual(app.state, .runningForeground)
    }

    /// Vers le haut on entre dans le panneau, tout en bas on revient sur sa commande, jamais sur une voisine.
    func testPanelReturnsToItsCommand() {
        let app = launch(["-screen", "menu"])
        for label in ["Image", "Commandes", "Partager"] {
            go(label, in: app)
            press(.up)
            usleep(400_000)
            XCTAssertTrue(inPanel(app), "vers le haut, on entre dans « \(label) » (\(focused(app).label))")
            for _ in 0 ..< 30 where inPanel(app) { press(.down) }
            XCTAssertTrue(check(app, "sous le panneau").hasPrefix(label), "sous « \(label) » : \(focused(app).label)")
        }
    }

    // MARK: Les panneaux

    /// Un panneau parcouru de haut en bas : le focus y reste, à l'écran, et passe par ce qu'on attend.
    private func walk(_ label: String, expects: [String], _ move: XCUIRemote.Button = .right, in app: XCUIApplication) {
        go(label, move, in: app)
        press(.select)
        usleep(700_000)
        var seen: [String] = []
        var rows: Set<String> = []
        for _ in 0 ..< 26 where inPanel(app) { press(.up); seen.append(check(app, label)); if seen.count > 2, seen.suffix(2).allSatisfy({ $0 == seen.last }) { break } }
        for _ in 0 ..< 30 where inPanel(app) {
            seen.append(check(app, label))
            // Une rangée de choix : jusqu'à un bout, puis à l'autre.
            for side in [XCUIRemote.Button.left, .right] {
                for _ in 0 ..< 5 {
                    let was = focused(app).frame
                    press(side)
                    guard inPanel(app), focused(app).frame != was else { break }
                    seen.append(check(app, label))
                }
            }
            press(.down)
            // Deux colonnes : bas, depuis la plus courte, mène dans la plus longue. Revenu sur une rangée
            // déjà parcourue, on descend tout droit.
            let here = focused(app).frame
            if inPanel(app), !rows.insert("\(Int(here.minX)),\(Int(here.minY))").inserted { press(.down, 6); break }
        }
        // Les espaces fines des catalogues comptent comme les autres.
        func plain(_ s: String) -> String { String(s.unicodeScalars.map { $0.properties.isWhitespace ? " " : Character($0) }) }
        for e in expects { XCTAssertTrue(seen.contains { plain($0).hasPrefix(plain(e)) }, "« \(e) » jamais atteint dans « \(label) » : \(seen)") }
        XCTAssertTrue(focused(app).label.hasPrefix(label), "la sortie du panneau mène à sa commande (\(focused(app).label))")
    }

    func testPicturePanelWalk() {
        let app = launch(["-screen", "menu", "-hdrScreen", "YES", "-demoPyroWave", "wifi", "-demoMenu", "all"])
        walk("Image", expects: ["Passer en HEVC", "Refaire le test", "Jeu", "Auto", "Débit −", "Débit +", "HEVC", "H.264", "PyroWave", "Tous les réglages"], in: app)
    }

    func testSoundAndControlsWalk() {
        let app = launch(["-screen", "menu", "-demoMenu", "all"])
        walk("Son", expects: ["Auto", "Stéréo", "Changer de sortie…", "Choisir un iPhone ou un iPad…"], in: app)
        walk("Commandes", expects: ["Ctrl", "Essayer les manettes", "Taper du texte", "Raccourcis"], in: app)
    }

    func testSharingAndComputerWalk() {
        let app = launch(["-screen", "menu", "-demoMenu", "all", "-demoLendInfo", "on"])
        walk("Partager", expects: ["Partager", "Prêter", "Enregistrer", "Créer un code"], in: app)
        walk("Tour du bureau", expects: ["Remettre", "Ouvrir", "Votre ordinateur"], .left, in: app)
        walk("Statistiques", expects: ["Garder"], in: app)
    }

    /// « Créer un code » remplace le bouton par le code : le focus reste dans le panneau.
    func testCreatingACodeKeepsTheFocus() {
        let app = launch(["-screen", "menu"])
        go("Partager", in: app)
        press(.up)
        for _ in 0 ..< 4 where focused(app).label != "Créer un code" { press(.down) }
        XCTAssertEqual(focused(app).label, "Créer un code")
        press(.select)
        sleep(3)
        XCTAssertTrue(app.buttons["Nouveau code"].exists, "le code est créé")
        XCTAssertTrue(inPanel(app), "le focus reste dans le panneau (\(check(app, "après le code")))")
        press(.menu)
        sleep(1)
        XCTAssertTrue(focused(app).label.hasPrefix("Partager"), focused(app).label)
    }

    /// Les pages ouvertes d'un panneau : Retour y revient, le focus aussi.
    func testPagesGiveTheFocusBack() {
        let app = launch(["-screen", "menu"])
        go("Commandes", in: app)
        for (button, inside) in [("Raccourcis", "Télécommande"), ("Taper du texte", "Envoyer"), ("Essayer les manettes", "Faire vibrer")] {
            press(.up)
            for _ in 0 ..< 12 where focused(app).label != button { press(.up) }
            if focused(app).label != button { for _ in 0 ..< 14 where focused(app).label != button { press(.down) } }
            if focused(app).label != button { press(.left) }
            if focused(app).label != button { press(.right) }
            XCTAssertEqual(focused(app).label, button)
            press(.select)
            sleep(2)
            XCTAssertTrue(app.descendants(matching: .any)[inside].firstMatch.exists, "« \(button) » ouvre sa page")
            press(.menu)
            sleep(2)
            XCTAssertTrue(app.buttons["Reprendre"].exists, "la barre est toujours là")
            XCTAssertEqual(check(app, "au retour de « \(button) »"), button)
            for _ in 0 ..< 14 where inPanel(app) { press(.down) }
        }
    }

    /// Le texte le plus grand : tout tient encore, et se rejoint.
    func testLargestText() {
        let app = launch(["-screen", "menu", "-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityXXXL", "-demoMenu", "recording"])
        walk("Image", expects: ["Jeu", "Tous les réglages"], in: app)
        go("Se déconnecter", in: app)
        go("Tour du bureau", .left, in: app)
    }

    // MARK: Partir, invité, ami

    /// Un enregistrement en cours : la question d'abord, « Rester » d'office.
    func testLeavingAsksFirst() {
        let app = launch(["-screen", "menu", "-demoMenu", "recording"])
        go("Se déconnecter", in: app)
        press(.select)
        sleep(1)
        XCTAssertEqual(check(app, "question"), "Rester")
        press(.select)
        sleep(1)
        XCTAssertTrue(focused(app).label.hasPrefix("Se déconnecter"), focused(app).label)
        XCTAssertTrue(app.buttons["Reprendre"].exists)
    }

    func testGuestBar() {
        let app = launch(["-screen", "guest-menu", "-demoRole", "player_kbm"])
        walk("Image", expects: ["Auto", "4K · 60 Hz"], in: app)
        walk("Commandes", expects: ["Taper du texte"], in: app)
        go("Quitter", in: app)
        XCTAssertFalse(app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Partager'")).firstMatch.exists, "un invité ne partage pas")
        press(.left, 9)
        check(app, "au bout à gauche")
    }

    func testBorrowerGivesBack() {
        let app = launch(["-screen", "borrow-menu"])
        go("Rendre l’ordinateur", in: app)
        press(.select)
        sleep(1)
        XCTAssertEqual(check(app, "question"), "Rendre l’ordinateur")
        XCTAssertTrue(inPanel(app))
        press(.menu)
        sleep(1)
        XCTAssertFalse(inPanel(app))
    }

    // MARK: Les questions sur l'image

    func testIdleQuestion() {
        let app = launch(["-screen", "passage", "-demoIdle", "YES"], opened: false)
        XCTAssertTrue(app.buttons["Rester"].waitForExistence(timeout: 14))
        sleep(1)
        XCTAssertEqual(check(app, "question"), "Rester")
        press(.menu)
        sleep(1)
        XCTAssertFalse(app.buttons["Rester"].exists, "Retour vaut « Rester »")
        XCTAssertEqual(app.state, .runningForeground)
    }

    /// « Reprendre » rend le jeu.
    func testResumeClosesTheBar() {
        let app = launch(["-screen", "menu"])
        press(.select)
        sleep(1)
        XCTAssertFalse(app.buttons["Reprendre"].exists)
        XCTAssertEqual(app.state, .runningForeground)
    }

    /// Une demande arrive, barre ouverte : « haut » depuis « Reprendre » mène à sa réponse, et l'on en revient.
    func testNoticeIsReachable() {
        let app = launch(["-screen", "menu", "-demoAsk", "YES"])
        XCTAssertTrue(app.buttons["Accepter"].waitForExistence(timeout: 6))
        sleep(1)
        press(.up)
        XCTAssertTrue(["Accepter", "Refuser"].contains(check(app, "avis")), "« haut » mène à l'avis (\(focused(app).label))")
        press(.right)
        XCTAssertEqual(check(app, "avis"), "Accepter")
        press(.left)
        XCTAssertEqual(check(app, "avis"), "Refuser")
        press(.down)
        XCTAssertTrue(focused(app).frame.maxY > bar, "« bas » revient à la barre (\(focused(app).label))")
        for _ in 0 ..< 4 where !["Accepter", "Refuser"].contains(focused(app).label) { press(.up) }
        press(.select)
        XCTAssertTrue(app.buttons["Accepter"].waitForNonExistence(timeout: 4), "la réponse ferme l'avis")
        sleep(1)
        check(app, "après la réponse")
    }

    /// Arrivée pendant que « Partager » était ouvert, la demande devient un avis en sortant du panneau ; la réponse le ferme.
    func testRequestFromThePanelLeavesWithItsAnswer() {
        let app = launch(["-screen", "menu", "-demoRequests", "1"], opened: false)
        XCTAssertTrue(app.buttons["Accepter"].waitForExistence(timeout: 14))
        sleep(2)
        press(.menu)
        sleep(1)
        XCTAssertFalse(inPanel(app), "Retour sort du panneau (\(focused(app).label))")
        XCTAssertTrue(app.buttons["Accepter"].exists, "la demande attend encore")
        for _ in 0 ..< 3 where !["Accepter", "Refuser"].contains(focused(app).label) { press(.up) }
        XCTAssertTrue(["Accepter", "Refuser"].contains(check(app, "avis")), focused(app).label)
        press(.select)
        XCTAssertTrue(app.buttons["Accepter"].waitForNonExistence(timeout: 4), "la réponse ferme l'avis")
    }

    /// La même demande pendant le jeu, barre fermée : l'avis vient sans attendre autre chose.
    func testNoticeComesDuringTheGame() {
        let app = launch(["-screen", "passage", "-demoAsk", "YES"], opened: false)
        XCTAssertTrue(app.buttons["Accepter"].waitForExistence(timeout: 12))
        XCTAssertFalse(app.buttons["Reprendre"].exists, "la barre reste fermée")
    }

    /// Coupée avant la première image : les étapes restent, et l'on peut partir.
    func testCutBeforeThePictureCanBeLeft() {
        let app = launch(["-screen", "connecting", "-demoCut", "YES"], opened: false)
        XCTAssertTrue(app.buttons["Annuler"].waitForExistence(timeout: 8))
        sleep(4)
        XCTAssertEqual(check(app, "coupée avant l'image"), "Annuler")
        press(.menu)
        XCTAssertTrue(app.buttons["Se connecter"].waitForExistence(timeout: 6), "Retour rend l'accueil")
    }

    /// Un double appui sur « Rendre l'ordinateur » ouvre la question, et s'arrête là.
    func testDoublePressDoesNotGiveBack() {
        let app = launch(["-screen", "borrow-menu"])
        go("Rendre l’ordinateur", in: app)
        remote.press(.select)
        remote.press(.select)
        sleep(2)
        XCTAssertTrue(inPanel(app), "la question attend sa réponse (\(focused(app).label))")
        XCTAssertTrue(app.buttons["Reprendre"].exists, "la session continue")
    }

    /// Tous les réglages, en session : ni « Retirer », ni mire du HDR ; le test d'Auto attend la fin.
    func testSettingsDuringTheSession() {
        let app = launch(["-screen", "menu", "-hdrScreen", "YES"])
        go("Image", in: app)
        press(.select)
        usleep(700_000)
        for _ in 0 ..< 24 where focused(app).label != "Tous les réglages" { press(.down); if !inPanel(app) { break } }
        XCTAssertEqual(focused(app).label, "Tous les réglages")
        press(.select)
        sleep(2)
        XCTAssertFalse(app.buttons["Reprendre"].isHittable, "la page couvre la session")
        XCTAssertFalse(app.descendants(matching: .any).matching(NSPredicate(format: "label BEGINSWITH 'Retirer' OR label BEGINSWITH 'Régler le HDR'")).firstMatch.exists)
        press(.menu, 2)
        sleep(2)
        XCTAssertEqual(focused(app).label, "Tous les réglages", "le focus revient d'où l'on vient")
        press(.menu, 2)
        sleep(1)
        XCTAssertEqual(app.state, .runningForeground)
    }

    func testDroppedConnection() {
        let app = launch(["-screen", "menu", "-demoCut", "YES"], opened: false)
        XCTAssertTrue(app.buttons["Réessayer"].waitForExistence(timeout: 14))
        sleep(1)
        XCTAssertEqual(check(app, "coupure"), "Réessayer")
        press(.left)
        XCTAssertEqual(check(app, "coupure"), "Se déconnecter")
        press(.menu)
        XCTAssertTrue(app.buttons["Réessayer"].exists, "Retour ne décide rien")
        XCTAssertTrue(app.buttons["Réessayer"].waitForNonExistence(timeout: 12), "l'image revenue, la question part")
        XCTAssertFalse(app.buttons["Reprendre"].exists, "et le jeu reprend la main")
    }
}
