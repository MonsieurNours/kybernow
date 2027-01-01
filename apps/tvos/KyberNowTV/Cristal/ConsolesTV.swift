// Les consoles PlayStation à la télé (docs/link-ui.md, « Consoles
// PlayStation » ; maquettes : `console.tele`, `console.telerecevoir`) :
// associer, recevoir d'un autre appareil, envoyer à un appareil. Où l'on en est :
// ConsoleModele.swift, commun avec le Mac et l'iPhone. Sans navigateur, un
// compte arrive d'un autre appareil, ou son identifiant se saisit ici.

import KyberKit
import SwiftUI

struct TVConsolePages: View {
    @ObservedObject var model: ConsoleSheets
    let app: AppModel
    let layout: TVLayout
    let stage: StageDirector
    @FocusState private var focus: String?
    @State private var gate = ListGate()
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    /// Une page de l'association ou des comptes est ouverte à la place de l'accueil ; « Recevoir » est une fenêtre.
    static func shows(_ m: ConsoleSheets) -> Bool { m.pair != nil || (m.accounts != nil && m.accounts != .receive) }

    var body: some View {
        if model.pair == .code { TVConsoleCode(model: model, layout: layout, stage: stage) }
        else if model.pair == nil, model.accounts == .list { TVConsoleAccounts(model: model, store: model.store, layout: layout, stage: stage) }
        else {
            TVColumn(layout: layout, stage: stage, first: first, back: back, focus: $focus) { content }
                .id("\(model.pair.map { "\($0)" } ?? "")|\(model.accounts.map { "\($0)" } ?? "")")
                .onChange(of: list, initial: true) { _, ids in gate.show(ids) }
        }
    }

    private var list: [String] { model.pair == .which ? model.free.map(\.id.uuidString) : model.accounts == .send ? model.handoff.waiting.map(\.address) : [] }

    private var first: String {
        switch (model.pair, model.accounts) {
        case (.which?, _): model.free.first.map { "psn-\($0.id)" } ?? "ajouter"
        case (.sony?, _): "recevoir"
        case (.byHand?, _): model.manualValid ? "ok" : "identifiant"
        case (nil, .send?): model.handoff.waiting.first.map { "vers-\($0.address)" } ?? "fermer"
        case (nil, .sendCode?): "c1"
        default: "ok"
        }
    }

    private func back() {
        switch (model.pair, model.accounts) {
        case (.byHand?, _): model.go(.sony, back: true)
        case (.sony?, _) where !model.free.isEmpty: model.go(.which, back: true)
        case (.some, _): model.closePair()
        case (nil, .sendCode?): model.show(.send, back: true)
        case (nil, .send?), (nil, .sent?), (nil, .received?): model.show(.list, back: true)
        default: model.closeAccounts()
        }
    }

