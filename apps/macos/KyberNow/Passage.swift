// Le passage (maquette « App · Le passage ») : l'accueil, photographié, se
// coupe en deux le long de la couture à 45° ; un tube néon s'allume dans la
// coupure pendant la préparation, puis les deux moitiés s'écartent et
// l'image de l'ordinateur apparaît derrière. À la fin, elles se referment sur
// la dernière image avant que l'accueil revienne.
//
// Core Animation : tout est animé par le serveur d'affichage, sur le GPU,
// sans solliciter l'app pendant que le décodeur démarre.

import AppKit
import QuartzCore

/// Délégué des fenêtres d'une session (la sienne, celles de ses autres
/// écrans) : il cache la barre des menus et le Dock en plein écran, et
/// prévient de la fermeture demandée (bouton rouge, ⌘W), que la session fait
/// elle-même une fois finie.
final class SessionWindowDelegate: NSObject, NSWindowDelegate {
    var onClose: (() -> Void)?
    var onExitFullScreen: (() -> Void)?

    // Plein écran sans barre des menus ni Dock : le haut de l'écran est à la barre KyberNow.
    func window(_ window: NSWindow, willUseFullScreenPresentationOptions proposedOptions: NSApplication.PresentationOptions = []) -> NSApplication.PresentationOptions {
        [.fullScreen, .hideDock, .hideMenuBar]
    }

    /// Fermer, c'est se déconnecter : la fenêtre reste le temps de la fin.
    func windowShouldClose(_ sender: NSWindow) -> Bool {
        guard let onClose else { return true }
        onClose()
        return false
    }

    func windowDidExitFullScreen(_ notification: Notification) {
        onExitFullScreen?()
    }
}
