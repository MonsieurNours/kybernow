// Accueil (maquette « 1 · Accueil : la scène de l'ordinateur », docs/link-ui.md) :
// l'ordinateur choisi occupe tout l'écran (sa dernière image en fond) avec son
// état, son nom, son système, l'écran que la session demandera, « Se
// connecter », les profils et l'accès à ses réglages ; rien de technique (les
// chiffres sont dans les Statistiques). En haut, la ligne des manettes et les
// réglages de l'app ; en bas, une rangée de cartes pour passer d'un
// ordinateur à l'autre (le focus d'une carte change la scène). Les consoles
// PlayStation sont dans la même rangée, avec leurs propres textes
// (docs/link-ui.md, « Consoles PlayStation »).

import KyberKit
import SwiftUI

struct HomeView: View {
    @EnvironmentObject private var app: AppModel
    @EnvironmentObject private var store: HostStore
    /// Les ordinateurs que des amis prêtent à cette Apple TV.
    @EnvironmentObject private var borrowed: BorrowedStore
    @EnvironmentObject private var pads: GamepadBridge
    @EnvironmentObject private var playstation: PlayStationStore
    /// Comptes KyberNow : les pastilles d'origine, le bouton du compte.
    @EnvironmentObject private var accounts: AccountStore
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    enum Focus: Hashable {
        case connect, watch, profile(Profile), hdr, settings, pads, host(UUID), borrowed(UUID), found(String), add, join, appSettings, takeBackNow, remove
        case console(UUID), consoleFound(String), account, consoleCustom
        /// Accueil sans ordinateur : « Se connecter à un compte KyberNow », puis les boutons de toujours.
        case signIn, emptyAdd, emptyJoin
        /// Le bandeau de la mise à jour de la Station, sous la rangée « Se connecter ».
        case stationUpdate, stationLater
        /// Compte KyberNow (WelcomeViews.swift) : le bouton du haut, la carte, le bandeau après un appairage.
        case accountTop, accountCard, pairedConnect, pairedLater
    }
    @FocusState private var focus: Focus?
    @State private var pulse = false
    /// « Retirer {nom} de cet appareil ? » pour un ordinateur prêté.
    @State private var removing: BorrowedComputer?
    /// Le refus de « Reprendre l'ordinateur », s'il y en a un.
    @State private var takeBackError: String?
    /// La puce « {pseudo} » ouverte : le choix du compte de la console.
    @State private var choosingAccount = false
    /// « Se déconnecter » du bouton du compte, à confirmer (comme dans « Comptes »).
    @State private var signingOut: KyberAccount?

    /// La console mise en avant.
    private var console: PlayStationConsole? {
        app.selected.flatMap(playstation.console) ?? (store.hosts.isEmpty && borrowed.computers.isEmpty ? playstation.consoles.first : nil)
    }
    /// L'ordinateur d'un ami mis en avant (prêter l'ordinateur).
    private var friend: BorrowedComputer? {
        guard console == nil else { return nil }
        return app.selected.flatMap(borrowed.computer) ?? (store.hosts.isEmpty ? borrowed.computers.first : nil)
    }
    private var host: Host? { friend != nil || console != nil ? nil : app.selected.flatMap(store.host) ?? store.ordered.first }
    /// Les cartes : quatre au plus, les ordinateurs d'abord, au moins une place
    /// pour ceux des amis et une pour les consoles quand il y en a.
    private var shownHosts: [Host] {
        let reserved = (borrowed.computers.isEmpty ? 0 : 1) + (playstation.consoles.isEmpty ? 0 : 1)
        return Array(store.ordered.prefix(4 - reserved))
    }
    private var shownBorrowed: [BorrowedComputer] {
        Array(borrowed.computers.prefix(4 - shownHosts.count - (playstation.consoles.isEmpty ? 0 : 1)))
    }
    private var shownConsoles: [PlayStationConsole] { Array(playstation.consoles.prefix(4 - shownHosts.count - shownBorrowed.count)) }
    /// Cartes de la rangée prises par ses ordinateurs et ses consoles.
    private var ownCards: Int { shownHosts.count + shownBorrowed.count + shownConsoles.count }
    /// En ligne, hors ligne, ou nil tant qu'il n'a pas répondu (« Recherche… »).
    private func online(_ h: Host) -> Bool? { store.status[h.id]?.online }

    var body: some View {
        ZStack(alignment: .topLeading) {
            // Le décor : l'image de l'ordinateur choisi.
            ZStack {
                if let host {
                    HostBackdrop(host: host, online: online(host) != false)
                        .id(host.id)
                        .transition(.opacity.combined(with: .blurReplace))
                } else if let console {
                    Signature(seed: console.name)
                        .id(console.id)
                        .transition(.opacity.combined(with: .blurReplace))
                } else if let friend {
                    Signature(seed: friend.title)
                        .id(friend.id)
                        .transition(.opacity.combined(with: .blurReplace))
                } else {
                    Signature(seed: "KyberNow")
                }
            }
            .animation(.timingCurve(0.2, 0.9, 0.1, 1, duration: 0.7), value: host?.id ?? console?.id ?? friend?.id)

            topBar
                .padding(.leading, 96).padding(.top, 56)
                .frame(width: 1920, alignment: .leading)
            hero
                // Toute la largeur : la rangée des boutons (profils, HDR, « Regarder »,
                // « Réglages ») la prend, les textes ont chacun la leur.
                .frame(width: 1920 - 192, alignment: .leading)
                .padding(.leading, 96).padding(.top, 176)
            shelf
                .frame(width: 1920 - 192)
                .padding(.leading, 96).padding(.top, 1080 - 56 - 216 - 20 - 30)
        }
        .frame(width: 1920, height: 1080, alignment: .topLeading)
        .defaultFocus($focus, store.hosts.isEmpty && borrowed.computers.isEmpty && playstation.consoles.isEmpty ? .signIn : .connect)
        .onChange(of: focus) { _, new in
            if case let .host(id)? = new, app.selected != id {
                app.selected = id
            }
            if case let .borrowed(id)? = new, app.selected != id {
                app.selected = id
            }
            if case let .console(id)? = new, app.selected != id {
                app.selected = id
            }
        }
        .confirmationDialog(PSText.whichAccount, isPresented: $choosingAccount, titleVisibility: .visible) {
            if let console {
                ForEach(playstation.pairedAccounts(console)) { a in
                    Button(playstation.name(a)) { playstation.choose(a, for: console) }
                }
            }
            Button(StationText.cancel, role: .cancel) {}
        }
        .confirmationDialog(AccountText.signOutQuestion(signingOut?.displayName ?? ""),
                            isPresented: Binding(get: { signingOut != nil }, set: { if !$0 { signingOut = nil } }), titleVisibility: .visible) {
            Button(AccountText.signOut, role: .destructive) {
                if let a = signingOut { accounts.signOut(a) }
                signingOut = nil
            }
            Button(StationText.cancel, role: .cancel) { signingOut = nil }
        }
        .confirmationDialog(removing.map { LendText.removeQuestion($0.hostName) } ?? "", isPresented: Binding(get: { removing != nil }, set: { if !$0 { removing = nil } }),
                            titleVisibility: .visible) {
            Button(StationText.removeConfirm, role: .destructive) {
                if let removing { app.removeBorrowed(removing) }
                removing = nil
            }
            Button(StationText.cancel, role: .cancel) { removing = nil }
        }
        // « {appareil} est connecté » après « Mettre à jour » du bandeau : la confirmation des réglages.
        .alert(homeConfirm?.title ?? "", isPresented: Binding(get: { homeConfirm != nil },
                                                              set: { if !$0, let c = homeConfirm { store.stationConfirm = nil; store.cancelStationFromBanner(c.hostID) } }),
               presenting: homeConfirm) { c in
            Button(c.confirmLabel, role: .destructive) {
                store.stationConfirm = nil
                if let host = store.host(c.hostID) { store.updateStationFromBanner(host, force: true) }
            }
            Button(StationText.cancel, role: .cancel) {
                store.stationConfirm = nil
                store.cancelStationFromBanner(c.hostID)
            }
        } message: { c in
            Text(c.message)
        }
        // « Hors de chez vous ? » (Welcome.swift) : sans navigateur, « Connecter un compte » ouvre le code.
        .alert(WelcomeText.awayTitle, isPresented: Binding(get: { app.welcome.away != nil }, set: { if !$0 { app.welcome.away = nil } }),
               presenting: app.welcome.away) { _ in
            Button(accounts.signInTitle) { app.showMainAccountCode(from: .home) }
            Button(WelcomeText.notNow, role: .cancel) {}
        } message: { host in
            Text(WelcomeText.awayText(host.name))
        }
        // Le bandeau après un appairage, quand la place sous les boutons est libre.
        .task(id: "\(app.welcome.pairedPending?.uuidString ?? "")|\(host.map { store.stationBanner($0) != nil } ?? false)") {
            if let host { app.welcome.revealPaired(host, stationBanner: store.stationBanner(host) != nil) }
        }
        .onAppear {
            app.welcome.showIfNeeded()
            if app.selected == nil { app.selected = store.ordered.first?.id }
            guard !reduceMotion else { return }
            withAnimation(.easeInOut(duration: 1.2).repeatForever(autoreverses: true)) { pulse = true }
        }
    }

