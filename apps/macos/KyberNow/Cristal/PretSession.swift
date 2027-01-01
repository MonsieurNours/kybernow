// Le prêt pendant une session, sur l'image, qui reste : chez l'hôte, la demande
// et le créneau, en haut à droite ; chez l'ami, le préavis, en grand puis rangé
// dans le coin. Aucun ne prend la manette ni le clavier (docs/link-ui.md, « Le prêt »).

import KyberKit
import SwiftUI

/// Quand chaque demande est arrivée sur cet appareil : le temps qui reste se
/// compte d'ici, l'horloge de l'ordinateur peut avancer ou retarder.
@MainActor
enum LendArrivals {
    private static var seen: [String: Date] = [:]
    static func date(_ r: LendRequest) -> Date {
        #if DEBUG
        if !Available.searching, let s = r.since { return s }
        #endif
        if let s = seen[r.id] { return s }
        seen = seen.filter { $0.value.timeIntervalSinceNow > -600 }
        seen[r.id] = .now
        return .now
    }
}

/// Les mots d'une demande ou d'un créneau : qui, quoi, le temps qui reste.
struct LendAskWords: View {
    let request: LendRequest
    var heading: CGFloat = 29
    @Environment(\.kn) private var kn
    @Environment(\.knSecond) private var second
    @Environment(\.knUnit) private var u

    var body: some View {
        let clock = LendClock(end: LendArrivals.date(request).addingTimeInterval(120), total: 120)
        TimelineView(.periodic(from: .now, by: second)) { t in
            VStack(alignment: .leading, spacing: 0) {
                HStack(spacing: 10 * u) {
                    KNDot(state: .waiting, text: 16 * u)
                    if request.slot { KNText(lend("sTimeSlot", ["a": request.name]), .body(16, weight: 600), maxLines: 1) } else {
                        let from = ShareText.app(request.app) ?? String(localized: "Un appareil")
                        KNText(request.viaRelay ? lend("awayFromHome", ["d": from]) : from, .body(), color: kn.muted, maxLines: 1)
                    }
                }
                .padding(.bottom, 8 * u)
                DialogTitle(request.slot ? lend("theComputerIsLentTo", ["t": LinkFormat.countdown(clock.left(t.date).rounded(.up))]) : lend("wantsToBorrowTheComputer", ["a": request.name]), size: heading)
                DialogWords(lend(request.slot ? "yourSessionWillCloseNot" : "ifYouAcceptYourSession"))
                LendBar(part: clock.part(t.date)).frame(height: 12 * u).padding(.top, 18 * u)
            }
        }
    }
}

/// Les deux gestes. `yes` nil : on a compris, le créneau suit son cours.
struct LendAskActions: View {
    let request: LendRequest
    var keys = false
    let answer: (Bool?) -> Void
    @Environment(\.knUnit) private var u

    var body: some View {
        DialogActions {
            KNButton(lend(request.slot ? "gotIt" : "accept"), kind: .primary, size: .large) { answer(request.slot ? nil : true) }
                .keyboardShortcut(keys && request.slot ? .defaultAction : nil)
            KNButton(lend(request.slot ? "notThisTime" : "decline"), size: .large) { answer(false) }
        }
        .padding(.top, 22 * u)
    }
}

/// La carte de l'hôte, en session.
struct LendAskCard: View {
    let request: LendRequest
    /// La réponse est partie.
    var busy = false
    let answer: (Bool?) -> Void

    var body: some View {
        let r = RoundedRectangle(cornerRadius: 16, style: .circular)
        VStack(alignment: .leading, spacing: 0) {
            LendAskWords(request: request, heading: 25)
            LendAskActions(request: request, answer: answer).disabled(busy)
        }
        .padding(EdgeInsets(top: 24, leading: 26, bottom: 22, trailing: 26))
        .frame(width: 430, alignment: .leading)
        .background(KN.color(0x0C1118, 0.95), in: r)
        .overlay { r.strokeBorder(KN.color(0x2B3742), lineWidth: 1) }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(verbatim: LendText.wantsToBorrow(request.name)))
    }
}

