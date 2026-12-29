// Les pièces de l'ancien écran de session qui servent encore à une partie sur
// console PlayStation (PlayStationSessionView.swift), jusqu'à ce qu'elle prenne
// le tiroir et les pages de la 0.90.

import KyberKit
import SwiftUI
import UIKit

/// Les deux moitiés de l'accueil (l'ordinateur, son nom, le bouton allumé),
/// le tube de néon de la couture à 45°, puis l'ouverture sur l'image. Même
/// passage que sur Mac et Apple TV.
struct Passage: View {
    /// L'ordinateur (sa dernière image) ; nil : une console, sur sa signature (`seed`).
    let host: Host?
    let open: Bool
    /// Le titre de la session (« Invité sur {nom} » pour un invité) et le bouton de l'accueil qu'il imite.
    var title: String?
    var button = String(localized: "Se connecter")
    /// Une console PlayStation : la signature de son accueil.
    var seed: String?
    @State private var tube = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        GeometryReader { g in
            let w = g.size.width, h = g.size.height
            let push = max(w, h) * 0.5
            ZStack {
                half(.topLeading, size: g.size)
                    .offset(x: open && !reduceMotion ? -push : 0, y: open && !reduceMotion ? -push : 0)
                half(.bottomTrailing, size: g.size)
                    .offset(x: open && !reduceMotion ? push : 0, y: open && !reduceMotion ? push : 0)
                // La couture : lumière et tube néon, le long de x + y = (w + h) / 2.
                ZStack {
                    Rectangle()
                        .fill(EllipticalGradient(colors: [Theme.accentFill.opacity(0.45), Theme.accentFill.opacity(0)], center: .center, startRadiusFraction: 0, endRadiusFraction: 0.5))
                        .frame(width: (w + h) * 1.1, height: min(w, h) * 0.6)
                        .blendMode(.screen)
                    ZStack {
                        Ellipse().fill(EllipticalGradient(colors: [Theme.accentFill.opacity(0.75), Theme.accentFill.opacity(0)], center: .center, startRadiusFraction: 0, endRadiusFraction: 0.5))
                            .frame(height: 84).blur(radius: 14)
                        Capsule().fill(Theme.accent).frame(height: 15).blur(radius: 5).opacity(0.95)
                        Capsule().fill(Theme.rgb(0xB9AFFF)).frame(height: 6)
                        Capsule().fill(Theme.neonCore).frame(height: 3).shadow(color: .white, radius: 4)
                    }
                    .frame(width: (w + h) * 0.72)
                    .mask(LinearGradient(stops: [.init(color: .clear, location: 0), .init(color: .black, location: 0.14),
                                                 .init(color: .black, location: 0.86), .init(color: .clear, location: 1)],
                                         startPoint: .leading, endPoint: .trailing))
                    .scaleEffect(x: tube ? 1 : 0.25, y: 1)
                }
                .rotationEffect(.degrees(-45))
                .position(x: w / 2, y: h / 2)
                .opacity(open ? 0 : (tube ? 1 : 0))
            }
            .opacity(open ? 0 : 1)
            .blur(radius: open && !reduceMotion ? 12 : 0)
            .animation(.timingCurve(0.2, 0.9, 0.1, 1, duration: reduceMotion ? 0.6 : 1.2), value: open)
        }
        .onAppear {
            // Allumage du tube : grésillement, puis lumière franche.
            if reduceMotion { tube = true; return }
            withAnimation(.easeOut(duration: 0.08)) { tube = true }
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.09) { withAnimation(.linear(duration: 0.05)) { tube = false } }
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.16) { withAnimation(.easeOut(duration: 0.25)) { tube = true } }
        }
    }

    private func half(_ corner: Alignment, size: CGSize) -> some View {
        let compact = size.height < 500
        return ZStack(alignment: .topLeading) {
            if let host { HostBackdrop(host: host) } else { Signature(seed: seed ?? "KyberNow").opacity(0.8) }
            VStack(alignment: .leading, spacing: 12) {
                Text(title ?? host?.name ?? "")
                    .font(Theme.display(compact ? 34 : 54, 680))
                    .tracking(-(compact ? 34 : 54) * 0.04)
                    .lineLimit(2)
                    .minimumScaleFactor(0.5)
                    .foregroundStyle(Theme.text)
                Text(button)
                    .font(Theme.sans(17, .semibold))
                    .padding(.horizontal, 20)
                    .frame(height: 56)
                    .background(SignalCorner(radius: 9, chamfer: 10).fill(Theme.accentFill))
                    .foregroundStyle(.white)
                    .neon(.lit)
            }
            .frame(maxWidth: 360, alignment: .leading)
            .padding(.leading, 24)
            .padding(.top, size.height * (compact ? 0.22 : 0.34))
        }
        .frame(width: size.width, height: size.height, alignment: .topLeading)
        .clipShape(HalfShape(corner: corner))
    }
}