    /// Le bandeau après un appairage (sans compte), à la place de la phrase du profil.
    private var pairedBanner: some View {
        HStack(spacing: 20) {
            Icon("globe-hemisphere-west", size: 30).foregroundStyle(Theme.accentLight).frame(width: 36)
            Text(WelcomeText.pairedText)
                .font(Theme.sans(21)).foregroundStyle(Theme.text2)
                .lineLimit(2).minimumScaleFactor(0.8)
                .frame(maxWidth: .infinity, alignment: .leading)
            Button { app.showMainAccountCode(from: .home) } label: {
                Text(accounts.signInTitle).padding(.horizontal, 8).lineLimit(1).minimumScaleFactor(0.7)
            }
            .buttonStyle(PrimaryButton(height: 60, fontSize: 22))
            .focused($focus, equals: .pairedConnect)
            Button { withAnimation(Theme.join) { app.welcome.dismissPairedBanner() } } label: {
                Text(WelcomeText.later).font(Theme.sans(22, .medium)).lineLimit(1)
                    .padding(.horizontal, 24).frame(height: 60)
            }
            .buttonStyle(GlassButton(radius: 16))
            .focused($focus, equals: .pairedLater)
        }
        .padding(.leading, 24).padding(.trailing, 14).padding(.vertical, 10)
        .frame(maxWidth: 1240, alignment: .leading)
        .background(RoundedRectangle(cornerRadius: 20, style: .continuous).fill(Theme.accentFill.opacity(0.12)))
        .glass(20)
        .overlay(RoundedRectangle(cornerRadius: 20, style: .continuous).strokeBorder(Theme.accent.opacity(0.5)))
        .focusSection()
    }

    /// La confirmation demandée par le bandeau de la mise à jour de la Station.
    private var homeConfirm: StationConfirm? { store.stationConfirm.flatMap { $0.home ? $0 : nil } }

    // MARK: Mise à jour des Stations

    /// Le bandeau (maquette « MajStationBandeau ») : la flèche, le texte,
    /// « Mettre à jour » (le principal) et « Plus tard » ; la suite d'une mise
    /// à jour lancée ici.
    private func stationBanner(_ host: Host, _ banner: StationBanner) -> some View {
        let failed: Bool = if case .failed = banner { true } else { false }
        return HStack(spacing: 20) {
            Group {
                switch banner {
                case .updating: ProgressView()
                case .done: Icon("check-circle", size: 30).foregroundStyle(Theme.ok)
                case .failed: Icon("warning", size: 30).foregroundStyle(Theme.warn)
                default: Icon("arrow-up", size: 30, bold: true).foregroundStyle(Theme.accent)
                }
            }
            .frame(width: 36)
            Text(banner.text)
                .font(Theme.sans(21))
                .foregroundStyle(failed ? Theme.warnText : Theme.text2)
                .lineLimit(2)
                .minimumScaleFactor(0.8)
                .frame(maxWidth: .infinity, alignment: .leading)
            if banner.canUpdate {
                Button { store.updateStationFromBanner(host) } label: {
                    Text(banner.updateLabel).padding(.horizontal, 8)
                }
                .buttonStyle(PrimaryButton(height: 60, fontSize: 22))
                .focused($focus, equals: .stationUpdate)
            }
            if banner.canLater {
                Button { store.stationLater(host, version: banner.version) } label: {
                    Text(StationOfferText.later).font(Theme.sans(22, .medium))
                        .padding(.horizontal, 24)
                        .frame(height: 60)
                }
                .buttonStyle(GlassButton(radius: 16))
                .focused($focus, equals: .stationLater)
            }
        }
        .padding(.leading, 24).padding(.trailing, 14).padding(.vertical, 10)
        .frame(maxWidth: 1240, alignment: .leading)
        .glass(20)
        .overlay(RoundedRectangle(cornerRadius: 20, style: .continuous).strokeBorder(failed ? Theme.warnLine : Theme.accent.opacity(0.35)))
        .focusSection()
    }

    // MARK: Haut : marque, manettes, réglages de l'app

    private var topBar: some View {
        HStack(spacing: 20) {
            Mark(size: 34)
            Wordmark(size: 28)
            Spacer(minLength: 0)
            padsLine
            // Sans compte : « Connecter un compte » (le code et son QR code) ;
            // avec un compte : son nom et son menu (docs/link-ui.md, « Bouton du compte »).
            if accounts.accounts.isEmpty {
                Button { app.showMainAccountCode(from: .home) } label: {
                    HStack(spacing: 12) {
                        Icon("user", size: 28).foregroundStyle(Theme.accent)
                        Text(accounts.signInTitle).font(Theme.sans(22, .medium)).lineLimit(1)
                    }
                    .padding(.leading, 20).padding(.trailing, 24)
                    .frame(height: 60)
                }
                .buttonStyle(GlassButton(radius: 30))
                .fixedSize()
                .focused($focus, equals: .accountTop)
            } else {
                accountMenu
            }
            Button { app.screen = .appSettings } label: {
                HStack(spacing: 12) {
                    Icon("sliders-horizontal", size: 28).foregroundStyle(Theme.accent)
                    Text("Réglages de l'app").font(Theme.sans(22, .medium))
                }
                .padding(.leading, 20).padding(.trailing, 24)
                .frame(height: 60)
            }
            .buttonStyle(GlassButton(radius: 30))
            .focused($focus, equals: .appSettings)
        }
        .frame(width: 1920 - 192, height: 60)
        // Monter depuis n'importe où atteint la barre.
        .focusSection()
    }

