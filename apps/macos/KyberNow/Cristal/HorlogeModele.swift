// Ce que le panneau de l'icône montre, tiré de l'état de l'app. Le menu du clic
// droit et lui partent des mêmes règles : MenuContent, ComputerState.

import KyberKit
import SwiftUI

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.system("linkMenu." + key, values) }

extension ClockSign {
    @MainActor static func of(_ app: AppModel) -> ClockSign {
        let live = app.sessions.live
        return of(attention: !ClockDesk.asks(app).isEmpty, recording: live.contains { !$0.isVisitor && $0.recordingShown?.active == true },
                  lent: live.contains(where: \.isBorrower) || app.store.lends.values.contains(where: \.isLent),
                  session: !live.isEmpty, update: UpdateChannels.shared.available != nil, online: app.store.hosts.map { app.store.status[$0.id]?.online })
    }

    /// Le nom de l'état, dit au survol et au lecteur d'écran.
    var name: String {
        let key = switch self { case .attention: "attention"; case .recording: "recording"; case .lent: "lent"; case .session: "inSession"; case .update: "update"; case .stopped: "noneOnline"; case .idle: "idle" }
        return Ecran.system("iconState.\(key)")
    }

    /// Une image modèle : macOS la teinte selon la barre (brand/v3/produits/icones-systeme/mac/modeles).
    var image: NSImage? {
        guard let image = NSImage(named: "link-\(rawValue)Template") else { return nil }
        image.size = NSSize(width: 18, height: 18)
        image.isTemplate = true
        return image
    }
}

@MainActor
enum ClockDesk {
    /// La version à laquelle on a dit « Plus tard ».
    static var dismissed: String?

    static func facts(_ app: AppModel, page: ClockPage) -> ClockFacts {
        switch page {
        case .root: root(app)
        case let .session(id): app.sessions.session(for: id).map(controls) ?? root(app)
        case let .computer(id): app.store.host(id).map { computer($0, app) } ?? root(app)
        case .add: add
        case .more: more(app)
        }
    }

    /// Un créneau suit son cours tout seul : ce n'est pas une demande.
    static func asks(_ app: AppModel) -> [ClockAsk] {
        ClockAsk.all(live: app.sessions.live.filter { !$0.isVisitor }.map { s in (s.host.id, s.share.requests.map(\.name), s.lend.requests.filter { !$0.slot }.map(\.name)) },
                     lends: app.store.ordered.map { h in (h.id, app.store.lends[h.id]?.requests.filter { !$0.slot }.map(\.name) ?? []) })
    }

    private static func root(_ app: AppModel) -> ClockFacts {
        let store = app.store, hosts = store.ordered, live = app.sessions.active.flatMap { $0.isLive ? $0 : nil } ?? app.sessions.live.first
        var f = ClockFacts(title: t("yourComputers"))
        let online = hosts.map { store.status[$0.id]?.online }
        if let s = live {
            f.session = session(s)
            (f.title, f.text) = (f.session!.title, f.session!.metrics)
        } else if !online.isEmpty, online.allSatisfy({ $0 == false }) {
            (f.title, f.text) = (t("noComputerOnline"), t("checkYourNetworkOrWake"))
        } else { f.text = ClockWords.count(on: online.filter { $0 == true }.count, off: online.filter { $0 == false }.count) }
        let asks = asks(app)
        if let a = asks.first {
            f.title = asks.count == 1 ? Ecran.system("status.aRequestIsWaitingFor") : asks.count == 2 ? Ecran.system("status.twoRequestsAreWaitingFor") : ShareText.requestCount(asks.count)
            if live == nil { f.text = t("requestFrom", ["personne": a.person]) }
            f.card = ClockCard(title: Ecran.system(a.borrows ? "notification.wantsToBorrowTheComputer" : "notification.asksToJoin", ["personne": a.person]), text: store.host(a.host)?.name ?? "",
                               buttons: [ClockButton(title: t("show"), primary: live == nil, action: a.live ? .request(a.host, borrows: a.borrows) : .open)])
        } else if let v = UpdateChannels.shared.available, v != dismissed, live == nil {
            f.card = ClockCard(title: t("kybernowLinkIsReady", ["version": v]), text: t("itInstallsInOneClick"),
                               buttons: [ClockButton(title: Ecran.system("notification.update"), primary: true, action: .checkForUpdates), ClockButton(title: Ecran.system("notification.later"), action: .later)])
        }
        // Un seul bouton plein : le premier ordinateur prêt, quand rien d'autre n'attend.
        let calm = live == nil && f.card == nil && !store.lends.values.contains(where: \.isLent)
        let first = calm ? hosts.first { store.status[$0.id]?.online == true }?.id : nil
        f.computers = hosts.filter { $0.id != live?.host.id }.map { row($0, app, primary: $0.id == first) }
        if live == nil, f.card == nil { f.recents = recents(app) }
        var rows: [ClockRow] = []
        if let s = f.session, !s.visitor { rows.append(ClockRow(id: "cmd", icon: .clavier, title: t("sessionControls"), trailing: .suite, page: .session(s.id))) }
        rows.append(ClockRow(id: "open", icon: .home, title: t("openKybernowLink"), trailing: .biais, action: .open))
        rows.append(ClockRow(id: "add", icon: .plus, title: t("addOrJoin"), trailing: .suite, page: .add))
        rows.append(ClockRow(id: "more", icon: .accounts, title: t("accountSettingsQuit"), trailing: .suite, page: .more))
        f.groups = [rows]
        return f
    }