/// Moitié de l'écran le long de la couture (45°, par le centre).
struct HalfShape: Shape {
    let corner: Alignment

    func path(in r: CGRect) -> Path {
        let w = r.width, h = r.height
        let s = (w + h) / 2 // x + y = s
        var p = Path()
        // Points où la couture coupe les bords.
        let top = CGPoint(x: min(w, s), y: max(0, s - w))
        let bottom = CGPoint(x: max(0, s - h), y: min(h, s))
        if corner == .topLeading {
            p.move(to: .zero)
            p.addLine(to: CGPoint(x: top.x, y: 0))
            if top.y > 0 { p.addLine(to: top) }
            if bottom.x > 0 { p.addLine(to: bottom) }
            p.addLine(to: CGPoint(x: 0, y: bottom.y))
        } else {
            p.move(to: top.y > 0 ? top : CGPoint(x: top.x, y: 0))
            p.addLine(to: CGPoint(x: w, y: top.y))
            p.addLine(to: CGPoint(x: w, y: h))
            p.addLine(to: CGPoint(x: bottom.x, y: h))
            if bottom.x > 0 { p.addLine(to: bottom) } else { p.addLine(to: CGPoint(x: 0, y: bottom.y)) }
        }
        p.closeSubpath()
        return p
    }
}

/// La carte de connexion, commune aux ordinateurs et aux consoles
/// (docs/link-ui.md, « Connexion ») : le symbole allumé, l'état (les étapes),
/// « Annuler ».
struct ConnectingCardLayout<Status: View>: View {
    let cancel: () -> Void
    @ViewBuilder let status: () -> Status

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            HStack(spacing: 14) {
                Mark(size: 30, level: .lit)
                status()
                Spacer(minLength: 0)
            }
            Button("Annuler", action: cancel)
                .buttonStyle(GlassButton(height: 48, fontSize: 16))
                .frame(maxWidth: .infinity)
        }
        .padding(18)
        .glass(22, tint: 0.5)
    }
}

/// Une étape de la connexion : faite (coche), en cours (roue, « … »), à venir.
struct ConnectingStep: View {
    let index: Int
    let title: String
    let current: Int

    var body: some View {
        let done = index < current
        let now = index == current
        HStack(spacing: 10) {
            ZStack {
                if done {
                    Icon("check", size: 12, bold: true).foregroundStyle(Theme.ok)
                } else if now {
                    HomeSpinner(size: 13).foregroundStyle(Theme.accentLight)
                } else {
                    Circle().strokeBorder(Theme.ghost, lineWidth: 1.4).frame(width: 9, height: 9)
                }
            }
            .frame(width: 16, height: 16)
            Text(now ? title + "…" : title)
                .font(Theme.sans(15, now ? .semibold : .regular))
                .foregroundStyle(done || now ? Theme.text : Theme.faint)
        }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(now ? .updatesFrequently : [])
    }
}

/// Sous la barre pilotée par la manette : le jeu ne reçoit rien.
struct PadModeNote: View {
    var body: some View {
        Text("Pendant la barre, la manette pilote KyberNow Link ; le jeu ne reçoit rien.")
            .font(Theme.sans(12)).foregroundStyle(Theme.muted)
            .multilineTextAlignment(.center)
            .fixedSize(horizontal: false, vertical: true)
            // Sous la barre, sur une ligne comme sur deux (fenêtre étroite).
            .alignmentGuide(.bottom) { $0[.top] - 12 }
    }
}

/// Une commande de la barre : son icône et son libellé.
struct BarItemLabel: View {
    let icon: String
    let text: String

    var body: some View {
        VStack(spacing: 2) {
            Icon(icon, size: 18).foregroundStyle(Theme.accentLight)
            Text(text).font(Theme.sans(9.5)).foregroundStyle(Theme.text2).lineLimit(1)
        }
        .frame(minWidth: 48, minHeight: 44)
        .padding(.horizontal, 4)
    }
}

struct StateCapsule<Actions: View>: View {
    var icon: String?
    var tint: Color = Theme.muted
    var neon = false
    let title: String
    let detail: String?
    @ViewBuilder var actions: () -> Actions

