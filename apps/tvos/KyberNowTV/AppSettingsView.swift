// Réglages de l'app (docs/link-ui.md, « Réglages de l'app ») : ce qui vaut
// sur cette Apple TV pour tous les ordinateurs : iCloud, langue, test des
// manettes, clavier branché, à propos (version, « Envoyer le journal »), et
// ce que l'Apple TV sait faire (écran, décodage, sortie du son). Les réglages
// de connexion, eux, vont par ordinateur (SettingsView).

import AVFoundation
import KyberKit
import SwiftUI

struct AppSettingsView: View {
    @EnvironmentObject private var app: AppModel
    @EnvironmentObject private var cloud: CloudSync
    @EnvironmentObject private var pads: GamepadBridge
    /// Comptes KyberNow (Accounts.swift).
    @EnvironmentObject private var accounts: AccountStore
    @ObservedObject private var prefs = Preferences.shared
    /// Langue choisie ici ; celle du lancement reste affichée jusqu'à la relance.
    @State private var language = LanguageChoice.current
    private static let launchLanguage = LanguageChoice.current
    @State private var route = AudioRoute.current
    /// « Envoyer le journal » : le panneau du QR code, ouvert.
    @State private var journal: JournalSend?
    /// « Voir les raccourcis » : la liste, à l'écran entier.
    @State private var shortcuts: ShortcutSheet?
    @FocusState private var focus: Target?
    /// Le focus est arrivé une première fois à sa place ; ensuite, il est à la personne.
    @State private var arrived = false
    @State private var last: Target?

    enum Target: Hashable { case back, row(String) }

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

            // La liste défile sous le titre : elle tient plus qu'un écran.
            ScrollView(.vertical, showsIndicators: false) {
                VStack(alignment: .leading, spacing: 14) {
                    Text("Réglages de l'app").font(Theme.display(64, 660)).tracking(-64 * 0.035)
                    Text("Pour tous vos ordinateurs, sur cette Apple TV. L'image, le son et les commandes se règlent par ordinateur.")
                        .font(Theme.sans(22)).foregroundStyle(Theme.muted)
                        .fixedSize(horizontal: false, vertical: true)
                        .padding(.bottom, 18)
                    accountsRow
                    replayRow
                    icloudRow
                    languageRow
                    padsRow
                    // Raccourcis (docs/link-ui.md, « Raccourcis ») : la liste, et le rappel de chaque session.
                    shortcutsRow
                    shortcutsReminderRow
                    // « Réglage du HDR » : seulement sur un téléviseur HDR ; les valeurs sont celles du téléviseur.
                    if app.screenHDR { calibrationRow }
                    keyboardRow
                    versionRow
                    journalRow
                }
                .focusSection()
                .frame(width: 1040, alignment: .leading)
                .padding(.leading, 96).padding(.top, 170).padding(.bottom, 80)
            }
            // De la place à droite : la ligne choisie grossit, elle n'est plus rognée.
            .frame(width: 1040 + 96 + 60, alignment: .leading)

