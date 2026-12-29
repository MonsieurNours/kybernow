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
                .preferredColorScheme(app.appearance.scheme)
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
/// `-demoWidth 320 -demoHeight 568` (iPad) : l'app dans une fenêtre de cette taille (vue partagée, Stage
/// Manager, petit iPhone) ; sous 600 points, en largeur réduite comme le fait iPadOS.
private struct DemoWidth: ViewModifier {
    private let width = CGFloat(UserDefaults.standard.double(forKey: "demoWidth"))
    private let height = CGFloat(UserDefaults.standard.double(forKey: "demoHeight"))

    func body(content: Content) -> some View {
        if width > 0 {
            content
                .environment(\.horizontalSizeClass, width < 600 ? .compact : .regular)
                .frame(width: width, height: height > 0 ? height : nil)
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
        RootStage(app: app)
        .hdrCalibrationCover(isPresented: $app.calibrating)
        // Le panneau du test du profil Auto, ouvert depuis l'accueil.
        .modifier(AutoTestPresenter(model: app.autoTest, origin: .home))
        // Accueil au premier lancement, « Hors de chez vous ? » (WelcomeViews.swift).
        .modifier(WelcomePresenter(app: app, welcome: app.welcome))
        .sheet(item: $app.sheet) { sheet in
            Group { switch sheet {
            case let .addHost(candidate): AddHostView(link: candidate)
            case .scan: AddHostView(link: nil, scan: true)
            case let .join(link): JoinView(link: link)
            case let .settings(id): SettingsView(hostID: id)
            case .appSettings: AppSettingsView()
            case let .invite(invite): InviteView(invite: invite)
            case let .borrowPassword(id):
                if let computer = app.borrowed.computer(id) { BorrowPasswordView(computer: computer) }
            case let .consoleSettings(id):
                if let console = app.playstation.console(id) { ConsoleSettingsView(console: console, store: app.playstation) }
            } }
            // Ces écrans attendent leur refonte : ils sont dessinés pour le fond sombre.
            .preferredColorScheme(.dark)
        }
        .confirmationDialog(app.removing?.question ?? "", isPresented: Binding(get: { app.removing != nil }, set: { if !$0 { app.removing = nil } }), titleVisibility: .visible) {
            Button(StationText.removeConfirm, role: .destructive) { if let r = app.removing { app.remove(r) } }
            Button(StationText.cancel, role: .cancel) {}
        }
        .confirmationDialog(AccountText.signOutQuestion(app.signingOut?.displayName ?? ""), isPresented: Binding(get: { app.signingOut != nil }, set: { if !$0 { app.signingOut = nil } }), titleVisibility: .visible) {
            Button(AccountText.signOut, role: .destructive) { if let a = app.signingOut { app.accounts.signOut(a) } }
            Button(StationText.cancel, role: .cancel) {}
        }
        // En données mobiles, « Sessions en données mobiles » coupé : on
        // demande avant d'ouvrir la session (AppModel.connect).
        .alert(Text("Se connecter en données mobiles ?"),
               isPresented: Binding(get: { app.mobileDataAsk != nil }, set: { if !$0 { app.mobileDataAsk = nil } }),
               presenting: app.mobileDataAsk) { id in
            Button("Se connecter") { app.connect(id, mobileDataOK: true) }
            Button("Toujours autoriser") {
                app.prefs.allowCellular = true
                app.connect(id)
            }
            Button("Annuler", role: .cancel) {}
        } message: { _ in
            Text("Une session peut consommer plusieurs gigaoctets par heure sur votre forfait.")
        }
        // Consoles PlayStation : l'association (compte PSN, puis le code de la console).
        .sheet(item: Binding(get: { app.playstation.pairing }, set: { app.playstation.pairing = $0 })) { target in
            PairConsoleSheet(target: target, store: app.playstation)
        }
        // Après une mise à jour de l'app : les Stations à mettre à jour aussi
        // (LinkUI.swift), sur l'accueil seulement.
        .modifier(StationNoticePresenter(store: app.store, free: app.launched && app.sheet == nil && !app.inSession))
        .onChange(of: app.inSession, initial: true) { _, inSession in
            sessionChanged(inSession)
        }
    }

    private func sessionChanged(_ inSession: Bool) {
        // Une partie sur console se joue couchée ; un ordinateur, comme on tient l'appareil, sauf avec la manette à l'écran.
        if let lock = HomeRules.locksLandscape(session: app.session != nil, console: app.consoleSession != nil) { Orientation.lockLandscape(lock) }
        // Une partie sur console : rien n'est demandé aux ordinateurs pour leurs titres.
        Titles.pause(app.consoleSession != nil)
        // Mise à jour des Stations : ni bandeau ni vérification en session ; l'avis attend la fin.
        app.store.sessionOpen = inSession
    }
}