    /// Le bouton du compte : le nom du compte, et son menu (« Changer de
    /// compte » : déconnecté sans confirmation, puis le code sur le même
    /// relais ; « Gérer le compte » : le QR code de sa page, dans « Comptes » ;
    /// « Se déconnecter », confirmé) ; une rubrique par compte avec plusieurs comptes.
    private var accountMenu: some View {
        let names = AccountText.names(accounts.accounts)
        return Menu {
            if accounts.accounts.count == 1, let a = accounts.accounts.first {
                accountActions(a)
            } else {
                ForEach(accounts.accounts) { a in
                    Section(a.displayName) { accountActions(a) }
                }
            }
        } label: {
            HStack(spacing: 12) {
                Icon("user", size: 28).foregroundStyle(Theme.accent)
                Text(verbatim: AccountText.buttonName(accounts.accounts)).font(Theme.sans(22, .medium)).lineLimit(1)
            }
            .padding(.leading, 20).padding(.trailing, 24)
            .frame(height: 60)
        }
        .menuStyle(.button)
        .buttonStyle(GlassButton(radius: 30))
        .fixedSize()
        .focused($focus, equals: .accountTop)
        .accessibilityLabel(Text(AccountText.menuAccount(names)))
    }

    @ViewBuilder private func accountActions(_ a: KyberAccount) -> some View {
        Button(AccountText.switchAccount) {
            // Pas de confirmation : l'action dit déjà ce qu'elle fait ; puis le code sur le même relais.
            let relay = a.relay
            accounts.signOut(a)
            app.showAccountCode(relay: relay, from: .home)
        }
        Button(AccountText.manage) { app.showAccounts(from: .home, managing: a.key) }
        Button(AccountText.signOut, role: .destructive) { signingOut = a }
    }

    // MARK: L'ordinateur choisi

    @ViewBuilder private var hero: some View {
        if let console {
            consoleHero(console)
        } else if let friend {
            friendHero(friend)
        } else if let host {
            let state = online(host)
            let problem = store.status[host.id]?.problem
            // Prêté par cet appareil : « Prêté à Léa », « Reprendre l'ordinateur ».
            let lent = LentHome.view(of: host.id, in: store)
            VStack(alignment: .leading, spacing: 22) {
                HStack(spacing: 12) {
                    HStack(spacing: 12) {
                        statusDot(state)
                        Text(lent.map(LentHome.line) ?? LinkText.status(state, away: store.status[host.id]?.away == true)).font(Theme.sans(21))
                    }
                    .padding(.leading, 16).padding(.trailing, 18)
                    .frame(height: 44)
                    .glass(22)
                    // D'où vient l'ordinateur (« Compte », « Appairé »…), quand un compte KyberNow est connecté.
                    if let origin = accounts.origins[host.id] {
                        Text(verbatim: origin).font(Theme.sans(19, .medium)).foregroundStyle(Theme.text2)
                            .padding(.horizontal, 16)
                            .frame(height: 44)
                            .glass(22)
                    }
                }
                // Une ligne, interligne de 0,9 comme la maquette : un nom long rétrécit.
                Text(host.name)
                    .font(Theme.display(140, 680))
                    .tracking(-140 * 0.045)
                    .lineLimit(1)
                    .minimumScaleFactor(0.5)
                    .foregroundStyle(Theme.text)
                    .padding(.vertical, -16)
                    .frame(maxWidth: 1080, alignment: .leading)
                if let os = store.status[host.id]?.info?.os {
                    Text(os).font(Theme.sans(24)).foregroundStyle(Theme.muted)
                }
                if let problem {
                    HStack(spacing: 12) {
                        Icon("warning", size: 26).foregroundStyle(Theme.warn)
                        Text(LinkText.problem(problem)).font(Theme.sans(22)).foregroundStyle(Theme.warnText)
                            .frame(maxWidth: 1080, alignment: .leading)
                    }
                }
                HStack(spacing: 14) {
                    Icon("monitor", size: 28).foregroundStyle(Theme.accent)
                    Text(screenLine(host)).font(Theme.sans(24)).foregroundStyle(Theme.text2)
                }
                if let lent {
                    lentActions(host, view: lent)
                        .padding(.top, 26)
                } else {
                HStack(spacing: 24) {
                    Button { primaryAction(host, state: state) } label: {
                        HStack(spacing: 16) {
                            Text(primaryLabel(host, state: state))
                            Icon(state != false ? "arrow-right" : store.canWake(host) ? "power" : "arrows-clockwise", size: 28, bold: true)
                        }
                    }
                    .buttonStyle(PrimaryButton(height: 80, fontSize: 28))
                    .focused($focus, equals: .connect)
                    HStack(spacing: 6) {
                        ForEach(Profile.allCases) { p in
                            Button(p.label) { select(p, for: host) }
                                .buttonStyle(ChoiceButton(selected: host.settings.profile == p, height: 64))
                                .focused($focus, equals: .profile(p))
                        }
                    }
                    .padding(6)
                    .glass(16)
                    .focusSection()
                    hdrChip(host)
                    // Avec les deux droits du compte, « Regarder » est parmi les actions de l'ordinateur.
                    if state != false, store.canWatch(host), !store.watchOnly(host) {
                        Button { app.watch(host.id) } label: {
                            HStack(spacing: 12) {
                                Icon("eye", size: 26)
                                Text(verbatim: Share.watchWord(.action)).font(Theme.sans(22, .medium))
                            }
                            .padding(.leading, 20).padding(.trailing, 24)
                            .frame(height: 64)
                        }
                        .buttonStyle(GlassButton(radius: 18))
                        .focused($focus, equals: .watch)
                    }
                    Button { app.showSettings(host.id) } label: {
                        HStack(spacing: 12) {
                            Icon("sliders-horizontal", size: 26)
                            Text("Réglages").font(Theme.sans(22, .medium))
                        }
                        .padding(.leading, 20).padding(.trailing, 24)
                        .frame(height: 64)
                    }
                    .buttonStyle(GlassButton(radius: 18))
                    .focused($focus, equals: .settings)
                    .accessibilityLabel(LinkText.settingsTitle(host.name))
                }
                .fixedSize(horizontal: true, vertical: false)
                .padding(.top, 26)
                // La puce « HDR » focalisée : son aide, ou sa raison si elle est
                // inactive ; sans le focus, le bandeau de la Station passe d'abord
                // (docs/link-ui.md : la raison le remplaçait à jamais).
                let hdr = hdrState(host)
                if focus == .hdr, hdr.shown, let reason = hdr.reason {
                    HStack(spacing: 10) {
                        Icon("monitor", size: 22).foregroundStyle(Theme.faint)
                        Text(verbatim: "\(HDRText.label) · \(reason)")
                    }
                    .font(Theme.sans(22))
                    .foregroundStyle(Theme.muted)
                } else if let banner = store.stationBanner(host) {
                    // Sous la rangée « Se connecter » et profils, un bandeau au plus : la
                    // mise à jour de la Station, à la place de la phrase du profil
                    // (la rangée des cartes reste libre en dessous). Flèche bas depuis
                    // « Se connecter » : ses boutons.
                    stationBanner(host, banner)
                        .transition(.opacity)
                } else if app.welcome.showsPairedBanner(host, stationBanner: false) {
                    // Sinon, après un appairage sans compte (un seul bandeau à la fois).
                    pairedBanner
                        .transition(.opacity)
                } else {
                    Text(focus == .hdr ? HDRText.help : (store.status[host.id]?.online == false ? store.wakeNotes[host.id] : nil) ?? Profile.hint(host.settings.profile))
                        .font(Theme.sans(22))
                        .foregroundStyle(Theme.muted)
                }
                }
            }
        } else {
            VStack(alignment: .leading, spacing: 22) {
                HStack(spacing: 14) {
                    Circle().fill(Theme.accent).frame(width: 9, height: 9)
                    Theme.eyebrow(String(localized: "Bienvenue")).font(Theme.mono(18))
                }
                // Sans aucun ordinateur (ni appairé ni d'un compte) : « Retrouvez vos
                // ordinateurs » (docs/link-ui.md, « Comptes KyberNow »), le code d'abord.
                // Une ligne : la rangée des cartes reste libre en dessous.
                Text(AccountText.findTitle)
                    .font(Theme.display(76, 680))
                    .tracking(-76 * 0.045)
                    .lineLimit(1)
                    .minimumScaleFactor(0.7)
                    .foregroundStyle(Theme.text)
                    .frame(width: 1080, alignment: .leading)
                Text(AccountText.findText)
                    .font(Theme.sans(24)).foregroundStyle(Theme.text2)
                    .frame(width: 900, alignment: .leading)
                    .fixedSize(horizontal: false, vertical: true)
                VStack(alignment: .leading, spacing: 14) {
                    // Sans compte, sur le dernier relais : « Se connecter à {relais} », son code directement.
                    Button { app.showMainAccountCode(from: .home) } label: {
                        HStack(spacing: 16) {
                            Text(accounts.signInTitle).lineLimit(1).minimumScaleFactor(0.7)
                            Icon("arrow-right", size: 28, bold: true)
                        }
                    }
                    .buttonStyle(PrimaryButton(height: 80, fontSize: 28))
                    .focused($focus, equals: .signIn)
                    Text(AccountText.signInHelpCode).font(Theme.sans(21)).foregroundStyle(Theme.muted)
                }
                .padding(.top, 14)
                HStack(spacing: 16) {
                    Rectangle().fill(Theme.line2).frame(width: 60, height: 1.5)
                    Text(AccountText.withoutAccount).font(Theme.sans(21)).foregroundStyle(Theme.muted)
                    Rectangle().fill(Theme.line2).frame(width: 60, height: 1.5)
                }
                HStack(spacing: 20) {
                    Button { app.screen = .addHost } label: {
                        HStack(spacing: 12) {
                            Icon("plus", size: 26)
                            Text(LinkText.addTitle).font(Theme.sans(22, .medium))
                        }
                        .padding(.horizontal, 24)
                        .frame(height: 64)
                    }
                    .buttonStyle(GlassButton(radius: 18))
                    .focused($focus, equals: .emptyAdd)
                    Button { app.screen = .join(nil) } label: {
                        HStack(spacing: 12) {
                            Icon("share-network", size: 26)
                            Text(ShareText.join).font(Theme.sans(22, .medium))
                        }
                        .padding(.horizontal, 24)
                        .frame(height: 64)
                    }
                    .buttonStyle(GlassButton(radius: 18))
                    .focused($focus, equals: .emptyJoin)
                }
                .focusSection()
            }
            .focusSection()
        }
    }

