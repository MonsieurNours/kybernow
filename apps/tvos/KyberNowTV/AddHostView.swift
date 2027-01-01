// Ajouter un ordinateur ou une console (maquette « 2 · Ajouter un
// ordinateur ») : sans rien taper à la télécommande, de préférence. Depuis le
// Mac (iCloud), trouvé sur le réseau (compte à saisir, au clavier de
// l'iPhone), code à accepter dans KyberNow Admin sur l'ordinateur, ou adresse
// (VPN : une Station ou une console) ; consoles PlayStation dans leur onglet
// (PlayStationAdd.swift).
//
// Chaque fois, l'empreinte du certificat d'Admin est retenue (et comparée à
// celle de l'annonce Bonjour quand il y en a une).

import Combine
import KyberKit
import Network
import SwiftUI

struct AddHostView: View {
    @EnvironmentObject private var app: AppModel
    @EnvironmentObject private var store: HostStore
    @ObservedObject private var prefs = Preferences.shared
    #if DEBUG
    /// Vérification sans télécommande : `-addMethod 0…3`.
    @State private var method = AppModel.current?.adding != nil ? 2 : UserDefaults.standard.integer(forKey: "addMethod")
    #else
    /// Un ordinateur déjà choisi : son code, tout de suite.
    @State private var method = AppModel.current?.adding != nil ? 2 : 0
    #endif
    @FocusState private var focus: Target?

    enum Target: Hashable { case back, method(Int) }

    private let methods: [(icon: String, title: String, sub: String, badge: String?)] = [
        ("cloud", String(localized: "Depuis votre Mac"), String(localized: "Synchronisés par iCloud, avec leurs accès"), String(localized: "Conseillé")),
        ("wifi-high", String(localized: "Sur le réseau"), String(localized: "Compte à saisir, au clavier de l'iPhone"), nil),
        ("number-square-one", String(localized: "Code à l'écran"), String(localized: "À accepter dans KyberNow Admin"), nil),
        ("globe-hemisphere-west", String(localized: "Adresse"), String(localized: "VPN ou réseau sans découverte"), nil),
        // Prêter l'ordinateur (docs/pret.md) : l'ordinateur qu'un ami prête, sur ce réseau.
        ("key", LendText.withFriendAccount, String(localized: "L'ordinateur qu'un ami vous prête"), nil),
        // Consoles PlayStation (docs/playstation.md) : comptes, consoles, envoi entre appareils.
        ("game-controller", PSText.tab, String(localized: "Comptes, consoles, envoi entre appareils"), nil),
    ]

    var body: some View {
        ZStack(alignment: .topLeading) {
            AmbientBackground()
            Button { app.screen = .home } label: {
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

            VStack(alignment: .leading, spacing: 14) {
                Text(LinkText.addTitle).font(Theme.display(56, 660)).tracking(-56 * 0.035).lineLimit(2).minimumScaleFactor(0.7).padding(.bottom, 4)
                Text("Sans rien taper à la télécommande, de préférence.")
                    .font(Theme.sans(23)).foregroundStyle(Theme.muted).padding(.bottom, 12)
                ForEach(Array(methods.enumerated()), id: \.offset) { i, m in
                    methodButton(i, m)
                }
            }
            .focusSection()
            .frame(width: 640, alignment: .leading)
            .padding(.leading, 96).padding(.top, 180)

            Group {
                switch method {
                case 0: CloudPane()
                case 1: NetworkPane()
                case 2: CodePane()
                case 3: AddressPane()
                case 4: FriendPane()
                default: PlayStationPane()
                }
            }
            .id(method)
            .transition(.opacity.combined(with: .offset(x: 28)))
            .padding(.horizontal, 60).padding(.vertical, 56)
            .frame(width: 1920 - 840 - 96, height: 1080 - 180 - 96, alignment: .topLeading)
            .glass(30)
            .focusSection()
            .padding(.leading, 840).padding(.top, 180)
            .animation(Theme.easeOut, value: method)
        }
        .frame(width: 1920, height: 1080, alignment: .topLeading)
        .ignoresSafeArea()
        // Le volet change au clic seulement : après le clavier (écran ou
        // iPhone), tvOS rend le focus à la colonne, et le formulaire doit rester.
        .tvArrives($focus, .method(method))
        .onExitCommand { app.screen = .home }
    }

    private func methodButton(_ i: Int, _ m: (icon: String, title: String, sub: String, badge: String?)) -> some View {
        let on = method == i
        return Button { method = i } label: {
            HStack(spacing: 22) {
                Icon(m.icon, size: 30)
                    .foregroundStyle(on ? .white : Theme.muted)
                    .frame(width: 64, height: 64)
                    .background(RoundedRectangle(cornerRadius: 16, style: .continuous).fill(on ? Theme.accentFill : Color.white.opacity(0.06)))
                VStack(alignment: .leading, spacing: 6) {
                    Text(m.title).font(Theme.sans(27, .semibold))
                    Text(m.sub).font(Theme.sans(19)).foregroundStyle(Theme.muted)
                }
                Spacer(minLength: 0)
                if let badge = m.badge {
                    Text(badge.uppercased())
                        .font(Theme.mono(14, .medium)).tracking(0.8)
                        .foregroundStyle(Theme.accentLight)
                        .padding(.horizontal, 12).padding(.vertical, 6)
                        .background(RoundedRectangle(cornerRadius: 8).fill(Theme.accentFill.opacity(0.2)))
                }
            }
            .padding(.horizontal, 28)
            .frame(width: 640, height: 100)
        }
        .buttonStyle(GlassButton(radius: 22, selected: on, scale: 1.04, fill: on ? Color.white.opacity(0.1) : Color.clear))
        .focused($focus, equals: .method(i))
    }
}

// MARK: - Éléments communs

private func paneTitle(_ eyebrow: String, _ title: String) -> some View {
    VStack(alignment: .leading, spacing: 28) {
        Theme.eyebrow(eyebrow)
        Text(title).font(Theme.display(48, 640)).tracking(-48 * 0.03).foregroundStyle(Theme.text)
    }
}

private struct WaitingDots: View {
    @State private var on = false