    @ViewBuilder private var content: some View {
        switch (model.pair, model.accounts) {
        case (.which?, _):
            TVHeadline(gm("common.whichAccount"))
            TVLead(gm("pairing.pair", ["n": model.name]), color: kn.textSecond)
            VStack(spacing: 14 * u) {
                ForEach(model.free) { a in
                    TVOption(id: "psn-\(a.id)", focus: $focus, icon: .accounts, title: model.store.name(a), text: PSText.consoleCount(model.store.consoles(of: a).count), height: 102) { gate.run { model.take(a) } }
                }
                TVOption(id: "ajouter", focus: $focus, icon: .plus, title: gm("pairing.addAnAccount"), text: gm("accounts.yourOtherDevices"), height: 102) { gate.run { model.go(.sony) } }
            }
            .padding(.top, 34 * u).focusSection()
        case (.sony?, _):
            TVHeadline(model.alone ? gm("pairing.addAnAccount") : gm("pairing.pair", ["n": model.name]))
            TVLead(gm("pairing.onlyOnceAfterThatYou"), color: kn.textSecond)
            VStack(spacing: 14 * u) {
                TVOption(id: "recevoir", focus: $focus, icon: .telecharger, title: gm("receive.receiveFromAnotherDevice"), text: gm("accounts.yourOtherDevices"), height: 102) { model.show(.receive) }
                TVOption(id: "main", focus: $focus, icon: .clavier, title: gm("pairing.enterTheIdByHand"), text: gm("pairing.accountId"), height: 102) { model.go(.byHand) }
            }
            .padding(.top, 34 * u).focusSection()
        case (.byHand?, _):
            TVHeadline(gm("pairing.enterTheIdByHand"))
            VStack(alignment: .leading, spacing: 14 * u) {
                TVEntry(label: gm("pairing.accountId"), text: $model.manualID, id: "identifiant", focus: $focus, mono: true)
                TVEntry(label: gm("pairing.name"), text: $model.manualName, id: "nom", focus: $focus, help: gm("pairing.toRecogniseItInThe"), submit: model.useManual)
            }
            .padding(.top, 34 * u)
            TVActions(actions: [.init(id: "ok", title: gm("common.continue"), kind: .primary, enabled: model.manualValid, run: model.useManual)], focus: $focus)
        case (.refused?, _):
            TVHeadline(gm("pairing.theConsoleRefusesThisAccount"))
            TVLead(gm("pairing.checkThatThisAccountIs"), color: kn.textSecond)
            TVActions(actions: [.init(id: "ok", title: gm("pairing.pickAnotherAccount"), kind: .primary, run: model.other), .init(id: "annuler", title: gm("common.cancel"), run: model.closePair)], focus: $focus)
        case (.paired?, _):
            TVHeadline(gm("pairing.isPaired", ["n": model.name]))
            TVLead(gm("pairing.canPlayOnItFrom", ["c": model.account.map(model.store.name) ?? ""]), color: kn.textSecond)
            TVActions(actions: [.init(id: "ok", title: gm("common.play"), kind: .primary, run: model.playNow), .init(id: "tard", title: gm("pairing.later"), run: model.closePair)], focus: $focus)
        case (nil, .send?):
            TVHeadline(gm("send.sendToADevice"))
            TVLead(model.handoff.waiting.isEmpty ? gm("send.noDeviceWaiting") + " " + gm("send.onTheTvOrThe") : gm("send.goTogetherEncryptedOverYour", ["x": model.load]), color: kn.textSecond)
            VStack(spacing: 14 * u) {
                ForEach(model.handoff.waiting.prefix(4), id: \.address) { w in
                    TVOption(id: "vers-\(w.address)", focus: $focus, icon: .devices, title: w.name, text: PSPlatform.label(w.platform), height: 102) { gate.run { model.handoff.choose(w); model.show(.sendCode) } }
                }
            }
            .padding(.top, model.handoff.waiting.isEmpty ? 0 : 34 * u).focusSection()
            TVActions(actions: [.init(id: "fermer", title: gm("common.close")) { model.show(.list, back: true) }], focus: $focus)
        case (nil, .sendCode?):
            TVHeadline(gm("send.sendToADevice"))
            TVLead(gm("send.enterTheCodeShownOn", ["a": model.handoff.chosen?.name ?? ""]), color: kn.textSecond)
            HStack(alignment: .top, spacing: 60 * u) {
                TVCodePad(code: $model.code, length: 6, bad: model.error != nil, busy: model.handoff.sending, size: 44, focus: $focus) { focus = "ok" }
                VStack(alignment: .leading, spacing: 24 * u) {
                    TVItem(title: gm("send.send"), id: "ok", focus: $focus, look: .primary, enabled: model.digits.count == 6 && !model.handoff.sending) { model.send() }
                    if let e = model.error { KNText(e, .body(26, weight: 550), color: kn.bad).frame(maxWidth: 340 * u, alignment: .leading) }
                }
                .focusSection()
            }
            .padding(.top, 34 * u)
        case (nil, .sent?):
            TVHeadline(gm("send.accountsAndConsolesSentTo", ["a": model.handoff.chosen?.name ?? ""]))
            TVLead(gm("send.nothingToRedoThereThe"), color: kn.textSecond)
            TVActions(actions: [.init(id: "ok", title: gm("common.close"), kind: .primary, run: model.closeAccounts)], focus: $focus)
        case (nil, .received?):
            TVHeadline(gm("receive.receiveFromAnotherDevice"))
            TVLead(model.handoff.received ?? "", color: kn.textSecond)
            TVActions(actions: [.init(id: "ok", title: gm("common.close"), kind: .primary, run: model.closeAccounts)], focus: $focus)
        default: EmptyView()
        }
    }
}

/// Les comptes PlayStation Network de cette Apple TV, les consoles à associer, envoyer et recevoir.
private struct TVConsoleAccounts: View {
    @ObservedObject var model: ConsoleSheets
    @ObservedObject var store: PlayStationStore
    let layout: TVLayout
    let stage: StageDirector
    @FocusState private var focus: String?
    @State private var gate = ListGate()
    /// Le compte choisi : le renommer, ou le retirer.
    @State private var chosen: PSNAccount?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private var near: [PlayStation.Found] { store.onNetwork.filter { f in store.console(hostID: f.hostID).map { !store.paired.contains($0.id) } ?? true } }

