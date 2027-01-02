// Les avis et les fenêtres centrales d'une session : lequel paraît, où, et ce
// que font ses boutons. Un seul avis à la fois ; il se place sous la barre
// ouverte, ou en bas de l'image quand un panneau tient le haut.

import KyberKit
import SwiftUI

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.session(key, values) }

struct NoticeFacts {
    /// Le même avis redit reste en place ; un autre le remplace.
    let id: String
    var icon: KN.Icon?
    var warns = false
    var title: String?
    /// Avant la combinaison dessinée : « Retour ou ».
    var lead: String?
    var combo: String?
    let text: String
    var actions: [NoticeAction] = []
    /// Deux réponses à une question : à l'étroit, elles restent côte à côte.
    var paired = false
    var close: (() -> Void)?
}

#if os(macOS)
extension SessionController.Hint {
    /// Ce que VoiceOver lit.
    var spoken: String? {
        switch self {
        case .mouse: String(localized: "Souris des jeux.")
        case let .fallback(s), let .notice(s, _), let .gamepads(s), let .arrival(s): s
        case let .request(g): t("share.wantsToJoin2", ["n": g.name])
        case let .weak(from, to): t("weakNetwork.theNetworkIsSlowingDown") + ". " + t("weakNetwork.theBitrateWentFromTo", ["n": "\(from)", "m": "\(to)"])
        }
    }
}

extension SessionController {
    var engineless: Bool { !hasEngine }

    /// L'avis à montrer maintenant ; nil : l'image seule.
    var noticeShown: NoticeFacts? {
        // La carte du prêt passe devant : les autres avis attendent.
        guard phase == .streaming, shortcuts == nil, lendShown == nil else { return nil }
        if let copied, copied == t("share.linkCopied") { return NoticeFacts(id: "copied", icon: .ok, text: copied) }
        // Quelqu'un attend une réponse : avant la question de la fenêtre, elle-même avant les rappels.
        if case .request? = hint, let hint { return facts(hint) }
        // Une minute pour répondre : elle passe devant les avis.
        if var n = nearNotice {
            // Montrée après une autre, elle a sa demi-seconde à elle.
            n.actions = n.actions.map { a in NoticeAction(a.id, a.title, primary: a.primary) { [weak self] in self?.noticeGate.run(a.run) } }
            return n
        }
        if let ask = followNotice(.question) { return ask }
        if let hint { return facts(hint) }
        if let offer = followNotice(.offer) { return offer }
        if pyrowaveBanner {
            if autoNetworkBanner {
                return NoticeFacts(id: "auto", icon: .sessionStats, title: AutoText.otherNetwork, text: AutoText.otherNetworkText,
                                   actions: [NoticeAction("again", AutoText.again, primary: true) { [weak self] in self?.runAutoTest() }], close: { [weak self] in self?.closePyroWaveBanner() })
            }
            return NoticeFacts(id: "pyrowave", icon: .alerte, warns: true, title: pyrowaveBannerTitle, text: PyroWaveText.bannerBody,
                               actions: isVisitor ? [] : [NoticeAction("hevc", PyroWaveText.switchToHEVC, primary: true) { [weak self] in self?.switchToHEVC() }], close: { [weak self] in self?.closePyroWaveBanner() })
        }
        if screenOfferShown, let o = screenOffer {
            return NoticeFacts(id: "screen", icon: .displays, text: String(localized: "L'écran a changé : adapter l'image à \(LinkFormat.dims(o.width, o.height)) ?"),
                               actions: [NoticeAction("later", String(localized: "Plus tard")) { [weak self] in self?.dismissScreenOffer() }, NoticeAction("adapt", String(localized: "Adapter"), primary: true) { [weak self] in self?.adaptToScreen() }])
        }
        return nil
    }

    private func facts(_ hint: Hint) -> NoticeFacts {
        switch hint {
        case .mouse:
            return NoticeFacts(id: "mouse", icon: .commandes, text: [String(localized: "Souris des jeux."), "⌃⌥⌘M", String(localized: "pour reprendre le pointeur")].joined(separator: " "))
        case let .fallback(s): return NoticeFacts(id: s, icon: .alerte, warns: true, text: s)
        case let .notice(s, icon): return NoticeFacts(id: s, icon: icon, text: s)
        case let .gamepads(s): return NoticeFacts(id: s, icon: .pad, text: s)
        case let .arrival(s): return NoticeFacts(id: s, text: s)
        case let .request(g):
            return NoticeFacts(id: "ask." + g.id, icon: .sessionPartage, title: t("share.wantsToJoin", ["n": g.name]), text: ShareText.requestDetail(g),
                               actions: [NoticeAction("no", t("common.decline")) { [weak self] in self?.noticeGate.run { self?.answer(g, false) } }, NoticeAction("yes", t("common.accept"), primary: true) { [weak self] in self?.noticeGate.run { self?.answer(g, true) } }])
        case let .weak(from, to):
            var actions = [NoticeAction("why", t("weakNetwork.seeWhy")) { [weak self] in self?.dismissHint(); self?.openPanel(.state) }]
            if lighterMode != nil { actions.append(NoticeAction("lighten", t("weakNetwork.lightenThePicture"), primary: true) { [weak self] in self?.lighten() }) }
            return NoticeFacts(id: "weak", icon: .sessionStats, warns: true, title: t("weakNetwork.theNetworkIsSlowingDown"), text: t("weakNetwork.theBitrateWentFromTo", ["n": "\(from)", "m": "\(to)"]), actions: actions)
        }
    }

