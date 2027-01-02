// Notifications du système (docs/link-ui.md, « Notifications »), seulement
// quand l'app n'est pas au premier plan : mise à jour de la Station prête (une
// fois par version et par ordinateur), ordinateur en ligne après un réveil, ou
// toujours muet au bout de 2 min, session arrêtée sans « Se déconnecter »
// (toujours quand d'autres sessions continuent, même app au premier plan,
// sauf un échec de la connexion dont le message reste dans sa fenêtre :
// plusieurs ordinateurs), fin d'un
// redémarrage ou d'une mise à jour lancés hors de la fenêtre ; et, une
// seule fois, « KyberNow Link est toujours là » à la première fermeture de la
// fenêtre. L'autorisation est demandée à la première notification. Un clic
// ouvre l'app sur ce qu'elle annonce ; ses boutons agissent comme le menu.

import AppKit
import Combine
import KyberKit
import UserNotifications

@MainActor
final class Notifier: NSObject {
    enum Kind: String {
        case stationUpdate = "station-update"
        case stationSetup = "station-setup"
        case online
        case wakeTimeout = "wake-timeout"
        case sessionEnded = "session-ended"
        case sessionStopped = "session-stopped"
        case stationDone = "station-done"
        case stillHere = "still-here"
        case stillThere = "still-there"
        /// Session d'invité finie par le partage (KyberNow Share), sans bouton.
        case shareEnded = "share-ended"
        /// Quelqu'un demande à rejoindre, ou à emprunter l'ordinateur.
        case joinRequest = "join-request"
        case lendRequest = "lend-request"
    }

    /// Boutons des notifications.
    enum Button: String {
        case connect, update
        case takeBack = "take-back"
        case resume
        case open
        case quit
    }

    private weak var app: AppModel?
    private var watchers = Set<AnyCancellable>()
    /// Réveils en cours, pour savoir lesquels viennent de finir.
    private var waking: Set<UUID> = []
    /// Redémarrages et mises à jour lancés hors de la fenêtre (menu,
    /// notification) : leur fin est notifiée.
    private(set) var following: Set<UUID> = []

    /// Versions de la Station déjà annoncées, par ordinateur.
    private static let announcedKey = "stationUpdatesAnnounced"
    /// « KyberNow Link est toujours là » a été dit.
    private static let stillHereKey = "stillHereShown"

    private var center: UNUserNotificationCenter { .current() }

    func install(_ app: AppModel) {
        self.app = app
        center.delegate = self
        center.setNotificationCategories([
            category(.stationUpdate, .update, String(localized: "Mettre à jour"), foreground: false),
            category(.online, .connect, String(localized: "Se connecter")),
            category(.sessionEnded, .takeBack, String(localized: "Reprendre la main")),
            category(.sessionStopped, .resume, String(localized: "Reprendre")),
            UNNotificationCategory(identifier: Kind.stillHere.rawValue, actions: [UNNotificationAction(identifier: Button.open.rawValue, title: Self.stillHereWords[2], options: .foreground),
                                                                                UNNotificationAction(identifier: Button.quit.rawValue, title: Self.stillHereWords[3])], intentIdentifiers: []),
        ])
        let store = app.store
        store.$status.receive(on: DispatchQueue.main)
            .sink { [weak self] _ in self?.checkStationUpdates() }.store(in: &watchers)
        store.$waking.receive(on: DispatchQueue.main)
            .sink { [weak self] in self?.wakingChanged($0) }.store(in: &watchers)
        store.$stationTasks.receive(on: DispatchQueue.main)
            .sink { [weak self] in self?.tasksChanged($0) }.store(in: &watchers)
        // Une mise à jour vue pendant que l'app était au premier plan s'annonce dès qu'elle ne l'est plus.
        NotificationCenter.default.publisher(for: NSApplication.didResignActiveNotification)
            .receive(on: DispatchQueue.main)
            .sink { [weak self] _ in self?.checkStationUpdates() }.store(in: &watchers)
    }

