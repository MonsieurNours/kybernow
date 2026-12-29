// « Comme la fenêtre » (docs/ecran-fenetre.md) : l'app dit au cœur la taille de
// l'image, le début et la fin du geste, le plein écran. Le cœur décide quand
// l'ordinateur change de taille ; ici, on montre sa proposition ou sa question.

import AppKit
import KyberKit
import SwiftUI

/// Ce que la fenêtre de session dit au cœur, tant que l'écran la suit.
@MainActor
final class WindowFollower {
    private var tokens: [NSObjectProtocol] = []

    /// `size` : la taille à montrer pendant le geste ; nil quand il finit.
    init(_ window: NSWindow, engine: SessionEngine, pixels: @escaping @MainActor () -> (width: Int, height: Int), size show: @escaping @MainActor ((width: Int, height: Int)?) -> Void) {
        func on(_ name: Notification.Name, _ act: @escaping @MainActor () -> Void) {
            tokens.append(NotificationCenter.default.addObserver(forName: name, object: window, queue: .main) { _ in MainActor.assumeIsolated(act) })
        }
        let tell = { [weak engine] in
            let size = pixels()
            engine?.windowSize(width: size.width, height: size.height)
        }
        var held = false
        on(NSWindow.didResizeNotification) {
            tell()
            if held { show(pixels()) }
        }
        // Un autre écran n'a pas les mêmes pixels par point.
        on(NSWindow.didChangeBackingPropertiesNotification, tell)
        on(NSWindow.willStartLiveResizeNotification) { [weak engine] in
            held = true
            engine?.windowDragging(true)
        }
        on(NSWindow.didEndLiveResizeNotification) { [weak engine] in
            tell()
            held = false
            engine?.windowDragging(false)
            show(nil)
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

/// L'heure et l'attente des avis.
@MainActor
final class FollowClock {
    var now: () -> TimeInterval = { ProcessInfo.processInfo.systemUptime }
    var rest: () async -> Void = { try? await Task.sleep(for: .milliseconds(500)) }
}

/// Ce que le cœur propose ou demande, tant que la fenêtre garde cette taille.
struct FollowShown: Equatable {
    enum Kind { case offer, question }
    let kind: Kind
    let text: String
    /// L'avis est sur l'image. Refermé, la commande reste dans le panneau Image.
    var notice = true

    static let questionTime = 10.0, offerTime = 12.0
    static var adapt: String { String(localized: "Adapter l'écran") }
}

/// La taille de la fenêtre qu'on tire.
struct WindowSizeTag: View {
    let size: String
    var body: some View {
        KNText(size, .custom(13, weight: 500, leading: 1, tracking: -0.035, mono: true), color: KNPalette(dark: true, tint: .spectre).text, maxLines: 1)
            .fixedSize()
            .padding(.horizontal, 11.7).padding(.vertical, 6.5)
            .background(Color(red: 9 / 255, green: 13 / 255, blue: 18 / 255).opacity(0.88), in: RoundedRectangle(cornerRadius: 6))
            .padding(.bottom, 20)
            .accessibilityHidden(true)
    }
}

extension SessionController {
    /// L'écran de l'ordinateur suit la fenêtre, si c'est la définition choisie
    /// pour lui. Une session de plus garde la taille de sa fenêtre au départ.
    func followWindow() {
        guard let engine else { return }
        guard host.settings.display == .window, extraWindow == nil, !isVisitor, let window else {
            if follower != nil { engine.followWindow(max: nil) }
            return stopFollowing()
        }
        engine.onFollow = { [weak self] in self?.follow($0) }
        let largest = Self.largestScreen(NSScreen.screens.map(DisplayInfo.nativePixels))
        // L'échelle reste celle du début : le texte ne saute pas du simple au double.
        let room = (width: largest.width, height: largest.height, scale: followRoom?.scale ?? (window.backingScaleFactor >= 1.5 ? 2 : 1))
        followRoom = room
        engine.followWindow(max: (room.width, room.height), scale: room.scale)
        follower = WindowFollower(window, engine: engine) { [weak self] in
            guard let self, let screen = self.window?.screen ?? NSScreen.main else { return (0, 0) }
            let m = wantedMode(host.settings, on: screen)
            return (m.width, m.height)
        } size: { [weak self] in self?.resizing($0) }
    }

    /// « 1860 × 920 », en bas de l'image : pendant le geste, puis le temps que
    /// l'ordinateur change ou que la personne réponde.
    func resizing(_ size: (width: Int, height: Int)?) {
        followSizeHide?.cancel()
        if let size { return followSize = LinkFormat.dims(size.width, size.height) }
        followSizeHide = Task { [weak self] in
            try? await Task.sleep(for: .seconds(1.5))
            if !Task.isCancelled, self?.followShown?.notice != true { self?.followSize = nil }
        }
    }

    /// La fenêtre peut passer sur n'importe quel écran branché : la place est
    /// celle du plus large et du plus haut.
    static func largestScreen(_ screens: [(width: Int, height: Int)]) -> (width: Int, height: Int) {
        (screens.map(\.width).max() ?? 0, screens.map(\.height).max() ?? 0)
    }

    /// Un écran branché ou débranché. Plus petit, la place d'avant suffit.
    func followScreens() {
        guard follower != nil, let room = followRoom else { return }
        let largest = Self.largestScreen(NSScreen.screens.map(DisplayInfo.nativePixels))
        if largest.width > room.width || largest.height > room.height { followWindow() }
    }

    func stopFollowing() {
        follower = nil
        followRoom = nil
        followSize = nil
        show(follow: nil)
    }

    private func follow(_ notice: SessionEngine.FollowNotice) {
        switch notice {
        case let .offer(_, text): show(follow: FollowShown(kind: .offer, text: text))
        case let .question(_, text): show(follow: FollowShown(kind: .question, text: text))
        case .cleared: show(follow: nil)
        case let .failed(_, _, text):
            show(follow: nil)
            showHint(.notice(text, .alerte), after: 0, for: 6)
        }
    }

    func show(follow shown: FollowShown?) {
        guard shown != followShown else { return }
        followHide?.cancel()
        // Le même avis, plus tard, attend de nouveau sa demi-seconde.
        followGate.show([])
        withAnimation(shown == nil ? .easeIn(duration: 0.25) : Theme.easeOut) { followShown = shown }
        if shown?.notice != true {
            followRect = .zero
            followSize = nil
        }
        updateCompositing()
        guard let shown, shown.notice else { return }
        Self.announce((shown.kind == .question ? Ecran.session("taille.matchTheDisplayToThis") + " " : "") + shown.text)
        followHide = Task { [weak self, followClock] in
            // Seulement le temps où on le voit : une demande d'invité passe devant,
            // et la manette ou un panneau ouvert laissent le temps de choisir.
            var left = shown.kind == .question ? FollowShown.questionTime : FollowShown.offerTime
            // Le temps vraiment passé : un Mac chargé dort plus d'une demi-seconde.
            var last = followClock.now()
            while left > 0 {
                await followClock.rest()
                guard !Task.isCancelled, let self else { return }
                let now = followClock.now()
                if followSeen { left -= now - last }
                last = now
            }
            self?.closeFollow()
        }
    }

    private var followSeen: Bool { noticeShown?.id.hasPrefix("follow.") == true && !padMode && panel == nil }

    /// La croix, ou le temps passé : ce n'est pas une réponse, rien ne change
    /// et la commande reste dans le panneau Image.
    func closeFollow() {
        guard var shown = followShown, shown.notice else { return }
        shown.notice = false
        show(follow: shown)
    }

    func answerFollow(_ yes: Bool) {
        show(follow: nil)
        engine?.followAnswer(yes)
    }

    /// L'avis à montrer ; ses boutons attendent une demi-seconde : il arrive
    /// quand la souris vient de lâcher la fenêtre.
    func followNotice(_ kind: FollowShown.Kind) -> NoticeFacts? {
        guard let shown = followShown, shown.kind == kind, shown.notice else { return nil }
        func act(_ id: String, _ title: String, primary: Bool = false, _ yes: Bool) -> NoticeAction {
            NoticeAction(id, title, primary: primary) { [weak self] in self?.followGate.run { self?.answerFollow(yes) } }
        }
        switch kind {
        case .question:
            return NoticeFacts(id: "follow.question", icon: .displays, title: Ecran.session("taille.matchTheDisplayToThis"), text: shown.text,
                               actions: [act("no", Ecran.session("taille.keep"), false), act("yes", Ecran.session("taille.match"), primary: true, true)])
        case .offer:
            return NoticeFacts(id: "follow.offer", icon: .displays, text: shown.text, actions: [act("adapt", FollowShown.adapt, true)], close: { [weak self] in self?.closeFollow() })
        }
    }
}
