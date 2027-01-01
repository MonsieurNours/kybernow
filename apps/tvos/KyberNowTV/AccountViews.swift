// Comptes KyberNow sur l'Apple TV (docs/comptes.md, lot 3 ; textes :
// docs/link-ui.md, « Comptes KyberNow » ; maquette, rangée « Apps Link ») :
// l'écran du code (approuvé depuis le téléphone), « Un autre relais… », et
// les comptes de l'Apple TV (Réglages de l'app › Comptes). Le modèle est
// commun aux apps Apple (apps/macos/KyberNow/Accounts.swift) ; l'Apple TV
// n'a pas de navigateur : « Gérer le compte » montre le QR code de la page
// du compte, à ouvrir sur le téléphone.

import KyberKit
import SwiftUI

// MARK: - Les comptes (Réglages de l'app)

/// Réglages de l'app › « Comptes » : chaque compte (nom, e-mail, relais),
/// « Gérer le compte » (le QR code de la page du compte, à ouvrir sur le
/// téléphone : créer, changer le mot de passe, supprimer s'y font) et « Se
/// déconnecter », confirmé ; « Ajouter un compte » ouvre le code.
struct AccountsView: View {
    @EnvironmentObject private var app: AppModel
    @EnvironmentObject private var accounts: AccountStore
    @FocusState private var focus: Target?
    /// « Gérer le compte » : le QR code de sa page, à droite.
    @State private var managing: String?
    /// « Se déconnecter », à confirmer.
    @State private var signingOut: KyberAccount?

    enum Target: Hashable { case back, add, sync, manage(String), signOut(String) }

