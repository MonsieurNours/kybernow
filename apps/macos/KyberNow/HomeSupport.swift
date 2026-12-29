// Ce que d'autres écrans prennent encore à l'ancien accueil : la puce HDR, la
// ligne de l'écran, l'avis des Stations à mettre à jour, la carte d'un
// ordinateur trouvé, les dates. Chacun part quand son écran passe à la 0.90.

import KyberKit
import SwiftUI

/// L'apparence de la puce « HDR » : ordinateurs et consoles PlayStation.
struct HDRChipButton: View {
    let on: Bool
    let available: Bool
    let help: String
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 8) {
                Icon("sparkle", size: 16, bold: true)
                Text(verbatim: HDRText.label).lineLimit(1)
            }
            .font(Theme.sans(14, .semibold))
            .foregroundStyle(on ? Theme.accent : Theme.text2)
            .padding(.horizontal, 16)
            .frame(height: 40)
            .background(on ? Theme.accentSoft : Color.white.opacity(0.04), in: RoundedRectangle(cornerRadius: 10, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(on ? Theme.accentLine : Theme.line2))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        // Jamais « HD / R » sur deux lignes.
        .fixedSize()
        .disabled(!available)
        .opacity(available ? 1 : 0.45)
        .help(help)
        .accessibilityLabel(HDRText.accessibility(on))
        .accessibilityHint(help)
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// L'écran de la fenêtre de l'accueil est-il HDR ? Suivi quand la fenêtre
/// change d'écran ou que les écrans changent.
@MainActor
final class HDRScreenWatch: ObservableObject {
    @Published private(set) var hdr = HomeScreen.screenHDR
    private var observers: [NSObjectProtocol] = []

    init() {
        let update: () -> Void = { [weak self] in
            MainActor.assumeIsolated {
                guard let self else { return }
                let now = HomeScreen.screenHDR
                if now != self.hdr { self.hdr = now }
            }
        }
        observers = HDRDisplay.observe(update)
        observers.append(NotificationCenter.default.addObserver(forName: NSWindow.didChangeScreenNotification, object: nil, queue: .main) { _ in update() })
        observers.append(NotificationCenter.default.addObserver(forName: NSWindow.didBecomeKeyNotification, object: nil, queue: .main) { _ in update() })
    }

    deinit { observers.forEach(NotificationCenter.default.removeObserver) }
}

extension AppModel {
    /// La puce « HDR » de l'accueil ou l'interrupteur des réglages : gardé
    /// pour l'ordinateur ; en session, appliqué tout de suite (comme le profil).
    func setHDR(_ on: Bool, for host: Host) {
        if let session = sessions.session(for: host.id), session.isLive {
            session.setHDR(on)
            return
        }
        guard var h = store.host(host.id) else { return }
        h.settings.hdr = on
        store.update(h)
    }
}

/// L'écran que la session demandera, dit comme sur toutes les apps : même
/// calcul que la session (`SessionController.start`).
enum HomeScreen {
    /// L'écran de la fenêtre de l'accueil (ou l'écran principal) est HDR.
    static var screenHDR: Bool {
        HDRDisplay.isHDR((NSApp.keyWindow ?? NSApp.mainWindow)?.screen ?? NSScreen.main)
    }

    #if DEBUG
    /// Vitrine : la ligne des maquettes, à la place de l'écran de ce Mac.
    static var demoLines: [UUID: String] = [:]
    static func demoLine(_ id: UUID) -> String? { demoLines[id] }
    #else
    static func demoLine(_ id: UUID) -> String? { nil }
    #endif

    static func line(for host: Host, info: HostInfo?) -> String {
        #if DEBUG
        if let line = demoLines[host.id] { return line }
        #endif
        let s = host.settings
        let screen = NSScreen.main ?? NSScreen.screens[0]
        let virtual = s.display != .physical && (info?.virtualDisplay ?? true)
        // HDR allumé et possible : « …, en HDR » (plusieurs écrans : dès qu'un écran de ce Mac l'est).
        let hdrScreen = NSScreen.screens.contains { HDRDisplay.isHDR($0) }
        // Plusieurs écrans : le nombre que prendra la session, calculé par le cœur.
        if let count = HomeScreen.screenCount(for: host, info: info) {
            return LinkText.screens(count, hdr: s.hdrOn(info, screenHDR: hdrScreen))
        }
        let hdr = s.hdrOn(info, screenHDR: screenHDR)
        switch s.display {
        case .custom:
            return LinkText.screen(width: s.customWidth, height: s.customHeight, refresh: s.customRefresh, virtual: virtual, sizedForThisScreen: false, hdr: hdr)
        case .window:
            // Session fenêtrée : l'écran prendra la taille de la fenêtre, en pixels.
            let window = NSApp.keyWindow ?? NSApp.mainWindow
            let content = window?.contentLayoutRect.size ?? screen.frame.size
            let scale = CGFloat(DisplayInfo.nativePixels(screen).width) / screen.frame.width
            let w = Int(content.width * scale) / 2 * 2, h = Int(content.height * scale) / 2 * 2
            guard virtual else { return LinkText.screen(width: w, height: h, refresh: 0, virtual: false, sizedForThisScreen: false) }
            return hdr ? String(localized: "Écran de \(LinkFormat.dims(w, h)) à \(max(30, screen.maximumFramesPerSecond)) Hz, à la taille de cette fenêtre, en HDR")
                : String(localized: "Écran de \(LinkFormat.dims(w, h)) à \(max(30, screen.maximumFramesPerSecond)) Hz, à la taille de cette fenêtre")
        case .match, .physical:
            let m = DisplayInfo.mode(for: screen, codec: s.codec, limit4K: s.limit4K)
            return LinkText.screen(width: m.width, height: m.height, refresh: m.refresh, virtual: virtual, sizedForThisScreen: !s.limit4K || m.width == DisplayInfo.mode(for: screen, codec: s.codec).width, hdr: hdr)
        }
    }
}

extension HomeScreen {
    /// Écrans que prendra la session (au moins deux), nil pour un : le plan
    /// du cœur, le même que celui de la session (docs/multi-ecrans.md).
    static func screenCount(for host: Host, info: HostInfo?) -> Int? {
        let s = host.settings
        let current = (NSApp.keyWindow ?? NSApp.mainWindow)?.screen ?? NSScreen.main
        // L'écran virtuel utilisable sur la Station est dans `request` : le cœur décide.
        let request = DisplayInfo.deviceScreens(current: current, settings: s, info: info).request
        return SessionEngine.sessionPlan(request, profile: s.profile?.rawValue, virtualDisplay: s.display != .physical, codec: s.codec)?.count
    }
}

let cardSize = CGSize(width: 244, height: 164)

/// L'avis après une mise à jour de l'app (maquette « MajStationAvis ») : une
/// feuille ; une Station, ou une ligne par Station avec « Tout mettre à jour ».
struct StationNoticeSheet: View {
    @ObservedObject var store: HostStore

    var body: some View {
        if let notice = store.stationNotice {
            VStack(alignment: .leading, spacing: 18) {
                HStack(spacing: 12) {
                    Icon("arrow-up", size: 22, bold: true).foregroundStyle(Theme.accent)
                    Text(notice.title).font(Theme.sans(20, .semibold)).foregroundStyle(Theme.text)
                }
                Text(notice.text).font(Theme.sans(14)).foregroundStyle(Theme.muted).fixedSize(horizontal: false, vertical: true)
                if notice.single, let line = notice.lines.first {
                    if let status = line.status { lineStatus(line, status) }
                } else {
                    VStack(spacing: 0) {
                        ForEach(notice.lines) { line in
                            row(line)
                            if line.id != notice.lines.last?.id { Divider().overlay(Theme.line) }
                        }
                    }
                    .glass(12)
                }
                HStack(spacing: 10) {
                    Spacer()
                    Button(notice.dismissLabel) { store.noticeDismiss() }
                        .buttonStyle(GhostButton(height: 38))
                        .keyboardShortcut(.cancelAction)
                    if !notice.allDone {
                        if notice.single, let line = notice.lines.first {
                            if case .inSession = line.state {
                                Button(StationConfirm(hostID: line.hostID, kind: .update, device: "").confirmLabel) { Task { await store.noticeUpdate(line.hostID, force: true) } }
                                    .buttonStyle(PrimaryButton(height: 38))
                            } else {
                                Button(StationText.update) { Task { await store.noticeUpdate(line.hostID) } }
                                    .buttonStyle(PrimaryButton(height: 38))
                                    .disabled(notice.busy)
                                    .keyboardShortcut(.defaultAction)
                            }
                        } else {
                            Button(StationOfferText.updateAll) { store.noticeUpdateAll() }
                                .buttonStyle(PrimaryButton(height: 38))
                                .disabled(notice.busy)
                                .keyboardShortcut(.defaultAction)
                        }
                    }
                }
            }
            .padding(28)
            .frame(width: 520)
            .background(Theme.surface)
            .preferredColorScheme(.dark)
        }
    }

    private func lineStatus(_ line: StationNotice.Line, _ status: String) -> some View {
        HStack(spacing: 8) {
            if line.state == .updating { ProgressView().controlSize(.small) }
            if line.state == .done { Icon("check", size: 14, bold: true).foregroundStyle(Theme.ok) }
            Text(status).font(Theme.sans(13)).foregroundStyle(lineColor(line))
        }
    }

    private func lineColor(_ line: StationNotice.Line) -> Color {
        switch line.state {
        case .failed, .inSession: return Theme.warnText
        case .done: return Theme.ok
        default: return Theme.muted
        }
    }

    private func row(_ line: StationNotice.Line) -> some View {
        HStack(spacing: 12) {
            VStack(alignment: .leading, spacing: 3) {
                Text(line.name).font(Theme.sans(14.5, .semibold)).foregroundStyle(Theme.text).lineLimit(1)
                if let status = line.status {
                    lineStatus(line, status)
                } else {
                    Text(StationOfferText.version(line.version)).font(Theme.sans(13)).foregroundStyle(Theme.muted)
                }
            }
            Spacer(minLength: 12)
            switch line.state {
            case .pending, .failed:
                Button(StationOfferText.update) { Task { await store.noticeUpdate(line.hostID) } }
                    .buttonStyle(GhostButton(height: 32))
                    .disabled(store.stationNotice?.busy == true)
            case .inSession:
                Button(StationConfirm(hostID: line.hostID, kind: .update, device: "").confirmLabel) { Task { await store.noticeUpdate(line.hostID, force: true) } }
                    .buttonStyle(GhostButton(height: 32))
            case .updating, .done:
                EmptyView()
            }
        }
        .padding(.horizontal, 14).padding(.vertical, 11)
    }
}

/// La pastille d'origine d'un ordinateur (docs/link-ui.md, « Comptes
/// KyberNow ») : « Compte », « Compte · {relais} », l'organisation, « Ouvert
/// par {prénom} », « Appairé ». Le texte vient du cœur.
struct OriginBadge: View {
    let text: String
    var size: CGFloat = 12

    var body: some View {
        Text(verbatim: text)
            .font(Theme.sans(size, .medium))
            .foregroundStyle(Theme.text2)
            .lineLimit(1)
            .padding(.horizontal, size * 0.7).padding(.vertical, size * 0.3)
            .background(Capsule().fill(Theme.background.opacity(0.72)))
            .overlay(Capsule().strokeBorder(Theme.line2))
    }
}

/// Ordinateur annoncé sur le réseau : il s'allume en apparaissant, puis reste en veille.
/// Aussi sur l'écran 3 de l'accueil (« Ordinateurs à portée »), avec son propre « Ajouter ».
struct FoundCard: View {
    @EnvironmentObject var app: AppModel
    let found: Discovery.Found
    let candidate: Candidate
    var onAdd: (() -> Void)? = nil
    @State private var ignite = 0
    @State private var breathe = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            VStack(alignment: .leading, spacing: 6) {
                HStack(spacing: 7) {
                    Icon("wifi-high", size: 14)
                    Theme.eyebrow(String(localized: "Sur le réseau"), color: Theme.accentLight)
                }
                .foregroundStyle(Theme.accentLight)
                Text(found.name).font(Theme.display(22, .semibold)).tracking(-0.4).foregroundStyle(Theme.text).lineLimit(1)
            }
            Spacer(minLength: 0)
            Button("Ajouter") { if let onAdd { onAdd() } else { app.add(link: candidate) } }
            .buttonStyle(SignalButton(height: 32))
        }
        .padding(16)
        .frame(width: cardSize.width, height: cardSize.height, alignment: .topLeading)
        .background(Theme.accentFill.opacity(0.12), in: RoundedRectangle(cornerRadius: 14, style: .continuous))
        .background(.ultraThinMaterial, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).strokeBorder(Theme.accent.opacity(breathe ? 0.5 : 0.75)))
        .shadow(color: Theme.accentFill.opacity(breathe ? 0.2 : 0.35), radius: breathe ? 10 : 18)
        .neonIgnition(trigger: ignite, delay: 0.6)
        .task {
            ignite += 1
            if !reduceMotion {
                try? await Task.sleep(for: .seconds(1.8))
                Theme.breathe { breathe = $0 }
            }
        }
    }
}

