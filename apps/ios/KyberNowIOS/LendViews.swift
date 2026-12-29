// Prêter l'ordinateur (KyberNow Share) sur iPhone et iPad (docs/pret.md ;
// textes : docs/link-ui.md, « Prêt de l'ordinateur »). L'hôte : le panneau de
// « Prêter l'ordinateur… » dans la barre de session (durée, compte Steam,
// « Créer un code », code, QR code, « Copier le lien », « Annuler le code »,
// les demandes). L'ami : l'ajout d'un ordinateur prêté (lien d'invitation, ou
// « Avec un compte d'ami » dans l'ajout), sa carte et sa scène sur l'accueil.
// Les appels et les règles sont dans Lend.swift, commun aux apps d'Apple.

import KyberKit
import SwiftUI
import UIKit

// MARK: - Hôte : le panneau

/// Le QR code du lien du code de prêt (`kybernow://join…`), net, sur fond blanc.
// MARK: - Ami : ajouter un ordinateur prêté

/// « Avec un compte d'ami » : l'ordinateur (celui du lien d'invitation, ou un
/// ordinateur du réseau), l'identifiant, le mot de passe et « Retenir le mot
/// de passe ». « Ajouter » vérifie le compte auprès de la Station.
struct FriendAccountForm: View {
    @EnvironmentObject private var app: AppModel
    @EnvironmentObject private var discovery: Discovery
    @Environment(\.addHostWide) private var wide
    /// Le lien d'invitation, s'il y en a un ; sinon un ordinateur du réseau à choisir.
    let invite: LendInvite?
    let added: (BorrowedComputer) -> Void
    @State private var login = ""
    @State private var password = ""
    @State private var remember = true
    @State private var picked: Candidate?
    @State private var working = false
    @State private var error: String?
    @State private var resolved: [String: Candidate] = [:]

    private var target: LendInvite? {
        if let invite { return invite.with(login: login.trimmed) }
        guard let picked else { return nil }
        return LendInvite(host: picked.address, port: picked.port, fingerprint: picked.expected, login: login.trimmed)
    }
    private var valid: Bool { target != nil && !login.trimmed.isEmpty && !password.isEmpty && !working }

    var body: some View {
        VStack(alignment: .leading, spacing: wide ? 18 : 14) {
            if invite == nil { network }
            AddHostField(label: LendText.username, text: $login, content: .username)
            AddHostField(label: LendText.password, text: $password, secure: true, content: .password, submit: .go) { add() }
            Toggle(isOn: $remember) { Text(LendText.rememberPassword).font(Theme.sans(15)).foregroundStyle(Theme.text2) }
                .tint(Theme.accent)
            if let error { AddHostNotice(kind: .warn, text: error) }
            Button { add() } label: {
                HStack(spacing: 10) {
                    if working { HomeSpinner(size: 16) }
                    Text(LendText.add)
                }
            }
            .buttonStyle(PrimaryButton(height: 54, fontSize: 17))
            .disabled(!valid)
            .opacity(valid ? 1 : 0.45)
        }
        .onAppear { if let invite { login = invite.login } }
        .task(id: discovery.found.map(\.id)) {
            guard invite == nil else { return }
            for f in discovery.found where resolved[f.id] == nil {
                if let c = await Discovery.resolve(f) { resolved[f.id] = c }
            }
        }
    }

    /// Les ordinateurs annoncés sur le réseau : on choisit celui de l'ami.
    private var network: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 10) {
                Theme.eyebrow(String(localized: "Recherche sur le réseau local"))
                AddHostWaitingDots()
            }
            ForEach(discovery.found.filter { resolved[$0.id] != nil }) { f in
                let c = resolved[f.id]!
                let on = picked == c
                Button { picked = c } label: {
                    HStack(spacing: 12) {
                        Icon(on ? "check" : "monitor", size: 20).foregroundStyle(on ? Theme.accent : Theme.muted)
                        Text(f.name).font(Theme.sans(16, .semibold)).foregroundStyle(Theme.text).lineLimit(1)
                        Spacer(minLength: 8)
                        Text(verbatim: c.address).font(Theme.mono(12)).foregroundStyle(Theme.faint).lineLimit(1)
                    }
                    .padding(.horizontal, 16).frame(minHeight: 54)
                    .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(on ? Theme.accentFill.opacity(0.22) : Theme.surface))
                    .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(on ? Theme.accent.opacity(0.6) : Theme.line2))
                    .contentShape(Rectangle())
                }
                .buttonStyle(AddHostPressStyle())
                .accessibilityAddTraits(on ? .isSelected : [])
            }
        }
    }

    private func add() {
        guard valid, let target else { return }
        working = true
        error = nil
        let password = password, remember = remember
        Task {
            defer { working = false }
            do {
                let computer = try await app.borrowed.add(invite: target, password: password, remember: remember)
                added(computer)
            } catch {
                self.error = BorrowFlow.text(error)
            }
        }
    }
}