    var body: some View {
        HStack(spacing: -2) {
            ForEach(0..<3) { i in
                Circle().fill(Theme.accent).frame(width: 8, height: 8)
                    .opacity(on ? 1 : 0.25)
                    .animation(.easeInOut(duration: 0.7).repeatForever().delay(Double(i) * 0.2), value: on)
            }
        }
        .onAppear { on = true }
    }
}

// MARK: - Depuis votre Mac (iCloud)

private struct CloudPane: View {
    @EnvironmentObject private var app: AppModel
    @EnvironmentObject private var store: HostStore
    @ObservedObject private var prefs = Preferences.shared
    @EnvironmentObject private var cloud: CloudSync

    var body: some View {
        VStack(alignment: .leading, spacing: 28) {
            paneTitle(String(localized: "Trousseau iCloud"), String(localized: "Vos ordinateurs suivent votre Mac"))
            Text("Ceux que vous avez ajoutés dans KyberNow Link sur votre Mac arrivent ici avec leurs accès. Rien à taper, et un mot de passe changé sur le Mac suit tout seul.")
                .font(Theme.sans(23)).foregroundStyle(Theme.text2).lineSpacing(8)
                .frame(maxWidth: 860, alignment: .leading)
            VStack(alignment: .leading, spacing: 14) {
                if cloud.hosts.isEmpty {
                    Text("Aucun ordinateur publié par votre Mac pour l'instant. Ouvrez KyberNow Link sur le Mac, avec le même compte iCloud.")
                        .font(Theme.sans(21)).foregroundStyle(Theme.muted)
                        .padding(.horizontal, 28)
                        .frame(height: 84, alignment: .leading)
                        .background(RoundedRectangle(cornerRadius: 18, style: .continuous).fill(Color.white.opacity(0.04)))
                }
                ForEach(cloud.hosts) { c in
                    if store.host(c.id) != nil {
                        HStack(spacing: 20) {
                            Icon("check", size: 28, bold: true).foregroundStyle(Theme.ok)
                            Text(c.name).font(Theme.sans(25, .semibold))
                            Spacer()
                            Text("Déjà sur cette Apple TV").font(Theme.sans(19)).foregroundStyle(Theme.muted)
                        }
                        .padding(.horizontal, 28)
                        .frame(height: 84)
                        .background(RoundedRectangle(cornerRadius: 18, style: .continuous).fill(Color.white.opacity(0.04)))
                        .overlay(RoundedRectangle(cornerRadius: 18, style: .continuous).strokeBorder(Color.white.opacity(0.08)))
                    } else {
                        Button { _ = app.addFromCloud(c) } label: {
                            HStack(spacing: 20) {
                                Icon("plus", size: 28, bold: true).foregroundStyle(Theme.accent)
                                Text(c.name).font(Theme.sans(25, .semibold))
                                Spacer()
                                Text("Ajouter").font(Theme.sans(19, .semibold)).foregroundStyle(Theme.accentLight)
                            }
                            .padding(.horizontal, 28)
                            .frame(height: 84)
                        }
                        .buttonStyle(GlassButton(radius: 18, scale: 1.04, fill: Theme.accentFill.opacity(0.14)))
                    }
                }
            }
            Spacer(minLength: 0)
            Button { prefs.icloudSync.toggle() } label: {
                HStack(spacing: 16) {
                    Toggle2(on: prefs.icloudSync)
                    Text("Synchroniser avec iCloud · chaque membre du foyer voit ses propres ordinateurs")
                        .font(Theme.sans(20)).foregroundStyle(Theme.muted)
                }
                .padding(10)
            }
            .buttonStyle(GlassButton(radius: 16, scale: 1.03, fill: Color.clear))
        }
    }
}

// MARK: - Sur le réseau

private struct NetworkPane: View {
    @EnvironmentObject private var app: AppModel
    @EnvironmentObject private var discovery: Discovery
    @EnvironmentObject private var playstation: PlayStationStore
    @State private var candidate: Candidate?
    @State private var resolving: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 28) {
            if let candidate {
                LoginForm(candidate: candidate) { self.candidate = nil }
            } else {
                HStack(spacing: 14) {
                    Theme.eyebrow(String(localized: "Recherche sur le réseau local"))
                    WaitingDots()
                }
                Text("Trouvé autour de vous").font(Theme.display(48, 640)).tracking(-48 * 0.03)
                let list = app.newOnNetwork
                if list.isEmpty, playstation.newcomers.isEmpty {
                    Text("Rien de nouveau pour l'instant.").font(Theme.sans(23)).foregroundStyle(Theme.muted)
                }
                // Les consoles trouvées et pas encore associées : « {nom} · PS5 », « Associer ».
                ForEach(playstation.newcomers, id: \.hostID) { f in
                    Button { app.screen = .consolePair(AppModel.PairRequest(hostID: f.hostID, fromAdd: true)) } label: {
                        HStack(spacing: 24) {
                            Icon("game-controller", size: 36).foregroundStyle(Theme.accent)
                                .frame(width: 72, height: 72)
                                .background(RoundedRectangle(cornerRadius: 16).fill(Theme.surface))
                            VStack(alignment: .leading, spacing: 8) {
                                Text(verbatim: "\(f.name) · \(f.model)").font(Theme.display(34, 640)).tracking(-0.7)
                                Text(verbatim: f.ready ? PSText.on : PSText.standby).font(Theme.mono(17)).foregroundStyle(Theme.muted)
                            }
                            Spacer()
                            Text(PSText.pair).font(Theme.sans(22, .semibold)).foregroundStyle(Theme.accentLight)
                        }
                        .padding(.horizontal, 32)
                        .frame(height: 120)
                        .overlay(RoundedRectangle(cornerRadius: 22, style: .continuous).strokeBorder(Theme.accent.opacity(0.6), lineWidth: 2))
                    }
                    .buttonStyle(GlassButton(radius: 22, scale: 1.04, fill: Theme.accentFill.opacity(0.14)))
                }
                ForEach(list) { found in
                    Button { pick(found) } label: {
                        HStack(spacing: 24) {
                            Icon("monitor", size: 36).foregroundStyle(Theme.accent)
                                .frame(width: 72, height: 72)
                                .background(RoundedRectangle(cornerRadius: 16).fill(Theme.surface))
                            VStack(alignment: .leading, spacing: 8) {
                                Text(found.name).font(Theme.display(34, 640)).tracking(-0.7)
                                Text(resolving == found.id ? "Recherche de son adresse…" : "Annoncé par KyberNow Station")
                                    .font(Theme.mono(17)).foregroundStyle(Theme.muted)
                            }
                            Spacer()
                            Text("Ajouter").font(Theme.sans(22, .semibold)).foregroundStyle(Theme.accentLight)
                        }
                        .padding(.horizontal, 32)
                        .frame(height: 120)
                        .overlay(RoundedRectangle(cornerRadius: 22, style: .continuous).strokeBorder(Theme.accent.opacity(0.6), lineWidth: 2))
                    }
                    .buttonStyle(GlassButton(radius: 22, scale: 1.04, fill: Theme.accentFill.opacity(0.14)))
                }
                Text("Un ordinateur n'apparaît pas ? Il doit être allumé, sur le même réseau, avec KyberNow Station en marche. Par VPN, passez par l'adresse.")
                    .font(Theme.sans(21)).foregroundStyle(Theme.muted).lineSpacing(7)
                    .frame(maxWidth: 860, alignment: .leading)
                Spacer(minLength: 0)
            }
        }
    }

    private func pick(_ found: Discovery.Found) {
        resolving = found.id
        Task {
            let c = await Discovery.resolve(found)
            // Quittée entre-temps : une adresse trouvée après n'ouvre plus rien.
            guard resolving == found.id else { return }
            resolving = nil
            candidate = c
        }
    }
}