    // MARK: Consoles PlayStation

    /// La console choisie : son état, son nom, son modèle, le jeu en cours, le
    /// bouton principal, la puce du compte, la puce « HDR », « Auto » ou
    /// « Personnalisé », et ses réglages.
    private func consoleHero(_ c: PlayStationConsole) -> some View {
        let status = playstation.status(c)
        let paired = playstation.paired.contains(c.id)
        return VStack(alignment: .leading, spacing: 22) {
            HStack(spacing: 12) {
                statusDot(status.online)
                Text(status.text).font(Theme.sans(21))
            }
            .padding(.leading, 16).padding(.trailing, 18)
            .frame(height: 44)
            .glass(22)
            Text(verbatim: c.name)
                .font(Theme.display(140, 680))
                .tracking(-140 * 0.045)
                .lineLimit(1)
                .minimumScaleFactor(0.5)
                .foregroundStyle(Theme.text)
                .padding(.vertical, -16)
                .frame(maxWidth: 1080, alignment: .leading)
            Text(verbatim: c.model).font(Theme.sans(24)).foregroundStyle(Theme.muted)
            if let game = playstation.live(c)?.runningApp {
                HStack(spacing: 14) {
                    Icon("game-controller", size: 28).foregroundStyle(Theme.accent)
                    Text(verbatim: game).font(Theme.sans(24)).foregroundStyle(Theme.text2)
                }
            }
            HStack(spacing: 24) {
                Button { consolePrimary(c, status: status, paired: paired) } label: {
                    HStack(spacing: 16) {
                        Text(consolePrimaryLabel(c, status: status, paired: paired))
                        Icon(!paired ? "link-simple" : status == .standby ? "power" : status == .offline ? "arrows-clockwise" : "game-controller", size: 28, bold: true)
                    }
                }
                .buttonStyle(PrimaryButton(height: 80, fontSize: 28))
                .focused($focus, equals: .connect)
                // Associée avec plusieurs comptes : la puce « {pseudo} » ouvre le choix du compte.
                if paired, playstation.pairedAccounts(c).count > 1, let chosen = playstation.chosenAccount(c) {
                    Button { choosingAccount = true } label: {
                        HStack(spacing: 12) {
                            Icon("user", size: 24, bold: true)
                            Text(verbatim: playstation.name(chosen)).font(Theme.sans(22, .medium)).lineLimit(1)
                        }
                        .padding(.horizontal, 20)
                        .frame(height: 64)
                    }
                    .buttonStyle(GlassButton(radius: 18))
                    .focused($focus, equals: .account)
                    .accessibilityLabel(playstation.name(chosen))
                }
                // La puce « HDR » : mêmes règles que pour un ordinateur (téléviseur HDR ; PS5).
                if paired, c.hasHDR, app.screenHDR {
                    Button { playstation.setHDR(!c.hdr, for: c) } label: { Text(verbatim: HDRText.label) }
                        .buttonStyle(ChoiceButton(selected: c.hdr, height: 64))
                        .focused($focus, equals: .hdr)
                        .padding(6)
                        .glass(16)
                        .accessibilityLabel(HDRText.accessibility(c.hdr))
                }
                // « Auto » ou « Personnalisé » à la place des profils : ouvre les réglages.
                Button { app.screen = .consoleSettings(c.id) } label: {
                    Text(playstation.isCustom(c) ? PSText.custom : PSText.auto)
                }
                .buttonStyle(ChoiceButton(selected: true, height: 64))
                .focused($focus, equals: .consoleCustom)
                .padding(6)
                .glass(16)
                Button { app.screen = .consoleSettings(c.id) } label: {
                    HStack(spacing: 12) {
                        Icon("sliders-horizontal", size: 26)
                        Text("Réglages").font(Theme.sans(22, .medium))
                    }
                    .padding(.leading, 20).padding(.trailing, 24)
                    .frame(height: 64)
                }
                .buttonStyle(GlassButton(radius: 18))
                .focused($focus, equals: .settings)
                .accessibilityLabel(LinkText.settingsTitle(c.name))
            }
            .fixedSize(horizontal: true, vertical: false)
            .padding(.top, 26)
            if focus == .hdr {
                Text(HDRText.help).font(Theme.sans(22)).foregroundStyle(Theme.muted)
            }
        }
    }