    private static func session(_ s: SessionController) -> ClockSession {
        let recording = s.recordingShown.flatMap { $0.active ? $0.clock() : nil }, picture = AppModel.shared.store.imagery.cgImage(s.host.id)
        if s.isBorrower {
            return ClockSession(id: s.host.id, title: LendText.lentBy(s.lendHost), metrics: BorrowClock.label(until: s.loan?.until, notice: s.lendNotice, host: s.lendHost) + " · " + MenuContent.metrics(s),
                                picture: picture, leave: t("giveTheComputerBack"), visitor: true)
        }
        if s.isGuest {
            return ClockSession(id: s.host.id, title: s.title, metrics: ShareText.role(s.shareRole) + " · " + MenuContent.metrics(s), picture: picture, recording: recording,
                                leave: s.isWatching ? Share.watchWord(.stop) : t("leaveTheShare"), visitor: true)
        }
        return ClockSession(id: s.host.id, title: t("inSessionOn", ["n": s.host.name]), metrics: MenuContent.metrics(s), picture: picture, recording: recording, leave: t("disconnect"))
    }

    private static func row(_ h: Host, _ app: AppModel, primary: Bool) -> ClockComputer {
        let store = app.store, s = ComputerState(h, store: store), full = app.sessions.isFull
        func made(_ dot: KNDot.State, _ state: String, off: Bool = false, _ b: ClockButton?) -> ClockComputer {
            ClockComputer(id: h.id, name: h.name, picture: store.imagery.thumbnail(h.id), tint: h.crystal, dot: dot, state: state, off: off, button: b)
        }
        // Une autre session ouverte : on y revient.
        if let other = app.sessions.session(for: h.id) { return made(.on, Ecran.system("iconState.inSession"), ClockButton(title: t("show"), action: .show(other.host.id))) }
        if let v = store.lends[h.id], v.isLent, let b = v.borrower {
            if let n = v.notice, v.state == .ending || n.reason == .takenBack {
                return made(.waiting, lend("takingBackIn2", ["t": LinkFormat.countdown(max(0, n.at.timeIntervalSinceNow))]), ClockButton(title: t("takeBack"), action: .takeBack(h.id, now: true)))
            }
            return made(.waiting, b.until.map { t("lentToUntil", ["personne": b.name, "heure": LinkFormat.clock($0)]) } ?? lend("lentTo", ["a": b.name]), ClockButton(title: t("takeBack"), action: .takeBack(h.id, now: false)))
        }
        if s.waking { return made(.waiting, store.wakeHelpers[h.id].map { t("requestSentBy", ["n": $0]) } ?? LinkText.waking, ClockButton(title: t("waking"), enabled: false, action: nil)) }
        if s.restarting || s.updating { return made(.waiting, s.updating ? StationText.updating : StationText.restarting, ClockButton(title: t("connect"), enabled: false, action: nil)) }
        if s.online == false {
            let seen = h.lastSession.map { t("lastSeen", ["quand": Moment.describe($0)]) } ?? LinkText.status(false)
            return made(.off, HomeScreen.demoLine(h.id) ?? seen, off: true, store.canWake(h) ? ClockButton(title: t("wake"), action: .wake(h.id)) : ClockButton(title: Ecran.link("home.retry"), action: .retry(h.id)))
        }
        return made(s.online == true ? .on : .waiting, LinkText.status(s.online, away: s.away),
                    ClockButton(title: t("connect"), primary: primary, enabled: !full, help: full ? LinkText.computersLimit : nil, action: .connect(h.id)))
    }

