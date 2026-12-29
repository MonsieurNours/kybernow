// Les avis de l'icône, en notifications de macOS : une fois chacun, retirés
// quand ils n'ont plus lieu d'être (demande traitée ou expirée). Leurs textes
// et leurs boutons viennent de server/tray/view/src/notices.rs.

import Foundation
import UserNotifications

final class Notifier: NSObject, UNUserNotificationCenterDelegate {
    private let center = UNUserNotificationCenter.current()
    private var shown: Set<String> = []
    private var knocked: Date?
    private var categories: [String: UNNotificationCategory] = [:]
    /// La demande du bouton touché, ou celle d'un clic sur la notification.
    var onOrder: ((JSON) -> Void)?

    override init() {
        super.init()
        center.delegate = self
        #if !ESSAI
        center.requestAuthorization(options: [.alert, .sound]) { _, _ in }
        #endif
    }

    func update(_ notices: [JSON]) {
        var now: Set<String> = []
        for notice in notices {
            guard let id = notice["id"] as? String else { continue }
            now.insert(id)
            if shown.contains(id) || (notice["once"] as? Bool == true && !first(id)) { continue }
            show(notice, id)
        }
        let gone = Array(shown.subtracting(now))
        shown = now
        if !gone.isEmpty {
            center.removeDeliveredNotifications(withIdentifiers: gone)
            center.removePendingNotificationRequests(withIdentifiers: gone)
        }
    }

    private func show(_ notice: JSON, _ id: String) {
        let buttons = notice["buttons"] as? [JSON] ?? []
        // Une sorte d'avis a toujours les mêmes boutons.
        let kind = String(id.prefix { $0 != ":" })
        if categories[kind] == nil {
            let actions = buttons.enumerated().map { i, b in
                // Faire entrer quelqu'un demande un Mac déverrouillé : sur l'écran
                // verrouillé, un passant ne peut pas accepter (STMAC-05).
                UNNotificationAction(identifier: "\(i)", title: b["text"] as? String ?? "", options: b["unlocked"] as? Bool == true ? [.authenticationRequired] : [])
            }
            categories[kind] = UNNotificationCategory(identifier: kind, actions: actions, intentIdentifiers: [], options: [])
            center.setNotificationCategories(Set(categories.values))
        }
        let content = UNMutableNotificationContent()
        content.title = notice["title"] as? String ?? ""
        content.body = notice["text"] as? String ?? ""
        content.categoryIdentifier = kind
        // « Toc toc » pour une demande, une fois, trois secondes d'écart au moins ; les autres avis sont muets (docs/sons.md).
        if notice["knock"] as? Bool == true, knocked.map({ Date().timeIntervalSince($0) >= 3 }) ?? true {
            content.sound = UNNotificationSound(named: UNNotificationSoundName("knock.wav"))
            knocked = Date()
        }
        content.userInfo = ["orders": jsonText([notice["open"] ?? NSNull()] + buttons.map { $0["cmd"] ?? NSNull() })]
        center.add(UNNotificationRequest(identifier: id, content: content, trigger: nil))
    }

    /// Une version prête ne s'annonce qu'une fois, même après un redémarrage.
    private func first(_ id: String) -> Bool {
        let key = "avis"
        var seen = UserDefaults.standard.stringArray(forKey: key) ?? []
        if seen.contains(id) { return false }
        seen.append(id)
        UserDefaults.standard.set(Array(seen.suffix(20)), forKey: key)
        return true
    }

    // L'icône n'a pas de fenêtre au premier plan : la notification s'affiche quand même.
    func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification,
                                withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void) {
        completionHandler([.banner, .list, .sound])
    }

    func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
                                withCompletionHandler completionHandler: @escaping () -> Void) {
        let text = response.notification.request.content.userInfo["orders"] as? String ?? "[]"
        let orders = (try? JSONSerialization.jsonObject(with: Data(text.utf8))) as? [Any] ?? []
        let index = response.actionIdentifier == UNNotificationDefaultActionIdentifier ? 0 : (Int(response.actionIdentifier) ?? -2) + 1
        if response.actionIdentifier != UNNotificationDismissActionIdentifier, orders.indices.contains(index), let order = orders[index] as? JSON {
            DispatchQueue.main.async { [weak self] in self?.onOrder?(order) }
        }
        completionHandler()
    }
}