    var body: some View {
        ZStack(alignment: .topLeading) {
            AmbientBackground()
            Button { app.screen = app.accountsReturn } label: {
                HStack(spacing: 10) {
                    Icon("arrow-left", size: 26, bold: true)
                    Text("Retour").font(Theme.sans(22, .medium))
                }
                .padding(.leading, 18).padding(.trailing, 26)
                .frame(height: 60)
            }
            .buttonStyle(GlassButton(radius: 30))
            .focused($focus, equals: .back)
            .padding(.leading, 96).padding(.top, 56)

            VStack(alignment: .leading, spacing: 16) {
                Text(AccountText.section).font(Theme.display(64, 660)).tracking(-64 * 0.035)
                Text(AccountText.sectionHelp).font(Theme.sans(22)).foregroundStyle(Theme.muted)
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(.bottom, 14)
                if accounts.accounts.isEmpty {
                    Text(AccountText.none).font(Theme.sans(24, .semibold)).foregroundStyle(Theme.text)
                }
                ForEach(accounts.accounts) { a in
                    row(a)
                }
                // Réglages synchronisés : seulement avec un compte connecté.
                if !accounts.accounts.isEmpty { syncRow }
                // Sans compte, sur le dernier relais : « Se connecter à {relais} », comme
                // l'accueil (relais-prive-et-sso.md, 5) ; « Un autre relais… » reste sur l'écran du code.
                Button { app.showMainAccountCode(from: .accounts) } label: {
                    HStack(spacing: 14) {
                        Icon("plus", size: 26, bold: true)
                        Text(accounts.accounts.isEmpty ? accounts.signInTitle : AccountText.add).lineLimit(1).minimumScaleFactor(0.7)
                    }
                }
                .buttonStyle(PrimaryButton(height: 72, fontSize: 24))
                .focused($focus, equals: .add)
                .padding(.top, 10)
                Text(AccountText.signInHelpCode).font(Theme.sans(19)).foregroundStyle(Theme.muted)
                // Le code de cet appareil, pour un relais privé.
                if let code = Accounts.deviceCode {
                    VStack(alignment: .leading, spacing: 4) {
                        Text(verbatim: AccountText.deviceCode(code)).font(Theme.sans(22, .semibold)).foregroundStyle(Theme.text2)
                        Text(AccountText.deviceCodeHelp).font(Theme.sans(19)).foregroundStyle(Theme.muted)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    .accessibilityElement(children: .combine)
                    .padding(.top, 18)
                }
            }
            .focusSection()
            .frame(width: 1080, alignment: .leading)
            .padding(.leading, 96).padding(.top, 170)

            if let key = managing, let a = accounts.account(key) {
                manageCard(a)
                    .frame(width: 520)
                    .padding(.leading, 1920 - 96 - 520).padding(.top, 250)
                    .transition(.opacity)
            }
        }
        .frame(width: 1920, height: 1080, alignment: .topLeading)
        .ignoresSafeArea()
        .tvArrives($focus, accounts.accounts.isEmpty ? .add : .manage(accounts.accounts[0].key))
        .onExitCommand { app.screen = app.accountsReturn }
        .onAppear {
            // « Gérer le compte » du bouton du compte de l'accueil : son QR code, tout de suite.
            if let key = app.accountsManaging {
                app.accountsManaging = nil
                if accounts.account(key) != nil {
                    managing = key
                    focus = .manage(key)
                }
            }
        }
        .animation(Theme.join, value: managing)
        .tvAsk(signingOut.map { a in
            TVQuestion(id: "signout", title: AccountText.signOutQuestion(a.displayName), action: AccountText.signOut, cancel: StationText.cancel) { yes in
                signingOut = nil
                guard yes else { return }
                if managing == a.key { managing = nil }
                accounts.signOut(a)
            }
        })
    }

    private func row(_ a: KyberAccount) -> some View {
        HStack(spacing: 20) {
            VStack(alignment: .leading, spacing: 4) {
                Text(verbatim: a.displayName).font(Theme.sans(24, .semibold)).foregroundStyle(Theme.text)
                if !a.name.isEmpty, !a.email.isEmpty {
                    Text(verbatim: a.email).font(Theme.sans(19)).foregroundStyle(Theme.text2)
                }
                Text(verbatim: a.relayLabel).font(Theme.mono(17)).foregroundStyle(Theme.muted)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            Button(AccountText.manage) { managing = managing == a.key ? nil : a.key }
                .buttonStyle(ChoiceButton(selected: managing == a.key, height: 60, light: true))
                .focused($focus, equals: .manage(a.key))
            Button(AccountText.signOut) { signingOut = a }
                .buttonStyle(ChoiceButton(selected: false, height: 60, light: true))
                .focused($focus, equals: .signOut(a.key))
        }
        .padding(.horizontal, 24).padding(.vertical, 14)
        .background(RoundedRectangle(cornerRadius: 18, style: .continuous).fill(Color.white.opacity(0.04)))
        .focusSection()
    }

    /// « Synchroniser les réglages des ordinateurs » (allumé par défaut, gardé sur cette Apple TV).
    private var syncRow: some View {
        Button { accounts.syncSettings.toggle() } label: {
            HStack(spacing: 24) {
                VStack(alignment: .leading, spacing: 6) {
                    Text(verbatim: Accounts.syncSettingsTitle).font(Theme.sans(24, .semibold)).foregroundStyle(Theme.text)
                    Text(verbatim: Accounts.syncSettingsHelp).font(Theme.sans(19)).foregroundStyle(Theme.muted)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                Toggle2(on: accounts.syncSettings)
            }
            .padding(.horizontal, 24).padding(.vertical, 14)
            .frame(minHeight: 88)
        }
        .buttonStyle(GlassButton(radius: 18, scale: 1.03, fill: Color.white.opacity(0.04)))
        .focused($focus, equals: .sync)
        .accessibilityValue(accounts.syncSettings ? Text("Activé") : Text("Désactivé"))
    }

    /// « Gérer le compte » : la page du compte, par le QR code et son adresse.
    private func manageCard(_ a: KyberAccount) -> some View {
        VStack(spacing: 18) {
            Text(AccountText.manage).font(Theme.sans(24, .semibold)).foregroundStyle(Theme.text)
            ZStack {
                RoundedRectangle(cornerRadius: 24, style: .continuous).fill(Theme.text)
                if let qr = Share.qrImage(for: a.console) {
                    Image(decorative: qr, scale: 1)
                        .interpolation(.none)
                        .resizable()
                        .aspectRatio(1, contentMode: .fit)
                        .padding(18)
                }
            }
            .frame(width: 340, height: 340)
            Text(AccountText.manageScan)
                .font(Theme.sans(19)).foregroundStyle(Theme.text2)
                .multilineTextAlignment(.center).fixedSize(horizontal: false, vertical: true)
            Text(verbatim: a.console.replacingOccurrences(of: "https://", with: ""))
                .font(Theme.mono(19)).foregroundStyle(Theme.muted)
                .lineLimit(1).minimumScaleFactor(0.6)
        }
        .padding(36)
        .glass(30)
    }
}