    /// Un titre de chaque ordinateur allumé à tour de rôle, quatre au plus.
    static func recents(_ app: AppModel) -> [ClockTitle] {
        let lists = app.store.ordered.filter { app.store.status[$0.id]?.online == true && app.store.lends[$0.id]?.isLent != true }.map { h -> [ClockTitle] in
            // Déjà ouverts d'ici, et qui peuvent l'être encore.
            guard let l = app.titles.list(h.id), l.canLaunch, l.resume != nil else { return [] }
            return l.titles.filter { $0.lastPlayed != nil && $0.lastPlayed != Ecran.link("titles.jamais") }.map { ClockTitle(id: h.id.uuidString + $0.id, title: $0, host: h.id, on: t("on", ["n": h.name])) }
        }
        return Array((0 ..< 4).flatMap { i in lists.compactMap { i < $0.count ? $0[i] : nil } }.prefix(4))
    }

    // MARK: Une page plus loin

    private static func controls(_ s: SessionController) -> ClockFacts {
        let id = s.host.id, hdr = s.hdrState
        var f = ClockFacts(title: t("sessionControls"))
        f.choice = ClockChoice(label: t("mouse"), titles: MouseChoice.allCases.map(\.label), selection: MouseChoice.allCases.firstIndex(of: s.host.settings.mouse), actions: MouseChoice.allCases.map { .mouse(id, $0) })
        var switches: [ClockRow] = []
        if s.canToggleFullScreen { switches.append(ClockRow(id: "full", icon: .ecran, title: t("fullScreen"), on: s.isFullScreen, action: .fullScreen(id))) }
        if hdr.shown { switches.append(ClockRow(id: "hdr", icon: .image, title: t("hdr"), on: hdr.on(s.host.settings.hdr), enabled: hdr.available, help: hdr.reason, action: .hdr(id))) }
        if AppModel.shared.sessions.count >= 2 { switches.append(ClockRow(id: "sound", icon: .sound, title: t("keepSound"), on: s.keepSound, action: .keepSound(id))) }
        var rows = [ClockRow(id: "stats", icon: .sessionStats, title: t("statistics"), action: .statistics(id)), ClockRow(id: "keys", icon: .clavier, title: t("shortcuts"), action: .shortcuts(id))]
        if let r = s.recordingShown {
            let enabled = r.allowed || r.active
            rows.append(ClockRow(id: "rec", icon: .rec, title: r.active ? t("stopRecording", ["heure": r.clock()]) : t("recordTheSession"), enabled: enabled, help: enabled ? nil : r.texts.disabled, red: r.active, action: .recording(id)))
        }
        f.groups = [switches, rows].filter { !$0.isEmpty }
        return f
    }

    private static func computer(_ h: Host, _ app: AppModel) -> ClockFacts {
        let store = app.store, s = ComputerState(h, store: store), all = Profile.allCases
        var f = ClockFacts(title: h.name)
        f.choice = ClockChoice(label: t("profile"), titles: all.map(\.label), selection: h.settings.profile.flatMap(all.firstIndex(of:)), actions: all.map { .profile(h.id, $0) })
        var rows = [ClockRow(id: "set", icon: .reglages, title: t("computerSettings"), trailing: .biais, action: .settings(h.id))]
        if s.online == true { rows.append(ClockRow(id: "admin", icon: .security, title: t("openAdmin"), trailing: .biais, action: .admin(h.id))) }
        // Ce que la Station permet à cet appareil, comme dans le menu (docs/droits.md).
        var station: [ClockRow] = []
        let info = store.stationInfo(h), may = store.mayRestart(h)
        if s.restarting { station.append(ClockRow(id: "restart", icon: .update, title: StationText.restarting, enabled: false)) } else if s.online == true, may || store.viaRelay(h), info != nil {
            station.append(ClockRow(id: "restart", icon: .update, title: t("restartTheStation"), enabled: may && !s.updating, help: may ? nil : StationText.viaRelay, action: .restart(h.id)))
        }
        if s.updating { station.append(ClockRow(id: "update", icon: .telecharger, title: StationText.updating, enabled: false)) } else if s.online == true, store.mayUpdate(h), let info, info.updateAvailable, info.installable, let v = info.updateVersion {
            station.append(ClockRow(id: "update", icon: .telecharger, title: t("updateTheStation", ["version": v]), enabled: !s.restarting, action: .update(h.id)))
        }
        f.groups = [rows, station].filter { !$0.isEmpty }
        return f
    }