    var body: some View {
        TVColumn(layout: layout, stage: stage, small: true, first: store.accounts.first.map { "psn-\($0.id)" } ?? "recevoir", back: model.closeAccounts, focus: $focus) {
            TVHeadline(gm("common.accountsAndConsoles"))
            ScrollView(.vertical) {
                VStack(alignment: .leading, spacing: 14 * u) {
                    ForEach(store.accounts) { a in
                        TVOption(id: "psn-\(a.id)", focus: $focus, icon: .accounts, title: store.name(a), text: PSText.consoleCount(store.consoles(of: a).count), height: 102) { gate.run { chosen = a } }
                    }
                    ForEach(near.prefix(3), id: \.hostID) { f in
                        TVOption(id: "ps-\(f.hostID)", focus: $focus, icon: .pad, title: gm("pairing.pair", ["n": f.name]), text: f.model, height: 102) {
                            gate.run { model.start(store.console(hostID: f.hostID).map { PairTarget(console: $0, live: f) } ?? PairTarget(found: f)) }
                        }
                    }
                    TVOption(id: "recevoir", focus: $focus, icon: .telecharger, title: gm("receive.receiveFromAnotherDevice"), text: gm("accounts.yourOtherDevices"), height: 102) { model.show(.receive) }
                    if !store.accounts.isEmpty {
                        TVOption(id: "envoyer", focus: $focus, icon: .devices, title: gm("accounts.sendToADevice"), text: gm("accounts.yourOtherDevices"), height: 102) { model.show(.send) }
                    }
                    TVOption(id: "main", focus: $focus, icon: .clavier, title: gm("pairing.enterTheIdByHand"), text: gm("pairing.accountId"), height: 102) { model.start(.newAccount); model.go(.byHand) }
                }
                .padding(10 * u)
            }
            .scrollIndicators(.hidden)
            .frame(height: min(700, CGFloat(store.accounts.count + min(3, near.count) + (store.accounts.isEmpty ? 2 : 3)) * 116 + 20) * u)
            .padding(.horizontal, -10 * u).padding(.top, 24 * u).focusSection()
        }
        .onChange(of: store.accounts.map(\.id.uuidString) + near.map(\.hostID), initial: true) { _, ids in gate.show(ids) }
        .confirmationDialog(chosen.map(store.name) ?? "", isPresented: Binding(get: { chosen != nil }, set: { if !$0 { chosen = nil } }), titleVisibility: .visible, presenting: chosen) { a in
            Button(gm("accounts.rename")) { model.newName = store.name(a); model.renaming = a }
            Button(gm("accounts.remove"), role: .destructive) { model.removing = a }
            Button(gm("common.cancel"), role: .cancel) {}
        }
        .alert(gm("accounts.rename"), isPresented: Binding(get: { model.renaming != nil }, set: { if !$0 { model.renaming = nil } }), presenting: model.renaming) { a in
            TextField(gm("pairing.name"), text: $model.newName)
            Button(gm("common.continue")) { store.rename(a, to: model.newName) }
            Button(gm("common.cancel"), role: .cancel) {}
        }
        .tvAsk(model.removing.map { a in
            TVQuestion(id: "psn-\(a.id)", title: PSText.removeQuestion(store.name(a), consoles: store.consoles(of: a).count), message: PSText.removeHelp, action: gm("accounts.remove"), cancel: gm("common.cancel")) { yes in
                model.removing = nil
                if yes { store.removeAccount(a) }
            }
        })
    }
}

/// Les huit chiffres que la console affiche.
private struct TVConsoleCode: View {
    @ObservedObject var model: ConsoleSheets
    let layout: TVLayout
    let stage: StageDirector
    @FocusState private var focus: String?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        TVColumn(layout: layout, stage: stage, small: true, first: "c1", back: { model.free.count > 1 ? model.other() : model.closePair() }, focus: $focus) {
            TVHeadline(gm("pairing.enterTheCodeShownBy"))
            TVLead(gm("pairing.onTheConsole") + " : " + (0 ..< 4).map { gm("pairing.consoleSteps.\($0)") }.joined(separator: " › "), color: kn.textSecond)
            HStack(alignment: .top, spacing: 60 * u) {
                TVCodePad(code: $model.code, length: 8, bad: model.error != nil, busy: model.busy, size: 44, focus: $focus) { focus = "ok" }
                VStack(alignment: .leading, spacing: 0) {
                    KNText(gm("pairing.account", ["c": model.account.map(model.store.name) ?? ""]), .body(28, weight: 600), maxLines: 2)
                    KNText(model.error ?? gm("pairing.itChangesEvery5Minutes"), .body(26, weight: model.error == nil ? 400 : 550), color: model.error == nil ? kn.muted : kn.bad).padding(.top, 14 * u)
                    TVItem(title: gm(model.busy ? "pairing.pairing" : "pairing.pair2"), id: "ok", focus: $focus, look: .primary, enabled: model.digits.count == 8 && !model.busy) { model.associate() }.padding(.top, 34 * u)
                }
                .frame(width: 360 * u, alignment: .leading).focusSection()
            }
            .padding(.top, 34 * u)
        }
    }
}

