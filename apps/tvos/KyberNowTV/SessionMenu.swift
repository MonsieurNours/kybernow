// Menu de session (maquette « 5 · En session ») : l'image recule, les
// statistiques du flux en haut (les seules mesures de la session, à la
// demande), les actions en bas : « Reprendre » et les départs à gauche, trois
// rubriques à droite, au-dessus ce que la session propose de régler
// (SessionMenuParts.swift). Tout est à un appui. Ouvert par le bouton Retour de la
// télécommande ou L1 + R1 + Start + Select ; pendant le menu, les manettes
// pilotent KyberNow et le jeu ne reçoit rien.

import AVKit
import KyberKit
import SwiftUI

struct SessionMenu: View {
    @ObservedObject var session: SessionController
    /// Le partage est observé à part : la liste des invités change avec le signe de vie, pas avec la session.
    @ObservedObject private var share: ShareHostModel
    /// Le prêt de l'ordinateur, observé à part comme le partage (demandes, code).
    @ObservedObject private var lend: LendHostModel
    @EnvironmentObject private var pads: GamepadBridge
    @ObservedObject private var prefs = Preferences.shared
    @State private var showPads = false
    @State private var typing = false
    @State private var sound = false
    /// Le choix d'un iPhone ou d'un iPad (Caméra de continuité).
    @State private var cameraPicker = false
    @State private var text = ""
    /// La liste des raccourcis, à l'écran entier (ligne « Raccourcis »).
    @State private var shortcuts: ShortcutSheet?
    @FocusState private var focus: Item?

    enum Item: Hashable { case resume, shortcuts, pads, sound, quality, qualityChoice(ShareQuality), screen, screenChoice(UInt32), mouse, padMouse, type, share, lend, record, disconnect, quit, restoreMode, hdr, pyrowave, autoTest, camera, soundClose, typeField }

    init(session: SessionController) {
        self.session = session
        _share = ObservedObject(wrappedValue: session.share)
        _lend = ObservedObject(wrappedValue: session.lend)
        _meter = ObservedObject(wrappedValue: session.meter)
    }

    /// Les mesures de chaque seconde (le menu se recalcule avec elles).
    @ObservedObject private var meter: SessionMeter