/// Le préavis de l'ami : neuf secondes en grand, puis le compte dans le coin.
struct LendLeaving: View {
    let notice: LendNotice
    let host: String
    @Environment(\.knSecond) private var second
    @Environment(\.kn) private var kn
    @Environment(\.accessibilityReduceMotion) private var reduce

    /// La Station dit pourquoi ; repris par l'hôte, c'est la phrase des maquettes.
    private func title(_ left: String) -> String {
        notice.reason == .takenBack ? lend("isTakingTheComputerBack", ["h": host, "t": left]) : notice.text(name: host)
    }

    var body: some View {
        let clock = LendClock(end: notice.at, total: 120, warns: true)
        TimelineView(.periodic(from: .now, by: second)) { t in
            let left = clock.left(t.date).rounded(.up), big = left > 111, time = LinkFormat.countdown(left)
            VStack(alignment: .leading, spacing: 10) {
                if big {
                    VStack(alignment: .leading, spacing: 6) {
                        KNText(title(time), .custom(27, weight: 620, width: 112, leading: 1.2, tracking: -0.015))
                        KNText(lend("saveYourGame"), .custom(20, leading: 1.4), color: kn.textSecond, maxLines: 1)
                    }
                } else {
                    HStack(alignment: .firstTextBaseline, spacing: 14) {
                        KNText(lend("saveNow"), .custom(18, weight: 600, leading: 1.35), maxLines: 1)
                        KNText(time, .custom(20, leading: 1.35, mono: true), color: kn.warn, maxLines: 1)
                    }
                    .fixedSize()
                }
                LendBar(part: clock.part(t.date), warns: true).frame(height: 9)
            }
            .fixedSize(horizontal: !big, vertical: true)
            .padding(EdgeInsets(top: big ? 24 : 14, leading: big ? 32 : 22, bottom: big ? 26 : 16, trailing: big ? 32 : 22))
            .frame(width: big ? 660 : nil)
            .background(KN.color(0x0C1118, 0.94), in: RoundedRectangle(cornerRadius: big ? 18 : 14, style: .circular))
            .overlay { RoundedRectangle(cornerRadius: big ? 18 : 14, style: .circular).strokeBorder(kn.warn, lineWidth: 1.5) }
            .padding(.top, big ? 44 : 26).padding(.horizontal, 26)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: big ? .top : .topTrailing)
            .animation(reduce ? nil : .easeInOut(duration: 0.5), value: big)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(verbatim: title(LinkFormat.countdown(max(0, notice.at.timeIntervalSinceNow).rounded(.up))) + ". " + lend("saveYourGame")))
        .accessibilityAddTraits(.updatesFrequently)
    }
}

#if os(macOS)
/// La place de ces avis dans la fenêtre de la session.
struct SessionLend: View {
    @ObservedObject var session: SessionController
    @ObservedObject var model: LendHostModel
    /// La carte arrive pendant qu'on joue : ses boutons attendent une demi-seconde.
    @State private var gate = ListGate()
    @Environment(\.accessibilityReduceMotion) private var reduce
    @Environment(\.knPainted) private var painted

    var body: some View {
        let asked = session.lendShown
        ZStack(alignment: .topTrailing) {
            Color.clear
            if let asked {
                LendAskCard(request: asked, busy: session.lendAnswering) { yes in gate.run { session.answerLend(asked, yes) } }
                    .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { session.lendAskedRect = $0 }
                    .padding(.top, session.barVisible && session.barAnchor == nil ? 72 : 24).padding(.trailing, 24)
                    .transition(painted ? .identity : .opacity)
            }
            if session.isBorrower, session.phase == .streaming, let notice = session.lendNotice {
                LendLeaving(notice: notice, host: session.lendHost).allowsHitTesting(false).transition(painted ? .identity : .opacity)
            }
        }
        .animation(reduce ? nil : .easeOut(duration: 0.25), value: asked?.id)
        .onChange(of: asked?.id, initial: true) { _, id in gate.show([id ?? ""]) }
        .ignoresSafeArea()
    }
}
#endif