    private func answer(_ g: ShareGuest, _ yes: Bool) {
        dismissHint()
        Task { await share.answer(g, accept: yes) }
    }
}

/// La place des avis, montée tant qu'il y en a un (ou qu'il s'en va).
struct SessionNotices: View {
    @ObservedObject var session: SessionController
    /// Le dernier montré : il reste dessiné pendant qu'il se retire.
    @State private var last: NoticeFacts?
    @Environment(\.kn) private var kn

    var body: some View {
        let now = session.noticeShown, panel = session.panel != nil
        GeometryReader { g in ZStack {
            if let n = now ?? last {
                KNSurface(shown: now != nil, space: SessionBoardSpace.name, radius: 8, chamfer: 12, gone: { last = nil }) {
                    SessionNotice(icon: n.icon, tint: n.warns ? kn.warn : nil, title: n.title, combo: n.combo, text: n.text, actions: n.actions, close: n.close, room: g.size.width)
                        .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { r in
                            session.hintRect = r
                            session.screenOfferRect = r
                            session.pyrowaveBannerRect = r
                            session.followRect = r
                        }
                }
                .id(n.id)
                // À la manette, la barre ouverte, la question se choisit d'abord.
                .environment(\.knDeckLayer, n.id == "follow.question" ? 2 : 0)
                .onAppear {
                    // Revenue après une autre : de nouveau une demi-seconde.
                    if n.id.hasPrefix("follow.") { session.followGate.show([]); session.followGate.show([n.id]) }
                    if n.id.hasPrefix("ask.") || n.id.hasPrefix("near.") { session.noticeGate.show([]); session.noticeGate.show([n.id]) }
                }
            }
        }
        .padding(.top, session.barVisible && session.barAnchor == nil ? 72 : 14)
        .padding(.bottom, 16)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: panel ? .bottom : .top) }
        .allowsHitTesting(!(now?.actions.isEmpty ?? true) || now?.close != nil)
        .onChange(of: now?.id, initial: true) { _, _ in if let now { last = now } }
        .ignoresSafeArea()
    }
}

/// L'image coupée, la session prise ailleurs.
struct SessionDialogs: View {
    @ObservedObject var session: SessionController

    private enum Moment: Equatable { case none, dropped, elsewhere }
    @State private var gate = ListGate()
    private var moment: Moment {
        if session.takenOver != nil { return .elsewhere }
        if case .reconnecting = session.phase { return .dropped }
        return .none
    }

    var body: some View {
        ZStack {
            if moment != .none {
                if let last = session.takenOver?.picture {
                    Image(decorative: last, scale: 1).resizable().aspectRatio(contentMode: .fit).frame(maxWidth: .infinity, maxHeight: .infinity).background(.black)
                }
                SessionCut()
                KNSurface(shown: true, space: SessionBoardSpace.name, radius: 10, chamfer: SessionDialog.chamfer) { dialog }.environment(\.knDeckLayer, 2).id(moment)
                    .onAppear {
                        // Elle arrive pendant qu'on joue : un appui déjà parti ne relance pas la session et ne reprend pas la main.
                        gate.show([])
                        gate.show(["\(moment)"])
                    }
            } else if let (from, idle) = session.idleHere {
                KNSurface(shown: true, space: SessionBoardSpace.name, radius: 10, chamfer: SessionDialog.chamfer) { IdleDialog(from: from, idle: idle, away: from !== session) }
                    .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { session.idleRect = $0 }
                    .id(idle.notice.id)
                    .onAppear { from.idleDisplayed(idle.notice.id) }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .ignoresSafeArea()
        .preference(key: StagePageKey.self, value: moment == .none ? 0 : StagePageKey.cut)
    }

    @ViewBuilder private var dialog: some View {
        if moment == .dropped {
            SessionDialog(title: t("connectionLost.theConnectionDropped"), text: session.near == nil ? t("connectionLost.yourComputerKeepsRunningThe") : NearText.lost(session.host.name), status: t("connectionLost.reconnecting"), actions: [
                NoticeAction("leave", session.near != nil ? Ecran.link("titles.useAsDisplay.stop") : session.isWatching ? Share.watchWord(.stop) : session.isGuest ? t("leave.leave") : t("common.disconnect")) { gate.run { session.end() } },
                NoticeAction("again", t("connectionLost.tryAgain"), primary: true) { gate.run { session.connectAgain() } },
            ].filter { $0.id != "again" || !session.isVisitor })
        } else {
            SessionDialog(title: t("openElsewhere.theSessionOnHasEnded", ["n": session.host.name]), text: session.takenOver?.known == false ? "" : session.takenOver?.reason ?? t("openElsewhere.anotherDeviceTookOverOr"), actions: [
                NoticeAction("home", session.isAlone ? t("openElsewhere.backToHome") : t("common.close")) { gate.run { session.dismissFailure() } },
                // Une panne, pas un autre appareil : on réessaie, il n'y a pas de main à reprendre.
                NoticeAction("back", t(session.takenOver?.reason == nil ? "openElsewhere.takeBackControl" : "connectionLost.tryAgain"), primary: true) { gate.run { session.connectAgain() } },
            ])
        }
    }
}
#endif
