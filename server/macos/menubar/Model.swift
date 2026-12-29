// Ce que l'icône sait de la Station, et les actions qui le changent. Pendant
// de server/tray/src/model.rs. Un relevé toutes les 2 s panneau ouvert, toutes
// les 6 s sinon ; l'affichage n'est refait que si quelque chose a changé.

import AppKit
import ScreenCaptureKit

/// Attend l'état voulu de Kyber ; rend ce qui n'a pas marché, ou rien.
func waitFor(_ state: ServiceState) -> Refusal? {
    for _ in 0..<100 {
        if serviceState(Labels.kyber) == state { return nil }
        Thread.sleep(forTimeInterval: 0.3)
    }
    return Refusal(t("error.service"))
}

final class Model {
    private let admin = AdminClient()
    private let queue = DispatchQueue(label: "kybernow.releve")
    private var timer: Timer?
    private var polling = false
    private var again = false

    private var kyber = ServiceState.missing, console = ServiceState.missing
    private var state: JSON?
    private var answeredAt = Date.distantPast
    /// Depuis quand Admin n'a pas répondu.
    private var silentSince = Date()
    private var startup = false
    private var permissions = PermissionState(screen: true, accessibility: true, microphone: "granted")
    private var busy: String?
    private var setupCode: String?
    private var checked = false
    private var displays: Any = NSNull()
    private var waiting = false
    /// Les demandes en cours, et celles qui attendent leur tour.
    private var running: Set<String> = []
    private var pending: [Job] = []
    private var error: String?
    private var known = false
    private var mark = ""

    /// Quelque chose a changé (fil principal).
    var onChange: (() -> Void)?
    /// Panneau ouvert : relevé plus souvent, et ses erreurs s'y lisent.
    var watched = false { didSet { if watched != oldValue { schedule() } } }

    var answered: Bool { state != nil }
    var recording: JSON? { state?["recording"] as? JSON }

    func start() {
        schedule()
        refresh()
    }

    private func schedule() {
        timer?.invalidate()
        let every: TimeInterval = watched ? 2 : 6
        let timer = Timer(timeInterval: every, repeats: true) { [weak self] _ in self?.refresh() }
        // macOS regroupe les réveils : l'icône n'en ajoute pas.
        timer.tolerance = every / 4
        RunLoop.main.add(timer, forMode: .common)
        self.timer = timer
    }

    /// L'entrée de `StationView.view`.
    func input() -> JSON {
        let permissions: JSON = ["screen": self.permissions.screen, "accessibility": self.permissions.accessibility, "microphone": self.permissions.microphone]
        return [
            "os": "mac", "lang": lang == .fr ? "fr" : "en",
            "now": Date().timeIntervalSince1970, "utc_offset": TimeZone.current.secondsFromGMT(),
            "kyber": known ? kyber.rawValue : "unknown", "admin": console.rawValue, "startup": startup, "permissions": permissions,
            "busy": busy ?? NSNull(), "setup_code": setupCode ?? NSNull(), "checked": checked, "displays": displays,
            "silent": state == nil && Date().timeIntervalSince(silentSince) > 10, "waiting": waiting, "error": error ?? NSNull(), "state": state ?? NSNull(),
        ]
    }

    /// Un relevé à la fois : Admin bloqué rend un relevé plus long que
    /// l'intervalle, la file grossirait sans fin (STMAC-14).
    func refresh() {
        dispatchPrecondition(condition: .onQueue(.main))
        if polling {
            again = true
            return
        }
        polling = true
        let waitingCode = setupCode != nil
        queue.async { [weak self] in
            guard let self else { return }
            let kyber = serviceState(Labels.kyber), console = serviceState(Labels.admin)
            let state = console == .running ? self.admin.state() : nil
            let startup = startsWithMac(), permissions = PermissionState.current()
            // Le mot de passe a été choisi : le code ne sert plus.
            let configured = waitingCode && state != nil && self.admin.configured() == true
            DispatchQueue.main.async {
                self.polling = false
                self.known = true
                (self.kyber, self.console, self.startup, self.permissions) = (kyber, console, startup, permissions)
                if let state {
                    self.state = state
                    self.answeredAt = Date()
                    self.silentSince = Date()
                } else if Date().timeIntervalSince(self.answeredAt) > 10 {
                    self.state = nil
                }
                if configured { self.setupCode = nil }
                if state?["update_available"] is String { self.checked = false }
                self.changed()
                if self.again {
                    self.again = false
                    self.refresh()
                }
            }
        }
    }

