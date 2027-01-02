// Les trois pages du premier lancement, à la télé (maquettes :
// `bienvenue.tele.b1` à `b3`) : ce que fait l'app, le compte par un code, puis
// l'ordinateur. Le modèle est commun (Welcome.swift). Retour revient d'une page.

import KyberKit
import SwiftUI

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.link("start.\(key)", values) }

struct TVWelcome: View {
    @ObservedObject var welcome: WelcomeStore
    let app: AppModel
    @ObservedObject var found: FoundComputers
    let layout: TVLayout
    let stage: StageDirector
    @FocusState private var focus: String?
    @State private var tv = TVFocus()
    @State private var owner = UUID()
    /// « La Station n'est pas encore installée ? » : l'adresse du site, en QR code.
    @State private var site = false
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private var page: WelcomeStore.Page { welcome.page }
    private var near: [FoundComputers.Item] { found.newcomers(app.store) }
    private var first: String {
        switch page {
        case .intro: "continuer"
        case .account: "sans"
        case .computer: near.first.map { "pc-\($0.id)" } ?? "joindre"
        }
    }

    private func back() {
        if let p = WelcomeStore.Page(rawValue: page.rawValue - 1) { welcome.page = p } else { welcome.finish() }
    }

    var body: some View {
        if site { download } else {
            ZStack(alignment: .topLeading) {
                Group {
                    switch page {
                    case .intro: intro
                    case .account: TVWelcomeAccount(welcome: welcome, accounts: app.accounts, demo: app.store.demo, focus: $focus).environment(\.knUnit, 1)
                    case .computer: computer
                    }
                }
                .id(page)
                KNLogo(size: 44).padding(.leading, 100 * u).padding(.top, 64 * u)
                TVItem(title: t(page == .computer ? "common.later" : "welcome.skip"), id: "passer", focus: $focus, look: .bar) { welcome.finish() }
                    .padding(.trailing, 86 * u).padding(.top, 46 * u)
                    .frame(width: 1920, alignment: .trailing).focusSection()
                HStack(spacing: 14 * u) {
                    ForEach(1 ... 3, id: \.self) { i in RoundedRectangle(cornerRadius: 3.5 * u).fill(i <= page.rawValue ? kn.text : kn.text.opacity(0.3)).frame(width: 80 * u, height: 7 * u) }
                }
                .padding(.top, 1025).frame(width: 1920)
                .accessibilityElement().accessibilityLabel(Text(verbatim: t("welcome.screenOf3", ["n": "\(page.rawValue)"])))
            }
            .frame(width: 1920, height: 1080, alignment: .topLeading)
            .environment(\.tvFocus, tv)
            .defaultFocus($focus, first)
            // Un ordinateur qui apparaît se range en tête sans prendre le focus : OK irait à lui.
            .tvKeepsFocus($focus, first, once: true)
            .onExitCommand(perform: back)
            .onChange(of: first, initial: true) { _, _ in
                place()
                tv.settles()
                #if DEBUG
                if TVVitrine.on { tv.shown = first }
                #endif
            }
            .onChange(of: page) { _, _ in place() }
            .onChange(of: layout) { _, _ in place() }
            .onDisappear { stage.pagePlace(nil, owner: owner) }
        }
    }

    private func place() { stage.pagePlace(page == .account ? layout.away : layout.block(.journey), owner: owner) }

    private func column<C: View>(@ViewBuilder _ content: () -> C) -> some View {
        VStack(alignment: .leading, spacing: 0, content: content)
            .tvFits(960 - 2 * 60 * (u - 1) / 0.28)
            .frame(width: 960 * u, height: 960, alignment: .leading)
            .padding(.leading, TVLayout.column(u)).padding(.top, 60)
    }

    private var intro: some View {
        column {
            ComputerName(t("welcomeScreen1.yourComputerOnAllYour"), size: 92, width: 960, leading: 1.04, tracking: -0.03, lines: 3)
            TVLead(t("welcomeScreen1.playWorkAndGetBack"))
            TVActions(actions: [.init(id: "continuer", title: t("common.continue"), kind: .primary) { welcome.next() }], focus: $focus)
        }
    }

    private var computer: some View {
        column {
            TVHeadline(t("welcomeScreen3.addYourComputer"))
            KNText(t("welcomeScreen3.kybernowStationGoesOnThe"), .body(31), color: kn.textSecond).frame(maxWidth: 930 * u, alignment: .leading).padding(.top, 22 * u)
            VStack(alignment: .leading, spacing: 0) {
                if near.isEmpty { TVWaiting(t("add.searchingThisNetwork")).padding(.bottom, 1 * u) }
                VStack(spacing: 14 * u) {
                    ForEach(near.prefix(2)) { n in
                        TVOption(id: "pc-\(n.id)", focus: $focus, icon: .ecran, title: n.name, text: t("welcomeScreen3.onThisNetwork")) { app.add(link: n.candidate) }
                    }
                    TVOption(id: "joindre", focus: $focus, icon: .code, title: t("welcomeScreen3.didAFriendGiveYou"), text: t("welcomeScreen3.enterItToOpenTheir")) { app.join() }
                    TVOption(id: "station", focus: $focus, icon: .telecharger, title: t("welcomeScreen3.stationNotInstalledYet"), text: t("welcomeScreen3.wwwKybernowAppEnDownload"), trailing: .biais) { site = true }
                }
            }
            .padding(.top, 34 * u).focusSection()
        }
    }