            deviceCard
                .frame(width: 1920 - 1040 - 96 - 96 - 60)
                .padding(.leading, 96 + 1040 + 60).padding(.top, 290)
        }
        .overlay {
            if let journal {
                JournalPanel(send: journal) { self.journal = nil }
            }
        }
        .frame(width: 1920, height: 1080, alignment: .topLeading)
        .ignoresSafeArea()
        .defaultFocus($focus, .row("icloud"))
        .tvKeepsFocus($focus, shortcuts == nil && journal == nil ? .row("icloud") : nil, takes: !arrived) { last }
        .onChange(of: focus) { _, now in
            guard let now else { return }
            if now == .row("icloud") { arrived = true }
            if arrived { last = now }
        }
        .onExitCommand { if journal == nil, shortcuts == nil { app.screen = .home } }
        .fullScreenCover(isPresented: Binding(get: { shortcuts != nil }, set: { if !$0 { closeShortcuts() } })) {
            if let shortcuts { ShortcutsScreenTV(sheet: shortcuts, close: closeShortcuts) }
        }
        .onReceive(NotificationCenter.default.publisher(for: AVAudioSession.routeChangeNotification).receive(on: RunLoop.main)) { _ in
            route = AudioRoute.current
        }
    }

    // MARK: Lignes

    private var icloudRow: some View {
        let n = cloud.hosts.count
        // « Ordinateurs et consoles » (link-ui) : les comptes PlayStation et leurs consoles suivent aussi.
        let scope = String(localized: "Ordinateurs et consoles")
        let detail = !prefs.icloudSync ? String(localized: "Vos ordinateurs et leurs accès suivent votre Mac et votre compte iCloud.")
            : n == 0 ? String(localized: "Aucun ordinateur dans iCloud pour l'instant.")
            : n == 1 ? String(localized: "1 ordinateur dans iCloud.")
            : String(localized: "\(n) ordinateurs dans iCloud.")
        let note = "\(scope) · \(detail)"
        return Button {
            prefs.icloudSync.toggle()
            // Activée : ceux déjà publiés arrivent tout de suite.
            if prefs.icloudSync { for c in cloud.hosts { _ = app.addFromCloud(c) } }
        } label: {
            HStack(spacing: 24) {
                label(String(localized: "Synchroniser avec iCloud"), note)
                Toggle2(on: prefs.icloudSync)
            }
            .padding(.horizontal, 24).padding(.vertical, 10)
            .frame(minHeight: 88)
        }
        .buttonStyle(GlassButton(radius: 18, scale: 1.03, fill: Color.white.opacity(0.04)))
        .focused($focus, equals: .row("icloud"))
        .accessibilityValue(prefs.icloudSync ? Text("Activé") : Text("Désactivé"))
    }

    // Langue de l'app (docs/i18n.md) : prise en compte à la relance.
    private var languageRow: some View {
        HStack(spacing: 24) {
            label(String(localized: "Langue"),
                  language == Self.launchLanguage ? String(localized: "Auto : la langue de l'Apple TV ; pour KyberNow Link seulement") : String(localized: "Relancez KyberNow Link pour changer de langue."),
                  noteColor: language == Self.launchLanguage ? Theme.muted : Theme.warnText)
            HStack(spacing: 8) {
                ForEach(LanguageChoice.allCases) { choice in
                    Button(choice.label) {
                        language = choice
                        LanguageChoice.current = choice
                    }
                    .buttonStyle(ChoiceButton(selected: language == choice, height: 60, light: true))
                    .focused($focus, equals: .row("language.\(choice.rawValue)"))
                }
            }
            .fixedSize()
            .focusSection()
        }
        .padding(.horizontal, 24).padding(.vertical, 10)
        .frame(minHeight: 88)
        .background(RoundedRectangle(cornerRadius: 18, style: .continuous).fill(Color.white.opacity(0.04)))
    }

    /// « Comptes » : les comptes de cette Apple TV, « Ajouter un compte », « Se déconnecter ».
    private var accountsRow: some View {
        let names = accounts.accounts.map(\.displayName)
        let note = names.isEmpty ? AccountText.none : names.joined(separator: ", ")
        return Button { app.showAccounts() } label: {
            HStack(spacing: 24) {
                label(AccountText.section, note)
                Icon("arrow-right", size: 22, bold: true).foregroundStyle(Theme.faint)
            }
            .padding(.horizontal, 24).padding(.vertical, 10)
            .frame(minHeight: 88)
        }
        .buttonStyle(GlassButton(radius: 18, scale: 1.03, fill: Color.white.opacity(0.04)))
        .focused($focus, equals: .row("accounts"))
    }

    /// « Revoir l'accueil » : l'accueil du premier lancement, rejoué (Welcome.swift).
    private var replayRow: some View {
        Button { app.welcome.replay() } label: {
            HStack(spacing: 24) {
                Text(WelcomeText.replay).font(Theme.sans(24, .medium)).foregroundStyle(Theme.text)
                    .frame(maxWidth: .infinity, alignment: .leading)
                Icon("arrow-right", size: 22, bold: true).foregroundStyle(Theme.faint)
            }
            .padding(.horizontal, 24).padding(.vertical, 10)
            .frame(minHeight: 88)
        }
        .buttonStyle(GlassButton(radius: 18, scale: 1.03, fill: Color.white.opacity(0.04)))
        .focused($focus, equals: .row("welcome"))
    }

    private var padsRow: some View {
        Button { app.showGamepads(from: .appSettings) } label: {
            HStack(spacing: 24) {
                label(String(localized: "Tester les manettes"), padsSummary)
                Icon("arrow-right", size: 22, bold: true).foregroundStyle(Theme.faint)
            }
            .padding(.horizontal, 24).padding(.vertical, 10)
            .frame(minHeight: 88)
        }
        .buttonStyle(GlassButton(radius: 18, scale: 1.03, fill: Color.white.opacity(0.04)))
        .focused($focus, equals: .row("pads"))
    }

    private var calibrationRow: some View {
        let calibrated = HDRCalibrationStore.ScreenRef.current().map { HDRCalibrationStore.luminance(for: $0).calibrated } ?? false
        return Button { app.showCalibration(from: .appSettings) } label: {
            HStack(spacing: 24) {
                label(HDRText.calibration, HDRText.calibrationState(calibrated))
                Icon("arrow-right", size: 22, bold: true).foregroundStyle(Theme.faint)
            }
            .padding(.horizontal, 24).padding(.vertical, 10)
            .frame(minHeight: 88)
        }
        .buttonStyle(GlassButton(radius: 18, scale: 1.03, fill: Color.white.opacity(0.04)))
        .focused($focus, equals: .row("hdrCalibration"))
    }

    private var padsSummary: String {
        let n = pads.pads.count
        let waiting = pads.pads.filter(\.waiting).count
        var text = LinkText.controllers(n)
        if waiting > 0 { text += " " + String(localized: "(\(waiting) en attente : quatre au plus sur l'ordinateur)") }
        if pads.remoteConnected { text += ", " + String(localized: "1 télécommande") }
        return text
    }

    /// « Voir les raccourcis » : toute la liste (télécommande, manette, partie PlayStation).
    private var shortcutsRow: some View {
        let texts = Shortcuts.texts(.settings(.appletv))
        // En dessous, comment l'ouvrir en session : « Retour : menu et raccourcis ».
        let how = Shortcuts.reminder(ShortcutContext(device: .appletv, session: true, backMenu: prefs.menuBack, combo: prefs.menuCombo), always: true)
        return Button { shortcuts = Shortcuts.sheet(.settings(.appletv)) } label: {
            HStack(spacing: 24) {
                label(texts.see, how?.text ?? texts.entry)
                Icon("question", size: 26).foregroundStyle(Theme.faint)
            }
            .padding(.horizontal, 24).padding(.vertical, 10)
            .frame(minHeight: 88)
        }
        .buttonStyle(GlassButton(radius: 18, scale: 1.03, fill: Color.white.opacity(0.04)))
        .focused($focus, equals: .row("shortcuts"))
    }

    private func closeShortcuts() {
        shortcuts = nil
        focus = .row("shortcuts")
    }

    /// « Rappel à chaque session » : l'avis bref de l'arrivée de la première image.
    private var shortcutsReminderRow: some View {
        let texts = Shortcuts.texts(.settings(.appletv))
        return Button { prefs.shortcutsReminder.toggle() } label: {
            HStack(spacing: 24) {
                label(texts.reminder, texts.reminderHelp)
                Toggle2(on: prefs.shortcutsReminder)
            }
            .padding(.horizontal, 24).padding(.vertical, 10)
            .frame(minHeight: 88)
        }
        .buttonStyle(GlassButton(radius: 18, scale: 1.03, fill: Color.white.opacity(0.04)))
        .focused($focus, equals: .row("shortcutsReminder"))
        .accessibilityValue(prefs.shortcutsReminder ? Text("Activé") : Text("Désactivé"))
    }

    /// Clavier branché : « Clavier Apple ISO », qui décrit le clavier, pas
    /// l'ordinateur (docs/link-ui.md, « Réglages de l'app » › Clavier).
    private var keyboardRow: some View {
        Button { prefs.appleISOKeyboard.toggle() } label: {
            HStack(spacing: 24) {
                label(KeyboardText.appleISO, KeyboardText.appleISOHelp)
                Toggle2(on: prefs.appleISOKeyboard)
            }
            .padding(.horizontal, 24).padding(.vertical, 10)
            .frame(minHeight: 88)
        }
        .buttonStyle(GlassButton(radius: 18, scale: 1.03, fill: Color.white.opacity(0.04)))
        .focused($focus, equals: .row("iso"))
        .accessibilityValue(prefs.appleISOKeyboard ? Text("Activé") : Text("Désactivé"))
    }

    /// « Envoyer le journal » : par un QR code que le téléphone scanne.
    private var journalRow: some View {
        Button {
            let send = JournalSend(relay: accounts.accounts.first?.relay)
            journal = send
            send.start()
        } label: {
            HStack(spacing: 24) {
                label(JournalText.send, JournalText.helpTV)
                Icon("arrow-right", size: 22, bold: true).foregroundStyle(Theme.faint)
            }
            .padding(.horizontal, 24).padding(.vertical, 10)
            .frame(minHeight: 88)
        }
        .buttonStyle(GlassButton(radius: 18, scale: 1.03, fill: Color.white.opacity(0.04)))
        .focused($focus, equals: .row("journal"))
    }

    private var versionRow: some View {
        let info = Bundle.main.infoDictionary
        let version = info?["CFBundleShortVersionString"] as? String ?? "—"
        let build = info?["CFBundleVersion"] as? String ?? ""
        return HStack(spacing: 24) {
            label(JournalText.version, String(localized: "KyberNow Link pour l'Apple TV"))
            Text(verbatim: build.isEmpty ? version : "\(version) (\(build))").font(Theme.mono(19)).foregroundStyle(Theme.text2)
        }
        .padding(.horizontal, 24).padding(.vertical, 10)
        .frame(minHeight: 88)
        .background(RoundedRectangle(cornerRadius: 18, style: .continuous).fill(Color.white.opacity(0.03)))
    }

    // MARK: Cette Apple TV

    /// Ce que l'Apple TV sait faire : les profils s'y adaptent.
    private var deviceCard: some View {
        let n = TVDisplay.native
        let caps = DecoderCapabilities.current
        return VStack(alignment: .leading, spacing: 18) {
            Theme.eyebrow(String(localized: "Cette Apple TV"))
            fact(String(localized: "Écran"), String(localized: "\(LinkFormat.dims(n.width, n.height)) à \(n.refresh) Hz"))
            fact(String(localized: "Décodage matériel"), caps.summary)
            fact(String(localized: "Texte net (4:4:4)"), caps.hevc444 ? String(localized: "décodé") : String(localized: "non décodé"))
            fact(String(localized: "Sortie du son"), "\(route.name) · \(route.channelsLabel)")
            fact(String(localized: "Retard mesuré de la sortie"), "\(route.latencyMs) ms", warn: route.isLate)
        }
        .padding(.horizontal, 32).padding(.vertical, 30)
        .frame(maxWidth: .infinity, alignment: .leading)
        .glass(26)
    }

    private func fact(_ title: String, _ value: String, warn: Bool = false) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(title).font(Theme.sans(18)).foregroundStyle(Theme.muted)
            Text(verbatim: value).font(Theme.mono(21)).foregroundStyle(warn ? Theme.warnText : Theme.text)
                .fixedSize(horizontal: false, vertical: true)
        }
    }

    private func label(_ title: String, _ note: String, noteColor: Color = Theme.muted) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(title).font(Theme.sans(24, .semibold)).foregroundStyle(Theme.text)
            Text(note).font(Theme.sans(17)).foregroundStyle(noteColor).lineLimit(2)
                .fixedSize(horizontal: false, vertical: true)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}
