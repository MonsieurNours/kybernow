// Une console PlayStation à l'accueil : sa stèle, son état, un bouton
// (docs/link-ui.md, « Consoles PlayStation »). Le dessin seul ; la vitrine et
// l'app le remplissent avec les mêmes faits.

import KyberKit
import SwiftUI

func gm(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.games(key, values) }

struct ConsoleFacts {
    var id: UUID
    var name: String
    var model: String
    var dot: KNDot.State = .on
    var state: String
    var text: String?
    var main: HomeAction
    var accounts: [KNChoice<UUID>.Option] = []
    var account: UUID?
    var choose: (UUID) -> Void = { _ in }
    /// nil : pas encore associée.
    var settings: (() -> Void)?
    var picture: (() -> Void)?
    var custom = false
    /// nil : pas de HDR ici (PS4, ou écran sans HDR).
    var hdr: Bool?
    var setHDR: (Bool) -> Void = { _ in }
}

struct ConsoleColumn: View {
    let facts: ConsoleFacts
    /// Ouvre ou ferme le choix du compte.
    let pick: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .firstTextBaseline, spacing: 10 * u) {
                KNDot(state: facts.dot, text: 16 * u).alignmentGuide(.firstTextBaseline) { $0[.bottom] }
                KNText(facts.state, .body(16, weight: 600), maxLines: 1)
                KNText(facts.model, .body(), color: kn.muted, maxLines: 1).padding(.leading, 4 * u)
            }
            .accessibilityElement(children: .combine)
            ComputerName(facts.name, size: 58, width: 704).padding(.top, 10 * u).padding(.bottom, 12 * u)
            if let t = facts.text { KNText(t, .body(17), color: kn.muted).frame(maxWidth: 440 * u, alignment: .leading) }
            HStack(spacing: 10 * u) {
                HeroButton(action: facts.main)
                if facts.accounts.count > 1 {
                    KNButton(facts.accounts.first { $0.id == facts.account }?.title ?? "", icon: .accounts, trailing: .bas, size: .large) { pick() }
                        .fixedSize().knCommand("compte")
                        .accessibilityLabel(Text(verbatim: gm("common.accountForTheGame", ["c": facts.accounts.first { $0.id == facts.account }?.title ?? ""])))
                }
                if let settings = facts.settings { KNButton(gm("common.consoleSettings"), size: .large, action: settings).fixedSize() }
            }
            .padding(.top, 22 * u)
            if let picture = facts.picture {
                HStack(spacing: 8 * u) {
                    ConsoleChip(title: gm(facts.custom ? "common.pictureCustom" : "common.pictureAuto"), icon: .ecran, action: picture)
                    if let on = facts.hdr { ConsoleChip(title: gm("common.hdr"), icon: on ? .ok : .plus, on: on) { facts.setHDR(!on) } }
                }
                .padding(.top, 18 * u)
            }
        }
        .accessibilityElement(children: .contain)
    }
}

/// Une puce sous les boutons : une image réglée, un interrupteur.
private struct ConsoleChip: View {
    let title: String
    let icon: KN.Icon
    var on: Bool?
    let action: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        let ink = on == true ? kn.text : on == false ? kn.muted : kn.textSecond
        KNPressable(action: action, radius: 9 * u) { s in
            HStack(spacing: 9 * u) {
                KNIcon(icon, side: KNIcon.side(for: 15) * u, color: ink)
                KNText(title, .custom(15, weight: 550), color: ink, maxLines: 1)
            }
            .padding(.leading, 13 * u).padding(.trailing, 16 * u).frame(height: 44 * u)
            .background {
                let r = RoundedRectangle(cornerRadius: 9 * u, style: .circular)
                r.fill(s.hover ? kn.text.opacity(0.12) : kn.background.opacity(0.42))
                    .overlay { r.strokeBorder(on == true ? kn.accent : kn.lineStrong, lineWidth: on == true ? 1.5 : 1) }
            }
        }
        .fixedSize()
        .accessibilityAddTraits(on == nil ? [] : .isToggle)
        .accessibilityValue(Text(verbatim: on.map { rg($0 ? "yes" : "no") } ?? ""))
    }
}

