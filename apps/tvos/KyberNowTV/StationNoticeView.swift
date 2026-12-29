// Après une mise à jour de l'app : les Stations à mettre à jour aussi (docs/link-ui.md,
// « Mise à jour des Stations »). L'habillage de la 0.90 vient avec l'étape 4.

import KyberKit
import SwiftUI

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
                    // Sur toute la largeur : on y descend depuis les boutons des lignes, à droite.
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .focusSection()
                }
                .frame(width: 1240, alignment: .leading)
            }
        }
        .defaultFocus($focus, first)
        .tvKeepsFocus($focus, first)
    }

    /// Pendant les mises à jour, le bouton principal attend : il reste « Plus tard ».
    private var first: Focus { store.stationNotice.map { $0.allDone || $0.busy } == true ? .dismiss : .primary }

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