/// « Avec un compte d'ami », dans l'ajout d'un ordinateur.
struct AddHostFriendPane: View {
    @EnvironmentObject private var app: AppModel

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            AddHostHeader(eyebrow: String(localized: "Ajouter un ordinateur"), title: LendText.withFriendAccount)
            FriendAccountForm(invite: nil) { computer in
                app.sheet = nil
                app.selected = computer.id
            }
        }
    }
}

/// Le lien d'invitation ouvert (`kybernow://borrow?…`) : « {hôte} vous prête
/// son ordinateur. » quand on sait qui (le prénom du lien, ou l'ordinateur
/// déjà ajouté), sinon « Avec un compte d'ami » ; l'identifiant rempli, le mot
/// de passe à taper, « Ajouter ».
struct InviteView: View {
    @EnvironmentObject private var app: AppModel
    @Environment(\.dismiss) private var dismiss
    let invite: LendInvite

    private var known: BorrowedComputer? { app.borrowed.existing(for: invite) }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                HStack(alignment: .top) {
                    Text(LendText.invitationTitle(invite.name ?? known?.hostName))
                        .font(Theme.display(34, 660)).tracking(-34 * 0.03)
                        .foregroundStyle(Theme.text)
                        .fixedSize(horizontal: false, vertical: true)
                        .accessibilityAddTraits(.isHeader)
                    Spacer(minLength: 12)
                    Button { dismiss() } label: {
                        Icon("x", size: 16).foregroundStyle(Theme.muted).frame(width: 44, height: 44)
                    }
                    .accessibilityLabel(Text(StationText.cancel))
                }
                Text(verbatim: invite.host).font(Theme.mono(13)).foregroundStyle(Theme.faint)
                FriendAccountForm(invite: invite) { computer in
                    dismiss()
                    app.selected = computer.id
                }
            }
            .padding(24)
            .frame(maxWidth: 560, alignment: .leading)
            .frame(maxWidth: .infinity)
        }
        .scrollDismissesKeyboard(.interactively)
        .background(Theme.background)
        .environment(\.addHostWide, DeviceDisplay.isPad)
    }
}

/// Le mot de passe d'un ordinateur prêté, quand il n'est pas retenu (ou
/// refusé) : demandé à « Emprunter ».
struct BorrowPasswordView: View {
    @EnvironmentObject private var app: AppModel
    @Environment(\.dismiss) private var dismiss
    let computer: BorrowedComputer
    @State private var password = ""
    @State private var remember: Bool

    init(computer: BorrowedComputer) {
        self.computer = computer
        _remember = State(initialValue: computer.rememberPassword)
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                HStack(alignment: .top) {
                    Text(computer.title)
                        .font(Theme.display(30, 660)).foregroundStyle(Theme.text)
                        .fixedSize(horizontal: false, vertical: true)
                    Spacer(minLength: 12)
                    Button { dismiss() } label: {
                        Icon("x", size: 16).foregroundStyle(Theme.muted).frame(width: 44, height: 44)
                    }
                    .accessibilityLabel(Text(StationText.cancel))
                }
                Text(verbatim: computer.login).font(Theme.mono(13)).foregroundStyle(Theme.faint)
                Text(LendText.enterPassword).font(Theme.sans(15)).foregroundStyle(Theme.text2)
                    .fixedSize(horizontal: false, vertical: true)
                AddHostField(label: LendText.password, text: $password, secure: true, content: .password, submit: .go) { borrow() }
                Toggle(isOn: $remember) { Text(LendText.rememberPassword).font(Theme.sans(15)).foregroundStyle(Theme.text2) }
                    .tint(Theme.accent)
                Button(LendText.borrow) { borrow() }
                    .buttonStyle(PrimaryButton(height: 54, fontSize: 17))
                    .disabled(password.isEmpty)
                    .opacity(password.isEmpty ? 0.45 : 1)
            }
            .padding(24)
            .frame(maxWidth: 560, alignment: .leading)
            .frame(maxWidth: .infinity)
        }
        .background(Theme.background)
    }

    private func borrow() {
        guard !password.isEmpty else { return }
        app.borrowed.updatePassword(password, remember: remember, for: computer)
        dismiss()
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { app.borrow(computer) }
    }
}

// MARK: - Ami : l'accueil

enum BorrowedLook {
    /// Le point de l'état : allumé quand on peut emprunter tout de suite, éteint hors ligne, à l'attente sinon.
    static func online(_ state: BorrowedState) -> Bool? {
        switch state {
        case .offline: return false
        case .checking: return nil
        default: return state.availability == .free || state.comesBack
        }
    }
}