/// Un code de chiffres, et son pavé à la télécommande. Un chiffre de trop est ignoré.
struct TVCodePad: View {
    @Binding var code: String
    let length: Int
    var bad = false
    var busy = false
    var size: CGFloat = 62
    let focus: FocusState<String?>.Binding
    /// Le dernier chiffre est là.
    let full: () -> Void
    @Environment(\.tvFocus) private var page
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private var digits: String { String(code.filter(\.isNumber).prefix(length)) }
    private var shown: String {
        let d = Array(digits) + Array(repeating: Character("·"), count: max(0, length - digits.count))
        return String(d.prefix(length / 2)) + " " + String(d.suffix(length / 2))
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 28 * u) {
            TVCodeTiles(code: shown, size: size, typed: (digits.count >= length / 2 ? digits.count + 1 : digits.count, bad))
            TVDigitKeys(focus: focus) { k in
                guard !busy else { return }
                if k == "<" { code = String(digits.dropLast()) } else if digits.count < length {
                    code = digits + k
                    // Le focus va au bouton : l'appui de trop sur le dernier chiffre n'envoie rien.
                    if digits.count == length { full(); page.settles() }
                }
            }
        }
        .focusSection()
    }
}

/// Les touches 1 à 9, 0, et effacer.
struct TVDigitKeys: View {
    let focus: FocusState<String?>.Binding
    let type: (String) -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        let keys = [["1", "2", "3"], ["4", "5", "6"], ["7", "8", "9"], ["", "0", "<"]]
        VStack(spacing: 12 * u) {
            ForEach(keys, id: \.self) { row in
                HStack(spacing: 12 * u) {
                    ForEach(row, id: \.self) { k in
                        if k.isEmpty { Color.clear.frame(width: 165.3 * u, height: 82 * u) } else { key(k) }
                    }
                }
            }
        }
        .accessibilityElement(children: .contain).accessibilityLabel(Text(verbatim: Ecran.link("start.join.sixDigitCode")))
    }

    private func key(_ k: String) -> some View {
        TVPress(id: "c\(k)", focus: focus, action: { type(k) }) { on in
            let r = RoundedRectangle(cornerRadius: 12 * u, style: .circular), ink = on ? KN.color(0x05070A) : kn.text
            Group {
                if k == "<" { KNIcon(.retour, side: KNIcon.side(for: 30) * u, color: ink) } else { KNText(k, .custom(34, weight: 600, leading: 1.08), color: ink, maxLines: 1) }
            }
            .frame(width: 165.3 * u, height: 82 * u)
            .background { if on { r.fill(KN.color(0xE3EDF0)) } else { r.strokeBorder(kn.lineStrong, lineWidth: 2 * u) } }
        }
        .accessibilityLabel(Text(verbatim: k == "<" ? Ecran.link("start.common.delete") : k))
    }
}

/// « Recevoir d'un autre appareil » : six chiffres en grand, valables cinq minutes.
struct TVReceiveSheet: View {
    @ObservedObject var model: ConsoleSheets
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        TVDialog(first: model.handoff.expired ? "nouveau" : "fermer", look: .wide, cancel: close) { focus in
            KNText(gm("receive.receiveFromAnotherDevice"), .title(52, leading: 1.06, tracking: -0.018), wrap: .balance).accessibilityAddTraits(.isHeader)
            if model.handoff.expired {
                KNText(gm("receive.codeExpired"), .body(29), color: kn.warn).padding(.top, 27 * u)
            } else {
                KNText(PSHandoffModel.spaced(model.handoff.code ?? "······"), .custom(168, weight: 500, leading: 1, tracking: -0.072, mono: true), maxLines: 1).padding(.top, 41 * u)
                    .accessibilityLabel(Text(verbatim: (model.handoff.code ?? "").map(String.init).joined(separator: " ")))
                KNText(gm("receive.onYourComputerOrPhone"), .body(29), color: kn.textSecond).padding(.top, 41 * u)
                if let end = model.until {
                    TimelineView(.periodic(from: .now, by: 1)) { t in
                        KNText(gm("receive.validForAnother", ["t": "`\(LinkFormat.countdown(max(0, end.timeIntervalSince(t.date)).rounded(.up)))`"]), .body(29), color: kn.textSecond, maxLines: 1)
                    }
                    .padding(.top, 12 * u)
                }
            }
            HStack(spacing: 18 * u) {
                if model.handoff.expired { TVItem(title: gm("receive.newCode"), id: "nouveau", focus: focus, look: .primary) { model.handoff.startReceiving(store: model.store) } }
                TVItem(title: gm("common.close"), id: "fermer", focus: focus, action: close)
            }
            .padding(.top, 26 * u).focusSection()
        }
    }
    /// Refermée pendant une association, on y revient.
    private func close() { model.closeAccounts() }
}
