// Une date et une durée dites simplement, pareil sur le Mac, l'iPhone et l'iPad.

import Foundation
import KyberKit

/// Dates, durées et mesures dites comme on les dit.
enum Moment {
    /// Français : « 14 h 05 », « le 3 octobre » ; anglais : heure et date
    /// dans le format de la région du Mac.
    private static var french: Bool { LanguageChoice.effective == "fr" }

    static func describe(_ date: Date, now: Date = Date()) -> String {
        let cal = Calendar.current
        let time = french
            ? date.formatted(.dateTime.hour(.twoDigits(amPM: .omitted)).minute(.twoDigits).locale(Locale(identifier: "fr_FR")))
                .replacingOccurrences(of: ":", with: " h ")
            : date.formatted(date: .omitted, time: .shortened)
        if cal.isDateInToday(date) {
            return now.timeIntervalSince(date) < 120 ? String(localized: "à l'instant") : String(localized: "aujourd'hui, \(time)")
        }
        if cal.isDateInYesterday(date) { return String(localized: "hier, \(time)") }
        let days = cal.dateComponents([.day], from: cal.startOfDay(for: date), to: cal.startOfDay(for: now)).day ?? 0
        if days < 7 { return String(localized: "il y a \(days) jours") }
        let day = french
            ? date.formatted(.dateTime.day().month(.wide).locale(Locale(identifier: "fr_FR")))
            : date.formatted(.dateTime.day().month(.wide))
        return String(localized: "le \(day)")
    }

    static func duration(_ seconds: TimeInterval) -> String {
        let minutes = Int(seconds / 60)
        if minutes < 60 { return "\(max(1, minutes)) min" }
        let rest = String(format: "%02d", minutes % 60)
        return "\(minutes / 60) h \(rest)"
    }

    /// Une décimale sous 100 ms, virgule en français, point en anglais.
    static func ms(_ value: Double, unit: Bool = true) -> String {
        var text = value >= 100 ? String(Int(value.rounded())) : String(format: "%.1f", value)
        if french { text = text.replacingOccurrences(of: ".", with: ",") }
        return unit ? "\(text) ms" : text
    }
}