    private func category(_ kind: Kind, _ button: Button, _ title: String, foreground: Bool = true) -> UNNotificationCategory {
        let action = UNNotificationAction(identifier: button.rawValue, title: title, options: foreground ? [.foreground] : [])
        return UNNotificationCategory(identifier: kind.rawValue, actions: [action], intentIdentifiers: [])
    }

    // MARK: - Ce qui est annoncé

    /// Une version de la Station est prête : une fois par version et par ordinateur.
    func checkStationUpdates() {
        guard let app, !NSApp.isActive else { return }
        let before = app.defaults.dictionary(forKey: Self.announcedKey) as? [String: String] ?? [:]
        var announced = before
        for host in app.store.hosts {
            guard let station = app.store.status[host.id]?.info?.station, station.updateAvailable,
                  let v = station.updateVersion, station.installable || station.requiresSetup,
                  !station.installing, app.store.stationTasks[host.id]?.working != true,
                  // De loin, l'accueil le dit ; ici, à qui peut la mettre à jour.
                  !app.store.viaRelay(host), app.store.mayUpdate(host),
                  announced[host.id.uuidString] != v else { continue }
            announced[host.id.uuidString] = v
            let title = French.elides(host.name)
                ? String(localized: "Mise à jour de la Station d'\(host.name)")
                : String(localized: "Mise à jour de la Station de \(host.name)")
            if station.installable {
                post(.stationUpdate, host: host.id, title: title,
                     body: String(localized: "La version \(v) est prête. Environ une minute ; une session en cours sera coupée."))
            } else {
                post(.stationSetup, host: host.id, title: title, body: StationText.requiresSetup(v))
            }
        }
        // Écrit seulement quand une annonce part (pas à chaque état sondé, MAC-28).
        if announced != before { app.defaults.set(announced, forKey: Self.announcedKey) }
    }

    /// Fin d'un réveil : en ligne, ou toujours rien au bout de 2 min.
    private func wakingChanged(_ now: Set<UUID>) {
        let finished = waking.subtracting(now)
        waking = now
        guard let app else { return }
        for id in finished {
            guard let host = app.store.host(id) else { continue }
            if app.store.status[id]?.online == true {
                post(.online, host: id, title: String(localized: "\(host.name) est en ligne"),
                     body: String(localized: "Vous pouvez vous connecter."), sound: UISounds.shared.confide(.lamp))
            } else {
                post(.wakeTimeout, host: id, title: String(localized: "\(host.name) ne répond toujours pas"),
                     body: app.store.wakeNotes[id] ?? String(localized: "Vérifiez qu'il est branché au réseau et que le réveil est autorisé sur l'ordinateur (Admin › Système)."), sound: UISounds.shared.confide(.snag))
            }
        }
    }

    func follow(_ id: UUID) { following.insert(id) }
    func unfollow(_ id: UUID) { following.remove(id) }

    /// Fin d'un redémarrage ou d'une mise à jour lancés hors de la fenêtre :
    /// les textes de fin de la rubrique Station (ou son refus : trop tôt…).
    private func tasksChanged(_ tasks: [UUID: StationTask]) {
        for id in following {
            switch tasks[id] {
            case let .done(text)?, let .failed(text)?:
                following.remove(id)
                if let host = app?.store.host(id) { post(.stationDone, host: id, title: host.name, body: text) }
            default:
                break
            }
        }
    }