    var body: some View {
        // Fenêtre étroite (iPad en vue partagée) : les boutons passent sous le texte.
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 12) {
                message
                actions()
            }
            VStack(alignment: .trailing, spacing: 8) {
                HStack(spacing: 12) { message }
                HStack(spacing: 12) { actions() }
            }
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 10)
        .glass(16, tint: 0.55)
        .transition(.opacity.combined(with: .offset(y: -10)))
    }

    @ViewBuilder private var message: some View {
        if neon {
            Mark(size: 24, level: .lit)
        } else if let icon {
            Icon(icon, size: 20).foregroundStyle(tint)
        }
        VStack(alignment: .leading, spacing: 3) {
            Text(title).font(Theme.sans(14, .semibold)).foregroundStyle(Theme.text)
            if let detail { Text(detail).font(Theme.sans(12.5)).foregroundStyle(Theme.muted) }
        }
        .frame(minWidth: 110, idealWidth: 110, maxWidth: .infinity, alignment: .leading)
    }
}

/// « La connexion a échoué » (avant l'image) ou « La session s'est arrêtée »,
/// puis la raison en une phrase.
struct SessionFailure: View {
    /// L'ordinateur ; nil : une console, sur sa signature (`seed`).
    let host: Host?
    var seed: String?
    /// Le titre : le nom de l'ordinateur, ou « Invité sur {nom} ».
    var title: String?
    let message: String
    /// Avant la première image.
    var connecting = true
    /// Fin d'une session d'invité par le partage : la raison seule, sans titre d'échec.
    var shareEnd = false
    /// Le surtitre de la carte (« KyberNow Share » pour la fin d'un emprunt).
    var eyebrow: String?
    /// Le bouton de fin (« Fermer » pour un emprunt), sinon « Retour ».
    var doneTitle: String?
    /// Un emprunt coupé (réseau perdu) : « Vous pouvez revenir pendant 15 min. » et « Revenir ».
    var comeBack: (() -> Void)?
    let done: () -> Void

    private var reason: String {
        let text = message.prefix(1).uppercased() + message.dropFirst()
        return text.hasSuffix(".") ? text : text + "."
    }

    var body: some View {
        ZStack(alignment: .topLeading) {
            if let host { HostBackdrop(host: host, online: false) } else { Signature(seed: seed ?? "KyberNow").opacity(0.5) }
            VStack(alignment: .leading, spacing: 16) {
                if let eyebrow { Theme.eyebrow(eyebrow, color: Theme.faint) }
                if !shareEnd {
                    HStack(spacing: 10) {
                        Icon("warning", size: 20).foregroundStyle(Theme.warn)
                        Theme.eyebrow(connecting ? String(localized: "La connexion a échoué") : String(localized: "La session s'est arrêtée"), color: Theme.warnText)
                    }
                }
                Text(title ?? host?.name ?? "").font(Theme.display(40, 680)).tracking(-40 * 0.04).foregroundStyle(Theme.text)
                Text(reason)
                    .font(Theme.sans(16)).foregroundStyle(Theme.text2)
                if let comeBack {
                    Text(LendText.comeBackHint).font(Theme.sans(15)).foregroundStyle(Theme.text)
                    Button(LendText.comeBack, action: comeBack)
                        .buttonStyle(PrimaryButton())
                        .frame(maxWidth: 320)
                        .padding(.top, 8)
                    Button(doneTitle ?? String(localized: "Retour"), action: done)
                        .buttonStyle(GlassButton(height: 48, fontSize: 16))
                        .frame(maxWidth: 320)
                } else if let doneTitle {
                    Button(doneTitle, action: done)
                        .buttonStyle(PrimaryButton())
                        .frame(maxWidth: 320)
                        .padding(.top, 8)
                } else {
                    Button("Retour", action: done)
                        .buttonStyle(PrimaryButton())
                        .frame(maxWidth: 320)
                        .padding(.top, 8)
                }
            }
            .frame(maxWidth: 520, alignment: .leading)
            .padding(32)
        }
        .ignoresSafeArea()
    }
}

enum Format {
    private static var french: Bool { LanguageChoice.effective == "fr" }

    /// « 9,8 ms » (une décimale sous 100 ms).
    static func ms(_ v: Double) -> String {
        let s = v >= 100 ? String(Int(v.rounded())) : String(format: "%.1f", v)
        return (french ? s.replacingOccurrences(of: ".", with: ",") : s) + " ms"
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
