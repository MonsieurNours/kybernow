// Pièces des écrans d'avant la 0.90 qui servent encore : boutons, avis des
// Stations, témoin d'attente. Chacune part avec l'écran qui s'en sert.

import KyberKit
import SwiftUI

// MARK: - Bouton principal

/// Le filet clair le long du pan coupé (coin de signal du bouton principal).
struct HomeChamferEdge: Shape {
    var chamfer: CGFloat

    func path(in r: CGRect) -> Path {
        var p = Path()
        p.move(to: CGPoint(x: r.maxX + 1, y: r.maxY - chamfer - 1))
        p.addLine(to: CGPoint(x: r.maxX - chamfer - 1, y: r.maxY + 1))
        return p
    }
}

/// « Se connecter » : aplat Spectre, pan coupé bordé de givre. Hors ligne
/// (« Réessayer »), le même bouton en encre, sans lumière.
struct HomeCTAStyle: ButtonStyle {
    var online: Bool
    var height: CGFloat
    var fontSize: CGFloat
    /// Lumière du moment : l'allumage à l'arrivée, la veille au survol du pointeur.
    var glow: NeonLevel = .off

    /// Pan coupé à 8 pt du coin (mesuré sur la diagonale), filet de 1,8 pt.
    private static let cut: CGFloat = 8 * 2.squareRoot()
    private static let edge: CGFloat = 8.9 * 2.squareRoot()

    func makeBody(configuration: Configuration) -> some View {
        let shape = SignalCorner(radius: 9, chamfer: Self.cut)
        return configuration.label
            .font(Theme.sans(fontSize, .semibold))
            .foregroundStyle(Color.white)
            .frame(minHeight: height)
            .background(shape.fill(online ? Theme.accentFill : Theme.line))
            .overlay(
                HomeChamferEdge(chamfer: Self.edge)
                    .stroke(online ? Theme.neonCore : Theme.line2, lineWidth: 1.8)
                    .clipShape(shape)
            )
            .contentShape(shape)
            .neon(online ? (configuration.isPressed ? .flash : glow) : .off)
            .scaleEffect(configuration.isPressed ? 0.97 : 1)
            .animation(.easeOut(duration: 0.15), value: configuration.isPressed)
    }
}

/// Bouton rond de la barre du haut (QR code, ajout, réglages) : verre, 44 pt.
struct HomeCircleStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .foregroundStyle(Theme.text)
            .frame(width: 44, height: 44)
            .glass(22)
            .contentShape(Circle())
            .scaleEffect(configuration.isPressed ? 0.94 : 1)
            .animation(.easeOut(duration: 0.15), value: configuration.isPressed)
    }
}

/// Bouton en pilule de la barre du haut (iPad : « Scanner un QR code »).
struct HomePillStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(Theme.sans(15, .medium))
            .foregroundStyle(Theme.text)
            .lineLimit(1)
            .padding(.leading, 14).padding(.trailing, 18)
            .frame(height: 44)
            .glass(22)
            .contentShape(Capsule())
            .scaleEffect(configuration.isPressed ? 0.97 : 1)
            .animation(.easeOut(duration: 0.15), value: configuration.isPressed)
    }
}

/// Une carte touchée s'enfonce un peu (le retour du doigt).
struct HomePressStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed ? 0.97 : 1)
            .animation(.easeOut(duration: 0.15), value: configuration.isPressed)
    }
}

// MARK: - Mise à jour des Stations

/// L'avis après une mise à jour de l'app (maquette « MajStationAvis ») : une
/// feuille par-dessus l'accueil, jamais pendant une session ni par-dessus une
/// autre feuille ; il attend leur fin.
struct StationNoticePresenter: ViewModifier {
    @ObservedObject var store: HostStore
    let free: Bool

    func body(content: Content) -> some View {
        content.sheet(isPresented: Binding(get: { free && store.stationNotice != nil },
                                           set: { if !$0, store.stationNotice != nil { store.noticeDismiss() } })) {
            StationNoticeSheet(store: store)
                .presentationDetents([.medium, .large])
        }
    }
}

struct StationNoticeSheet: View {
    @ObservedObject var store: HostStore