/// Le compte de l'ordinateur : tapé à l'écran ou au clavier de l'iPhone (tvOS
/// propose la saisie sur l'iPhone à proximité, et le Trousseau).
private struct LoginForm: View {
    let candidate: Candidate
    let cancel: () -> Void
    @EnvironmentObject private var app: AppModel
    @State private var username = ""
    @State private var password = ""
    /// La page quittée, la réponse qui arrive ne compte plus.
    @State private var turn = AskTurn()
    @State private var checking = false
    @State private var error: String?
    @State private var seen: String?
    /// L'empreinte vue, à comparer une fois avec Admin : le mot de passe ne part que vers elle.
    @State private var compare: String?
    @State private var compared: String?

    var body: some View {
        // Une seule page : passer de la comparaison au formulaire n'est pas la quitter.
        ZStack(alignment: .topLeading) { if let compare {
            TVCompare(name: candidate.name, fingerprint: compare, words: Ecran.link("start.checkComputer.lookAtAdminOnThe")) {
                compared = compare
                self.compare = nil
                add()
            } different: {
                (password, self.compare) = ("", nil)
                error = Ecran.link("start.wrongComputer.thisIsntTheComputerYou")
            }
        } else { form } }
        .onDisappear { turn.leave() }
    }

    private var form: some View {
        VStack(alignment: .leading, spacing: 26) {
            (French.elides(candidate.name) ? Text("Le compte d'\(candidate.name)") : Text("Le compte de \(candidate.name)"))
                .font(Theme.display(48, 640)).tracking(-48 * 0.03)
            Text("Celui choisi à l'installation de KyberNow Station sur cet ordinateur.")
                .font(Theme.sans(22)).foregroundStyle(Theme.text2)
            field(String(localized: "Identifiant")) {
                TextField("Identifiant", text: $username)
                    .textContentType(.username)
                    .autocorrectionDisabled()
                    .textInputAutocapitalization(.never)
            }
            field(String(localized: "Mot de passe")) {
                SecureField("Mot de passe", text: $password)
                    .textContentType(.password)
            }
            HStack(spacing: 18) {
                Icon("device-mobile", size: 34).foregroundStyle(Theme.accent)
                Text("Une notification s'affiche sur votre iPhone : tapez avec son clavier, ou remplissez d'un geste avec le Trousseau.")
                    .font(Theme.sans(20)).foregroundStyle(Theme.text2).lineSpacing(6)
            }
            .padding(.horizontal, 24).padding(.vertical, 18)
            .frame(width: 760, alignment: .leading)
            .background(RoundedRectangle(cornerRadius: 16).fill(Color.white.opacity(0.04)))
            if let error {
                Text(error).font(Theme.sans(21)).foregroundStyle(Theme.dangerText)
            }
            HStack(spacing: 20) {
                Button(action: add) { checking ? Text("Vérification…") : Text("Ajouter \(candidate.name)") }
                    .buttonStyle(PrimaryButton(height: 72, fontSize: 25))
                    .disabled(username.isEmpty || password.isEmpty || checking)
                Button("Annuler", action: cancel)
                    .buttonStyle(ChoiceButton(selected: false, height: 72, light: true))
            }
        }
        .task {
            seen = await ConsoleClient(host: candidate.address, port: candidate.port, username: "", password: "", fingerprint: nil).probeFingerprint()
        }
    }

