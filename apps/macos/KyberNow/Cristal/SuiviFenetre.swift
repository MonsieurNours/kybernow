// « Comme la fenêtre » (docs/ecran-fenetre.md) : l'app dit au cœur la taille de
// l'image, le début et la fin du geste, le plein écran. Le cœur décide quand
// l'ordinateur change de taille ; ici, on ne fait que poser sa question.

import AppKit
import KyberKit

/// Ce que la fenêtre de session dit au cœur, tant que l'écran la suit.
@MainActor
final class WindowFollower {
    private var tokens: [NSObjectProtocol] = []

    init(_ window: NSWindow, engine: SessionEngine, pixels: @escaping @MainActor () -> (width: Int, height: Int)) {
        func on(_ name: Notification.Name, _ act: @escaping @MainActor () -> Void) {
            tokens.append(NotificationCenter.default.addObserver(forName: name, object: window, queue: .main) { _ in MainActor.assumeIsolated(act) })
        }
        let tell = { [weak engine] in
            let size = pixels()
            engine?.windowSize(width: size.width, height: size.height)
        }
        on(NSWindow.didResizeNotification, tell)
        // Un autre écran n'a pas les mêmes pixels par point.
        on(NSWindow.didChangeBackingPropertiesNotification, tell)
        on(NSWindow.willStartLiveResizeNotification) { [weak engine] in engine?.windowDragging(true) }
        on(NSWindow.didEndLiveResizeNotification) { [weak engine] in
            tell()
            engine?.windowDragging(false)
        }
        // Avant l'animation : ses tailles de passage ne comptent pas.
        on(NSWindow.willEnterFullScreenNotification) { [weak engine] in engine?.windowFullScreen(true) }
        on(NSWindow.didExitFullScreenNotification) { [weak engine] in
            engine?.windowFullScreen(false)
            tell()
        }
        engine.windowFullScreen(window.styleMask.contains(.fullScreen))
        tell()
    }

    deinit { tokens.forEach(NotificationCenter.default.removeObserver) }
}

extension SessionController {
    /// L'écran de l'ordinateur suit la fenêtre, si c'est la définition choisie
    /// pour lui. Une session de plus garde la taille de sa fenêtre au départ.
    func followWindow() {
        guard let engine else { return }
        guard host.settings.display == .window, extraWindow == nil, !isVisitor, let window, let screen = window.screen ?? NSScreen.main else {
            if follower != nil { engine.followWindow(max: nil) }
            follower = nil
            return
        }
        engine.onFollowQuestion = { [weak self] size in
            guard let self else { return }
            if let size { return showHint(.followGame(ScreenMode(width: size.width, height: size.height, refresh: 0)), after: 0, for: 20) }
            if case .followGame = hint { dismissHint() }
        }
        engine.onFollowFailed = { [weak self] kept, _ in
            self?.showHint(.notice(Ecran.session("taille.theComputerCouldntUseThis", ["n": LinkFormat.dims(kept.width, kept.height)]), .alerte), after: 0, for: 6)
        }
        let native = DisplayInfo.nativePixels(screen)
        engine.followWindow(max: (Int(native.width), Int(native.height)), scale: window.backingScaleFactor >= 1.5 ? 2 : 1)
        follower = WindowFollower(window, engine: engine) { [weak self] in
            guard let self, let screen = self.window?.screen ?? NSScreen.main else { return (0, 0) }
            let m = wantedMode(host.settings, on: screen)
            return (m.width, m.height)
        }
    }

    /// La réponse à « Adapter l'écran à cette fenêtre ? ».
    func answerFollow(_ yes: Bool) {
        dismissHint()
        engine?.followAnswer(yes)
    }
}
