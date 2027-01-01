// « Vous êtes toujours là ? » : l'avis d'une session oubliée, deux minutes avant
// sa fin (docs/sessions-inactives.md ; maquettes : session, « absent »). Il ne
// prend ni le clavier ni la manette : la première vraie action le lève, et va
// aussi à l'ordinateur. Les textes viennent du cœur.

#if os(macOS)
import AppKit
#endif
import KyberKit
import SwiftUI

#if os(macOS)
struct IdleDialog: View {
    /// La session oubliée ; une autre que celle-ci si `away`.
    let from: SessionController
    let idle: IdleShown
    let away: Bool
    let gate: (() -> Void) -> Void

    var body: some View {
        let n = idle.notice, rec = from.recordingShown
        return SessionDialog(title: away ? n.away : n.title, text: n.text, extra: AnyView(IdleCount(ends: idle.ends, recording: rec?.active == true ? { rec?.clock(at: $0) ?? "" } : nil)), keys: false,
                      actions: from.idleActions(stay: n.stay, held: idle.ends == nil).map { a in NoticeAction(a.id, a.title, primary: a.primary) { gate(a.run) } })
    }
}
#endif

/// « 1:14 » et sa jauge ; pendant un enregistrement, sa durée.
struct IdleCount: View {
    let ends: Date?
    var recording: ((Date) -> String)?
    @Environment(\.kn) private var kn
    @Environment(\.knSecond) private var second
    @Environment(\.knUnit) private var u
    @Environment(\.sessionSizes) private var sizes

    var body: some View {
        TimelineView(.periodic(from: .now, by: second)) { t in
            if let ends {
                let left = max(0, ends.timeIntervalSince(t.date)), late = left <= IdleRules.late
                VStack(alignment: .leading, spacing: 13.5 * u) {
                    KNText(LinkFormat.countdown(left.rounded(.up)), .custom(51, leading: 1, tracking: -0.06, mono: true), color: late ? kn.warn : kn.text, maxLines: 1)
                    GeometryReader { g in ZStack(alignment: .leading) { SessionInk.medium; (late ? kn.warn : kn.beam).frame(width: g.size.width * min(1, left / IdleRules.warning)) } }.frame(height: sizes.tele ? 3 : 3 * u)
                }
                .padding(.top, 17.85 * u)
            } else if let recording {
                HStack(spacing: 14.25 * u) {
                    Circle().fill(kn.bad).frame(width: 12.5 * u, height: 12.5 * u).frame(width: 26.72 * u)
                    KNText(recording(t.date), .custom(28.5 * 0.84, leading: 1, tracking: -0.035, mono: true), color: .white, maxLines: 1)
                }
                .frame(height: 32.3 * u).padding(.top, 17.1 * u)
            }
        }
        // Lu une fois avec l'avis, jamais à chaque seconde.
        .accessibilityHidden(true)
    }
}

#if os(macOS)
extension SessionController {
    /// L'avis à montrer dans cette fenêtre : le sien, ou celui d'une session derrière.
    var idleHere: (SessionController, IdleShown)? {
        guard phase == .streaming else { return nil }
        if let idle { return (self, idle) }
        if let from = idleAway, let idle = from.idle { return (from, idle) }
        return nil
    }

    fileprivate func idleActions(stay title: String, held: Bool) -> [NoticeAction] {
        let stay = NoticeAction("stay", title, primary: true) { [weak self] in self?.stay() }
        if held {
            guard canToggleRecording else { return [stay] }
            return [NoticeAction("stop", Ecran.session("stillThere.stopRecording")) { [weak self] in self?.stay(); self?.toggleRecording() }, stay]
        }
        let leave = isBorrower ? LendText.giveBack : isWatching ? Share.watchWord(.stop) : Ecran.session(isGuest ? "leave.leave" : "common.disconnect")
        return [NoticeAction("leave", leave) { [weak self] in
            guard let self else { return }
            if isBorrower { giveBackNow() } else { end() }
        }, stay]
    }

    /// Ce que la Station dit à chaque signe de vie ; nil : quelqu'un est là.
    func idleChanged(_ notice: IdleNotice?) {
        guard isLive, phase != .ending, let notice else { return idleCleared() }
        let fresh = idle?.notice.id != notice.id
        idle = IdleShown(notice)
        let seen = phase == .streaming && !windowsHidden
        let other = NSApp.isActive ? AppModel.shared.sessions.all.first { $0 !== self && $0.phase == .streaming && $0.focusActive && !$0.windowsHidden } : nil
        let place = IdleRules.place(visible: notice.visible, seen: seen, other: other != nil)
        for s in AppModel.shared.sessions.all where s !== self && s.idleAway === self && (s !== other || place != .other) { s.idleAway = nil }
        if fresh {
            idleTold = nil
            Self.announce((place == .image ? notice.title : notice.away) + " " + notice.text)
        }
        updateCompositing()
        switch place {
        case .image: if idleTold == notice.id { confirmIdle(notice.id) }
        case .other:
            // Confirmé une fois à l'écran (`idleDisplayed`), puis à chaque signe de vie.
            if other?.idleAway === self, idleTold == notice.id { return confirmIdle(notice.id) }
            idleTold = nil
            other?.idleAway = self
            other?.updateCompositing()
        case .system:
            guard idleNotified != notice.id else { return confirmIdle(notice.id) }
            idleNotified = notice.id
            Task { [weak self] in
                guard let self else { return }
                if await !AppModel.shared.notifier.stillThere(host.id, title: notice.away, text: notice.text) {
                    NSApp.dockTile.badgeLabel = "1"
                    NSApp.requestUserAttention(.criticalRequest)
                }
                if idle?.notice.id == notice.id { confirmIdle(notice.id) }
            }
        case .nowhere: break
        }
    }

    /// L'avis est vraiment dessiné, ici ou au-dessus d'une autre session.
    func idleDisplayed(_ id: UInt64) {
        guard idle?.notice.id == id else { return }
        idleTold = id
        // Derrière sa fenêtre cachée, il n'est pas vu : le prochain signe de vie décidera.
        if !windowsHidden || AppModel.shared.sessions.all.contains(where: { $0.idleAway === self && !$0.windowsHidden }) { confirmIdle(id) }
    }

    /// « Rester », ou une action que l'ordinateur ne reçoit pas.
    func stay() {
        idleStay()
        idleCleared()
    }

    func idleCleared() {
        guard idle != nil else { return }
        idle = nil
        (idleTold, idleNotified) = (nil, nil)
        for s in AppModel.shared.sessions.all where s.idleAway === self { s.idleAway = nil; s.updateCompositing() }
        NSApp.dockTile.badgeLabel = nil
        AppModel.shared.notifier.forgetStillThere(host.id)
        updateCompositing()
    }
}
#endif
