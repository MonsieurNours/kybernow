// Les règles de l'écran en plus, sans interface (docs/ecran-en-plus.md) :
// quelle fenêtre se montre, quand les commandes partent, et ce qui fait que plus
// personne ne regarde l'écran. Mac, iPhone et iPad ; essayées par
// apps/macos/tests/near-regles, sans fenêtre ni Station.

import Combine
import Foundation

/// La fenêtre de l'accueil : se proposer, répondre, puis attendre l'écran. Une seule à la fois.
enum NearPage: Equatable {
    case offer
    /// Le numéro de la demande.
    case asked(String)
    /// L'ordinateur qui prépare l'écran.
    case waits(String)

    /// `busy` : on tape, une question est posée, le test Auto tourne ; une demande attend, elle seule.
    static func now(session: Bool, busy: Bool = false, opening: String?, offering: Bool, request: String?) -> NearPage? {
        // Pendant une session, la demande s'y montre en avis (SessionNear.swift).
        guard !session else { return nil }
        if let opening { return .waits(opening) }
        return offering ? .offer : busy ? nil : request.map { .asked($0) }
    }
}

/// Ce que montrait la fenêtre : elle le garde pendant qu'elle se referme. Tenu par l'accueil,
/// hors de la fenêtre, qui oublie tout en se refermant.
@MainActor
final class NearMemory<Request> {
    /// Un second appui sur « Ajouter » ou « Accepter » n'annule pas l'attente qui prend leur place.
    let gate: ListGate
    private(set) var page: NearPage?
    private(set) var request: Request?

    init(gate: ListGate? = nil) { self.gate = gate ?? ListGate() }

    func sees(_ page: NearPage?, _ request: Request?) {
        if let page { self.page = page }
        if let request { self.request = request }
        gate.show([String(describing: page)])
    }
}

enum NearRules {
    /// Rien ne part à l'ordinateur avant la première image, ni pendant que l'écran se retire.
    static func holds(display: Bool, shown: Bool, leaving: Bool) -> Bool { display && (!shown || leaving) }

    /// Qui a demandé : l'ordinateur, et l'appareil quand c'en est un.
    static func asker(computer: String, device: String?) -> String { device.map { "\(computer) (\($0))" } ?? computer }
}

/// Un écran que personne ne regarde n'en est plus un : l'app s'en va, l'appareil
/// se verrouille, la fenêtre est réduite ou cachée.
@MainActor
final class NearSight: NSObject {
    enum News {
        /// Plus personne devant : l'appareil ne se propose plus, et l'écran s'arrête.
        case gone
        case back
        /// Seul l'écran ne se voit plus.
        case unseen
        /// Le Mac s'endort : l'écran s'arrête, et celui qui se préparait ne s'ouvrira pas au réveil.
        case asleep
    }

    struct Signal {
        let center: NotificationCenter
        let name: Notification.Name
        let news: News
        /// Ce qui l'annonce compte : la fenêtre de l'écran, pas une autre.
        var concerns: (Any?) -> Bool = { _ in true }
    }

    private let signals: [Signal]
    private let away: (Bool) -> Void
    private let abandon: () -> Void
    private let end: () -> Void

    init(_ signals: [Signal], away: @escaping (Bool) -> Void, abandon: @escaping () -> Void = {}, end: @escaping () -> Void) {
        (self.signals, self.away, self.abandon, self.end) = (signals, away, abandon, end)
        super.init()
        for s in signals {
            #if os(macOS)
            // Sans cela, le verrouillage n'arriverait qu'au retour de l'app au premier plan.
            if let system = s.center as? DistributedNotificationCenter {
                system.addObserver(self, selector: #selector(heard), name: s.name, object: nil, suspensionBehavior: .deliverImmediately)
                continue
            }
            #endif
            s.center.addObserver(self, selector: #selector(heard), name: s.name, object: nil)
        }
    }

    /// Il écoute tant que ces abonnements vivent.
    func store(in kept: inout Set<AnyCancellable>) { AnyCancellable { _ = self }.store(in: &kept) }

    deinit { for s in signals { s.center.removeObserver(self) } }

    @objc private func heard(_ note: Notification) {
        for s in signals where s.name == note.name && s.concerns(note.object) {
            switch s.news {
            case .gone: away(true); end()
            case .back: away(false)
            case .unseen: end()
            case .asleep: abandon(); end()
            }
        }
    }
}

#if os(macOS)
import AppKit

extension NearSight {
    /// Ce Mac : verrouillé, endormi ou passé à un autre utilisateur ; ou la fenêtre de l'écran réduite, l'app cachée.
    /// Couverte par une autre fenêtre, elle reste un écran.
    static func mac(local: NotificationCenter = .default, workspace: NotificationCenter = NSWorkspace.shared.notificationCenter,
                    system: NotificationCenter = DistributedNotificationCenter.default(), isDisplay: @escaping (Any?) -> Bool) -> [Signal] {
        [Signal(center: system, name: .init("com.apple.screenIsLocked"), news: .gone),
         Signal(center: system, name: .init("com.apple.screenIsUnlocked"), news: .back),
         Signal(center: workspace, name: NSWorkspace.sessionDidResignActiveNotification, news: .gone),
         Signal(center: workspace, name: NSWorkspace.sessionDidBecomeActiveNotification, news: .back),
         Signal(center: workspace, name: NSWorkspace.willSleepNotification, news: .asleep),
         Signal(center: local, name: NSApplication.didHideNotification, news: .unseen),
         Signal(center: local, name: NSWindow.didMiniaturizeNotification, news: .unseen, concerns: isDisplay)]
    }
}
#endif

#if os(iOS)
import UIKit

extension NearSight {
    /// iPhone et iPad : l'app en arrière-plan. Verrouiller l'appareil l'y met aussi.
    static func touch(_ local: NotificationCenter = .default) -> [Signal] {
        [Signal(center: local, name: UIApplication.didEnterBackgroundNotification, news: .gone),
         Signal(center: local, name: UIApplication.willEnterForegroundNotification, news: .back)]
    }
}
#endif
