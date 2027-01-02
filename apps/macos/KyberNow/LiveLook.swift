// L'image en direct de la session d'un autre appareil, dans le bloc de
// l'accueil (docs/envoyer.md) : seulement avec l'accord de cet appareil, le
// temps que la carte est à l'écran et que quelqu'un s'en sert, sur le réseau de
// l'ordinateur. Commun au Mac, à l'iPhone et à l'iPad ; essayé par
// apps/macos/tests/live.
//
//   live.aim(id)       l'ordinateur que montre l'accueil ; nul : aucun
//   live.show = { … }  où poser l'image ; nulle : reprendre la dernière gardée

import KyberKit
import SwiftUI

@MainActor
final class LiveLook: ObservableObject {
    /// L'ordinateur regardé en ce moment.
    @Published private(set) var host: UUID?
    /// Pose l'image dans le bloc, sans passer par les vues : huit fois par seconde.
    var show: (CGImage?) -> Void = { _ in }
    /// Ni données mobiles, ni partage de connexion. Tant que l'app ne le dit pas, non.
    var affordable: () -> Bool = { false }
    /// L'app est devant.
    var front = true { didSet { if front != oldValue { front ? follow() : leave() } } }
    /// Écoute les gestes dans l'app, et rend de quoi arrêter.
    var listen: (@escaping @MainActor () -> Void) -> () -> Void = { _ in {} }

    private let store: HostStore
    private weak var center: NearCenter?
    /// La dernière image reçue, pour le passage qui suivrait.
    private var last: CGImage?
    private var aimed: UUID?
    private var engine: SessionEngine?
    private var opened: NearOpened?
    private var clock: Task<Void, Never>?
    /// La demande partie, et quand redemander après une fin ou un refus.
    private var asking: UUID?
    /// Accepté une fois, sans accord gardé : jusqu'à la fin de ce regard.
    private var once: UUID?
    private var rest: [UUID: Date] = [:]
    /// Le dernier geste ; personne depuis `quiet`, le regard s'arrête, et reprend au suivant.
    private var stirred = Date()
    private var drowsy = false
    private var deaf: (() -> Void)?

    private static let every = Duration.milliseconds(125)
    private static let pause: TimeInterval = 30
    static var quiet: TimeInterval = 300

    init(store: HostStore, center: NearCenter) { (self.store, self.center) = (store, center) }

    func aim(_ id: UUID?) {
        guard id != aimed else { return }
        aimed = id
        follow()
    }

    /// Cet ordinateur peut se regarder d'ici : sur son réseau, sans que personne ne le paie. Jamais par le relais.
    func able(_ id: UUID) -> Bool { affordable() && store.status[id].map { $0.online && !$0.away } == true }

    /// À chaque nouvelle des appareils proches, et quand l'accueil change.
    func follow() {
        let there = aimed.flatMap { center?.sessions[$0.uuidString] }
        let wanted = aimed.flatMap { id in there?.live == true || there != nil && once == id ? id : nil }.flatMap { front && !drowsy && able($0) ? $0 : nil }
        if let host, host != wanted { leave() }
        guard let wanted, host == nil, asking != wanted, rest[wanted].map({ $0 < Date() }) ?? true, let device = there?.id else { return }
        asking = wanted
        // Un accord gardé : là-bas, rien ne se demande ; l'œil s'y montre avant l'image.
        center?.ask(wanted.uuidString, to: device, .live, quiet: true)
        again(wanted)
    }

    /// Le jeton échangé : l'image peut venir, si rien n'a changé depuis la demande.
    func start(_ o: NearOpened) {
        guard let id = UUID(uuidString: o.computerID), id == aimed, front, able(id), engine == nil, let h = store.host(id), let password = h.account != nil ? "" : store.password(for: h) else {
            center?.end(o.computerID, o.id)
            return
        }
        // Sans relais : l'image ne sort pas du réseau de l'ordinateur.
        var p = SessionEngine.Params(host: h.address, consolePort: h.consolePort, username: h.username, password: password, consoleFingerprint: h.consoleFingerprint,
                                     mode: o.mode, audioChannels: 0, virtualDisplay: false,
                                     settings: .init(profile: nil, codec: .hevc, yuv444: false, mbps: 20, reliable: false))
        p.account = store.sessionAccount(for: h)
        p.near = o
        p.computerName = h.name
        p.offscreen = true
        // Sans fenêtre : les images se décodent, et l'accueil en prend une de temps en temps.
        let engine = SessionEngine(view: StreamView(frame: CGRect(x: 0, y: 0, width: 640, height: 360)))
        engine.onPhase = { [weak self, weak engine] phase in
            if case .ended = phase, let self, self.engine === engine { self.stop(pausing: true) }
        }
        do { try engine.start(p) } catch { return center?.end(o.computerID, o.id) ?? () }
        (self.engine, opened, asking, once, stirred) = (engine, o, nil, id, Date())
        host = id
        hear()
        clock = Task { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(for: Self.every)
                guard let self, !Task.isCancelled, self.engine === engine else { return }
                // Le réseau a changé, ou plus personne n'est là : on n'attend pas la prochaine nouvelle.
                if !self.able(id) { return self.leave() }
                if Date().timeIntervalSince(self.stirred) > Self.quiet { self.drowsy = true; return self.leave() }
                let image = await Task.detached(priority: .utility) { engine.snapshot(maxWidth: 1280) }.value
                guard !Task.isCancelled, self.engine === engine, let image else { continue }
                self.last = image
                self.show(image)
            }
        }
    }

    /// La session vient ici : le regard finit, et rend la dernière image, qui reste jusqu'à la sienne.
    func handOver(_ id: UUID) -> CGImage? {
        guard host == id else { return nil }
        let image = last
        stop(keeping: true)
        return image
    }

    /// Ce que l'on regardait n'est plus à l'écran, ou ne se regarde plus d'ici.
    private func leave() {
        stop()
        if !drowsy { mute() }
    }

    /// `pausing` : l'autre y a mis fin, ou l'image n'est pas venue ; on ne redemande pas aussitôt.
    private func stop(keeping: Bool = false, pausing: Bool = false) {
        guard let engine else { return }
        clock?.cancel()
        if let o = opened { center?.end(o.computerID, o.id) }
        if pausing, let host { rest[host] = Date().addingTimeInterval(Self.pause); again(host) }
        self.engine = nil
        (opened, host, clock, once, last) = (nil, nil, nil, nil, nil)
        engine.stop()
        if !keeping { show(nil) }
    }

    // MARK: Quelqu'un est là

    private func hear() {
        guard deaf == nil else { return }
        deaf = listen { [weak self] in
            guard let self else { return }
            self.stirred = Date()
            guard self.drowsy else { return }
            self.drowsy = false
            self.follow()
        }
    }
    private func mute() { deaf?(); deaf = nil }

    /// Plus tard, si la carte est toujours là.
    private func again(_ id: UUID) {
        DispatchQueue.main.asyncAfter(deadline: .now() + Self.pause + 1) { [weak self] in
            guard let self else { return }
            if self.asking == id, self.host == nil { self.asking = nil }
            self.follow()
        }
    }
}