    /// Une session s'est arrêtée sans « Se déconnecter » : un autre appareil
    /// ou Admin y a mis fin, ou une erreur (sa raison, en une phrase).
    /// `evenInForeground` : d'autres sessions continuent (plusieurs
    /// ordinateurs) et sa fenêtre a disparu, dite même app au premier plan,
    /// même si c'était la session active.
    /// `moved` : elle continue sur cet appareil.
    func sessionEnded(_ host: Host, error: String?, moved: String? = nil, evenInForeground: Bool = false) {
        if let moved {
            // Sans bouton : la reprendre se demande à l'autre appareil, depuis l'app.
            post(.shareEnded, host: host.id, title: Ecran.session("continueOn.theSessionContinuesOn", ["n": moved]), body: Near.word("moved_text", ["computer": host.name]), always: evenInForeground)
        } else if let error {
            post(.sessionStopped, host: host.id, title: String(localized: "La session sur \(host.name) s'est arrêtée"), body: Self.sentence(error),
                 always: evenInForeground)
        } else {
            post(.sessionEnded, host: host.id, title: String(localized: "La session sur \(host.name) est terminée"),
                 body: String(localized: "Un autre appareil a pris la main, ou Admin y a mis fin."), always: evenInForeground)
        }
    }

    /// Une session d'invité finie par le partage : sa raison (« {hôte} a
    /// arrêté le partage. »), seule, sans bouton. Un clic ouvre l'app.
    func shareEnded(_ text: String, session: UUID, evenInForeground: Bool = false) {
        post(.shareEnded, host: session, title: text, body: "", always: evenInForeground)
    }

    /// « {ordinateur} : vous êtes toujours là ? », si les notifications sont déjà
    /// permises : on ne les demande pas pour cela. Faux : rien n'est parti.
    func stillThere(_ host: UUID, title: String, text: String) async -> Bool {
        switch await center.notificationSettings().authorizationStatus {
        case .notDetermined, .denied: return false
        default: post(.stillThere, host: host, title: title, body: text, always: true); return true
        }
    }

    func forgetStillThere(_ host: UUID) {
        center.removeDeliveredNotifications(withIdentifiers: ["\(Kind.stillThere.rawValue)-\(host.uuidString)"])
    }

    /// Première fermeture de la fenêtre, une seule fois.
    func stillHere() {
        guard let app, !app.defaults.bool(forKey: Self.stillHereKey) else { return }
        app.defaults.set(true, forKey: Self.stillHereKey)
        post(.stillHere, host: nil, title: Self.stillHereWords[0], body: Self.stillHereWords[1], always: true)
    }

    /// Le titre, le texte, puis « Ouvrir » et « Quitter plutôt ».
    static var stillHereWords: [String] {
        [Ecran.system("notification.kybernowLinkIsStillHere"), Ecran.system("notification.ferme.yourComputersAreWaitingIn"), Ecran.session("displays.open"), Ecran.system("notification.quitInstead")]
    }

    /// Les raisons du cœur commencent par une minuscule, sans point.
    static func sentence(_ text: String) -> String {
        var s = text.prefix(1).uppercased() + text.dropFirst()
        if let last = s.last, !".!?…".contains(last) { s += "." }
        return s
    }

    /// Une demande arrivée app au second plan : devant, sa carte ou son avis la montre déjà.
    func request(_ id: String, person: String, borrows: Bool, host: Host, sound: UISound?) {
        post(borrows ? .lendRequest : .joinRequest, host: host.id, title: Ecran.system(borrows ? "notification.wantsToBorrowTheComputer" : "notification.asksToJoin", ["personne": person]),
             body: host.name, sound: sound)
    }

    // MARK: - Envoi