    private func field<F: View>(_ label: String, @ViewBuilder _ content: () -> F) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(label).font(Theme.sans(19)).foregroundStyle(Theme.muted)
            content()
                .font(Theme.sans(27))
                .frame(width: 760)
        }
    }

    private func add() {
        checking = true
        error = nil
        let mine = turn.ask()
        Task {
            defer { checking = false }
            // L'empreinte annoncée (Bonjour, lien) doit être celle vue.
            if let expected = candidate.expected, let seen, expected.lowercased() != seen.lowercased() {
                error = String(localized: "Le certificat de la Station ne correspond pas à l'annonce : ce n'est peut-être pas votre ordinateur.")
                return
            }
            guard let compared else {
                if seen == nil { seen = await ConsoleClient(host: candidate.address, port: candidate.port, username: "", password: "", fingerprint: nil).probeFingerprint() }
                if let seen, candidate.expected.map({ Fingerprint.same($0, seen) }) ?? true { compare = seen }
                else { error = Ecran.link(seen == nil ? "start.address.nothingAnswersAtThisAddress" : "start.wrongComputer.thisIsntTheComputerYou") }
                return
            }
            let console = ConsoleClient(host: candidate.address, port: candidate.port, username: username, password: password, fingerprint: compared)
            do {
                let info = try await console.info()
                // Page quittée pendant la vérification : rien ne s'ajoute.
                guard turn.current(mine) else { return }
                if let known = app.store.same(compared) {
                    // Déjà là : il prend cette adresse et ce compte, et garde ses réglages.
                    _ = app.store.renew(known, address: candidate.address, port: candidate.port, username: username, password: password, byCode: false)
                    app.selected = known.id
                } else {
                    var host = Host(name: info.hostname ?? candidate.name, address: candidate.address, consolePort: candidate.port, username: username)
                    host.consoleFingerprint = compared
                    app.store.add(host, password: password)
                    app.selected = host.id
                    app.welcome.paired(host)
                }
                app.screen = .home
            } catch ConsoleError.http(401, _) {
                error = String(localized: "Identifiant ou mot de passe refusé.")
            } catch {
                self.error = error.localizedDescription
            }
        }
    }
}

