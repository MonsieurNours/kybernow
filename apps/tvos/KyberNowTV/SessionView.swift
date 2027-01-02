// La session à l'écran : l'image de l'ordinateur, seule ; son menu et ses
// rappels. La connexion, l'entrée dans l'image et les échecs sont sur la scène
// de l'app (Cristal/Stage.swift, Pages.swift) ; le passage et la carte de la
// connexion, plus bas, ne servent plus qu'aux consoles PlayStation.
//
// L'image vit dans un GCEventViewController : tant que le menu est fermé, la
// manette et la télécommande ne parlent qu'au jeu (le bouton Retour ne fait
// pas quitter l'app, il ouvre le menu) ; menu ouvert, elles pilotent KyberNow.

import AVKit
import GameController
import KyberKit
import SwiftUI

struct SessionView: View {
    @ObservedObject var session: SessionController
    @EnvironmentObject private var pads: GamepadBridge
    @Environment(\.dynamicTypeSize) private var type

    var body: some View {
        ZStack {
            Color.black
            // L'ordinateur, en direct, plein écran, opaque, sans transformation
            // ni coin arrondi : menu fermé, la couche Metal est seule. Une couche
            // transparente laissée au-dessus d'elle, même à opacité 0, oblige
            // tvOS à composer l'image au lieu de l'envoyer telle quelle à
            // l'écran, soit un balayage de plus (16,7 ms à 60 Hz).
            // Pendant la reconnexion, la télécommande revient à l'app (question posée).
            SessionStage(view: session.streamView, gameOnly: SessionRules.gameOwnsRemote(session.phase.stage) && !session.ownsInputs, scale: 1, corner: 0)
                .frame(width: 1920, height: 1080)
            if showsStop, let near = session.near {
                TVAsDisplay(name: session.host.name, place: near.place, shown: session.stopShown, leaving: session.withdrawing) { session.stopDisplay() }.environment(\.knUnit, type.tvScale)
            } else if showsBoard { TVSessionBoard(session: session, share: session.share, lend: session.lend) }
        }
        .frame(width: 1920, height: 1080)
        .ignoresSafeArea()
        .onExitCommand {
            // Bouton Retour quand l'app a la main : il ferme le menu, garde la
            // session (« Vous êtes toujours là ? »), ou annule l'attente.
            session.exitCommand()
        }
        .fullScreenCover(isPresented: Binding(get: { session.sheet != nil && session.sheet != .shortcuts }, set: { if !$0 { closeSheet() } })) {
            switch session.sheet {
            case .pads: GamepadsView(inSession: true, onClose: closeSheet).environmentObject(pads)
            case .settings: if let app = AppModel.shared { TVComputerSettings(hostID: session.host.id, onClose: closeSheet, live: session, auto: app.autoTest).environmentObject(session.store).background { KN.color(0x05070A).ignoresSafeArea() } }
            case .typing: TVTyping(name: session.host.name, send: { session.type($0); session.closeMenu() }, close: closeSheet).knTheme(session.host.crystal, overPicture: true, alwaysDark: true)
            // Les raccourcis se posent sur l'image (SessionBoardTV.swift).
            case .shortcuts, nil: EmptyView()
            }
        }
    }

    private func closeSheet() {
        let was = session.sheet
        session.sheet = nil
        if was == .settings { session.settingsReturned() }
    }

    /// Un écran de plus : « Arrêter » seulement, le temps qu'il se montre et se retire.
    private var showsStop: Bool { session.phase == .streaming && (session.stopShown || session.withdrawing || session.boardLingers) }

    /// Rien au-dessus de l'image quand il n'y a rien à dire.
    private var showsBoard: Bool {
        guard session.revealedAt != nil else { return false }
        if case .reconnecting = session.phase { return true }
        return session.phase == .streaming && (session.menuOpen || session.idle != nil || session.figuresPinned || session.noticeShown != nil || leaving)
    }

    /// L'avis ou le menu se retire encore : ce qui le dessine reste le temps qu'il parte.
    private var leaving: Bool { session.boardLingers }
}

// MARK: - L'image (GCEventViewController)

struct SessionStage: UIViewControllerRepresentable {
    let view: StreamView
    /// La manette et la télécommande ne parlent qu'au jeu.
    let gameOnly: Bool
    /// Recul de l'image (menu, passage) et coins arrondis : animés par UIKit,
    /// sur la vue elle-même. Un effet SwiftUI sur une vue Metal la fige sur
    /// une copie de sa première image.
    let scale: CGFloat
    let corner: CGFloat

    func makeUIViewController(context: Context) -> GCEventViewController {
        let controller = GCEventViewController()
        let container = UIView(frame: CGRect(x: 0, y: 0, width: 1920, height: 1080))
        container.backgroundColor = .black
        view.frame = container.bounds
        view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        view.layer.cornerCurve = .continuous
        // Le découpage aux coins arrondis n'est posé que le temps du menu :
        // un masque sur la vue, même rectangulaire, empêche la présentation
        // directe de la couche Metal (voir SessionView).
        view.clipsToBounds = corner > 0
        container.addSubview(view)
        controller.view = container
        controller.controllerUserInteractionEnabled = !gameOnly
        apply(animated: false)
        return controller
    }

    func updateUIViewController(_ controller: GCEventViewController, context: Context) {
        controller.controllerUserInteractionEnabled = !gameOnly
        apply(animated: true)
    }

    private func apply(animated: Bool) {
        // Agrandissement autour d'un point à 30 % de la hauteur, comme dans la maquette.
        let anchorY = (0.3 - 0.5) * view.bounds.height
        let transform = CGAffineTransform(a: scale, b: 0, c: 0, d: scale, tx: 0, ty: anchorY * (1 - scale))
        guard view.transform != transform || view.layer.cornerRadius != corner else { return }
        let view = self.view
        if corner > 0 { view.clipsToBounds = true }
        let change = {
            view.transform = transform
            view.layer.cornerRadius = corner
        }
        // Coins revenus à zéro : le découpage est retiré, une fois l'animation finie.
        let settle = { (finished: Bool) in
            if finished, corner == 0, view.layer.cornerRadius == 0 { view.clipsToBounds = false }
        }
        if animated {
            UIView.animate(withDuration: scale == 1 && corner == 0 ? 1.2 : 0.5, delay: 0,
                           usingSpringWithDamping: 1, initialSpringVelocity: 0, options: [.beginFromCurrentState, .allowUserInteraction],
                           animations: change, completion: settle)
        } else {
            change()
            settle(true)
        }
    }
}