    /// « Associer », « Jouer », « Réveiller et jouer » (« Réveil de la
    /// console… » pendant le réveil), « Connexion à la console… » hors de chez
    /// soi, « Réessayer » hors ligne.
    private func consolePrimaryLabel(_ c: PlayStationConsole, status: PlayStationStore.Status, paired: Bool) -> String {
        if !paired { return PSText.pair }
        if playstation.waking.contains(c.id) { return PSText.waking }
        if playstation.reaching.contains(c.id) { return PSText.connecting }
        switch status {
        case .standby: return PSText.wakeAndPlay
        case .offline: return String(localized: "Réessayer")
        default: return PSText.play
        }
    }

    private func consolePrimary(_ c: PlayStationConsole, status: PlayStationStore.Status, paired: Bool) {
        guard paired else {
            app.screen = .consolePair(AppModel.PairRequest(hostID: c.hostID))
            return
        }
        guard !playstation.waking.contains(c.id), !playstation.reaching.contains(c.id) else { return }
        if status == .offline {
            Task { await playstation.searchOnce() }
        } else {
            app.play(c)
        }
    }

    /// Une console dans la rangée : son nom et son état.
    private func consoleCard(_ c: PlayStationConsole) -> some View {
        let status = playstation.status(c)
        return Button {
            if app.selected == c.id, status == .on || status == .away, playstation.paired.contains(c.id) { app.play(c) } else { app.selected = c.id }
        } label: {
            VStack(alignment: .leading, spacing: 0) {
                ZStack {
                    Signature(seed: c.name)
                    Icon("game-controller", size: 40).foregroundStyle(Theme.accentLight.opacity(0.85))
                }
                .frame(width: Self.cardWidth, height: 124)
                .clipped()
                VStack(alignment: .leading, spacing: 6) {
                    Text(verbatim: c.name).font(Theme.sans(23, .semibold)).foregroundStyle(status.online == false ? Theme.muted : Theme.text).lineLimit(1)
                    HStack(spacing: 9) {
                        if status.online == true {
                            Circle().fill(Theme.ok).frame(width: 9, height: 9)
                        } else {
                            Circle().strokeBorder(Theme.faint, lineWidth: 1.5).frame(width: 9, height: 9)
                        }
                        Text(status.text).font(Theme.sans(17)).foregroundStyle(Theme.muted).lineLimit(1)
                    }
                }
                .padding(.horizontal, 18).padding(.vertical, 14)
                Spacer(minLength: 0)
            }
            .frame(width: Self.cardWidth, height: 216, alignment: .topLeading)
            .overlay(alignment: .bottom) {
                if c.id == console?.id {
                    UnevenRoundedRectangle(topLeadingRadius: 2, topTrailingRadius: 2)
                        .fill(Theme.accent)
                        .frame(height: 4)
                        .padding(.horizontal, 18)
                        .shadow(color: Theme.accentFill, radius: 6)
                }
            }
        }
        .buttonStyle(GlassButton(radius: 18))
        .focused($focus, equals: .console(c.id))
        .accessibilityLabel("\(c.name), \(status.text)")
    }

    /// Une console trouvée sur le réseau, pas encore associée : « Sur le réseau », « Associer ».
    private func consoleFoundCard(_ f: PlayStation.Found) -> some View {
        Button { app.screen = .consolePair(AppModel.PairRequest(hostID: f.hostID)) } label: {
            VStack(alignment: .leading) {
                HStack(spacing: 9) {
                    Icon("wifi-high", size: 20, bold: true)
                    Text(String(localized: "Sur le réseau").uppercased()).font(Theme.mono(14, .medium)).tracking(1.1)
                }
                .foregroundStyle(Theme.accentLight)
                Spacer()
                Text(verbatim: f.name).font(Theme.display(32, 640)).tracking(-0.6).lineLimit(2).minimumScaleFactor(0.55)
                Text(verbatim: f.model).font(Theme.sans(17)).foregroundStyle(Theme.muted)
                Spacer()
                Text(PSText.pair).font(Theme.sans(19, .semibold)).foregroundStyle(Theme.accentLight)
            }
            .padding(20)
            .frame(width: Self.cardWidth, height: 216, alignment: .leading)
            .overlay(
                RoundedRectangle(cornerRadius: 18, style: .continuous)
                    .strokeBorder(Theme.accent.opacity(pulse ? 0.45 : 0.75), lineWidth: 2)
                    .shadow(color: Theme.accentFill.opacity(pulse ? 0.2 : 0.35), radius: pulse ? 12 : 22)
            )
        }
        .buttonStyle(GlassButton(radius: 18, fill: Theme.accentFill.opacity(0.14)))
        .focused($focus, equals: .consoleFound(f.hostID))
    }

    // MARK: Prêter l'ordinateur

    /// L'ordinateur d'un ami : son état, « Ordinateur de {hôte} », le créneau,
    /// « Emprunter » (« Demander à {hôte} », « Revenir », « Réessayer »), « Retirer ».
    private func friendHero(_ computer: BorrowedComputer) -> some View {
        let state = borrowed.states[computer.id] ?? .checking
        return VStack(alignment: .leading, spacing: 22) {
            BorrowedHeroText(computer: computer, state: state)
            HStack(spacing: 24) {
                Button {
                    if state == .offline { Task { await borrowed.refresh(computer) } } else { app.borrow(computer) }
                } label: {
                    HStack(spacing: 16) {
                        Text(state.primaryLabel(host: computer.hostName))
                        Icon(state == .offline ? "arrows-clockwise" : "arrow-right", size: 28, bold: true)
                    }
                }
                .buttonStyle(PrimaryButton(height: 80, fontSize: 28))
                .focused($focus, equals: .connect)
                .disabled(!state.primaryEnabled)
                Button { removing = computer } label: {
                    HStack(spacing: 12) {
                        Icon("trash", size: 26)
                        Text(LendText.removeComputer).font(Theme.sans(22, .medium))
                    }
                    .padding(.leading, 20).padding(.trailing, 24)
                    .frame(height: 64)
                }
                .buttonStyle(GlassButton(radius: 18))
                .focused($focus, equals: .remove)
            }
            .padding(.top, 26)
        }
    }

    /// Prêté par cet appareil : « Reprendre l'ordinateur » ; pendant le préavis,
    /// « Reprise dans 1:42 » et « Reprendre tout de suite ».
    private func lentActions(_ host: Host, view: LendView) -> some View {
        VStack(alignment: .leading, spacing: 16) {
            HStack(spacing: 24) {
                if view.notice?.reason == .takenBack {
                    TimelineView(.periodic(from: .now, by: 1)) { context in
                        Text(LentHome.takingBack(view, now: context.date) ?? "")
                            .font(Theme.sans(30, .semibold)).foregroundStyle(Theme.neonCore)
                    }
                    Button { takeBack(host, now: true) } label: {
                        HStack(spacing: 16) { Icon("power", size: 28, bold: true); Text(LendText.takeBackNow) }
                    }
                    .buttonStyle(PrimaryButton(height: 80, fontSize: 28))
                    .focused($focus, equals: .connect)
                } else {
                    Button { takeBack(host, now: false) } label: {
                        HStack(spacing: 16) { Icon("key", size: 28, bold: true); Text(LendText.takeBack) }
                    }
                    .buttonStyle(PrimaryButton(height: 80, fontSize: 28))
                    .focused($focus, equals: .connect)
                }
            }
            if let takeBackError {
                Text(takeBackError).font(Theme.sans(22)).foregroundStyle(Theme.warnText)
            }
        }
    }