// MARK: - Outils

/// Arrivée en cascade : opacité et petite montée, une fois.
struct Rise: ViewModifier {
    let arrived: Bool
    let delay: Double
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    func body(content: Content) -> some View {
        content
            .opacity(arrived || reduceMotion ? 1 : 0)
            .offset(y: arrived || reduceMotion ? 0 : 18)
            .animation(Animation.timingCurve(0.2, 0.9, 0.1, 1, duration: 0.8).delay(delay), value: arrived)
    }
}

/// Dates, durées et mesures dites comme on les dit.
enum Moment {
    /// Français : « 14 h 05 », « le 3 octobre » ; anglais : heure et date
    /// dans le format de la région du Mac.
    private static var french: Bool { LanguageChoice.effective == "fr" }

    static func describe(_ date: Date, now: Date = Date()) -> String {
        let cal = Calendar.current
        let time = french
            ? date.formatted(.dateTime.hour(.twoDigits(amPM: .omitted)).minute(.twoDigits).locale(Locale(identifier: "fr_FR")))
                .replacingOccurrences(of: ":", with: " h ")
            : date.formatted(date: .omitted, time: .shortened)
        if cal.isDateInToday(date) {
            return now.timeIntervalSince(date) < 120 ? String(localized: "à l'instant") : String(localized: "aujourd'hui, \(time)")
        }
        if cal.isDateInYesterday(date) { return String(localized: "hier, \(time)") }
        let days = cal.dateComponents([.day], from: cal.startOfDay(for: date), to: cal.startOfDay(for: now)).day ?? 0
        if days < 7 { return String(localized: "il y a \(days) jours") }
        let day = french
            ? date.formatted(.dateTime.day().month(.wide).locale(Locale(identifier: "fr_FR")))
            : date.formatted(.dateTime.day().month(.wide))
        return String(localized: "le \(day)")
    }

    static func duration(_ seconds: TimeInterval) -> String {
        let minutes = Int(seconds / 60)
        if minutes < 60 { return "\(max(1, minutes)) min" }
        let rest = String(format: "%02d", minutes % 60)
        return "\(minutes / 60) h \(rest)"
    }

    /// Une décimale sous 100 ms, virgule en français, point en anglais.
    static func ms(_ value: Double, unit: Bool = true) -> String {
        var text = value >= 100 ? String(Int(value.rounded())) : String(format: "%.1f", value)
        if french { text = text.replacingOccurrences(of: ".", with: ",") }
        return unit ? "\(text) ms" : text
    }
}

struct Toast: View {
    let text: String
    var warning = false

    var body: some View {
        HStack(spacing: 12) {
            Icon(warning ? "warning" : "check", size: 14, bold: true)
                .foregroundStyle(warning ? Theme.warn : Theme.ok)
            Text(text).font(Theme.sans(13)).foregroundStyle(Theme.text)
        }
        .padding(.horizontal, 16).padding(.vertical, 13)
        .glass(12, tint: 0.6)
        .shadow(color: .black.opacity(0.45), radius: 20, y: 10)
    }
}

