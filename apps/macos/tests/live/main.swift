// L'image en direct, par les vrais chemins de LiveLook : l'accueil vise un ordinateur, la Station dit qui y est, le jeton arrive.
import CoreGraphics
import Foundation

var failed = 0
func check(_ ok: Bool, _ what: String) { print(ok ? "ok      \(what)" : "ÉCHEC   \(what)"); if !ok { failed += 1 } }

@MainActor final class Bench {
    let store = HostStore(), center = NearCenter(), id = UUID(), live: LiveLook
    var paid = false, shown: [Bool] = [], stirs: (@MainActor () -> Void)?
    var key: String { id.uuidString }

    init(live granted: Bool = true) {
        LiveLook.quiet = 300
        store.all[id] = Host(id: id)
        store.status[id] = HostStatus()
        live = LiveLook(store: store, center: center)
        live.affordable = { [unowned self] in !paid }
        live.listen = { [unowned self] s in stirs = s; return { self.stirs = nil } }
        live.show = { [unowned self] in shown.append($0 != nil) }
        center.sessions[key] = NearSession(live: granted)
    }
    /// L'accueil la montre, et le jeton arrive.
    func looks() { live.aim(id); live.start(NearOpened(id: "l1", computerID: key)) }
    func wait(_ ms: Int = 300) async { try? await Task.sleep(for: .milliseconds(ms)) }
    var on: Bool { live.host == id }
}

@MainActor func all() async {
    var b = Bench()
    b.live.aim(b.id)
    check(b.center.asked == [true], "un accord gardé : l'image se demande, sans rien montrer")
    b.live.start(NearOpened(id: "l1", computerID: b.key))
    await b.wait()
    check(b.on && b.shown.contains(true), "l'image va au bloc")
    check(SessionEngine.last?.params?.relay == nil, "jamais de relais donné au moteur")
    b.live.aim(nil)
    check(!b.on && SessionEngine.last!.stopped && b.center.ended == ["l1"] && b.shown.last == false && b.stirs == nil, "la carte s'en va : tout s'arrête, et la Station le sait")

    b = Bench(live: false)
    b.live.aim(b.id)
    check(b.center.asked.isEmpty, "sans accord, rien ne se demande tout seul")

    for (what, change) in [("en données mobiles", { (b: Bench) in b.paid = true }), ("hors de chez soi", { b in b.store.status[b.id]?.away = true }),
                           ("état inconnu", { b in b.store.status[b.id] = nil }), ("app derrière une autre", { b in b.live.front = false })] {
        b = Bench()
        change(b)
        b.looks()
        check(b.center.asked.isEmpty && !b.on && b.center.ended == ["l1"], "\(what) : rien ne se demande, et un jeton arrivé quand même est rendu")
        b = Bench()
        b.looks()
        change(b)
        await b.wait()
        check(!b.on && SessionEngine.last!.stopped, "\(what), pendant qu'on regarde : l'image s'arrête d'elle-même")
    }

    b = Bench()
    b.looks()
    b.live.front = false
    b.live.front = true
    check(b.center.asked.count == 2, "l'app revient devant : l'image se redemande aussitôt")

    // Accepté une fois, sans accord gardé : l'image tient, et ne se redemande pas ensuite.
    b = Bench(live: false)
    b.looks()
    b.live.follow()
    check(b.on, "« Accepter une fois » tient tant que la carte est là")
    b.live.aim(nil)
    b.live.aim(b.id)
    check(b.center.asked.isEmpty, "finie, elle ne repose pas la question à la place de la personne")

    // Plus personne.
    b = Bench()
    LiveLook.quiet = 0.2
    b.looks()
    await b.wait(700)
    check(!b.on && SessionEngine.last!.stopped, "sans geste, l'image s'arrête")
    let before = b.center.asked.count
    b.live.follow()
    check(b.center.asked.count == before, "et ne revient pas seule")
    b.stirs?()
    check(b.center.asked.count == before + 1, "un geste la redemande")

    // La session vient ici.
    b = Bench()
    b.looks()
    await b.wait()
    let image = b.live.handOver(b.id)
    check(image != nil && !b.on && b.shown.last == true, "la session vient ici : la dernière image reste, et sert au bloc")
    check(b.live.handOver(b.id) == nil, "une fois")

    // L'autre y met fin.
    b = Bench()
    b.looks()
    SessionEngine.last?.onPhase?(.ended)
    b.live.follow()
    check(!b.on && b.center.asked.count == 1, "arrêtée là-bas : on ne redemande pas aussitôt")
}

Task { @MainActor in
    await all()
    print(failed == 0 ? "Tout est bon." : "\(failed) échec(s)")
    exit(failed == 0 ? 0 : 1)
}
dispatchMain()