    var body: some View {
        ZStack(alignment: .topLeading) {
            // En haut : où l'on est, et la santé du flux.
            HStack(alignment: .top) {
                VStack(alignment: .leading, spacing: 10) {
                    // Un invité : son rôle au-dessus de « Invité sur {nom} » ; « Par le relais » à côté quand la session passe par lui.
                    HStack(spacing: 18) {
                        if session.isBorrower {
                            // Un ami : « Prêté par {hôte} » et le temps restant (« Encore 1 h 20 »).
                            TimelineView(.periodic(from: .now, by: 15)) { context in
                                Theme.eyebrow(LendText.lentBy(session.lendHost) + " · "
                                    + BorrowClock.label(until: session.loan?.until, notice: session.lendNotice, host: session.lendHost, now: context.date))
                            }
                        } else if session.isGuest {
                            Theme.eyebrow(ShareText.role(session.shareRole))
                        } else {
                            Theme.eyebrow(String(localized: "En session depuis \(minutesLabel)"))
                        }
                        if session.path.viaRelay { relayChip }
                    }
                    Text(session.title).font(Theme.display(60, 660)).tracking(-60 * 0.035).foregroundStyle(Theme.text)
                        .lineLimit(1).minimumScaleFactor(0.5)
                }
                Spacer(minLength: 24)
                VStack(alignment: .trailing, spacing: 10) {
                    Theme.eyebrow(String(localized: "Statistiques"))
                    statsStrip
                    // « Débit visé » (docs/link-ui.md, « Statistiques ») : le texte du cœur ; rien sans.
                    // L'Apple TV n'a pas de courbe du débit : la ligne seule.
                    if let target = session.stats?.target {
                        HStack(spacing: 14) {
                            Text(TargetBitrate.label).foregroundStyle(Theme.muted)
                            Text(verbatim: target.text).font(Theme.mono(18)).foregroundStyle(Theme.text2)
                        }
                        .font(Theme.sans(18))
                        .accessibilityElement(children: .combine)
                    }
                    // PyroWave : « Définition ramenée à {l} × {h} pour tenir dans {n} Mbit/s. »
                    if let l = session.stats?.lowered {
                        HStack(spacing: 10) {
                            Icon("monitor", size: 20).foregroundStyle(Theme.warn)
                            Text(PyroWaveRules.loweredText(width: l.width, height: l.height, refresh: l.refresh, mbps: l.mbps))
                        }
                        .font(Theme.sans(18)).foregroundStyle(Theme.warnText)
                    }
                    // La caméra de l'iPhone, allumée : « 1280 × 720 · 30 i/s · H.264 · 1,4 Mbit/s ».
                    if let camera = session.cameraStatsLine {
                        HStack(spacing: 14) {
                            Text(CameraText.camera).foregroundStyle(Theme.muted)
                            Text(verbatim: camera).font(Theme.mono(18)).foregroundStyle(Theme.text2)
                        }
                        .font(Theme.sans(18))
                        .accessibilityElement(children: .combine)
                    }
                    // Trajet d'une image : où partent les millisecondes (le HDR les change-t-il ?).
                    FramePath(stats: session.stats)
                }
            }
            .frame(width: 1920 - 192)
            .padding(.leading, 96).padding(.top, 56)

            // Sous le titre, à gauche du trajet d'une image.
            if prefs.latencyAlert, session.route.isLate, session.host.settings.audio != .off {
                audioWarning
                    .frame(width: 600)
                    .padding(.leading, 96).padding(.top, 178)
            }

            // Le menu.
            MenuFrame {
                alerts
            } leave: {
                leave
            } groups: {
                if showsControls { MenuGroup(title: String(localized: "Commandes")) { controlRows } }
                MenuGroup(title: String(localized: "Image et son")) { pictureRows }
                if showsSharing { MenuGroup(title: String(localized: "Partage")) { sharingRows } }
            } help: {
                // Un avis bref, menu ouvert (le refus d'un enregistrement, sa raison
                // quand il est coupé dans Admin) : à la place de l'aide.
                if let note = session.notice, session.fallbackNote == nil {
                    MenuHint(text: note, icon: session.noticeIcon)
                        .transition(.opacity)
                } else {
                    Glyph(kind: .remote, role: .back, size: 28)
                    Text("Retour ou L1 + R1 + Start + Select : fermer le menu")
                    Spacer()
                    Text("Pendant le menu, les manettes pilotent KyberNow Link ; le jeu ne reçoit rien.")
                }
            }

            if typing {
                typingPanel
            }
            if sound {
                soundPanel
            }
            if session.qualityPanel {
                qualityPanelView
            }
            if session.screenPanel {
                screenPanelView
            }
            if session.sharePanel {
                SharePanelTV(session: session, share: session.share) { closePanel(.share) }
            }
            if session.lendPanel {
                LendPanelTV(computer: session.host.name, os: session.host.os, lend: session.lend) { closePanel(.lend) }
            }
            if session.giveBackAsked {
                GiveBackPanel(host: session.lendHost, confirm: { session.giveBack() }, cancel: { session.giveBackAsked = false })
            }
        }
        .frame(width: 1920, height: 1080, alignment: .topLeading)
        .defaultFocus($focus, .resume)
        .onAppear {
            // Le menu s'ouvre sur « Reprendre », allumé.
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) { focus = .resume }
        }
        // Un droit repris pendant que sa fenêtre est ouverte : elle se ferme (le texte tapé ne partirait plus).
        .onChange(of: session.shareRole) { _, role in
            guard session.isGuest else { return }
            if !role.keyboardAndMouse, typing { typing = false; text = "" }
            if !role.pads { showPads = false }
        }
        .fullScreenCover(isPresented: $showPads) {
            GamepadsView(inSession: true) { showPads = false }
                .environmentObject(pads)
        }
        .fullScreenCover(isPresented: Binding(get: { shortcuts != nil }, set: { if !$0 { closeShortcuts() } })) {
            if let shortcuts { ShortcutsScreenTV(sheet: shortcuts, close: closeShortcuts) }
        }
    }

    /// Retour : la liste se ferme, le focus revient à sa ligne.
    private func closeShortcuts() {
        shortcuts = nil
        focus = .shortcuts
    }

    // MARK: Santé du flux

    private var minutesLabel: String {
        let m = session.sessionMinutes
        let mm = String(format: "%02d", m % 60)
        return m < 60 ? String(localized: "\(m) min") : String(localized: "\(m / 60) h \(mm)")
    }

    private var statsStrip: some View {
        let s = session.stats
        let lost = (s?.lostFrames ?? 0) + (s?.lostPackets ?? 0)
        let codec = LinkFormat.codec(session.imageCodec == .av1 ? .hevc : session.imageCodec)
        let pyrowave = session.imageCodec == .pyrowave
        let format = s?.format.components(separatedBy: " ").first ?? "4:2:0"
        return HStack(spacing: 28) {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text(s?.latencyMs.map { LinkFormat.decimal($0) } ?? "—").font(Theme.mono(30, .medium)).foregroundStyle(Theme.text)
                Text(verbatim: "ms")
            }
            Rectangle().fill(Color.white.opacity(0.14)).frame(width: 1, height: 32)
            Text("\(Int((s?.fps ?? 0).rounded())) i/s")
            Text("\(Int((s?.mbps ?? 0).rounded())) Mbit/s")
            Text(verbatim: "\(codec) \(format)")
            // « HDR » après le format, quand un écran de la session l'est.
            if session.streamHDR { Text(verbatim: HDRText.label) }
            // « Chemin » : Direct, Par le relais, Par le relais (TCP).
            Text(verbatim: session.path.label)
            if pyrowave {
                // PyroWave : une image perdue est sautée ; leur part sur 30 s.
                let share = session.lostFramesShare
                HStack(spacing: 8) {
                    Circle().fill(share == 0 ? Theme.ok : Theme.warn).frame(width: 9, height: 9)
                    Text(verbatim: "\(PyroWaveText.lostFrames) \(LinkFormat.percent(share))")
                }
            } else {
                HStack(spacing: 8) {
                    Circle().fill(lost == 0 ? Theme.ok : Theme.warn).frame(width: 9, height: 9)
                    lost == 0 ? Text("0 perte") : Text("\(lost) pertes")
                }
            }
        }
        .font(Theme.mono(18))
        .foregroundStyle(Theme.text2)
        .lineLimit(1)
        .fixedSize()
        .padding(.horizontal, 30)
        .frame(height: 72)
        .glass(20, tint: 0.55)
    }

    /// « HDR » cochable (docs/hdr.md) : seulement sur un téléviseur HDR, ni
    /// pour un invité ; le changer relance l'image (« Premières images »).
    /// Inactif (pas de focus sur tvOS) : sa raison dessous.
    @ViewBuilder private var hdrRow: some View {
        let hdr = session.hdrState
        if hdr.shown {
            let on = session.hdrOn
            Button { session.setHDR(!session.host.settings.hdr) } label: {
                MenuRowLabel(icon: "monitor", iconColor: hdr.available ? Theme.accent : Theme.ghost, title: HDRText.label,
                             detail: hdr.reason ?? "", titleColor: hdr.available ? Theme.text : Theme.ghost, toggle: on)
            }
            .menuRow()
            .disabled(!hdr.available)
            .focused($focus, equals: .hdr)
            .accessibilityLabel(HDRText.accessibility(on))
            .accessibilityHint(HDRText.help(hdr))
        }
    }

    /// « Par le relais » : la session passe par le relais, hors de chez soi.
    private var relayChip: some View {
        HStack(spacing: 10) {
            Icon("globe-hemisphere-west", size: 22, bold: true).foregroundStyle(Theme.accentLight)
            Text(LinkText.viaRelay).font(Theme.sans(20, .semibold)).foregroundStyle(Theme.text)
        }
        .padding(.horizontal, 18)
        .frame(height: 40)
        .glass(20, tint: 0.55)
        .accessibilityElement(children: .combine)
    }

    private var audioWarning: some View {
        let r = session.route
        let title = String(localized: "\(r.name) : le son arrive \(r.latencyMs) ms après l'image")
        let channels = session.route.channelsLabel
        let body: String = switch r.kind {
        case .airpods: !prefs.spatialAudio
            ? String(localized: "Pour jouer en rythme, préférez la sortie HDMI du téléviseur ou de l'ampli.")
            : session.route.channels > 2
            ? String(localized: "Le \(channels) du jeu est spatialisé dans les AirPods, sans suivi de la tête. Pour jouer en rythme, préférez la sortie HDMI du téléviseur ou de l'ampli.")
            : String(localized: "Le son du jeu est spatialisé dans les AirPods, sans suivi de la tête. Pour jouer en rythme, préférez la sortie HDMI du téléviseur ou de l'ampli.")
        case .airplay: String(localized: "Par AirPlay, l'Apple TV ne peut pas retarder un jeu en direct pour l'aligner. Gardez le son sur l'ordinateur ou passez par la sortie HDMI.")
        default: String(localized: "Une sortie Bluetooth ajoute du retard. Pour jouer en rythme, préférez la sortie HDMI.")
        }
        return HStack(alignment: .top, spacing: 20) {
            Icon("warning", size: 34).foregroundStyle(Theme.warn)
            VStack(alignment: .leading, spacing: 8) {
                Text(title).font(Theme.sans(24, .semibold)).foregroundStyle(Theme.warnText)
                Text(body).font(Theme.sans(20)).foregroundStyle(Theme.rgb(0xD8CDB4)).lineSpacing(5)
            }
        }
        .padding(.horizontal, 28).padding(.vertical, 24)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(RoundedRectangle(cornerRadius: 22, style: .continuous).fill(Theme.rgb(0x1E1A12, 0.88)))
        .overlay(RoundedRectangle(cornerRadius: 22, style: .continuous).strokeBorder(Theme.rgb(0x4A3A1E)))
    }

    // MARK: Les lignes du menu

    /// Un invité : ses manettes s'il joue, le clavier et la souris seulement si
    /// l'hôte les lui a donnés ; pas de profil ni de réglages.
    private var padsAllowed: Bool { !session.isGuest || session.shareRole.pads }
    private var keyboardAllowed: Bool { !session.isGuest || session.shareRole.keyboardAndMouse }
    private var showsControls: Bool { padsAllowed || keyboardAllowed }
    /// « Partage » : l'hôte ; un invité, seulement pour dire que l'hôte enregistre. Rien pour un ami qui emprunte.
    private var showsSharing: Bool { !session.isBorrower && (!session.isGuest || session.recordingActive) }

    /// Ce que la session propose de régler, au-dessus des rubriques ; l'hôte seul
    /// (« Remettre » : le cœur ne le propose pas à un visiteur).
    @ViewBuilder private var alerts: some View {
        if !session.isBorrower, !session.isGuest {
            // PyroWave en Wi-Fi ou par le relais : la puce ambre, qui passe l'image en HEVC.
            if let chip = session.pyrowaveTile {
                Button { session.switchToHEVC() } label: {
                    MenuAlertLabel(icon: "warning", color: Theme.warn, title: chip, action: PyroWaveText.switchToHEVC)
                }
                .menuRow()
                .focused($focus, equals: .pyrowave)
                .accessibilityHint(Text(PyroWaveText.bannerBody))
            }
            // Profil Auto, autre réseau que celui du test : « Refaire le test » (à la fin de la session).
            if session.autoOtherNetwork {
                Button { session.runAutoTest() } label: {
                    MenuAlertLabel(icon: "sparkle", color: Theme.accent, title: AutoText.otherNetwork, action: AutoText.again)
                }
                .menuRow()
                .focused($focus, equals: .autoTest)
                .accessibilityHint(Text(AutoText.otherNetworkText))
            }
        }
        // L'ordinateur a changé de définition (profil Bureau).
        if let offer = session.modeRestoreOffer {
            Button { session.restoreMode() } label: {
                MenuAlertLabel(icon: "monitor", color: Theme.accent, title: offer)
            }
            .menuRow()
            .focused($focus, equals: .restoreMode)
        }
    }

    /// La colonne de gauche : « Reprendre », et de quoi partir.
    @ViewBuilder private var leave: some View {
        Button { session.closeMenu() } label: { MenuResumeLabel() }
            .buttonStyle(ResumeTileStyle())
            .focused($focus, equals: .resume)
        // « Raccourcis » (docs/link-ui.md) : entre « Reprendre » et ce qui fait partir.
        row(.shortcuts, icon: "question", title: Shortcuts.texts(session.shortcutsContext).entry, detail: "") {
            shortcuts = Shortcuts.sheet(session.shortcutsContext)
        }
        if session.isBorrower {
            // « Se déconnecter » ferme la session sans rendre l'ordinateur (« Revenir »
            // pendant 15 min) ; « Rendre l'ordinateur », après sa confirmation.
            row(.disconnect, icon: "power", title: LendText.disconnect, detail: LendText.comeBackHint) { session.end() }
            row(.quit, icon: "key", iconColor: Theme.danger, title: LendText.giveBack, detail: LendText.lentBy(session.lendHost)) { session.giveBackAsked = true }
        } else if session.isGuest {
            row(.quit, icon: "power", iconColor: Theme.danger, title: session.leaveLabel,
                detail: session.isWatching ? session.title : ShareText.guestOn(session.guest?.computer ?? "")) { session.end() }
        } else {
            row(.quit, icon: "power", iconColor: Theme.danger, title: String(localized: "Se déconnecter"), detail: String(localized: "L'ordinateur retrouve ses écrans")) { session.end() }
        }
    }

    @ViewBuilder private var controlRows: some View {
        if padsAllowed {
            row(.pads, icon: "game-controller", title: String(localized: "Manettes"), detail: padsDetail) { showPads = true }
        }
        if keyboardAllowed {
            mouseRow
            padMouseRow
            row(.type, icon: "keyboard", title: String(localized: "Taper du texte"), detail: String(localized: "Clavier tvOS ou iPhone")) { typing = true }
        }
    }

    @ViewBuilder private var pictureRows: some View {
        soundRow
        // La caméra d'un iPhone ou d'un iPad (docs/link-ui.md) : seulement si l'ordinateur la propose.
        if session.cameraOffered { cameraRow }
        // Un invité : la qualité de l'image reçue, et le choix des cinq.
        if session.isGuest { qualityRow }
        // Regarder, plusieurs écrans : « Écran » et le choix ; en changer relance l'image.
        if !session.watchScreens.isEmpty { screenRow }
        hdrRow
    }

    @ViewBuilder private var sharingRows: some View {
        if session.isGuest {
            // L'hôte enregistre : la ligne inactive « Enregistrement » (« {nom} enregistre la session. »).
            if session.recordingActive, let state = session.recording { guestRecordingRow(state) }
        } else {
            shareRow
            if showsLend { lendRow }
            // « Enregistrer », après « Prêter l'ordinateur… » ; seulement face à une Station qui enregistre.
            if session.recordingShown, let state = session.recording { recordingRow(state) }
        }
    }

    private func row(_ item: Item, icon: String, iconColor: Color = Theme.accent, title: String, detail: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            MenuRowLabel(icon: icon, iconColor: iconColor, title: title, detail: detail)
        }
        .menuRow()
        .focused($focus, equals: item)
    }

    /// Ferme le panneau ouvert par cette ligne, qui reprend le focus.
    private func closePanel(_ item: Item) {
        switch item {
        case .share: session.sharePanel = false
        case .lend: session.lendPanel = false
        case .quality: session.qualityPanel = false
        case .screen: session.screenPanel = false
        default: break
        }
        focus = item
    }

    /// « Partager » (KyberNow Share) : ouvre le partage de l'écran principal et
    /// son panneau ; sous-titre : les demandes d'abord, puis les invités (« 1 demande ·
    /// 2 invités »), sinon le code du partage ouvert, sinon « Code et QR code »
    /// (link-ui) ; estompé quand l'ordinateur ne le permet pas : la ligne reste
    /// sélectionnable, le panneau dit pourquoi.
    private var shareRow: some View {
        let availability = session.shareAvailability
        let detail = ShareText.tileDetail(requests: share.requests.count, guests: share.guests.count)
            ?? (share.isOpen ? Share.formatCode(share.state?.code ?? "") : ShareText.tileDetail)
        return Button {
            session.sharePanel = true
            if availability.isAvailable { Task { await share.openIfNeeded() } }
        } label: {
            MenuRowLabel(icon: "share-network", iconColor: share.isOpen ? Theme.accentLight : Theme.accent,
                         title: ShareText.share, detail: detail, toggle: share.isOpen ? true : nil)
        }
        .menuRow()
        .focused($focus, equals: .share)
        .opacity(availability.isAvailable ? 1 : 0.5)
    }

    /// La ligne du prêt : seulement avec une Station qui sait prêter (0.9.0 et
    /// suivantes ; tant que son info n'est pas lue, elle est là). Prêt coupé
    /// dans Admin : estompée, son panneau dit pourquoi.
    private var showsLend: Bool { lend.availability != .unavailable(LendText.tooOld) }

    /// « Prêter l'ordinateur… » : ouvre son panneau ; sous-titre : les demandes
    /// (« 1 demande »), sinon le code créé, sinon « Code et QR code », comme
    /// « Partager » ; estompée avec la raison quand la Station ne prête pas.
    private var lendRow: some View {
        let availability = lend.availability
        let requests = lend.requests.filter { !$0.slot }.count
        let detail = requests > 0 ? ShareText.requestCount(requests) : lend.code.map { Share.formatCode($0.code) } ?? ShareText.tileDetail
        return Button { session.lendPanel = true } label: {
            MenuRowLabel(icon: "key", iconColor: lend.code != nil ? Theme.accentLight : Theme.accent, title: LendText.lend, detail: detail)
        }
        .menuRow()
        .focused($focus, equals: .lend)
        .opacity(availability.isAvailable ? 1 : 0.5)
    }

    /// « Enregistrer » / « Sur l'ordinateur » ; pendant : « Arrêter
    /// l'enregistrement » / « 02:14 » en rouge, le temps chaque seconde.
    /// Coupé dans Admin : estompée, elle reste sélectionnable et donne la
    /// raison en avis bref.
    private func recordingRow(_ state: RecordingState) -> some View {
        Button { session.toggleRecording() } label: {
            TimelineView(.periodic(from: .now, by: 1)) { context in
                let line = state.tile(at: context.date)
                recordingLabel(title: line.title, detail: line.subtitle, red: state.active, time: state.active)
            }
        }
        .menuRow()
        .focused($focus, equals: .record)
        .opacity(state.allowed || state.active ? 1 : 0.5)
        .accessibilityHint(Text(verbatim: !state.allowed && !state.active ? state.texts.disabled : ""))
    }

    /// Un invité : « Enregistrement », inactive, pendant que l'hôte enregistre.
    private func guestRecordingRow(_ state: RecordingState) -> some View {
        Button {} label: {
            recordingLabel(title: state.texts.guestPill, detail: state.texts.guestTooltip, red: true)
        }
        .menuRow()
        .disabled(true)
    }

    /// Les lignes de l'enregistrement : le rond plein (rouge pendant, il bat
    /// une fois par seconde, fixe si le système demande moins d'animations).
    private func recordingLabel(title: String, detail: String, red: Bool, time: Bool = false) -> some View {
        MenuRowLabel(title: title, detail: detail, detailColor: red ? Theme.danger : Theme.muted, mono: time) {
            RecordingDotTV(active: red)
        }
    }

    private var padsDetail: String {
        guard !pads.pads.isEmpty else { return String(localized: "Aucune manette") }
        return pads.pads.prefix(2).map { p in
            let kind = p.kind == .xbox ? "Xbox" : p.kind == .playstation ? p.name.replacingOccurrences(of: " Controller", with: "") : String(localized: "Manette")
            return String(localized: "J\(p.player) \(kind)")
        }.joined(separator: " · ")
    }

    /// Le son : sa sortie ; un clic ouvre le détail et le choix de la sortie de l'Apple TV.
    private var soundRow: some View {
        let r = session.route
        let detail = session.host.settings.audio == .off ? String(localized: "Sur l'ordinateur")
            : r.kind == .hdmi ? String(localized: "\(r.channelsLabel) · \(r.name) · \(r.latencyMs) ms")
            : r.kind == .airpods && prefs.spatialAudio ? String(localized: "\(r.name) · audio spatial") : r.name
        return Button { sound = true } label: {
            MenuRowLabel(icon: "speaker-high", iconColor: r.isLate ? Theme.warn : Theme.accent, title: String(localized: "Son"), detail: detail)
        }
        .menuRow()
        .focused($focus, equals: .sound)
    }

    /// « Caméra » : l'allumer ou l'éteindre ; sans iPhone choisi, le choix de
    /// tvOS d'abord (« Choisir un iPhone ou un iPad… »), puis elle s'allume.
    private var cameraRow: some View {
        let state = session.cameraState
        let detail = state != .off ? CameraText.turnOff
            : session.cameraReady ? CameraText.turnOn : CameraText.chooseDevice
        return Button {
            if state == .off, !session.cameraReady { cameraPicker = true } else { session.toggleCamera() }
        } label: {
            MenuRowLabel(icon: state == .off ? "video-camera-slash" : "video-camera",
                      iconColor: state == .sending ? Theme.danger : Theme.accent,
                      title: state == .sending ? CameraText.indicator : CameraText.camera, detail: detail)
        }
        .menuRow()
        .focused($focus, equals: .camera)
        .continuityDevicePicker(isPresented: $cameraPicker) { device in
            // L'appareil choisi, pas la première caméra que la découverte voit.
            if let device { session.toggleCamera(chosen: device.videoDevices.first?.uniqueID) }
        }
    }

    /// « Qualité de l'image » (invité) : la qualité reçue (« 1080p · 60 Hz »,
    /// ou la qualité choisie tant que la taille n'est pas sue) ; un clic ouvre le choix des quatre.
    private var qualityRow: some View {
        Button { session.qualityPanel = true } label: {
            MenuRowLabel(icon: "monitor", title: ShareText.imageQuality, detail: session.shareImageLabel)
        }
        .menuRow()
        .focused($focus, equals: .quality)
    }

    /// Le choix de la qualité : « Auto », « Comme l'hôte », « 4K · 60 Hz »,
    /// « 1080p · 60 Hz », « 720p · 30 Hz » ; le cœur relance l'image de l'invité seulement.
    private var qualityPanelView: some View {
        ZStack {
            Color.black.opacity(0.55)
            VStack(alignment: .leading, spacing: 24) {
                Theme.eyebrow(ShareText.imageQuality)
                Text(verbatim: session.shareImageLabel)
                    .font(Theme.display(44, 640)).tracking(-1.2)
                HStack(spacing: 16) {
                    ForEach(ShareQuality.allCases, id: \.self) { quality in
                        Button { session.setShareQuality(quality) } label: { Text(quality.label).lineLimit(1).fixedSize() }
                            .buttonStyle(ChoiceButton(selected: session.shareQuality == quality, height: 72))
                            .focused($focus, equals: .qualityChoice(quality))
                    }
                }
                Button("Fermer") { closePanel(.quality) }
                    .buttonStyle(ChoiceButton(selected: false, height: 72))
            }
            .padding(56)
            .glass(30, tint: 0.6)
            .focusSection()
        }
        .frame(width: 1920, height: 1080)
        .onExitCommand { closePanel(.quality) }
        .onAppear { DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) { focus = .qualityChoice(session.shareQuality) } }
    }

    /// Regarder : la ligne « Écran », l'écran regardé en détail.
    private var screenRow: some View {
        let shown = session.watchDisplay
        let label = session.watchScreens.first { $0.id == shown }?.label ?? ""
        return Button { session.screenPanel = true } label: {
            MenuRowLabel(icon: "monitor", title: Share.watchWord(.screen), detail: label)
        }
        .menuRow()
        .focused($focus, equals: .screen)
    }

    /// Regarder : le choix de l'écran du PC (« Écran 1 — 3840 × 2160 », le
    /// principal d'abord) ; en changer relance l'image.
    private var screenPanelView: some View {
        let shown = session.watchDisplay
        return ZStack {
            Color.black.opacity(0.55)
            VStack(alignment: .leading, spacing: 24) {
                Theme.eyebrow(Share.watchWord(.screen))
                HStack(spacing: 16) {
                    ForEach(session.watchScreens) { screen in
                        Button {
                            session.watchScreen(screen.id)
                            closePanel(.screen)
                        } label: { Text(verbatim: screen.label).lineLimit(1).fixedSize() }
                            .buttonStyle(ChoiceButton(selected: screen.id == shown, height: 72))
                            .focused($focus, equals: .screenChoice(screen.id))
                    }
                }
                Button("Fermer") { closePanel(.screen) }
                    .buttonStyle(ChoiceButton(selected: false, height: 72))
            }
            .padding(56)
            .glass(30, tint: 0.6)
            .focusSection()
        }
        .frame(width: 1920, height: 1080)
        .onExitCommand { closePanel(.screen) }
        .onAppear { DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) { focus = .screenChoice(shown) } }
    }

    private var soundPanel: some View {
        let r = session.route
        return ZStack {
            Color.black.opacity(0.55)
            VStack(alignment: .leading, spacing: 24) {
                Theme.eyebrow(String(localized: "Son"))
                (session.host.settings.audio == .off ? Text("Le son reste sur l'ordinateur") : Text("Son \(r.channelsLabel) · \(r.name)"))
                    .font(Theme.display(44, 640)).tracking(-1.2)
                (session.host.settings.audio == .off
                    ? (French.elides(session.host.name)
                        ? Text("Ses haut-parleurs ou son casque. Pour l'entendre ici, choisissez Auto dans Réglages d'\(session.host.name), Son.")
                        : Text("Ses haut-parleurs ou son casque. Pour l'entendre ici, choisissez Auto dans Réglages de \(session.host.name), Son."))
                    : r.isLate
                    ? Text("Sortie mesurée : \(r.latencyMs) ms. Une sortie sans fil ajoute du retard : la sortie HDMI reste la plus rapide.")
                    : Text("Sortie mesurée : \(r.latencyMs) ms. C'est la sortie la plus rapide de l'Apple TV."))
                    .font(Theme.sans(23)).foregroundStyle(Theme.text2).frame(width: 900, alignment: .leading)
                HStack(spacing: 20) {
                    RoutePicker()
                        .frame(width: 80, height: 80)
                    Text("Changer de sortie : AirPods, HomePod, téléviseur").font(Theme.sans(22)).foregroundStyle(Theme.muted)
                }
                Button("Fermer") { closeSound() }
                    .buttonStyle(ChoiceButton(selected: false, height: 72))
                    .focused($focus, equals: .soundClose)
            }
            .padding(56)
            .glass(30, tint: 0.6)
            // Le focus reste dans le panneau : Retour le ferme lui seul, les
            // flèches n'atteignent plus les lignes derrière.
            .focusSection()
        }
        .frame(width: 1920, height: 1080)
        .onExitCommand { closeSound() }
        .onAppear { DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) { focus = .soundClose } }
    }

    private func closeSound() {
        sound = false
        focus = .sound
    }

    private var mouseRow: some View {
        Button { session.toggleRemoteMouse() } label: {
            MenuRowLabel(icon: "cursor", title: String(localized: "Pavé en souris"),
                      detail: session.remoteMouse ? String(localized: "Télécommande : pavé = pointeur, clic = clic gauche") : String(localized: "Désactivée · le pavé navigue"),
                      toggle: session.remoteMouse)
        }
        .menuRow()
        .focused($focus, equals: .mouse)
        .accessibilityValue(session.remoteMouse ? Text("Activée") : Text("Désactivée"))
    }

    /// La manette en souris : stick gauche, A / ✕, X / □…
    private var padMouseRow: some View {
        Button { session.togglePadMouse() } label: {
            MenuRowLabel(icon: "game-controller", title: String(localized: "Manette en souris"),
                      detail: session.padMouse ? String(localized: "Stick : pointeur · A clic · X clic droit") : String(localized: "Désactivée · la manette joue"),
                      toggle: session.padMouse)
        }
        .menuRow()
        .focused($focus, equals: .padMouse)
        .accessibilityValue(session.padMouse ? Text("Activée") : Text("Désactivée"))
    }

    // MARK: Texte

    private var typingPanel: some View {
        ZStack {
            Color.black.opacity(0.55)
            VStack(alignment: .leading, spacing: 26) {
                Theme.eyebrow(String(localized: "Taper du texte sur \(session.host.name)"))
                Text("Le texte part tel quel, à l'endroit où se trouve le curseur sur l'ordinateur.")
                    .font(Theme.sans(23)).foregroundStyle(Theme.text2)
                TextField("Texte à envoyer", text: $text)
                    .font(Theme.sans(27))
                    .frame(width: 900)
                    .focused($focus, equals: .typeField)
                    .onSubmit(send)
                HStack(spacing: 20) {
                    Button("Envoyer", action: send).buttonStyle(PrimaryButton(height: 72, fontSize: 25))
                    Button("Annuler") { closeTyping() }
                        .buttonStyle(ChoiceButton(selected: false, height: 72))
                }
            }
            .padding(56)
            .glass(30, tint: 0.6)
            .focusSection()
        }
        .frame(width: 1920, height: 1080)
        .onExitCommand { closeTyping() }
        .onAppear { DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) { focus = .typeField } }
    }

    private func closeTyping() {
        typing = false
        text = ""
        focus = .type
    }

    private func send() {
        guard !text.isEmpty else { return }
        session.type(text)
        text = ""
        typing = false
        session.closeMenu()
    }
}