// MARK: - Code à l'écran

/// On choisit l'ordinateur, puis il demande l'accord : le code part à lui seul
/// (PairOne.swift). Une demande refusée ou expirée ne repart pas sans un geste.
private struct CodePane: View {
    @EnvironmentObject private var app: AppModel
    @EnvironmentObject private var discovery: Discovery
    @StateObject private var pair = PairOne()
    @State private var now = Date()
    /// QR code d'Admin de l'ordinateur choisi.
    @State private var adminQR: CGImage?
    /// La liste change toute seule : un appui parti trop tôt viserait un autre ordinateur.
    @State private var gate = ListGate()
    @FocusState private var focus: Target?
    private let tick = Timer.publish(every: 1, on: .main, in: .common).autoconnect()

    private enum Target: Hashable { case again, cancel, computer(String) }

    var body: some View {
        Group {
            if case let .compare(print) = pair.step {
                TVCompare(name: name, fingerprint: print, words: Ecran.link("start.checkComputer.lookAtAdminOnThe")) { pair.same() } different: { pair.different() }
            } else if pair.step == .choosing { list } else { request }
        }
        .onReceive(tick) { now = $0 }
        .onAppear {
            pair.asks = !app.store.demo
            pair.accepted = { c, username, password, fingerprint in await added(c, username, password, fingerprint) }
            if let c = app.adding { app.adding = nil; ask(c) }
        }
        .onDisappear { pair.back() }
        // Retour pendant la recherche de l'adresse l'arrête, et laisse sur la liste.
        .onExitCommand { if pair.resolving != nil { pair.back() } else { app.screen = .home } }
        .onChange(of: found.map(\.id), initial: true) { _, ids in gate.show(ids) }
        .tvKeepsFocus($focus, first, takes: true)
    }

    private var found: [Discovery.Found] {
        #if DEBUG
        if app.store.demo { return ["PC du salon", "PC du bureau d'à côté"].map { .init(id: $0, name: $0, fingerprint: nil, endpoint: .hostPort(host: "192.0.2.40", port: 9443)) } }
        #endif
        return discovery.found
    }

    /// Dans la liste, le focus est à la personne ; pendant une demande, au geste qui reste.
    private var first: Target? {
        switch pair.step {
        case .choosing, .compare: nil
        case .waiting, .wrong: .cancel
        case .declined, .expired, .refused: .again
        }
    }

    // MARK: Choisir

    private var list: some View {
        VStack(alignment: .leading, spacing: 28) {
            HStack(spacing: 14) {
                Theme.eyebrow(String(localized: "Appairage par code"))
                WaitingDots()
            }
            Text("Choisissez l'ordinateur").font(Theme.display(48, 640)).tracking(-48 * 0.03)
            Text("Il recevra le code, et lui seul.").font(Theme.sans(23)).foregroundStyle(Theme.muted)
            if found.isEmpty {
                Text("Rien de nouveau pour l'instant.").font(Theme.sans(23)).foregroundStyle(Theme.muted)
            }
            ForEach(found.prefix(4)) { f in
                Button { gate.run { choose(f) } } label: {
                    HStack(spacing: 24) {
                        Icon("monitor", size: 36).foregroundStyle(Theme.accent)
                            .frame(width: 72, height: 72)
                            .background(RoundedRectangle(cornerRadius: 16).fill(Theme.surface))
                        VStack(alignment: .leading, spacing: 8) {
                            Text(f.name).font(Theme.display(34, 640)).tracking(-0.7).lineLimit(1)
                            Text(pair.resolving == f.id ? "Recherche de son adresse…" : "Annoncé par KyberNow Station")
                                .font(Theme.mono(17)).foregroundStyle(Theme.muted)
                        }
                        Spacer()
                    }
                    .padding(.horizontal, 32)
                    .frame(height: 120)
                }
                .buttonStyle(GlassButton(radius: 22, scale: 1.04, fill: Theme.accentFill.opacity(0.14)))
                .focused($focus, equals: .computer(f.id))
            }
            Spacer(minLength: 0)
        }
    }