    /// Pas de navigateur ici : le site s'ouvre sur le téléphone.
    private var download: some View {
        TVColumn(layout: layout, stage: stage, first: "ok", back: { site = false }, card: (WelcomeCore.stationDownloadURL?.absoluteString ?? "https://www.kybernow.app", t("welcomeScreen3.wwwKybernowAppEnDownload")), focus: $focus) {
            TVHeadline(t("welcomeScreen3.stationNotInstalledYet"))
            TVLead(t("tvAccount.scanTheQrCodeWith") + " " + t("welcomeScreen3.kybernowStationGoesOnThe"), color: kn.textSecond)
            KNText(t("welcomeScreen3.wwwKybernowAppEnDownload"), .body(28, weight: 620), maxLines: 1).padding(.top, 34 * u)
            TVActions(actions: [.init(id: "ok", title: t("common.back"), kind: .primary) { site = false }], focus: $focus)
        }
    }
}

/// « Avec un compte, tout vous suit » : quatre raisons, et le code à droite.
private struct TVWelcomeAccount: View {
    let welcome: WelcomeStore
    @StateObject private var code: AccountCodeModel
    /// Une démonstration ne demande aucun code au relais.
    let demo: Bool
    let focus: FocusState<String?>.Binding
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private static let perks: [(KN.Icon, String, String)] = [(.route, "awayFromHome", "reachYourComputerFromAnywhere"), (.devices, "allYourDevices", "yourComputersShowUpOn"),
                                                             (.guests, "shareAndLend", "inviteAFriendToPlay"), (.reglages, "yourSettings", "profileFormatAndBitrateFollow")]

    init(welcome: WelcomeStore, accounts: AccountStore, demo: Bool, focus: FocusState<String?>.Binding) {
        (self.welcome, self.demo, self.focus) = (welcome, demo, focus)
        // Sur le dernier relais s'il est proposé (docs/relais-prive-et-sso.md, 5).
        _code = StateObject(wrappedValue: AccountCodeModel(accounts: accounts, relay: accounts.signInRelay))
    }

    private var shown: AccountTVCode? { if case let .showing(c) = code.state { c } else { nil } }
    private var refused: String? { switch code.state { case let .denied(why), let .failed(why): why; default: nil } }

    var body: some View {
        ZStack(alignment: .topLeading) {
            VStack(alignment: .leading, spacing: 0) {
                ComputerName(t("welcomeScreen2.withAnAccountEverythingFollows"), size: 62, width: 880, leading: 1.04, tracking: -0.03, lines: 2)
                VStack(alignment: .leading, spacing: 26 * u) { ForEach(0 ..< 4, id: \.self) { perk($0) } }.padding(.top, 34 * u)
                TVItem(title: t("account.continueWithoutAnAccount"), id: "sans", focus: focus) { welcome.next() }.padding(.top, 44 * u).focusSection()
            }
            .frame(width: 880 * u, height: 1080 - 120 * u, alignment: .leading).padding(.leading, 110 * u).padding(.top, 90 * u)
            card.padding(.leading, 1210 * u).padding(.top, 201.6 * u)
        }
        .frame(width: 1920, height: 1080, alignment: .topLeading)
        .task(id: code.attempt) {
            #if DEBUG
            if demo { code.demo(); return }
            #endif
            await code.run()
        }
    }

    private func perk(_ i: Int) -> some View {
        let (icon, title, text) = Self.perks[i]
        return HStack(alignment: .top, spacing: 28 * u) {
            KNIcon(icon, side: 47.5 * u, color: kn.accent).padding(.top, 1 * u)
            VStack(alignment: .leading, spacing: 5 * u) {
                KNText(t("welcomeScreen2.\(title)"), .body(32, weight: 620), maxLines: 1)
                KNText(t("welcomeScreen2.\(text)"), .custom(27, leading: 1.4)).frame(maxWidth: 780 * u, alignment: .leading)
            }
        }
        .accessibilityElement(children: .combine)
    }

    private var card: some View {
        let r = RoundedRectangle(cornerRadius: 28 * u, style: .circular)
        return VStack(spacing: 0) {
            KNText(code.accounts.signInTitle, .body(32, weight: 620), maxLines: 1)
            TVQRCard(link: shown?.urlComplete, side: 360, label: t("tvAccount.qrCodeToSignIn"), lifted: false).padding(.top, 28.5 * u)
            TVCodeTiles(code: (shown?.code ?? "···· ····").replacingOccurrences(of: "-", with: " "), size: 38, gap: 4.95, edge: KN.color(0xE3EDF0, 0.24)).padding(.top, 32 * u)
            if let refused {
                KNText(refused, .body(24), color: kn.warn, align: .center).frame(maxWidth: 480 * u).padding(.top, 16 * u)
                TVItem(title: t("tvAccount.newCode"), id: "nouveau", focus: focus, look: .boxed) { code.restart() }.padding(.top, 12 * u).focusSection()
            } else {
                KNText(shown?.urlLabel ?? code.relayLabel + "/tv", .body(26), color: KN.color(0xC2CED3), maxLines: 1).padding(.top, 21 * u)
            }
        }
        .padding(.top, 43 * u).padding(.bottom, 38 * u)
        .frame(width: 560 * u).frame(minHeight: 676.8 * u, alignment: .top)
        .background { r.fill(kn.band).overlay { r.strokeBorder(KN.color(0xE3EDF0, 0.16), lineWidth: 2 * u) } }
        .accessibilityElement(children: .contain)
    }
}
