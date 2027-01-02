// Après une mise à jour de l'app : les Stations à mettre à jour aussi (docs/link-ui.md,
// « Mise à jour des Stations »). Une fenêtre sur l'accueil, jamais en session : elle
// attend le retour. Retour vaut « Plus tard ».

import KyberKit
import SwiftUI

struct StationNoticePresenter: ViewModifier {
    @ObservedObject var store: HostStore
    let free: Bool
    @Environment(\.dynamicTypeSize) private var type

    func body(content: Content) -> some View {
        content.fullScreenCover(isPresented: Binding(get: { free && store.stationNotice != nil },
                                                     set: { if !$0, store.stationNotice != nil { store.noticeDismiss() } })) {
            StationNoticeView(store: store).environment(\.knUnit, type.tvScale).knTheme(.spectre, alwaysDark: true).presentationBackground(.clear)
        }
    }
}

/// Un ordinateur : la phrase et « Mettre à jour la Station » ; plusieurs : une ligne
/// chacun, et « Tout mettre à jour ».
struct StationNoticeView: View {
    @ObservedObject var store: HostStore
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        if let n = store.stationNotice {
            TVDialog(first: n.allDone || n.busy ? "plustard" : "maj", look: .wide, cancel: store.noticeDismiss) { focus in
                KNIcon(.update, side: 52 * u, color: kn.accent).padding(.bottom, 22 * u)
                KNText(n.title, .title(52, leading: 1.06, tracking: -0.02), wrap: .balance).accessibilityAddTraits(.isHeader)
                KNText(n.text, .body(28.5), color: kn.textSecond).padding(.top, 18 * u)
                if n.single { if let line = n.lines.first, let said = line.status { status(line, said).padding(.top, 24 * u) } }
                else { VStack(spacing: 0) { ForEach(n.lines.prefix(5)) { row($0, busy: n.busy, focus: focus) } }.padding(.top, 24 * u) }
                HStack(spacing: 18 * u) {
                    if !n.allDone { main(n, focus) }
                    TVItem(title: n.dismissLabel, id: "plustard", focus: focus) { store.noticeDismiss() }
                }
                .padding(.top, 39 * u)
                // Sur toute la largeur : on y descend depuis les boutons des lignes, à droite.
                .frame(maxWidth: .infinity, alignment: .leading).focusSection()
            }
        }
    }

    private func again(_ line: StationNotice.Line) -> String { StationConfirm(hostID: line.hostID, kind: .update, device: "").confirmLabel }

    @ViewBuilder private func main(_ n: StationNotice, _ focus: FocusState<String?>.Binding) -> some View {
        if n.single, let line = n.lines.first {
            let force = if case .inSession = line.state { true } else { false }
            TVItem(title: force ? again(line) : StationText.update, id: "maj", focus: focus, look: .primary, enabled: force || !n.busy) { Task { await store.noticeUpdate(line.hostID, force: force) } }
        } else {
            TVItem(title: StationOfferText.updateAll, id: "maj", focus: focus, look: .primary, enabled: !n.busy) { store.noticeUpdateAll() }
        }
    }

    private func status(_ line: StationNotice.Line, _ said: String) -> some View {
        let (dot, ink): (KNDot.State, Color) = switch line.state { case .failed, .inSession: (.warning, kn.warn); case .done: (.on, kn.text); default: (.waiting, kn.textSecond) }
        return HStack(spacing: 14 * u) { KNDot(state: dot, text: 26 * u); KNText(said, .body(26), color: ink, maxLines: 2) }.accessibilityElement(children: .combine)
    }

    private func row(_ line: StationNotice.Line, busy: Bool, focus: FocusState<String?>.Binding) -> some View {
        HStack(spacing: 20 * u) {
            VStack(alignment: .leading, spacing: 4 * u) {
                KNText(line.name, .body(28, weight: 620), maxLines: 1)
                if let s = line.status { status(line, s) } else { KNText(StationOfferText.version(line.version), .body(25), color: kn.muted, maxLines: 1) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            switch line.state {
            case .pending, .failed: TVItem(title: StationOfferText.update, id: "ligne-\(line.hostID)", focus: focus, look: .boxed, enabled: !busy) { Task { await store.noticeUpdate(line.hostID) } }
            case .inSession: TVItem(title: again(line), id: "ligne-\(line.hostID)", focus: focus, look: .boxed) { Task { await store.noticeUpdate(line.hostID, force: true) } }
            case .updating, .done: EmptyView()
            }
        }
        .padding(.vertical, 14 * u).frame(minHeight: 92 * u)
        .overlay(alignment: .top) { kn.line.frame(height: 1) }
        .frame(maxWidth: .infinity).focusSection()
    }
}