    var body: some View {
        if let notice = store.stationNotice {
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    Icon("arrow-up", size: 26, bold: true).foregroundStyle(Theme.accent)
                    Text(notice.title).font(Theme.sans(22, .semibold)).foregroundStyle(Theme.text)
                        .fixedSize(horizontal: false, vertical: true)
                    Text(notice.text).font(Theme.sans(15)).foregroundStyle(Theme.muted)
                        .fixedSize(horizontal: false, vertical: true)
                    if notice.single, let line = notice.lines.first {
                        if let status = line.status { lineStatus(line, status) }
                    } else {
                        VStack(spacing: 0) {
                            ForEach(notice.lines) { line in
                                row(line, busy: notice.busy)
                                if line.id != notice.lines.last?.id { Divider().overlay(Theme.line) }
                            }
                        }
                        .glass(14)
                    }
                    VStack(spacing: 10) {
                        if !notice.allDone {
                            if notice.single, let line = notice.lines.first {
                                if case .inSession = line.state {
                                    primary(StationConfirm(hostID: line.hostID, kind: .update, device: "").confirmLabel) {
                                        Task { await store.noticeUpdate(line.hostID, force: true) }
                                    }
                                } else {
                                    primary(StationText.update) { Task { await store.noticeUpdate(line.hostID) } }
                                        .disabled(notice.busy)
                                }
                            } else {
                                primary(StationOfferText.updateAll) { store.noticeUpdateAll() }
                                    .disabled(notice.busy)
                            }
                        }
                        Button { store.noticeDismiss() } label: {
                            Text(notice.dismissLabel).frame(maxWidth: .infinity)
                        }
                        .buttonStyle(HomePillStyle())
                    }
                    .padding(.top, 4)
                }
                .padding(24)
            }
            .background(Theme.surface.ignoresSafeArea())
            .preferredColorScheme(.dark)
        }
    }

    private func primary(_ title: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(title).lineLimit(1).frame(maxWidth: .infinity)
        }
        .buttonStyle(HomeCTAStyle(online: true, height: 52, fontSize: 17))
    }

    private func lineStatus(_ line: StationNotice.Line, _ status: String) -> some View {
        HStack(spacing: 8) {
            if line.state == .updating { HomeSpinner(size: 14) }
            if line.state == .done { Icon("check", size: 14, bold: true).foregroundStyle(Theme.ok) }
            Text(status).font(Theme.sans(13.5)).foregroundStyle(lineColor(line)).fixedSize(horizontal: false, vertical: true)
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
        HStack(spacing: 12) {
            VStack(alignment: .leading, spacing: 4) {
                Text(line.name).font(Theme.sans(15.5, .semibold)).foregroundStyle(Theme.text).lineLimit(1)
                if let status = line.status {
                    lineStatus(line, status)
                } else {
                    Text(StationOfferText.version(line.version)).font(Theme.sans(13.5)).foregroundStyle(Theme.muted)
                }
            }
            Spacer(minLength: 10)
            switch line.state {
            case .pending, .failed:
                Button { Task { await store.noticeUpdate(line.hostID) } } label: { Text(StationOfferText.update).lineLimit(1) }
                    .buttonStyle(HomePillStyle())
                    .disabled(busy)
            case .inSession:
                Button { Task { await store.noticeUpdate(line.hostID, force: true) } } label: {
                    Text(StationConfirm(hostID: line.hostID, kind: .update, device: "").confirmLabel).lineLimit(1)
                }
                .buttonStyle(HomePillStyle())
            case .updating, .done:
                EmptyView()
            }
        }
        .padding(.horizontal, 16).padding(.vertical, 12)
    }
}

/// Petit cercle qui tourne pendant qu'on cherche l'ordinateur (« Réessayer »).
struct HomeSpinner: View {
    var size: CGFloat = 20
    @State private var turn = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        Icon("arrows-clockwise", size: size, bold: true)
            .rotationEffect(.degrees(turn ? 360 : 0))
            .onAppear {
                guard !reduceMotion else { return }
                withAnimation(.linear(duration: 1).repeatForever(autoreverses: false)) { turn = true }
            }
    }
}
