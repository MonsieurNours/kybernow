// « Envoyer le journal » sur l'Apple TV (docs/link-ui.md, « Réglages de
// l'app » › À propos, étapes par QR code) : le journal est préparé, chiffré
// sur l'Apple TV et déposé sur le relais du compte KyberNow (sinon le relais
// public), qui ne peut pas le lire ; le téléphone qui scanne le QR code
// l'ouvre, puis l'enregistre ou le partage (`AppJournal`, docs/relais.md,
// « Dépôt d'un journal »). Le panneau relit l'état du dépôt toutes les 2 s ;
// « Terminé » retire un dépôt pas encore ouvert.

import KyberKit
import SwiftUI

@MainActor
final class JournalSend: ObservableObject {
    enum Step: Equatable {
        case preparing, uploading
        case code(AppJournal.Deposit)
        case opened, expired
        case failed(AppJournal.Failure)
    }

    @Published private(set) var step: Step = .preparing
    private var qr: (url: String, image: CGImage)?
    private var polling: Task<Void, Never>?
    private let relay: String?

    init(relay: String?) {
        self.relay = relay
    }

    /// Le QR code du dépôt, fait une fois.
    func image(for deposit: AppJournal.Deposit) -> CGImage? {
        if let qr, qr.url == deposit.url { return qr.image }
        guard let image = Share.qrImage(for: deposit.url) else { return nil }
        qr = (deposit.url, image)
        return image
    }

    /// Prépare, dépose, puis suit le dépôt jusqu'à son ouverture ou son expiration.
    func start() {
        polling?.cancel()
        step = .preparing
        #if DEBUG
        // Démonstration : rien ne part.
        if AppModel.shared?.store.demo == true { step = .failed(.unreachable); return }
        #endif
        polling = Task { [weak self, relay] in
            // « Préparation du journal… » se voit le temps de lire le journal.
            try? await Task.sleep(for: .milliseconds(300))
            self?.step = .uploading
            let result = await AppJournal.upload(relay: relay)
            guard let self, !Task.isCancelled else { return }
            switch result {
            case let .failure(f):
                self.step = .failed(f)
            case let .success(deposit):
                self.step = .code(deposit)
                await self.follow(deposit)
            }
        }
    }

    private func follow(_ deposit: AppJournal.Deposit) async {
        while !Task.isCancelled {
            try? await Task.sleep(for: .seconds(2))
            guard !Task.isCancelled, case .code = step else { return }
            if Date() >= deposit.expires {
                step = .expired
                return
            }
            switch await AppJournal.state(deposit) {
            case .opened:
                step = .opened
                return
            case .gone:
                step = .expired
                return
            case .waiting, .unreachable:
                // Un relais muet un instant : le QR code reste, l'état se relit.
                break
            }
        }
    }

    /// « Terminé » : le dépôt pas encore ouvert est retiré.
    func finish() {
        polling?.cancel()
        polling = nil
        if case let .code(deposit) = step { Task { await AppJournal.remove(deposit) } }
    }
}
