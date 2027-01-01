// Essai de la barre de session (SessionChrome, PlayStationBar), hors écran :
// avec tout ce qu'elle peut montrer à la fois et pour chaque rôle, elle tient
// dans la fenêtre à toute largeur ; chaque panneau et chaque avis aussi, même
// dans une fenêtre étroite ou basse. Rien ne s'ouvre à l'écran (ni fenêtre, ni Dock).

import AppKit
import KyberKit
import SwiftUI

@MainActor enum BarTests {
    static let relay = RouteInfo(transport: .relay, relay: Relay.defaultServer, rttClient: 24, rttStation: 11)
    static var failures = 0

    /// `KyberDisplay` n'a pas d'initialiseur public : ses champs, dans l'ordre.
    static func display(_ id: UInt32, _ width: Int, _ height: Int) -> KyberDisplay {
        let p = UnsafeMutableRawPointer.allocate(byteCount: MemoryLayout<KyberDisplay>.stride, alignment: MemoryLayout<KyberDisplay>.alignment)
        defer { p.deallocate() }
        memset(p, 0, MemoryLayout<KyberDisplay>.stride)
        p.storeBytes(of: id, as: UInt32.self)
        p.storeBytes(of: width, toByteOffset: 8, as: Int.self)
        p.storeBytes(of: height, toByteOffset: 16, as: Int.self)
        return p.load(as: KyberDisplay.self)
    }