extension View {
    /// Une ligne ou une puce du menu : le verre et le focus de la charte, un
    /// grossissement léger (les lignes se touchent presque).
    func menuRow() -> some View { buttonStyle(GlassButton(radius: 20, scale: 1.04)) }
}

/// « Reprendre » : l'aplat Spectre et son pan coupé, allumé quand il a le focus.
struct ResumeTileStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        Styled(configuration: configuration)
    }

    private struct Styled: View {
        let configuration: Configuration
        @Environment(\.isFocused) private var focused

        var body: some View {
            configuration.label
                .foregroundStyle(.white)
                .background(SignalCorner(radius: 22, chamfer: 18).fill(Theme.accentFill))
                .neon(configuration.isPressed ? .flash : focused ? .lit : .off)
                .scaleEffect(focused ? 1.04 : 1)
                .animation(Theme.focus, value: focused)
        }
    }
}

/// Choix de la sortie du son de l'Apple TV (AirPods, HomePod, téléviseur).
struct RoutePicker: UIViewRepresentable {
    func makeUIView(context: Context) -> AVRoutePickerView {
        let view = AVRoutePickerView()
        view.tintColor = UIColor(Theme.text)
        view.activeTintColor = UIColor(Theme.accent)
        return view
    }

    func updateUIView(_ uiView: AVRoutePickerView, context: Context) {}
}

/// Le rond de l'enregistrement : plein, dans la couleur des icônes ; rouge et
/// battant (une pulsation par seconde) pendant, fixe quand le système demande
/// moins d'animations.
struct RecordingDotTV: View {
    let active: Bool
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var dim = false

    var body: some View {
        Circle()
            .fill(active ? Theme.danger : Theme.accent)
            .frame(width: 30, height: 30)
            .opacity(active && dim && !reduceMotion ? 0.4 : 1)
            .onAppear {
                withAnimation(.easeInOut(duration: 0.5).repeatForever(autoreverses: true)) { dim = true }
            }
            .accessibilityHidden(true)
    }
}