    /// Prévient si l'affichage a de quoi changer : ce qui ne fait qu'avancer
    /// (la durée d'un enregistrement) se lit à la prochaine minute.
    private func changed() {
        var input = self.input()
        input["now"] = Int(Date().timeIntervalSince1970 / 60)
        if var state = input["state"] as? JSON, var recording = state["recording"] as? JSON {
            recording["elapsed"] = nil
            state["recording"] = recording
            input["state"] = state
        }
        let data = (try? JSONSerialization.data(withJSONObject: input, options: [.sortedKeys])) ?? Data()
        let now = String(decoding: data, as: UTF8.self)
        if now != mark {
            mark = now
            onChange?()
        }
    }

    func clearError() {
        error = nil
    }

    // MARK: Actions

    /// Une action à la fois, hors du fil principal. `busy` occupe toute l'icône
    /// (démarrer, arrêter…) ; sinon, seuls les boutons attendent.
    /// Une demande faite pendant une autre attend son tour ; pendant une mise à
    /// jour, qui dure, Admin répond encore : elle part tout de suite. `key` la
    /// reconnaît : un second clic ne la refait pas.
    func run(_ busy: String?, key: String? = nil, _ job: @escaping () -> Refusal?) {
        let next = Job(key: key ?? busy ?? UUID().uuidString, busy: busy, work: job)
        if running.contains(next.key) || queue(contains: next.key) { return }
        if free(for: next) { begin(next) } else { pending.append(next) }
    }

    private struct Job {
        let key: String
        let busy: String?
        let work: () -> Refusal?
    }

    private func queue(contains key: String) -> Bool { pending.contains { $0.key == key } }

    private func free(for job: Job) -> Bool {
        !waiting && (busy == nil || (busy == "updating" && job.busy == nil))
    }

    private func begin(_ next: Job) {
        let (busy, job) = (next.busy, next.work)
        running.insert(next.key)
        error = nil
        if let busy { self.busy = busy } else { waiting = true }
        changed()
        DispatchQueue.global(qos: .userInitiated).async { [weak self] in
            let refusal = job()
            DispatchQueue.main.async {
                guard let self else { return }
                self.running.remove(next.key)
                if busy != nil {
                    self.busy = nil
                    self.answeredAt = .distantPast
                    self.silentSince = Date()
                } else {
                    self.waiting = false
                }
                if self.watched { self.error = refusal?.text }
                self.changed()
                self.refresh()
                if let first = self.pending.first, self.free(for: first) { self.begin(self.pending.removeFirst()) }
                if !self.watched, let refusal { alert(refusal.text) }
            }
        }
    }

    /// Un appel à Admin (`StationView.command`) ; sa réponse remplace tout de
    /// suite la partie de l'état qu'elle change.
    func ask(_ order: JSON) {
        guard let call = order["admin"] as? JSON, let method = call["method"] as? String, let path = call["path"] as? String else { return }
        let updates = order["updates"] as? String ?? ""
        let body = call["body"].flatMap { $0 is NSNull ? nil : $0 }
        if updates == "displays" { displays = NSNull() }
        run(nil, key: "\(method) \(path) \(body.map { "\($0)" } ?? "")") { [admin] in
            switch admin.ask(method, path, body: body) {
            case .failure(let refusal): return refusal
            case .success(var value):
                if updates == "displays" { value = Pictures.add(to: value) }
                if updates == "update", let why = (value as? JSON)?["error"] as? String { return Refusal(why) }
                DispatchQueue.main.sync { self.apply(value, to: updates) }
                return nil
            }
        }
    }

