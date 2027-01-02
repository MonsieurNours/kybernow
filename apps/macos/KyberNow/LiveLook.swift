// L'image en direct de la session d'un autre appareil, dans le bloc de
// l'accueil (docs/envoyer.md) : seulement avec l'accord de cet appareil, le
// temps que la carte est à l'écran, sur le réseau de l'ordinateur. Commun au
// Mac, à l'iPhone et à l'iPad.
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
    /// Ni données mobiles, ni partage de connexion.
    var affordable: () -> Bool = { true }
    /// La dernière image reçue, pour le passage qui suivrait.
    private(set) var last: CGImage?

    private let store: HostStore
    private weak var center: NearCenter?
    private var aimed: UUID?
    private var engine: SessionEngine?
    private var opened: NearOpened?
    private var clock: Task<Void, Never>?
    /// La demande partie, et quand redemander après une fin ou un refus.
    private var asking: UUID?
    /// Accepté une fois, sans accord gardé : jusqu'à la fin de ce regard.
    private var once: UUID?
    private var rest: [UUID: Date] = [:]

    private static let every = Duration.milliseconds(125)
    private static let pause: TimeInterval = 30

    init(store: HostStore, center: NearCenter) { (self.store, self.center) = (store, center) }

    func aim(_ id: UUID?) {
        guard id != aimed else { return }
        aimed = id
        follow()
    }

    /// À chaque nouvelle des appareils proches, et quand l'accueil change.
    func follow() {
        let there = aimed.flatMap { center?.sessions[$0.uuidString] }
        let wanted = aimed.flatMap { id in there?.live == true || there != nil && once == id ? id : nil }.flatMap { id in affordable() && store.status[id]?.away != true ? id : nil }
        if let host, host != wanted { stop() }
        guard let wanted, host == nil, asking != wanted, rest[wanted].map({ $0 < Date() }) ?? true, let device = there?.id else { return }
        asking = wanted
        // Un accord gardé : là-bas, rien ne se demande ; l'œil s'y montre avant l'image.
        center?.ask(wanted.uuidString, to: device, .live, quiet: true)
        again(wanted)
    }

    /// Le jeton échangé : l'image peut venir.
    func start(_ o: NearOpened) {
        guard let id = UUID(uuidString: o.computerID), id == aimed, engine == nil, let h = store.host(id), let password = h.account != nil ? "" : store.password(for: h) else {
            center?.end(o.computerID, o.id)
            return
        }
        var p = SessionEngine.Params(host: h.address, consolePort: h.consolePort, username: h.username, password: password, consoleFingerprint: h.consoleFingerprint,
                                     mode: o.mode, audioChannels: 0, virtualDisplay: false,
                                     settings: .init(profile: nil, codec: .hevc, yuv444: false, mbps: 20, reliable: false))
        p.relay = h.sessionRelay
        p.account = store.sessionAccount(for: h)
        p.near = o
        p.computerName = h.name
        // Sans fenêtre : les images se décodent, et l'accueil en prend une de temps en temps.
        let engine = SessionEngine(view: StreamView(frame: CGRect(x: 0, y: 0, width: 640, height: 360)))
        engine.onPhase = { [weak self, weak engine] phase in
            if case .ended = phase, let self, self.engine === engine { self.stop() }
        }
        do { try engine.start(p) } catch { return center?.end(o.computerID, o.id) ?? () }
        (self.engine, opened, asking, once) = (engine, o, nil, id)
        host = id
        clock = Task { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(for: Self.every)
                guard let engine = self?.engine else { return }
                let image = await Task.detached(priority: .utility) { engine.snapshot(maxWidth: 1280) }.value
                guard let self, !Task.isCancelled, self.engine === engine, let image else { continue }
                self.last = image
                self.show(image)
            }
        }
    }

    /// `keeping` : la session vient ici, la dernière image reste jusqu'à la sienne.
    func stop(keeping: Bool = false) {
        guard let engine else { return }
        clock?.cancel()
        if let o = opened { center?.end(o.computerID, o.id) }
        if let host { rest[host] = Date().addingTimeInterval(Self.pause); again(host) }
        self.engine = nil
        (opened, host, clock, once) = (nil, nil, nil, nil)
        engine.stop()
        if !keeping { last = nil; show(nil) }
    }

    /// Plus tard, si la carte est toujours là.
    private func again(_ id: UUID) {
        DispatchQueue.main.asyncAfter(deadline: .now() + Self.pause + 1) { [weak self] in
            guard let self else { return }
            if self.asking == id, self.host == nil { self.asking = nil }
            self.follow()
        }
    }
}