    private static var add: ClockFacts {
        ClockFacts(title: t("addOrJoin"), groups: [[ClockRow(id: "add", icon: .plus, title: t("addAComputerOrA"), small: t("onThisNetworkByAccount"), action: .add),
                                                   ClockRow(id: "join", icon: .code, title: t("joinWithACode"), small: t("aShareOrAComputer"), action: .join)]])
    }

    private static func more(_ app: AppModel) -> ClockFacts {
        let accounts = app.accounts.accounts, several = accounts.count > 1
        var groups = accounts.map { a in
            [ClockRow(id: "manage" + a.key, icon: .navigateur, title: t("manageAccount"), small: several ? a.displayName : nil, trailing: .biais, action: .manageAccount(a.key)),
             ClockRow(id: "switch" + a.key, icon: .accounts, title: t("switchAccount"), action: .switchAccount(a.key)),
             ClockRow(id: "out" + a.key, icon: .sso, title: t("signOut"), action: .signOutAccount(a.key))]
        }
        if accounts.isEmpty { groups.append([ClockRow(id: "in", icon: .accounts, title: app.accounts.signInTitle, action: .signIn)]) }
        groups.append([ClockRow(id: "app", icon: .reglages, title: t("appSettings"), trailing: .biais, action: .appSettings), ClockRow(id: "check", icon: .update, title: t("checkForUpdates"), action: .checkForUpdates)])
        groups.append([ClockRow(id: "quit", icon: .power, title: t("quitKybernowLink"), small: app.sessions.live.isEmpty ? nil : t("sessionsInProgressWillEnd"), action: .quit)])
        let one = accounts.count == 1 ? accounts.first : nil
        return ClockFacts(title: one.map { t("account", ["personne": $0.displayName]) } ?? t("accountSettingsQuit"), groups: groups)
    }
}

extension ClockFacts {
    /// Ce que visent les boutons du premier niveau, dans l'ordre.
    var aims: [String] { [card?.title ?? ""] + computers.map { "\($0.id) \($0.button?.action.map { "\($0)" } ?? "")" } }
}

/// Le panneau, tenu à jour tant qu'il est ouvert.
struct ClockPanelHost: View {
    @ObservedObject var app: AppModel
    @ObservedObject var window: ClockWindow
    @ObservedObject private var updates = UpdateChannels.shared
    @Environment(\.accessibilityReduceMotion) private var reduce
    /// « Reprendre » devient « reprendre maintenant » au même endroit : un double clic ne doit pas couper l'ami.
    @State private var gate = ListGate()

    var body: some View {
        TimelineView(.periodic(from: .now, by: 1)) { _ in
            let facts = ClockDesk.facts(app, page: window.page), aims = facts.aims
            ClockPanel(facts: facts, page: window.page, act: { a in if window.page == .root { gate.run { window.act(a) } } else { window.act(a) } }, play: { r in window.play(r) }, go: { p in withAnimation(reduce ? nil : .easeOut(duration: 0.18)) { window.page = p } })
                .id(window.page)
                .onChange(of: aims, initial: true) { _, ids in if window.page == .root { gate.show(ids) } }
        }
        .knTheme(.spectre)
        .background { ClockGround() }
        .fixedSize()
        .onGeometryChange(for: CGSize.self) { $0.size } action: { window.fit($0) }
    }
}

struct ClockGround: View {
    @Environment(\.colorScheme) private var scheme
    var body: some View {
        let kn = KNPalette(dark: scheme == .dark, tint: .spectre), r = RoundedRectangle(cornerRadius: 14, style: .circular)
        r.fill(scheme == .dark ? kn.band : KN.color(0xFBFCFC)).overlay { r.strokeBorder(kn.lineStrong, lineWidth: 1) }
    }
}