    private func apply(_ value: Any, to part: String) {
        switch part {
        case "displays": displays = value
        case "share": state?["share"] = (value as? JSON)?["open"] as? Bool == true ? value : NSNull()
        case "lend": state?["lend"] = value
        case "update": checked = (value as? JSON)?["available"] as? Bool != true
        default: break
        }
    }

    /// Installe la version prête : Admin fait le travail et relance l'icône ;
    /// s'il y renonce, il dit pourquoi.
    func update() {
        run("updating") { [admin] in
            func status() -> JSON? {
                guard case .success(let value) = admin.ask("GET", "/api/local/update", timeout: 4) else { return nil }
                return value as? JSON
            }
            let before = status()?["current"] as? String
            if case .failure(let refusal) = admin.ask("POST", "/api/local/update/install", body: JSON()) { return refusal }
            let limit = Date().addingTimeInterval(12 * 60)
            while Date() < limit {
                Thread.sleep(forTimeInterval: 2)
                guard let now = status() else { continue }
                if now["current"] as? String != before { return nil }
                if now["installing"] as? Bool != true {
                    return Refusal(now["install_error"] as? String ?? (now["last_failure"] as? JSON)?["message"] as? String ?? t("error.update"))
                }
            }
            return Refusal(t("error.update"))
        }
    }

    /// Efface le mot de passe d'Admin et montre le code pour en choisir un autre.
    func resetPassword(_ then: @escaping () -> Void) {
        run("resetting") {
            #if ESSAI
            let code: String? = "ESSA-ICOD"
            #else
            let codeFile = Paths.admin.appendingPathComponent("setup-code.txt")
            try? FileManager.default.removeItem(at: codeFile)
            stopService(Labels.admin)
            let (status, _) = launch(Paths.exe("kyber-admin").path, ["--data-dir", Paths.admin.path, "reset-password"])
            startService(Labels.admin)
            var code: String?
            for _ in 0..<40 where status == 0 && code == nil {
                if let text = try? String(contentsOf: codeFile, encoding: .utf8).trimmingCharacters(in: .whitespacesAndNewlines), !text.isEmpty {
                    code = text
                } else {
                    Thread.sleep(forTimeInterval: 0.5)
                }
            }
            #endif
            guard let code else { return Refusal(t("error.reset")) }
            DispatchQueue.main.async {
                self.setupCode = code
                then()
            }
            return nil
        }
    }
}

/// Une petite image de chaque écran, pour choisir lequel partager. Elle ne
/// quitte pas le Mac ni la mémoire ; sans l'autorisation d'enregistrer
/// l'écran, la page dessine un écran vide.
enum Pictures {
    static func add(to value: Any) -> Any {
        guard CGPreflightScreenCaptureAccess(), var all = value as? [JSON] else { return value }
        let done = DispatchSemaphore(value: 0)
        var pictures: [Int: String] = [:]
        let places = all.map { CGPoint(x: ($0["x"] as? NSNumber)?.doubleValue ?? .nan, y: ($0["y"] as? NSNumber)?.doubleValue ?? .nan) }
        Task.detached {
            defer { done.signal() }
            guard let content = try? await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: true) else { return }
            for (i, place) in places.enumerated() {
                guard let display = content.displays.first(where: { $0.frame.origin == place }) else { continue }
                let config = SCStreamConfiguration()
                config.width = 342
                config.height = max(1, 342 * display.height / max(1, display.width))
                config.showsCursor = false
                let filter = SCContentFilter(display: display, excludingWindows: [])
                guard let image = try? await SCScreenshotManager.captureImage(contentFilter: filter, configuration: config),
                      let jpeg = NSBitmapImageRep(cgImage: image).representation(using: .jpeg, properties: [.compressionFactor: 0.75]) else { continue }
                pictures[i] = "data:image/jpeg;base64,\(jpeg.base64EncodedString())"
            }
        }
        if done.wait(timeout: .now() + 3) == .success {
            for (i, picture) in pictures { all[i]["image"] = picture }
        }
        return all
    }
}