    /// Celui qui était montré au moment de l'appui.
    private func choose(_ f: Discovery.Found) {
        #if DEBUG
        if app.store.demo { return ask(Candidate(name: f.name, address: "192.0.2.40", port: 9443, expected: nil)) }
        #endif
        pair.choose(f.id) {
            let c = await Discovery.resolve(f)
            if let c { show(c) }
            return c
        }
    }

    private func ask(_ c: Candidate) {
        show(c)
        pair.ask(c)
    }

    private func show(_ c: Candidate) {
        adminQR = CoreAddress.adminURL(host: c.address, port: Int(c.port)).flatMap { Share.qrImage(for: $0.absoluteString) }
    }

    // MARK: Demander

    private var name: String { pair.chosen?.name ?? "" }

    private var request: some View {
        HStack(alignment: .top, spacing: 60) {
            VStack(alignment: .leading, spacing: 26) {
                paneTitle(name, String(localized: "Acceptez ce code sur l'ordinateur"))
                // Toujours entier : la chasse fixe de Martian Mono est large.
                Text(verbatim: pair.code.isEmpty ? "••• •••" : "\(pair.code.prefix(3)) \(pair.code.suffix(3))")
                    .font(Theme.mono(112, .medium))
                    .tracking(112 * 0.04)
                    .lineLimit(1)
                    .minimumScaleFactor(0.5)
                    .fixedSize(horizontal: false, vertical: true)
                    .foregroundStyle(pair.step == .waiting ? Theme.neonCore : Theme.faint)
                    .shadow(color: pair.step == .waiting ? Theme.accent : .clear, radius: 14)
                    .padding(.vertical, 10)
                    .accessibilityLabel("Code \(pair.code)")
                VStack(alignment: .leading, spacing: 14) {
                    step(1, String(localized: "Sur l'ordinateur, ouvrez KyberNow Admin (icône KyberNow Station près de l'horloge)."))
                    step(2, String(localized: "Appareils Link › « \(deviceName) » demande l'accès › Accepter."))
                    step(3, String(localized: "C'est tout : l'Apple TV reçoit son propre accès, révocable à tout moment."))
                }
                Spacer(minLength: 0)
                HStack(spacing: 14) {
                    if let trouble {
                        Icon("warning", size: 24).foregroundStyle(Theme.warn)
                        Text(trouble).font(Theme.sans(20)).foregroundStyle(Theme.warnText)
                            .fixedSize(horizontal: false, vertical: true)
                    } else {
                        WaitingDots()
                        Text("En attente de votre accord sur \(name)…").font(Theme.sans(21)).foregroundStyle(Theme.muted)
                            .fixedSize(horizontal: false, vertical: true)
                        Text("valable \(remaining)").font(Theme.mono(18)).foregroundStyle(Theme.faint)
                            .fixedSize()
                    }
                }
                HStack(spacing: 18) {
                    if first == .again {
                        Button { pair.again() } label: { Text(verbatim: Ecran.link("start.compareCode.askForANewCode")) }
                            .buttonStyle(PrimaryButton(height: 72, fontSize: 25))
                            .focused($focus, equals: .again)
                    }
                    Button {
                        let from = pair.chosen?.name
                        pair.back()
                        if let f = found.first(where: { $0.name == from }) ?? found.first { focus = .computer(f.id) }
                    } label: {
                        Text(verbatim: Ecran.link("start.common.cancel")).font(Theme.sans(25, .medium)).padding(.horizontal, 28).frame(height: 72)
                    }
                    .buttonStyle(GlassButton(radius: 18))
                    .focused($focus, equals: .cancel)
                }
            }
            VStack(spacing: 18) {
                if let qr = adminQR {
                    Image(decorative: qr, scale: 1)
                        .interpolation(.none)
                        .resizable()
                        .frame(width: 216, height: 216)
                        .padding(22)
                        .background(RoundedRectangle(cornerRadius: 22).fill(Theme.text))
                }
                Text("Ou ouvrez KyberNow Admin depuis votre téléphone")
                    .font(Theme.sans(19)).foregroundStyle(Theme.muted)
                    .multilineTextAlignment(.center)
            }
            .frame(width: 300)
            .frame(maxHeight: .infinity)
        }
    }

