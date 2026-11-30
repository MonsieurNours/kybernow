// KyberNow Link pour l'iPhone et l'iPad.

import KyberKit
import SwiftUI
import UIKit

@main
struct KyberNowApp: App {
    @UIApplicationDelegateAdaptor(AppDelegate.self) private var delegate
    @StateObject private var app = AppModel()

    init() {
        Theme.registerFonts()
        // Le cœur Rust : son journal dans le journal unifié, la langue de l'app.
        Core.install()
        _ = GamepadBridge.shared
        // Décodeurs sondés (PyroWave compris : une image de test décodée par le GPU)
        // et pipeline Metal compilé hors du fil principal, avant le premier flux.
        DispatchQueue.global(qos: .userInitiated).async { DecoderCapabilities.prepare() }
        // Câble Ethernet ou non (« Auto » et PyroWave, docs/pyrowave-client-apple.md).
        NetworkLink.start()
    }

    var body: some Scene {
        WindowGroup {
            Group {
                // `-demoHDR YES` (Debug) : la mire PQ par le vrai rendu, à la place de l'app.
                if let demo = HDRDemoHolder.demo {
                    HDRDemoView(demo: demo).ignoresSafeArea().statusBarHidden()
                } else {
                    RootView()
                }
            }
                .environmentObject(app)
                .environmentObject(app.store)
                .environmentObject(app.store.imagery)
                .environmentObject(app.cloud)
                .environmentObject(app.discovery)
                .environmentObject(GamepadBridge.shared)
                .preferredColorScheme(.dark)
                #if DEBUG && targetEnvironment(simulator)
                .modifier(DemoWidth())
                #endif
                .onOpenURL { app.open($0) }
        }
    }
}

/// La mire HDR de démonstration, gardée en vie pour l'app (nil hors démonstration).
@MainActor
enum HDRDemoHolder {
    static let demo: HDRDemo? = HDRDemo.requested ? HDRDemo() : nil
}

#if DEBUG && targetEnvironment(simulator)
/// `-demoWidth 320` (iPad) : l'app dans une fenêtre de cette largeur (vue partagée, Stage Manager) ;
/// sous 600 points, en largeur réduite comme le fait iPadOS.
private struct DemoWidth: ViewModifier {
    private let width = CGFloat(UserDefaults.standard.double(forKey: "demoWidth"))

    func body(content: Content) -> some View {
        if width > 0 {
            content
                .environment(\.horizontalSizeClass, width < 600 ? .compact : .regular)
                .frame(width: width)
                .clipped()
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(Color(white: 0.25))
        } else {
            content
        }
    }
}
#endif

/// Orientation : la session est toujours en paysage sur iPhone ; ailleurs, libre.
final class AppDelegate: NSObject, UIApplicationDelegate {
    static var orientationLock: UIInterfaceOrientationMask = .all

    func application(_ application: UIApplication, supportedInterfaceOrientationsFor window: UIWindow?) -> UIInterfaceOrientationMask {
        Self.orientationLock
    }

    /// L'écran externe a sa scène à nous (ExternalDisplay) ; la fenêtre de
    /// l'app reste celle de SwiftUI.
    func application(_ application: UIApplication, configurationForConnecting session: UISceneSession, options: UIScene.ConnectionOptions) -> UISceneConfiguration {
        if session.role == .windowExternalDisplayNonInteractive {
            let config = UISceneConfiguration(name: "Écran externe", sessionRole: session.role)
            config.delegateClass = ExternalSceneDelegate.self
            return config
        }
        return UISceneConfiguration(name: nil, sessionRole: session.role)
    }
}

enum Orientation {
    /// iPhone : paysage pendant la session, portrait ou paysage ailleurs.
    @MainActor
    static func lockLandscape(_ landscape: Bool) {
        guard !DeviceDisplay.isPad else { return }
        AppDelegate.orientationLock = landscape ? .landscape : .allButUpsideDown
        for case let scene as UIWindowScene in UIApplication.shared.connectedScenes {
            scene.requestGeometryUpdate(.iOS(interfaceOrientations: AppDelegate.orientationLock)) { _ in }
            scene.keyWindow?.rootViewController?.setNeedsUpdateOfSupportedInterfaceOrientations()
        }
    }
}

struct RootView: View {
    @EnvironmentObject private var app: AppModel

    var body: some View {
        ZStack {
            Theme.background.ignoresSafeArea()
            HomeView()
                .opacity(app.launched ? 1 : 0)
            if !app.launched {
                LaunchView { withAnimation(Theme.join) { app.launched = true } }
                    .transition(.opacity)
            }
            if let session = app.session {
                SessionView(session: session)
                    .transition(.opacity)
                    .zIndex(2)
            }
            if let session = app.consoleSession {
                PlayStationSessionView(session: session)
                    .transition(.opacity)
                    .zIndex(2)
            }
            if let toast = app.toast {
                VStack {
                    Spacer()
                    Text(toast)
                        .font(Theme.sans(14, .medium))
                        .foregroundStyle(Theme.text)
                        .padding(.horizontal, 18)
                        .padding(.vertical, 12)
                        .glass(16)
                        .padding(.bottom, 24)
                }
                .transition(.move(edge: .bottom).combined(with: .opacity))
                .zIndex(3)
            }
        }
        .hdrCalibrationCover(isPresented: $app.calibrating)
        // Le panneau du test du profil Auto, ouvert depuis l'accueil.
        .modifier(AutoTestPresenter(model: app.autoTest, origin: .home))
        // Accueil au premier lancement, « Hors de chez vous ? » (WelcomeViews.swift).
        .modifier(WelcomePresenter(app: app, welcome: app.welcome))
        .sheet(item: $app.sheet) { sheet in
            switch sheet {
            case let .addHost(candidate): AddHostView(link: candidate)
            case let .join(link): JoinView(link: link)
            case let .settings(id): SettingsView(hostID: id)
            case .appSettings: AppSettingsView()
            case let .invite(invite): InviteView(invite: invite)
            case let .borrowPassword(id):
                if let computer = app.borrowed.computer(id) { BorrowPasswordView(computer: computer) }
            case let .consoleSettings(id):
                if let console = app.playstation.console(id) { ConsoleSettingsView(console: console, store: app.playstation) }
            }
        }
        // Consoles PlayStation : l'association (compte PSN, puis le code de la console).
        .sheet(item: Binding(get: { app.playstation.pairing }, set: { app.playstation.pairing = $0 })) { target in
            PairConsoleSheet(target: target, store: app.playstation)
        }
        // Après une mise à jour de l'app : les Stations à mettre à jour aussi
        // (LinkUI.swift), sur l'accueil seulement.
        .modifier(StationNoticePresenter(store: app.store, free: app.launched && app.sheet == nil && !app.inSession))
        .onChange(of: app.inSession, initial: true) { _, inSession in
            Orientation.lockLandscape(inSession)
            // Mise à jour des Stations : ni bandeau ni vérification en session ; l'avis attend la fin.
            app.store.sessionOpen = inSession
        }
    }
}
