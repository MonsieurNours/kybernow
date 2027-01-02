// Les comptes KyberNow de l'Apple TV (docs/comptes.md ; maquette :
// `compte.tele.g1`) : la liste, et la page de chacun. L'Apple TV n'a pas de
// navigateur : le QR code ouvre la page du compte sur le téléphone.

import KyberKit
import SwiftUI

struct TVAccounts: View {
    @ObservedObject var app: AppModel
    @ObservedObject var accounts: AccountStore
    let layout: TVLayout
    let stage: StageDirector
    @FocusState private var focus: String?
    /// Quitté, un compte reprend le focus dans la liste.
    @State private var last: String?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private var managed: KyberAccount? { app.accountsManaging.flatMap(accounts.account) }

    var body: some View {
        Group {
            if let a = managed { page(a).id(a.key) } else { list }
        }
        .tvAsk(app.signingOut.map { a in
            TVQuestion(id: "signout", title: AccountText.signOutQuestion(a.displayName), action: AccountText.signOut, cancel: StationText.cancel) { yes in
                app.signingOut = nil
                guard yes else { return }
                accounts.signOut(a)
                leave(a)
            }
        })
    }

    /// Ouverte de l'accueil, la page y revient ; sinon, à la liste.
    private func leave(_ a: KyberAccount) {
        last = a.key
        app.accountsManaging = nil
        if app.accountsReturn == .home { app.screen = .home }
    }

    private func page(_ a: KyberAccount) -> some View {
        TVColumn(layout: layout, stage: stage, first: "quitter", back: { leave(a) }, card: (a.console, AccountText.manageScan), focus: $focus) {
            TVHeadline(Ecran.link("start.manageAccount.manageYourAccount"))
            TVLead(Ecran.link("start.manageAccount.scanThisQrCodeWith"), color: kn.textSecond)
            HStack(spacing: 12 * u) {
                KNIcon(.accounts, side: 37 * u, color: kn.textSecond)
                KNText(named(a), .body(28, weight: 620), maxLines: 1)
            }
            .padding(.top, 32 * u)
            .accessibilityElement(children: .combine)
            TVActions(actions: [.init(id: "quitter", title: Ecran.link("start.manageAccount.signOut")) { app.signingOut = a },
                                .init(id: "fermer", title: lend("close"), kind: .bare) { leave(a) }], focus: $focus, top: 45)
        }
    }

    private func named(_ a: KyberAccount) -> String {
        [a.displayName, a.email == a.displayName ? "" : a.email].filter { !$0.isEmpty }.joined(separator: " · ")
    }

    private var list: some View {
        TVColumn(layout: layout, stage: stage, small: true, first: last.map { "compte-\($0)" } ?? accounts.accounts.first.map { "compte-\($0.key)" } ?? "ajouter", back: { app.screen = app.accountsReturn }, focus: $focus) {
            TVHeadline(AccountText.section)
            TVLead(accounts.accounts.isEmpty ? AccountText.none : AccountText.sectionHelp, color: kn.textSecond)
            VStack(spacing: 14 * u) {
                ForEach(accounts.accounts) { a in
                    TVOption(id: "compte-\(a.key)", focus: $focus, icon: .accounts, title: a.displayName, text: (a.email == a.displayName || a.email.isEmpty ? "" : a.email + " · ") + a.relayLabel, height: 102) { app.accountsManaging = a.key }
                }
                // Sans compte, sur le dernier relais ; « Un autre relais » reste sur la page du code.
                TVOption(id: "ajouter", focus: $focus, icon: .plus, title: accounts.accounts.isEmpty ? accounts.signInTitle : AccountText.add, text: AccountText.signInHelpCode, height: 102) { app.showMainAccountCode(from: .accounts) }
                if !accounts.accounts.isEmpty {
                    TVOption(id: "synchro", focus: $focus, icon: .update, title: Accounts.syncSettingsTitle, text: rg(accounts.syncSettings ? "yes" : "no"), height: 102) { accounts.syncSettings.toggle() }
                }
            }
            .padding(.top, 34 * u).focusSection()
            // Le code de cet appareil, pour un relais privé.
            if let code = Accounts.deviceCode {
                VStack(alignment: .leading, spacing: 4 * u) {
                    KNText(AccountText.deviceCode(code), .body(26, weight: 600), maxLines: 1)
                    KNText(AccountText.deviceCodeHelp, .body(25), color: kn.muted)
                }
                .padding(.top, 26 * u)
                .accessibilityElement(children: .combine)
            }
        }
    }
}