    static func show(_ session: SessionController, _ size: CGSize, snapshot: String? = nil, during: (() async -> Void)? = nil) async {
        let host = NSHostingView(rootView: SessionChrome(session: session).frame(width: size.width, height: size.height)
            .background(Color(white: 0.3)))
        host.frame = NSRect(origin: .zero, size: size)
        let window = NSWindow(contentRect: host.frame, styleMask: [.borderless], backing: .buffered, defer: false)
        window.contentView = host
        host.layoutSubtreeIfNeeded()
        try? await Task.sleep(for: .milliseconds(250))
        host.layoutSubtreeIfNeeded()
        // KYBERNOW_BAR_SNAPSHOTS=dossier : l'image de la vue, pour la regarder.
        if let snapshot, let dir = ProcessInfo.processInfo.environment["KYBERNOW_BAR_SNAPSHOTS"],
           let rep = host.bitmapImageRepForCachingDisplay(in: host.bounds) {
            host.cacheDisplay(in: host.bounds, to: rep)
            let lang = Locale.preferredLanguages.first?.prefix(2) ?? "fr"
            try? rep.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: dir).appendingPathComponent("\(snapshot)-\(lang).png"))
        }
        // Pendant que la vue est là : ses boutons s'en vont avec elle.
        await during?()
        withExtendedLifetime(window) {}
    }

    static func expect(_ ok: Bool, _ text: String) {
        if !ok { failures += 1 }
        print((ok ? "ok      " : "ÉCHEC   ") + text)
    }

    static func bar(_ name: String, _ session: SessionController) async {
        for width in [2000.0, 1512, 1280, 1000, 860, 640, 480] {
            await show(session, CGSize(width: width, height: 420))
            let r = session.barRect
            expect(r.width > 0 && r.minX >= 0 && r.maxX <= width, "\(name), fenêtre de \(Int(width)) : barre de \(Int(r.minX)) à \(Int(r.maxX))")
        }
    }

    static func host(_ app: AppModel, recording: Bool, banner: String?) async -> SessionController {
        let s = SessionController(host: app.store.ordered.first!, store: app.store, opening: .first(home: nil)) { _ in }
        s.share.demo = true
        await s.share.openIfNeeded()
        for name in ["Léa", "Hugo", "Sam", "Zoé"] { s.share.demoAddGuest(name: name, app: "ios", role: .player, viaRelay: true) }
        for name in ["Inès", "Noé"] { s.share.demoAddGuest(name: name, app: "mac", pending: true, viaRelay: true) }
        s.demoHeadless()
        s.demoPath(relay)
        s.demoLendRequest(name: "Léa")
        s.demoEverything(recording: recording, banner: banner, screens: [display(1, 3840, 2160), display(2, 2560, 1440)])
        return s
    }

    /// « Manette vue par les jeux » : le choix gardé, donné au départ, et tout de suite en session.
    static func pads(_ app: AppModel) async {
        func kept(_ json: String) -> PadView? { try? JSONDecoder().decode(ConnectionSettings.self, from: Data(json.utf8)).padView }
        func written(_ v: PadView) -> String {
            var s = ConnectionSettings()
            s.padView = v
            let o = (try? JSONEncoder().encode(s)).flatMap { try? JSONSerialization.jsonObject(with: $0) as? [String: Any] } ?? [:]
            return "\(o["padView"] ?? "-") \(o["gamepad"] ?? "-")"
        }
        expect(kept(#"{"gamepad":"xbox360"}"#) == .auto && kept("{}") == .auto, "réglage d'avant « Xbox 360 », ou aucun : Auto")
        expect(kept(#"{"gamepad":"\#(GamepadChoice.faithful.rawValue)"}"#) == .asis, "réglage d'avant « Fidèle » : gardé tel quel")
        expect(PadView.allCases.map(written) == ["auto xbox360", "dualsense \(GamepadChoice.faithful.rawValue)", "xbox xbox360", "asis \(GamepadChoice.faithful.rawValue)"],
               "l'ancienne clé reste écrite pour les apps d'avant : \(PadView.allCases.map(written))")

        let s = SessionController(host: app.store.ordered.first!, store: app.store, opening: .first(home: nil)) { _ in }
        s.demoHeadless()
        s.edit { $0.padView = .asis }
        expect(s.startPadView == .asis, "au départ, le choix de l'ordinateur")
        let before = s.trialPadViews.count
        s.change(ControlsAction.padSeen("0", "dualsense"))
        expect(s.trialPadViews.count == before && s.host.settings.padView == .asis, "« Fidèle » se coche comme DualSense : le choisir ne reconnecte rien")
        s.change(ControlsAction.padSeen("0", "xbox"))
        expect(s.trialPadViews.last == "xbox" && s.host.settings.padView == .xbox, "changé en session : donné au moteur tout de suite, et gardé")
        s.edit { $0.audio = $0.audio }
        expect(s.trialPadViews.count == before + 1, "un autre réglage ne reconnecte pas la manette")
        s.edit { $0.padView = .auto }

        // Ce qui se montre est ce que dit le cœur.
        func shown(_ told: PadReading.Pad?, chooses: Bool = true) -> ControlsFacts.Pad { .init(id: "0", player: "Joueur 1", name: "DualSense", told: told, view: .auto, chooses: chooses) }
        let no = PadReading.read(#"{"view":"auto","dualsense":false,"pads":[{"id":1,"seen":"dualshock4","features":[{"key":"gyroscope","works":true,"why":null},{"key":"lightbar","works":false,"why":"computer"}]},{"id":2,"seen":null,"features":[{"key":"gyroscope","works":true,"why":null}]}]}"#)!
        let f = shown(no.pads[0])
        expect(f.features.map(\.works) == [true, false] && f.features[1].note != nil && f.detail.contains("DualShock 4"), "la liste du cœur, avec son « non » : \(f.features.map { "\($0.name) \($0.works ? "oui" : $0.note ?? "non")" })")
        expect(shown(no.pads[1]).features.isEmpty && shown(no.pads[1]).seen?.options.count == 3, "Station muette : les trois choix, sans rien promettre")
        expect(shown(no.pads[0], chooses: false).seen == nil, "un invité ne voit pas le réglage")
        let g = SessionController(guest: ShareFound(demoComputer: "PC-DE-MATTHIEU", host: "Matthieu", role: .player, viaRelay: true), store: app.store, opening: .first(home: nil)) { _ in }
        expect(g.startPadView == .auto, "un invité part en Auto")
    }

    /// « Comme la fenêtre » (docs/ecran-fenetre.md) : la proposition et la question sur l'image.
    static func follow(_ app: AppModel) async {
        let s = SessionController(host: app.store.ordered.first!, store: app.store, opening: .first(home: nil)) { _ in }
        s.demoHeadless()
        // L'heure n'avance que quand l'essai le dit : un Mac chargé n'y change rien.
        var time = 100.0
        s.followClock.now = { time }
        s.followClock.rest = { try? await Task.sleep(for: .milliseconds(2)) }
        func until(_ ok: () -> Bool) async { for _ in 0 ..< 2000 where !ok() { try? await Task.sleep(for: .milliseconds(5)) } }
        let size = CGSize(width: 1280, height: 720), slow = "Sur cet ordinateur, changer de taille prend quelques secondes."
        s.show(follow: FollowShown(kind: .offer, text: slow))
        await show(s, size, snapshot: "fenetre-proposee")
        expect(s.noticeShown?.id == "follow.offer" && s.followRect.width > 0, "proposition sur l'image, à sa place : \(Int(s.followRect.minX)) à \(Int(s.followRect.maxX))")
        s.closeFollow()
        expect(s.noticeShown == nil && s.pictureFacts.fit == slow, "refermée, elle reste dans le panneau Image")
        s.openPanel(.picture)
        await show(s, CGSize(width: 1280, height: 1150), snapshot: "fenetre-panneau")
        s.change(PictureAction.fit)
        expect(s.followShown == nil && s.pictureFacts.fit == nil, "choisie dans le panneau, elle s'en va")

        s.show(follow: FollowShown(kind: .question, text: Ecran.session("taille.theGameChangesResolutionIt")))
        s.followGate.show(["follow.question"])
        s.noticeShown?.actions.last?.run()
        expect(s.followShown != nil, "la question vient d'arriver : le clic ne compte pas")
        await show(s, size, snapshot: "fenetre-question")
        expect(s.noticeShown?.id == "follow.question" && s.noticeShown?.actions.count == 2 && s.pictureFacts.fit != nil, "« Garder » et « Adapter », aussi dans le panneau Image")
        // Une demande d'invité passe devant, puis la question revient.
        s.share.demoAddGuest(name: "Nadia", app: "ios", pending: true, viaRelay: true)
        s.showHint(.request(s.share.requests.last!), after: 0, for: 14)
        try? await Task.sleep(for: .milliseconds(100))
        expect(s.noticeShown?.id.hasPrefix("ask.") == true, "la demande d'un invité passe devant la question")
        s.dismissHint()
        expect(s.noticeShown?.id == "follow.question", "puis la question revient")
        // La manette : la barre ouverte, le premier choix est celui de la question.
        s.trialPad("combo")
        await show(s, size) {
            s.trialPad("a")
            expect(s.followShown != nil, "à la manette aussi, trop tôt ne compte pas")
            time += 0.6
            s.trialPad("a")
            expect(s.followShown == nil, "« Garder » choisi à la manette")
        }
        s.trialPad("combo")
        // La taille de la fenêtre qu'on tire, tant qu'une question attend.
        s.resizing((1860, 920))
        expect(s.followSize == LinkFormat.dims(1860, 920), "la taille pendant le geste : \(s.followSize ?? "rien")")
        s.show(follow: FollowShown(kind: .question, text: "…"))
        s.resizing(nil)
        try? await Task.sleep(for: .seconds(1.8))
        expect(s.followSize != nil, "elle reste avec la question")
        s.answerFollow(false)
        expect(s.followSize == nil, "et s'en va avec la réponse")
        // Le temps passé : rien ne change, la commande reste dans le panneau.
        s.show(follow: FollowShown(kind: .question, text: Ecran.session("taille.theGameChangesResolutionIt")))
        // La barre se referme : l'avis est de nouveau vu, et son temps compte.
        await until { s.noticeShown?.id == "follow.question" }
        try? await Task.sleep(for: .milliseconds(50))
        time += FollowShown.questionTime - 1
        try? await Task.sleep(for: .milliseconds(50))
        expect(s.noticeShown?.id == "follow.question", "neuf secondes après, la question est encore là")
        time += 1.5
        await until { s.noticeShown == nil }
        expect(s.noticeShown == nil && s.followShown?.kind == .question && s.pictureFacts.fit != nil, "sans réponse, elle s'efface et reste dans le panneau Image")
        s.show(follow: nil)
        s.show(follow: FollowShown(kind: .question, text: Ecran.session("taille.theGameChangesResolutionIt")))
        time += 0.6
        s.noticeShown?.actions.first?.run()
        expect(s.followShown == nil && s.noticeShown == nil, "une demi-seconde après, il compte")
    }

    /// La place annoncée : le plus grand écran branché, dans les deux sens.
    static func room() {
        let r = SessionController.largestScreen([(3024, 1964), (3840, 2160), (1080, 2560)])
        expect(r == (3840, 2560), "le plus large et le plus haut des écrans : \(r.width) × \(r.height)")
        expect(SessionController.largestScreen([]) == (0, 0), "aucun écran")
        // La fenêtre de session : l'image passe sous la barre de titre, sans points noirs.
        let frame = NSRect(x: 0, y: 0, width: 1200, height: 750)
        let window = NSWindow(contentRect: frame, styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView], backing: .buffered, defer: true)
        let area = SessionController.pictureArea(window)
        expect(area == frame.size && window.contentLayoutRect.height < area.height, "zone dessinée : \(Int(area.width)) × \(Int(area.height)), barre de titre comprise")
    }

    /// L'agrandissement : la valeur d'office de chaque profil, le choix gardé, la
    /// coupure, les réglages d'une ancienne version. Aucune vue, aucune fenêtre.
    static func upscaling(_ app: AppModel) async {
        let s = await host(app, recording: false, banner: nil)
        func row() -> PictureFacts.Toggle? { s.pictureFacts.upscale }
        // Ce que ferait vraiment l'image suivante.
        func drawn() -> Bool { s.demoUpscale?.demo() != nil }
        // Sur Mac, pour l'instant (docs/agrandissement.md) : le réglage se voit, éteint d'office.
        for profile in [Profile.jeu, .bureau, .max, .jeu] {
            s.select(profile)
            expect(row()?.on == false && !drawn() && s.host.settings.upscale == nil, "profil \(profile.rawValue) : éteint d'office")
        }
        s.change(.bitrate(0.5, done: true))
        expect(s.host.settings.profile == nil && s.host.settings.profileBase == .jeu && row()?.on == false, "« Personnalisé, à partir de Jeu » reste éteint")
        s.select(.bureau)
        s.change(.upscale(true))
        s.change(.sharpness(0.63, done: true))
        expect(row()?.on == true && s.host.settings.sharpness == 65 && s.host.settings.profile == .bureau, "netteté à 65 %, le profil reste : \(row()?.help ?? "—")")
        // Allumé par la personne en Jeu : gardé d'un profil à l'autre.
        s.select(.jeu)
        s.change(.upscale(true))
        for profile in [Profile.bureau, .jeu, .max, .jeu] { s.select(profile) }
        expect(row()?.on == true && drawn() && s.host.settings.upscale == true, "allumé par la personne en Jeu, gardé")
        s.demoUpscale?.demo(cut: true)
        expect(row()?.on == false && row()?.warns == true && s.host.settings.upscales, "coupé tout seul, le choix reste : \(row()?.help ?? "—")")
        s.change(.upscale(true))
        expect(row()?.on == true && row()?.warns == false, "rallumé : \(row()?.help ?? "—")")
        // Une coupure tient quand on change de profil ; seule la personne l'efface.
        s.demoUpscale?.demo(cut: true)
        for profile in [Profile.bureau, .jeu] { s.select(profile) }
        expect(row()?.warns == true && !drawn(), "coupé tout seul, puis profil changé : toujours coupé")
        // Réglages › Image, ouverts pendant la session : `edit`, sans passer par le panneau.
        s.edit { $0.upscale = false }
        expect(row()?.on == false && !drawn(), "Réglages, pendant la session : éteint")
        s.edit { $0.upscale = true }
        expect(row()?.on == true && row()?.warns == false && drawn(), "Réglages, pendant la session : rallumé, la coupure s'efface")
        s.edit { $0.sharpness = 80 }
        expect(s.demoUpscale?.demo() == 0.8, "Réglages, pendant la session : la netteté suit l'image en cours")
        s.edit { $0.upscale = nil; $0.apply(.jeu) }
        expect(!drawn(), "Réglages, pendant la session : profil Jeu, éteint d'office")
        s.edit { $0.apply(.bureau) }
        expect(!drawn(), "Réglages, pendant la session : profil Bureau, éteint d'office")
        s.edit { $0.profile = nil; $0.profileBase = nil }
        expect(!drawn(), "« Personnalisé » sans profil de départ connu : éteint")
        s.select(.bureau)
        s.change(.upscale(false))
        s.select(.bureau)
        expect(row()?.on == false && !drawn(), "éteint par la personne, gardé en Bureau : \(row()?.help ?? "—")")
        // Réglages enregistrés avant l'agrandissement, puis avec un choix.
        func read(_ profile: Profile, _ choice: Bool?) -> ConnectionSettings? {
            var old = ConnectionSettings()
            old.apply(profile)
            guard let data = try? JSONEncoder().encode(old), var json = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any] else { return nil }
            json["upscale"] = choice
            json["sharpness"] = nil
            return (try? JSONSerialization.data(withJSONObject: json)).flatMap { try? JSONDecoder().decode(ConnectionSettings.self, from: $0) }
        }
        expect(read(.jeu, nil)?.upscales == false && read(.bureau, nil)?.upscales == false && read(.max, nil)?.sharpness == 40, "réglages d'une ancienne version : éteint, netteté à 40 %")
        expect(read(.jeu, true)?.upscale == true && read(.bureau, false)?.upscales == false, "le choix se relit")
    }

    static func run() async {
        room()
        let app = AppModel.shared
        await upscaling(app)
        // Les règles seules : rien de dessiné.
        if ProcessInfo.processInfo.environment["KYBERNOW_BAR_RULES"] == "1" {
            print(failures == 0 ? "Règles de la session : tout est juste." : "Règles de la session : \(failures) échec(s).")
            exit(failures == 0 ? 0 : 1)
        }
        await follow(app)
        await pads(app)
        await bar("hôte qui enregistre", await host(app, recording: true, banner: nil))
        await bar("hôte, PyroWave en Wi-Fi", await host(app, recording: false, banner: "pyrowave"))
        for role in [ShareRole.spectator, .playerKbm] {
            let s = SessionController(guest: ShareFound(demoComputer: "PC-DE-MATTHIEU", host: "Matthieu", role: role, viaRelay: true), store: app.store,
                                      opening: .first(home: nil)) { _ in }
            s.demoHeadless()
            s.demoPath(relay)
            s.demoEverything(recording: true)
            await bar("invité (\(role))", s)
        }
        let screens = [ShareWatchScreen(demoID: 1, label: "Écran 1 — 3840 × 2160"), ShareWatchScreen(demoID: 2, label: "Écran 2 — 2560 × 1440")]
        let watch = SessionController(watch: app.store.ordered.first!, store: app.store, opening: .first(home: nil)) { _ in }
        watch.demoWatchHeadless(screens)
        watch.demoPath(relay)
        watch.demoEverything(recording: true)
        await bar("regarder", watch)
        let source = BorrowSource(target: LendTarget(host: "192.0.2.1", port: 1, fingerprint: nil), credentials: .code("482915"), name: "Camille", hostHint: "Matthieu")
        let friend = SessionController(borrow: source, store: app.store, opening: .first(home: nil)) { _ in }
        let ended = SessionController(borrow: source, store: app.store, opening: .first(home: nil)) { _ in }
        ended.demoHeadlessBorrow(waiting: false)
        expect(ended.trialTakenBack() == .lend, "prêt repris, sans plein écran à quitter : le bloc prend la place de la fin d'un prêt")
        friend.demoHeadlessBorrow(waiting: false)
        friend.demoPath(relay)
        friend.demoEverything(recording: false, banner: "pyrowave")
        await bar("ami", friend)
        // La colonne du bouton flottant (docs/link-ui.md, « Bouton flottant ») : à côté de la
        // pastille contre un bord, dans l'image ; elle défile dans une fenêtre basse.
        for (size, button, right) in [
            (CGSize(width: 1280, height: 900), CGRect(x: 12, y: 12, width: 48, height: 48), true),
            (CGSize(width: 1280, height: 900), CGRect(x: 1220, y: 700, width: 48, height: 48), false),
            (CGSize(width: 1000, height: 300), CGRect(x: 12, y: 200, width: 48, height: 48), true),
        ] {
            let s = await host(app, recording: true, banner: nil)
            s.demoFloatingBar(at: button, spot: CGPoint(x: right ? 0 : 1, y: button.minY / size.height))
            await show(s, size, snapshot: "colonne-\(Int(size.width))x\(Int(size.height))-\(right ? "droite" : "gauche")")
            let r = s.barRect
            let name = "colonne, fenêtre de \(Int(size.width)) × \(Int(size.height)), bouton en \(Int(button.minX)),\(Int(button.minY))"
            expect(abs(r.width - 300) < 1, "\(name) : largeur \(Int(r.width))")
            expect(right ? abs(r.minX - (button.maxX + 8)) < 1 : abs(r.maxX - (button.minX - 8)) < 1,
                   "\(name) : \(right ? "à droite" : "à gauche") du bouton (de \(Int(r.minX)) à \(Int(r.maxX)))")
            expect(r.minY >= 0 && r.maxY <= size.height, "\(name) : dans l'image (de \(Int(r.minY)) à \(Int(r.maxY)))")
        }
        // Chaque panneau tient dans la fenêtre, large, étroite et basse.
        let desk = await host(app, recording: true, banner: nil)
        for part in [SessionBarPart.computer, .state, .picture, .sound, .controls, .share, .end] {
            for size in [CGSize(width: 1512, height: 900), CGSize(width: 960, height: 620), CGSize(width: 640, height: 420)] {
                desk.openPanel(part)
                await show(desk, size, snapshot: "panneau-\(part.rawValue)-\(Int(size.width))")
                let r = desk.panelRect
                expect(r.width > 0 && r.minX >= 0 && r.maxX <= size.width && r.minY >= 0 && r.maxY <= size.height,
                       "panneau \(part.rawValue), fenêtre de \(Int(size.width)) × \(Int(size.height)) : \(Int(r.minX))…\(Int(r.maxX)), \(Int(r.minY))…\(Int(r.maxY))")
                desk.closePanel()
            }
        }
        // La ligne de l'agrandissement quand il s'est coupé tout seul.
        desk.change(.upscale(true))
        desk.demoUpscale?.demo(cut: true)
        desk.openPanel(.picture)
        await show(desk, CGSize(width: 1512, height: 900), snapshot: "panneau-agrandissement-coupe")
        desk.closePanel()
        // Un avis à boutons reste dans une fenêtre étroite.
        for width in [1280.0, 860, 640, 480] {
            let s = await host(app, recording: false, banner: nil)
            s.setBar(false)
            s.trial("faible")
            await show(s, CGSize(width: width, height: 420), snapshot: "avis-\(Int(width))")
            let r = s.hintRect
            expect(r.width > 0 && r.minX >= 0 && r.maxX <= width, "avis du réseau, fenêtre de \(Int(width)) : de \(Int(r.minX)) à \(Int(r.maxX))")
        }
        // Partir : la question d'abord, et l'accueil qui revient (il reste caché quand on ferme la fenêtre).
        func sharing() -> SessionController {
            let q = SessionController(host: app.store.ordered.first!, store: app.store, opening: .first(home: nil)) { _ in }
            q.demoHeadless()
            q.setBar(false)
            q.share.demoAddGuest(name: "Nadia", app: "ios")
            return q
        }
        var q = sharing()
        q.trialRedButton()
        expect(q.panel == .end && q.isLive, "bouton rouge, un invité là : la question d'abord")
        q.closePanel()
        q.askToLeave()
        expect(q.panel == .end && q.keyMode && q.barVisible, "puis ⌃⌥⌘D : la question, à laquelle on répond au clavier")
        q.answerLeave(true)
        expect(q.phase == .ending && !q.closedByWindow, "parti par là : l'accueil revient, le bouton rouge est oublié")
        q = sharing()
        q.trialRedButton()
        q.setBar(false)
        q.end()
        expect(!q.closedByWindow, "barre refermée, puis « Se déconnecter » : l'accueil revient")
        q = sharing()
        q.trialRedButton()
        q.answerLeave(true)
        expect(q.phase == .ending && q.closedByWindow, "bouton rouge puis « Se déconnecter » : la fenêtre se ferme")
        q = sharing()
        q.trialRedButton()
        q.trialRedButton()
        expect(q.phase == .ending && q.closedByWindow, "deux fois le bouton rouge : on part")
        // La pastille rejoint le bord le plus proche, un coin s'il est à moins de 84 points.
        let room = CGSize(width: 1000, height: 600)
        expect(FloatingMenuButton.settled(CGPoint(x: 40, y: 300), in: room) == CGPoint(x: 0, y: 0.5), "pastille : au bord gauche")
        expect(FloatingMenuButton.settled(CGPoint(x: 950, y: 560), in: room) == CGPoint(x: 1, y: 1), "pastille : au coin en bas à droite")
        expect(FloatingMenuButton.settled(CGPoint(x: 500, y: 20), in: room) == CGPoint(x: 0.5, y: 0), "pastille : au bord haut")
        // Jamais de séparateur de milliers dans une définition (docs/link-ui.md).
        expect(desk.modeRestoreOffer?.contains("2560 × 1440") == true, "définition à remettre : \(desk.modeRestoreOffer ?? "—")")
        print(failures == 0 ? "Barre de session : tout tient." : "Barre de session : \(failures) échec(s).")
        exit(failures == 0 ? 0 : 1)
    }
}

setbuf(stdout, nil)
MainActor.assumeIsolated {
    NSApplication.shared.setActivationPolicy(.prohibited)
    Theme.registerFonts()
    Task { @MainActor in await BarTests.run() }
    NSApplication.shared.run()
}