/// Le compte de la partie.
struct ConsoleAccounts: View {
    let facts: ConsoleFacts
    let add: () -> Void
    let close: () -> Void
    @Environment(\.knUnit) private var u
    var body: some View {
        VStack(spacing: 0) {
            ForEach(facts.accounts, id: \.id) { a in KNMenuRow(a.title, icon: a.id == facts.account ? .ok : .accounts) { close(); facts.choose(a.id) }.accessibilityAddTraits(a.id == facts.account ? .isSelected : []) }
            KNMenuRow(gm("settings.pairWithAnotherAccount"), icon: .plus) { close(); add() }
        }
        .padding(6 * u).frame(width: 286 * u).knPanel()
        .accessibilityElement(children: .contain).accessibilityLabel(Text(verbatim: gm("common.whichAccount")))
    }
}

@MainActor
extension ConsoleFacts {
    init(_ c: PlayStationConsole, store: PlayStationStore, app: AppModel, hdrScreen: Bool) {
        let s = store.status(c), paired = store.paired.contains(c.id)
        func act(_ key: String, icon: KN.Icon? = nil, enabled: Bool = true, _ run: @escaping () -> Void = {}) -> HomeAction {
            HomeAction(id: key, title: gm("common." + key), icon: icon, kind: .primary, enabled: enabled, run: run)
        }
        let main: HomeAction, text: String?
        if !paired {
            main = act("pair") { store.pairing = PairTarget(console: c, live: store.live(c)) }
            text = gm("common.kybernowFoundItAtHome")
        } else {
            switch s {
            case .on:
                main = act("play") { store.play(c, app: app) }
                text = store.live(c)?.runningApp.map { gm("common.isOpenOnTheConsole", ["j": $0]) } ?? gm("common.theConsolesHomeScreenIs")
            case .standby:
                main = act("wakeAndPlay") { store.wakeAndPlay(c, app: app) }
                text = gm("common.itWakesUpWhenYou")
            case .away:
                main = act("play") { store.playAway(c, app: app) }
                text = store.awayStation(c).map { gm("common.connectsYouToItThrough", ["m": $0.name]) }
            case .offline:
                main = act("tryAgain", icon: .update) { Task { await store.searchOnce() } }
                text = gm("common.itIsOffOrNot")
            default:
                main = act("play", enabled: false)
                text = nil
            }
        }
        self.init(id: c.id, name: c.name, model: c.model, dot: s == .offline ? .off : s == .standby || s.online == nil ? .waiting : .on,
                  state: paired ? s.text : gm("common.onYourNetwork"), text: text, main: main)
        if let session = store.sessions[c.id] {
            self.main = HomeAction(id: "show", title: Ecran.link("home.showSession"), kind: .primary) { session.bringToFront() }
        } else if store.waking.contains(c.id) || store.reaching.contains(c.id) {
            // Hors de chez soi, la Station la joint d'abord ; la fenêtre s'ouvre ensuite.
            self.main.enabled = false
            self.text = gm(store.waking.contains(c.id) ? "common.wakingTheConsole" : "common.connectingToTheConsole") + "…"
        }
        guard paired else { return }
        if s != .offline {
            accounts = store.pairedAccounts(c).map { .init(id: $0.id, title: store.name($0)) }
            account = store.chosenAccount(c)?.id
            choose = { id in if let a = store.account(id) { store.choose(a, for: c) } }
        }
        settings = { app.openSettings(c) }
        picture = { app.openSettings(c, section: .picture) }
        custom = store.isCustom(c)
        hdr = c.hasHDR && hdrScreen ? c.hdr : nil
        setHDR = { store.setHDR($0, for: c) }
    }
}