    private func takeBack(_ host: Host, now: Bool) {
        Task { takeBackError = await store.takeBack(host, now: now) }
    }

    /// L'ordinateur d'un ami, sur la rangée : son nom et son état.
    private func borrowedCard(_ c: BorrowedComputer) -> some View {
        let state = borrowed.states[c.id] ?? .checking
        let label = state.label ?? LinkText.status(nil)
        return Button { app.selected = c.id } label: {
            VStack(alignment: .leading, spacing: 0) {
                ZStack {
                    Signature(seed: c.title)
                    Icon("key", size: 40).foregroundStyle(Theme.accentLight.opacity(0.85))
                }
                .frame(width: Self.cardWidth, height: 124)
                .clipped()
                VStack(alignment: .leading, spacing: 6) {
                    Text(c.title).font(Theme.sans(23, .semibold)).foregroundStyle(state == .offline ? Theme.muted : Theme.text).lineLimit(1)
                    HStack(spacing: 9) {
                        if state.availability == .free {
                            Circle().fill(Theme.ok).frame(width: 9, height: 9)
                        } else {
                            Circle().strokeBorder(Theme.faint, lineWidth: 1.5).frame(width: 9, height: 9)
                        }
                        Text(label).font(Theme.sans(17)).foregroundStyle(Theme.muted).lineLimit(1)
                    }
                }
                .padding(.horizontal, 18).padding(.vertical, 14)
                Spacer(minLength: 0)
            }
            .frame(width: Self.cardWidth, height: 216, alignment: .topLeading)
            .overlay(alignment: .bottom) {
                if c.id == friend?.id {
                    UnevenRoundedRectangle(topLeadingRadius: 2, topTrailingRadius: 2)
                        .fill(Theme.accent)
                        .frame(height: 4)
                        .padding(.horizontal, 18)
                        .shadow(color: Theme.accentFill, radius: 6)
                }
            }
        }
        .buttonStyle(GlassButton(radius: 18))
        .focused($focus, equals: .borrowed(c.id))
        .accessibilityLabel("\(c.title), \(label)")
    }

    /// La ligne des manettes (apps de salon) : « 2 manettes » ; un clic ouvre leur test.
    /// Un ordinateur qui n'en crée pas : « Manettes indisponibles sur cet ordinateur ».
    private var padsLine: some View {
        let unavailable = host.map { !$0.gamepadsAvailable } ?? false
        return Button { app.showGamepads(from: .home) } label: {
            HStack(spacing: 12) {
                Icon("game-controller", size: 28).foregroundStyle(pads.pads.isEmpty || unavailable ? Theme.faint : Theme.accent)
                Text(unavailable ? LinkText.controllersUnavailable : LinkText.controllers(pads.pads.count)).font(Theme.sans(22, .medium))
            }
            .padding(.leading, 20).padding(.trailing, 24)
            .frame(height: 60)
        }
        .buttonStyle(GlassButton(radius: 30))
        .focused($focus, equals: .pads)
    }

    private func statusDot(_ on: Bool?) -> some View {
        Group {
            switch on {
            case true?:
                Circle().fill(Theme.ok).frame(width: 10, height: 10)
                    .background(Circle().fill(Theme.ok.opacity(pulse ? 0 : 0.25)).frame(width: pulse ? 26 : 18, height: pulse ? 26 : 18))
            case nil:
                Circle().fill(Theme.text2).frame(width: 10, height: 10).opacity(pulse ? 0.35 : 1)
            case false?:
                Circle().strokeBorder(Theme.faint, lineWidth: 1.5).frame(width: 10, height: 10)
            }
        }
        .frame(width: 10, height: 10)
    }

    // MARK: Vos ordinateurs

    private var shelf: some View {
        VStack(alignment: .leading, spacing: 20) {
            HStack {
                Theme.eyebrow(String(localized: "Vos ordinateurs"))
                Spacer()
                HStack(spacing: 30) {
                    HStack(spacing: 10) {
                        ZStack {
                            Circle().strokeBorder(Theme.muted, lineWidth: 1.6)
                            HStack(spacing: 8) {
                                Image(systemName: "arrowtriangle.left.fill").font(.system(size: 9))
                                Image(systemName: "arrowtriangle.right.fill").font(.system(size: 9))
                            }
                            .foregroundStyle(Theme.text)
                        }
                        .frame(width: 30, height: 30)
                        Text("Changer d'ordinateur")
                    }
                    .font(Theme.sans(19))
                    .foregroundStyle(Theme.muted)
                    GlyphHints()
                }
            }
            HStack(spacing: 24) {
                ForEach(shownHosts) { h in
                    hostCard(h)
                }
                ForEach(shownBorrowed) { c in
                    borrowedCard(c)
                }
                ForEach(shownConsoles) { c in
                    consoleCard(c)
                }
                // La rangée tient six cartes : les annonces du réseau (un
                // ordinateur, puis une console) laissent leur place à « Rejoindre avec un code ».
                let computerFound = ownCards < 4 ? app.newOnNetwork.first : nil
                if let found = computerFound {
                    foundCard(found)
                }
                if let f = playstation.newcomers.first, ownCards + (computerFound == nil ? 0 : 1) < 4 {
                    consoleFoundCard(f)
                }
                addCard
                joinCard
                // Sans compte, en dernier, s'il reste une place : la carte du compte.
                let used = ownCards + (computerFound == nil ? 0 : 1) + (playstation.newcomers.first != nil && ownCards + (computerFound == nil ? 0 : 1) < 4 ? 1 : 0) + 2
                if host != nil, used < 6, app.welcome.cardVisible {
                    TVAccountCard(welcome: app.welcome, width: Self.cardWidth) { app.showMainAccountCode(from: .home) }
                        .focused($focus, equals: .accountCard)
                }
                Spacer(minLength: 0)
            }
            .focusSection()
        }
    }

    private static let cardWidth: CGFloat = (1920 - 192 - 5 * 24) / 6