    /// Chaque refus a sa vraie raison.
    private var trouble: String? {
        switch pair.step {
        case .choosing, .waiting, .compare: nil
        case .declined: String(localized: "\(name) a refusé l'accès.")
        case .expired: PairText.expired + ". " + PairText.expiredHelp(name)
        case .wrong: String(localized: "\(name) ne présente pas le certificat annoncé : ce n'est peut-être pas votre ordinateur. Rien n'a été gardé.")
        case .refused(.noCodes): String(localized: "La Station de \(name) n'accepte pas encore les codes : mettez-la à jour sur l'ordinateur, ou passez par son identifiant.")
        case .refused(.tooMany): PairText.tooMany
        case .refused(.silent): String(localized: "Rien ne répond sur \(name). Vérifiez qu'il est allumé, sur le même réseau.")
        case let .refused(.said(why)): why
        }
    }

    private func added(_ c: Candidate, _ username: String, _ password: String, _ fingerprint: String?) async {
        // Déjà là, reconnu à son empreinte : il prend le nouvel accès et garde ses réglages.
        if let known = app.store.same(fingerprint) {
            _ = app.store.renew(known, address: c.address, port: c.port, username: username, password: password, byCode: true)
            app.selected = known.id
        } else {
            let info = try? await ConsoleClient(host: c.address, port: c.port, username: username, password: password, fingerprint: fingerprint).info()
            // Accepté, il est ajouté ; mais la page quittée entre-temps, l'écran ne bouge plus.
            var host = Host(name: info?.hostname ?? c.name, address: c.address, consolePort: c.port, username: username)
            host.consoleFingerprint = fingerprint
            // Compte créé par Admin pour cette Apple TV, à l'accord.
            host.pairedByCode = true
            app.store.add(host, password: password)
            if app.screen == .addHost { app.selected = host.id }
            app.welcome.paired(host)
        }
        if app.screen == .addHost { app.screen = .home }
    }

    private var deviceName: String { UIDevice.current.name }

    private var remaining: String {
        let s = max(0, Int(pair.expires.timeIntervalSince(now)))
        return "\(s / 60) min \(String(format: "%02d", s % 60))"
    }

    private func step(_ n: Int, _ text: String) -> some View {
        HStack(alignment: .top, spacing: 12) {
            Text(verbatim: "\(n).").font(Theme.sans(23, .semibold)).foregroundStyle(Theme.accent)
            Text(text).font(Theme.sans(23)).foregroundStyle(Theme.text2).lineSpacing(6)
                .fixedSize(horizontal: false, vertical: true)
        }
    }
}

// MARK: - Avec un compte d'ami

/// Un ordinateur du réseau qu'un ami prête : on le choisit, puis son
/// identifiant et son mot de passe (clavier tvOS ou de l'iPhone).
private struct FriendPane: View {
    @EnvironmentObject private var discovery: Discovery
    @State private var invite: LendInvite?
    @State private var resolving: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 28) {
            if let invite {
                FriendAccountForm(invite: invite) { self.invite = nil }
            } else {
                HStack(spacing: 14) {
                    Theme.eyebrow(LendText.withFriendAccount)
                    WaitingDots()
                }
                Text("Trouvé autour de vous").font(Theme.display(48, 640)).tracking(-48 * 0.03)
                if discovery.found.isEmpty {
                    Text("Rien de nouveau pour l'instant.").font(Theme.sans(23)).foregroundStyle(Theme.muted)
                }
                ForEach(discovery.found) { found in
                    Button { pick(found) } label: {
                        HStack(spacing: 24) {
                            Icon("monitor", size: 36).foregroundStyle(Theme.accent)
                                .frame(width: 72, height: 72)
                                .background(RoundedRectangle(cornerRadius: 16).fill(Theme.surface))
                            VStack(alignment: .leading, spacing: 8) {
                                Text(found.name).font(Theme.display(34, 640)).tracking(-0.7)
                                Text(resolving == found.id ? "Recherche de son adresse…" : "Annoncé par KyberNow Station")
                                    .font(Theme.mono(17)).foregroundStyle(Theme.muted)
                            }
                            Spacer()
                        }
                        .padding(.horizontal, 32)
                        .frame(height: 120)
                    }
                    .buttonStyle(GlassButton(radius: 22, scale: 1.04, fill: Theme.accentFill.opacity(0.14)))
                }
                Spacer(minLength: 0)
            }
        }
    }

    private func pick(_ found: Discovery.Found) {
        resolving = found.id
        Task {
            let c = await Discovery.resolve(found)
            // Quittée entre-temps : une adresse trouvée après n'ouvre plus rien.
            guard resolving == found.id else { return }
            resolving = nil
            if let c { invite = LendInvite(host: c.address, port: c.port, fingerprint: c.expected, login: "") }
        }
    }
}