    /// Seulement quand l'app n'est pas au premier plan (`always` : la
    /// première fermeture de la fenêtre, la fin d'une session qui n'était pas
    /// active). Une notification remplace la précédente du même genre pour le
    /// même ordinateur.
    private func post(_ kind: Kind, host: UUID?, title: String, body: String, always: Bool = false, sound: @autoclosure () -> UISound? = nil) {
        guard always || !NSApp.isActive else { return }
        let content = UNMutableNotificationContent()
        content.title = title
        content.body = body
        content.categoryIdentifier = kind.rawValue
        // Par macOS, qui le fait taire avec « Ne pas déranger ».
        if let s = sound() { content.sound = UNNotificationSound(named: UNNotificationSoundName(s.rawValue + ".wav")) }
        // Montrée aussi app au premier plan (`willPresent`).
        content.userInfo = ["kind": kind.rawValue, "host": host?.uuidString ?? "", "foreground": always]
        let id = host.map { "\(kind.rawValue)-\($0.uuidString)" } ?? kind.rawValue
        KyberLog.app.notice("notification \(kind.rawValue, privacy: .public) : \(title, privacy: .public) — \(body, privacy: .public)")
        #if DEBUG
        DemoRemote.journal("notification \(kind.rawValue) | \(title) | \(body)")
        // Démonstration : rien vers le centre de notifications sans `-demoNotify YES`
        // (même identifiant que l'app installée : à faire avec une copie réidentifiée).
        if AppModel.demo, !UserDefaults.standard.bool(forKey: "demoNotify") { return }
        #endif
        let request = UNNotificationRequest(identifier: id, content: content, trigger: nil)
        Task {
            guard await self.allowed() else { return }
            do {
                try await self.center.add(request)
            } catch {
                KyberLog.app.error("notification refusée : \(error.localizedDescription, privacy: .public)")
            }
        }
    }

    /// Autorisation demandée la première fois qu'il y a quelque chose à dire.
    private func allowed() async -> Bool {
        switch await center.notificationSettings().authorizationStatus {
        case .notDetermined:
            var options: UNAuthorizationOptions = [.alert, .sound]
            #if DEBUG
            // Démonstration : livrées sans demande, dans le centre de notifications.
            if AppModel.demo { options = [.alert, .provisional] }
            #endif
            return (try? await center.requestAuthorization(options: options)) ?? false
        case .denied:
            return false
        default:
            return true
        }
    }

    // MARK: - Réponses

    /// Un clic sur la notification ouvre l'app sur ce qu'elle annonce (l'accueil
    /// sur l'ordinateur, ou sa rubrique Station) ; un bouton agit.
    func respond(kind: String, host: String, action: String) {
        guard let app else { return }
        let h = UUID(uuidString: host).flatMap { app.store.host($0) }
        switch action {
        case Button.connect.rawValue, Button.takeBack.rawValue, Button.resume.rawValue:
            if let h { app.connectFromOutside(h) }
        case Button.open.rawValue: app.showWindow()
        case Button.quit.rawValue: NSApp.terminate(nil)
        case Button.update.rawValue:
            if let h { app.stationFromOutside(.update, h) }
        case UNNotificationDefaultActionIdentifier:
            switch Kind(rawValue: kind) {
            case .stationUpdate?, .stationSetup?, .stationDone?:
                if let h { app.openSettingsFromOutside(h, section: .maj) } else { app.showWindow() }
            case .online?, .wakeTimeout?, .sessionEnded?, .sessionStopped?:
                app.openHome(selecting: h)
            case .joinRequest?, .lendRequest?:
                // Dans la session si elle est ouverte ; sinon l'accueil pose la question.
                if let h, app.sessions.session(for: h.id)?.isLive == true { app.perform(.request(h.id, borrows: kind == Kind.lendRequest.rawValue)) } else { app.openHome(selecting: h) }
            default:
                app.showWindow()
            }
        default:
            break
        }
    }
}

extension Notifier: UNUserNotificationCenterDelegate {
    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification,
                                            withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void) {
        let foreground = notification.request.content.userInfo["foreground"] as? Bool ?? false
        DispatchQueue.main.async {
            // Au premier plan, l'app le montre déjà, sauf « toujours là » (dit en
            // fermant la fenêtre) et la fin d'une session qui n'était pas devant.
            let show = foreground || !NSApp.isActive
            completionHandler(show ? [.banner, .list, .sound] : [])
        }
    }

    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
                                            withCompletionHandler completionHandler: @escaping () -> Void) {
        let info = response.notification.request.content.userInfo
        let kind = info["kind"] as? String ?? ""
        let host = info["host"] as? String ?? ""
        let action = response.actionIdentifier
        DispatchQueue.main.async {
            MainActor.assumeIsolated { self.respond(kind: kind, host: host, action: action) }
            completionHandler()
        }
    }
}