    private func hostCard(_ h: Host) -> some View {
        let state = online(h)
        return Button {
            if state == true { app.connect(h.id) } else { app.selected = h.id }
        } label: {
            VStack(alignment: .leading, spacing: 0) {
                HostPicture(host: h, online: state != false)
                    .frame(width: Self.cardWidth, height: 124)
                    .clipped()
                    .overlay(alignment: .topLeading) {
                        // La pastille d'origine, quand un compte KyberNow est connecté.
                        if let origin = accounts.origins[h.id] {
                            Text(verbatim: origin).font(Theme.sans(15, .medium)).foregroundStyle(Theme.text)
                                .lineLimit(1)
                                .padding(.horizontal, 10).padding(.vertical, 4)
                                .background(Capsule().fill(Theme.background.opacity(0.72)))
                                .padding(10)
                        }
                    }
                VStack(alignment: .leading, spacing: 6) {
                    Text(h.name).font(Theme.sans(23, .semibold)).foregroundStyle(state == false ? Theme.muted : Theme.text).lineLimit(1)
                    HStack(spacing: 9) {
                        if state == true {
                            Circle().fill(Theme.ok).frame(width: 9, height: 9)
                        } else {
                            Circle().strokeBorder(Theme.faint, lineWidth: 1.5).frame(width: 9, height: 9)
                        }
                        // « En ligne · Mise à jour » quand sa Station en a une (docs/link-ui.md).
                        let status = LinkText.status(state, away: store.status[h.id]?.away == true)
                        Text(h.id != host?.id && store.stationChip(h) ? StationOfferText.chipped(status) : status).font(Theme.sans(17)).foregroundStyle(Theme.muted).lineLimit(1)
                    }
                }
                .padding(.horizontal, 18).padding(.vertical, 14)
                Spacer(minLength: 0)
            }
            .frame(width: Self.cardWidth, height: 216, alignment: .topLeading)
            .overlay(alignment: .bottom) {
                if h.id == host?.id {
                    UnevenRoundedRectangle(topLeadingRadius: 2, topTrailingRadius: 2)
                        .fill(Theme.accent)
                        .frame(height: 4)
                        .padding(.horizontal, 18)
                        .shadow(color: Theme.accentFill, radius: 6)
                }
            }
        }
        .buttonStyle(GlassButton(radius: 18))
        .focused($focus, equals: .host(h.id))
        .accessibilityLabel([h.name, accounts.origins[h.id], LinkText.status(state, away: store.status[h.id]?.away == true)].compactMap { $0 }.joined(separator: ", "))
    }

    private func foundCard(_ found: Discovery.Found) -> some View {
        Button { app.screen = .addHost } label: {
            VStack(alignment: .leading) {
                HStack(spacing: 9) {
                    Icon("wifi-high", size: 20, bold: true)
                    Text(String(localized: "Sur le réseau").uppercased()).font(Theme.mono(14, .medium)).tracking(1.1)
                }
                .foregroundStyle(Theme.accentLight)
                Spacer()
                Text(found.name).font(Theme.display(32, 640)).tracking(-0.6).lineLimit(2).minimumScaleFactor(0.55)
                Spacer()
                Text("Ajouter").font(Theme.sans(19, .semibold)).foregroundStyle(Theme.accentLight)
            }
            .padding(20)
            .frame(width: Self.cardWidth, height: 216, alignment: .leading)
            .overlay(
                RoundedRectangle(cornerRadius: 18, style: .continuous)
                    .strokeBorder(Theme.accent.opacity(pulse ? 0.45 : 0.75), lineWidth: 2)
                    .shadow(color: Theme.accentFill.opacity(pulse ? 0.2 : 0.35), radius: pulse ? 12 : 22)
            )
        }
        .buttonStyle(GlassButton(radius: 18, fill: Theme.accentFill.opacity(0.14)))
        .focused($focus, equals: .found(found.id))
    }

    private var addCard: some View {
        Button { app.screen = .addHost } label: {
            VStack(alignment: .leading) {
                Icon("plus", size: 40).foregroundStyle(Theme.accent)
                Spacer()
                VStack(alignment: .leading, spacing: 6) {
                    Text(LinkText.addTitle).font(Theme.sans(23, .semibold)).lineLimit(2)
                    Text("iCloud, réseau, code, adresse ou PlayStation").font(Theme.sans(17)).foregroundStyle(Theme.muted).lineLimit(2)
                }
            }
            .padding(20)
            .frame(width: Self.cardWidth, height: 216, alignment: .leading)
            .background(Stripes().opacity(0.03))
        }
        .buttonStyle(GlassButton(radius: 18, fill: Theme.background.opacity(0.5)))
        .focused($focus, equals: .add)
    }

    /// « Rejoindre avec un code » (KyberNow Share), à côté de l'ajout d'un ordinateur.
    private var joinCard: some View {
        Button { app.screen = .join(nil) } label: {
            VStack(alignment: .leading) {
                Icon("share-network", size: 40).foregroundStyle(Theme.accent)
                Spacer()
                Text(ShareText.join).font(Theme.sans(23, .semibold))
            }
            .padding(20)
            .frame(width: Self.cardWidth, height: 216, alignment: .leading)
            .background(Stripes().opacity(0.03))
        }
        .buttonStyle(GlassButton(radius: 18, fill: Theme.background.opacity(0.5)))
        .focused($focus, equals: .join)
    }

    // MARK: Bouton principal

    /// En ligne : « Se connecter » ; hors ligne : « Réveiller l'ordinateur »
    /// quand l'app connaît une de ses cartes réseau, sinon « Réessayer » ;
    /// pendant le réveil : « Réveil de l'ordinateur… », sans effet (le focus reste).
    private func primaryLabel(_ host: Host, state: Bool?) -> String {
        // Le droit « Regarder » seul (compte KyberNow) : « Regarder » à la place de « Se connecter ».
        guard state == false else { return store.watchOnly(host) ? Share.watchWord(.action) : String(localized: "Se connecter") }
        if store.waking.contains(host.id) { return LinkText.waking }
        return store.canWake(host) ? LinkText.wake : String(localized: "Réessayer")
    }

    private func primaryAction(_ host: Host, state: Bool?) {
        guard state == false else { app.connect(host.id); return }
        guard !store.waking.contains(host.id) else { return }
        // « Réessayer » sans réponse sur ce réseau, sans route par le relais : peut-être
        // « Hors de chez vous ? » (jamais pour « Réveiller » : un ordinateur qu'on réveille est chez soi).
        if store.canWake(host) { store.wake(host) } else {
            Task {
                await store.retry(host)
                app.welcome.offerAway(host, status: store.status[host.id])
            }
        }
    }

    // MARK: Textes

    /// Auto sans test gardé : le panneau du test (AutoProfile.swift).
    private func select(_ profile: Profile, for host: Host) {
        app.autoTest.choose(profile, for: host)
    }

    private func screenLine(_ h: Host) -> String {
        Self.screenLine(h, info: store.status[h.id]?.info, screenHDR: app.screenHDR)
    }

    /// L'écran que la session demandera (même calcul que la session) ;
    /// « …, en HDR » quand le HDR sera demandé.
    static func screenLine(_ h: Host, info: HostInfo?, screenHDR: Bool) -> String {
        let s = h.settings
        let m = TVDisplay.mode(for: s)
        let tv = TVDisplay.native
        let virtual = s.display != .physical && (info?.virtualDisplay ?? true)
        return LinkText.screen(width: m.width, height: m.height, refresh: m.refresh, virtual: virtual,
                               sizedForThisScreen: m.width == tv.width && m.height == tv.height,
                               hdr: s.hdrOn(info, screenHDR: screenHDR))
    }

    // MARK: HDR

    /// La puce de cet ordinateur sur ce téléviseur (docs/hdr.md).
    private func hdrState(_ h: Host) -> HDRState {
        h.settings.hdrState(store.status[h.id]?.info, screenHDR: app.screenHDR)
    }