// MARK: - Adresse

private struct AddressPane: View {
    @EnvironmentObject private var app: AppModel
    @State private var address = ""
    @State private var port = ""
    @State private var candidate: Candidate?
    /// Une console cherchée à l'adresse (1,5 s), avant la Station.
    /// La page quittée, la réponse qui arrive ne compte plus.
    @State private var turn = AskTurn()
    @State private var looking = false
    /// Une adresse seule (sans port d'Admin) où rien n'a répondu.
    @State private var nothing = false

    private var host: String { address.trimmingCharacters(in: .whitespaces) }
    /// Une adresse IPv4 : une console y est peut-être (la PlayStation ne parle qu'en IPv4).
    private var consoleAddress: Bool { IPv4Address(host) != nil }

    var body: some View {
        VStack(alignment: .leading, spacing: 26) {
            if let candidate {
                LoginForm(candidate: candidate) { self.candidate = nil }
            } else {
                paneTitle(String(localized: "VPN, autre réseau"), String(localized: "Son adresse et son port"))
                Text("Affichés dans KyberNow Admin, Appareils Link › « Ajouter un appareil ». Le port a été tiré au hasard à l'installation.")
                    .font(Theme.sans(22)).foregroundStyle(Theme.text2).lineSpacing(7)
                    .frame(maxWidth: 860, alignment: .leading)
                Text(PSText.addressHelp).font(Theme.sans(20)).foregroundStyle(Theme.muted)
                    .frame(maxWidth: 860, alignment: .leading)
                HStack(spacing: 20) {
                    VStack(alignment: .leading, spacing: 10) {
                        Text("Adresse ou nom").font(Theme.sans(19)).foregroundStyle(Theme.muted)
                        TextField(String("10.8.0.12"), text: $address)
                            .font(Theme.mono(26))
                            .keyboardType(.URL)
                            .autocorrectionDisabled()
                            .textInputAutocapitalization(.never)
                            .frame(width: 560)
                    }
                    VStack(alignment: .leading, spacing: 10) {
                        Text("Port d'Admin").font(Theme.sans(19)).foregroundStyle(Theme.muted)
                        TextField(String("31877"), text: $port)
                            .font(Theme.mono(26))
                            .keyboardType(.numberPad)
                            .frame(width: 220)
                    }
                }
                if nothing {
                    Text(PSText.unreachable).font(Theme.sans(21)).foregroundStyle(Theme.warnText)
                }
                Spacer(minLength: 0)
                HStack(spacing: 20) {
                    Button { go() } label: { looking ? Text(PSText.connecting) : Text("Continuer") }
                        .buttonStyle(PrimaryButton(height: 72, fontSize: 25))
                        .disabled(host.isEmpty || (UInt16(port) == nil && !consoleAddress) || looking)
                    Text("Ensuite : le compte de l'ordinateur.").font(Theme.sans(20)).foregroundStyle(Theme.muted)
                }
            }
        }
        .onDisappear { turn.leave() }
    }

    /// Une console et une Station cherchées à cette adresse : une console qui
    /// répond ouvre son association (adresse retenue) ; sinon la Station,
    /// comme avant ; une adresse seule où rien ne répond : « Console injoignable. ».
    private func go() {
        nothing = false
        let a = host
        let p = UInt16(port)
        guard consoleAddress else {
            if let p { candidate = Candidate(name: a, address: a, port: p, expected: nil) }
            return
        }
        looking = true
        let mine = turn.ask()
        Task {
            // La découverte en direct répond aussi pour les consoles du réseau local : seule celle de cette adresse compte.
            let list = await Task.detached(priority: .userInitiated) { PlayStation.search(direct: [a], wait: 1500) }.value
            looking = false
            guard turn.current(mine) else { return }
            if let console = list.first(where: { $0.address == a }) {
                app.playstation.remember(address: a, found: console)
                app.screen = .consolePair(AppModel.PairRequest(hostID: console.hostID, fromAdd: true))
            } else if let p {
                candidate = Candidate(name: a, address: a, port: p, expected: nil)
            } else {
                nothing = true
            }
        }
    }
}