    /// « HDR » à côté du profil, seulement sur un téléviseur HDR : allumée ou
    /// éteinte, gardée pour l'ordinateur ; inactive (pas de focus sur tvOS),
    /// sa raison est dite sous les boutons. Ne touche pas au profil.
    @ViewBuilder private func hdrChip(_ host: Host) -> some View {
        let hdr = hdrState(host)
        if hdr.shown {
            let on = hdr.on(host.settings.hdr)
            Button {
                var h = host
                h.settings.hdr.toggle()
                store.update(h)
            } label: {
                Text(verbatim: HDRText.label)
            }
            .buttonStyle(ChoiceButton(selected: on, height: 64))
            .disabled(!hdr.available)
            .focused($focus, equals: .hdr)
            .padding(6)
            .glass(16)
            .accessibilityLabel(HDRText.accessibility(on))
            .accessibilityHint(HDRText.help(hdr))
        }
    }

    static func short(_ name: String) -> String {
        name.replacingOccurrences(of: " Controller", with: "")
    }

    /// Virgule décimale en français, point en anglais.
    static func ms(_ v: Double) -> String {
        LinkFormat.decimal(v)
    }
}

/// Rayures fines à 135° (carte « Ajouter un ordinateur »).
struct Stripes: View {
    var body: some View {
        Canvas { ctx, size in
            var x: CGFloat = -size.height
            while x < size.width {
                var p = Path()
                p.move(to: CGPoint(x: x, y: size.height))
                p.addLine(to: CGPoint(x: x + size.height, y: 0))
                ctx.stroke(p, with: .color(.white), lineWidth: 1)
                x += 13
            }
        }
        .accessibilityHidden(true)
    }
}

// MARK: - Avis après une mise à jour de l'app

/// L'avis (maquette « MajStationAvis ») en plein écran, depuis l'accueil
/// seulement (jamais en session : il attend le retour à l'accueil) ; le
/// bouton Menu vaut « Plus tard ».
struct StationNoticePresenter: ViewModifier {
    @ObservedObject var store: HostStore
    let free: Bool

    func body(content: Content) -> some View {
        content.fullScreenCover(isPresented: Binding(get: { free && store.stationNotice != nil },
                                                     set: { if !$0, store.stationNotice != nil { store.noticeDismiss() } })) {
            StationNoticeView(store: store)
        }
    }
}

/// Une Station : son nom, le texte, « Mettre à jour la Station » et « Plus
/// tard » ; plusieurs : une ligne par ordinateur, « Tout mettre à jour ». Le
/// focus sur le bouton principal.
struct StationNoticeView: View {
    @ObservedObject var store: HostStore

    enum Focus: Hashable { case primary, dismiss, line(UUID) }
    @FocusState private var focus: Focus?

    var body: some View {
        ZStack {
            Theme.background.ignoresSafeArea()
            Signature(seed: "KyberNow").opacity(0.5).ignoresSafeArea()
            if let notice = store.stationNotice {
                VStack(alignment: .leading, spacing: 30) {
                    Icon("arrow-up", size: 48, bold: true).foregroundStyle(Theme.accent)
                    Text(notice.title)
                        .font(Theme.display(64, 680))
                        .tracking(-64 * 0.03)
                        .lineLimit(2)
                        .minimumScaleFactor(0.7)
                        .foregroundStyle(Theme.text)
                    Text(notice.text)
                        .font(Theme.sans(26))
                        .foregroundStyle(Theme.muted)
                        .fixedSize(horizontal: false, vertical: true)
                    if notice.single, let line = notice.lines.first {
                        if let status = line.status { lineStatus(line, status) }
                    } else {
                        VStack(spacing: 0) {
                            ForEach(notice.lines.prefix(5)) { line in
                                row(line, busy: notice.busy)
                                if line.id != notice.lines.prefix(5).last?.id { Divider().overlay(Theme.line) }
                            }
                        }
                        .glass(22)
                        .focusSection()
                    }
                    HStack(spacing: 24) {
                        if !notice.allDone {
                            primary(notice)
                        }
                        Button { store.noticeDismiss() } label: {
                            Text(notice.dismissLabel).font(Theme.sans(26, .medium))
                                .padding(.horizontal, 32)
                                .frame(height: 80)
                        }
                        .buttonStyle(GlassButton(radius: 18))
                        .focused($focus, equals: .dismiss)
                    }
                    .padding(.top, 10)
                    .focusSection()
                }
                .frame(width: 1240, alignment: .leading)
            }
        }
        .defaultFocus($focus, store.stationNotice?.allDone == true ? .dismiss : .primary)
    }

    @ViewBuilder private func primary(_ notice: StationNotice) -> some View {
        if notice.single, let line = notice.lines.first {
            if case .inSession = line.state {
                Button { Task { await store.noticeUpdate(line.hostID, force: true) } } label: {
                    Text(StationConfirm(hostID: line.hostID, kind: .update, device: "").confirmLabel)
                }
                .buttonStyle(PrimaryButton(height: 80, fontSize: 28))
                .focused($focus, equals: .primary)
            } else {
                Button { Task { await store.noticeUpdate(line.hostID) } } label: { Text(StationText.update) }
                    .buttonStyle(PrimaryButton(height: 80, fontSize: 28))
                    .focused($focus, equals: .primary)
                    .disabled(notice.busy)
            }
        } else {
            Button { store.noticeUpdateAll() } label: { Text(StationOfferText.updateAll) }
                .buttonStyle(PrimaryButton(height: 80, fontSize: 28))
                .focused($focus, equals: .primary)
                .disabled(notice.busy)
        }
    }

    private func lineStatus(_ line: StationNotice.Line, _ status: String) -> some View {
        HStack(spacing: 12) {
            if line.state == .updating { ProgressView() }
            if line.state == .done { Icon("check", size: 24, bold: true).foregroundStyle(Theme.ok) }
            Text(status).font(Theme.sans(22)).foregroundStyle(lineColor(line)).lineLimit(2)
        }
    }

    private func lineColor(_ line: StationNotice.Line) -> Color {
        switch line.state {
        case .failed, .inSession: return Theme.warnText
        case .done: return Theme.ok
        default: return Theme.muted
        }
    }

    private func row(_ line: StationNotice.Line, busy: Bool) -> some View {
        HStack(spacing: 20) {
            VStack(alignment: .leading, spacing: 6) {
                Text(line.name).font(Theme.sans(26, .semibold)).foregroundStyle(Theme.text).lineLimit(1)
                if let status = line.status {
                    lineStatus(line, status)
                } else {
                    Text(StationOfferText.version(line.version)).font(Theme.sans(22)).foregroundStyle(Theme.muted)
                }
            }
            Spacer(minLength: 20)
            switch line.state {
            case .pending, .failed:
                lineButton(StationOfferText.update, line) { Task { await store.noticeUpdate(line.hostID) } }
                    .disabled(busy)
            case .inSession:
                lineButton(StationConfirm(hostID: line.hostID, kind: .update, device: "").confirmLabel, line) {
                    Task { await store.noticeUpdate(line.hostID, force: true) }
                }
            case .updating, .done:
                EmptyView()
            }
        }
        .padding(.horizontal, 28).padding(.vertical, 18)
    }

    private func lineButton(_ title: String, _ line: StationNotice.Line, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(title).font(Theme.sans(22, .medium))
                .padding(.horizontal, 24)
                .frame(height: 60)
        }
        .buttonStyle(GlassButton(radius: 16))
        .focused($focus, equals: .line(line.hostID))
    }
}
