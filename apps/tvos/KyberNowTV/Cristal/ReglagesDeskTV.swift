// Les réglages d'un ordinateur à la télé : les mêmes demandes et les mêmes
// lectures que le Mac et l'iPhone (ReglagesDesk.swift, ReglagesVrai.swift),
// dites en lignes qu'une télécommande parcourt. Ce qui demande un clavier ou un
// doigt (titres, amis, créneaux) se règle ailleurs, et la page le dit.

import AVFoundation
import Combine
import KyberKit
import Network
import SwiftUI

extension RgSection {
    /// Ce que la télé règle, dans l'ordre des maquettes.
    var tvLines: [String] {
        switch self {
        case .image: ["profil", "refaire", "codec", "debit", "couleurs", "transport", "adaptatif", "def", "agrandir", "nettete", "hz", "sync", "garder", "caler", "ecranvirtuel"]
        case .son: ["voies", "camera", "spatial", "retard"]
        case .commandes: ["telesouris", "menuretour", "menucombo", "manette", "vibrations", "padsouris", "guide", "ordre"]
        case .connexion: ["directe", "reconnexion"]
        case .ecrans: ["virtuel", "jeudef", "hdrpc", "gamma", "sonpc", "qualite"]
        case .veille: ["reveil", "reveilpar", "reveille", "eveille", "demarrer"]
        case .apps: ["ouvrir", "fermer", "saufbureau", "titres", "titresinv"]
        case .invites: ["partage", "parler"]
        case .pret: ["pretok", "duree", "steam"]
        case .videos: ["enreg", "gardervid"]
        case .maj: ["version", "canal", "relance"]
        case .fiche: ["admin", "compte", "adresse", "empreinte", "derniere", "retirer"]
        }
    }
}

/// Ce que l'Apple TV règle pour elle-même, quel que soit l'ordinateur.
struct TVOwn {
    var matches = true, spatial = true, late = true, backMenu = true, combo = true, rumble = true
    var padSpeed = 1, guide = 0, order = 0
    var set: (String, Int) -> Void = { _, _ in }
}

extension ComputerDesk {
    static let tvProfiles: [Profile] = [.jeu, .bureau, .max, .auto]
    static let tvFormats: [VideoCodec?] = [nil, .hevc, .h264, .av1, .pyrowave]
    /// Les tailles que la télécommande choisit sans clavier.
    static let tvSizes = [(2560, 1440), (1920, 1080), (1280, 720)]

    /// Les phrases de la télé : la sienne d'abord, sans celles qui donnent un raccourci du clavier.
    func tvName(_ id: String) -> String { Ecran.known("settings", "tv.setting.\(id).label") ?? rg("setting.\(id).label", ["version": stationVersion ?? "–"]) }
    func tvHelp(_ id: String) -> String {
        let s = Ecran.known("settings", "tv.setting.\(id).help") ?? t("setting.\(id).help", ["place": freeSpace ?? "–", "a": ""])
        return TVWords.spoken(s)
    }
    func tvTitle(_ s: RgSection) -> String { s == .fiche ? name : Ecran.known("settings", "tv.section.\(s.rawValue).label") ?? t("section.\(s.rawValue).title") }
    func tvAbout(_ s: RgSection) -> String { Ecran.known("settings", "tv.section.\(s.rawValue).help") ?? t("section.\(s.rawValue).help") }

    // MARK: Les lignes

    /// Une rubrique, ligne par ligne. `own` : ce que l'Apple TV règle pour tous.
    func tvRows(_ section: RgSection, own: TVOwn) -> [TVSetting] { section.tvLines.compactMap { tvRow($0, own) } }

    private func words(_ id: String, _ n: Int, tv: Bool = false) -> [TVSetting.Option] {
        (0 ..< n).map { .init(name: tv ? tvs("value.\(id).\($0)") : rg("value.\(id).\($0)"), help: tvHelp(id)) }
    }
    private func pick(_ id: String, _ options: [TVSetting.Option], _ now: Int?, off: Bool = false, help: String? = nil, _ set: @escaping (Int) -> Void) -> TVSetting {
        TVSetting(id: id, name: tvName(id), help: help ?? tvHelp(id), value: now.flatMap { options[safe: $0]?.name } ?? "", kind: .choice(options, now), off: off, choose: set)
    }
    private func flip(_ id: String, _ on: Bool, off: Bool = false, help: String? = nil, _ set: @escaping (Bool) -> Void) -> TVSetting {
        TVSetting(id: id, name: tvName(id), help: help ?? tvHelp(id), value: rg(on ? "yes" : "no"), kind: .toggle(on), off: off) { set($0 == 1) }
    }
    private func press(_ id: String, _ value: String, off: Bool = false, help: String? = nil, _ act: @escaping () -> Void) -> TVSetting {
        TVSetting(id: id, name: tvName(id), help: help ?? tvHelp(id), value: value, kind: .button, off: off) { _ in act() }
    }
    private func station(_ id: String, _ path: String, _ values: [String]) -> TVSetting {
        let parts = path.split(separator: ".").map(String.init)
        return pick(id, words(id, values.count), values.firstIndex(of: json.text(path) ?? values[0]), off: readOnly || lock == .loading) { put(parts[0], [parts[1]: values[$0]], path, values[$0]) }
    }

    private func tvRow(_ id: String, _ own: TVOwn) -> TVSetting? {
        // Pas encore lus, ou prêté : les réglages de l'ordinateur se lisent sans changer.
        let s = settings, j = json, still = readOnly || lock == .loading
        switch id {
        // Image
        case "profil":
            let now = s.profile.flatMap(Self.tvProfiles.firstIndex)
            var r = pick(id, (0 ..< 4).map { .init(name: rg("profils.noms.\($0)"), help: rg("profils.phrases.\($0)")) }, now, help: "") { act(.profile(Self.tvProfiles[$0])) }
            r.name = tvs("profile")
            r.help = now.map { rg("profils.phrases.\($0)") } ?? customWords
            if now == nil { r.value = rg("profils.perso") }
            return r
        case "refaire":
            // Les réglages du test, et quand il a eu lieu ; il se refait d'ici.
            guard !Available.everything, s.profile == .auto, let r = s.auto else { return nil }
            return TVSetting(id: id, name: AutoText.again, help: AutoText.chosenBy(r), kind: .button) { _ in act(.test) }
        case "codec":
            let from = settings(for: base ?? .jeu).map(picture)?.codec, auto = s.profile != nil || sameCodec
            let list: [(String, String, String?)] = [
                (rg("formats.auto"), rg("formats.autoT.\(from == .pyrowave ? 2 : (base == .max || base == .auto) && pyrowave && !wired ? 1 : 0)"), nil),
                ("HEVC", rg("formats.hevc"), refused["hevc"]), ("H.264", rg("formats.h264"), refused["h264"]),
                ("AV1", rg("formats.av1"), refused["av1"]), ("PyroWave", rg("formats.pyrowave"), refused["pyrowave"])]
            var help = tvHelp(id)
            // PyroWave sans câble : ce que ça risque, à la place de l'explication générale.
            if picture.codec == .pyrowave, !wired { help = rg(link == .relay ? "formats.relais" : "formats.wifi") }
            return pick(id, list.map { .init(name: $0.0, help: $0.2 ?? $0.1, refused: $0.2 != nil) }, auto ? 0 : Self.tvFormats.firstIndex(of: s.codec), help: help) { tvFormat(Self.tvFormats[$0]) }
        case "debit": return tvRate
        case "couleurs":
            let c = picture
            var no: [Int: String] = [:]
            if !ConnectionSettings.decodes444(c.codec) { no[1] = rg(c.codec == .av1 ? "couleursNon.av1" : "couleursNon.h264") }
            if c.codec == .h264 { no[2] = rg("couleursNon.h264") } else if let why = hdrRefused { no[2] = why }
            return pick(id, (0 ..< (hdrShown ? 3 : 2)).map { .init(name: rg("value.couleurs.\($0)"), help: no[$0] ?? rg("couleursT.\($0)"), refused: no[$0] != nil) }, c.colours) { i in
                if i == 2 { return act(.hdr(true)) }
                if settings.hdr { act(.hdr(false)) }
                if (i == 1) != settings.yuv444 { byHand { $0.yuv444 = i == 1 } }
            }
        case "transport":
            return pick(id, (0 ..< 2).map { .init(name: rg("value.transport.\($0)"), help: rg("transportT.\($0)")) }, s.transport == .reliable ? 1 : 0) { i in
                if (i == 1) != (s.transport == .reliable) { byHand { $0.transport = i == 1 ? .reliable : .fast } }
            }
        case "adaptatif": return flip(id, s.adaptive, help: tvHelp(id) + (picture.codec == .pyrowave ? " " + rg("debit.pause") : "")) { on in edit { $0.adaptive = on } }
        case "def": return tvSize
        case "agrandir":
            guard shows(id) else { return nil }
            return flip(id, upscale.on, help: upscaleHeld) { on in edit { $0.upscale = on } }
        case "nettete":
            guard shows(id) else { return nil }
            let now = upscale.sharpness
            return TVSetting(id: id, name: tvName(id), help: tvHelp(id), value: TVNumbers.percent(now),
                             kind: .dial(TVDial(steps: Array(stride(from: 0, through: 100, by: 5)), now: now, words: TVNumbers.percent, part: { Double($0) / 100 })), off: !upscale.on) { v in edit { $0.sharpness = v } }
        case "hz":
            // 50 images par seconde : une télé d'Europe le tient, un ordinateur le demande.
            let list = Available.everything ? [0, 60, 30] : [0, 60, 50, 30].filter { $0 == 0 || $0 < screen.hz }
            let now = s.display != .custom || s.customRefresh == screen.hz ? 0 : list.firstIndex(of: s.customRefresh)
            return pick(id, list.map { .init(name: $0 == 0 ? rg("value.hz.0") : "\($0)", help: tvHelp(id)) }, s.display == .physical ? nil : now,
                        off: s.display == .physical, help: s.display == .physical ? SettingsText.ownRefresh : nil) { tvPace(list[$0]) }
        case "sync": return pick(id, words(id, 2), s.vsync ? 0 : 1, help: tvHelp(id) + (inSession ? " " + rg("prochaine") + "." : "")) { i in edit { $0.vsync = i == 0 } }
        case "garder": return flip(id, s.keepLastImage) { on in edit { $0.keepLastImage = on } }
        case "caler": return flip(id, own.matches) { own.set(id, $0 ? 1 : 0) }
        case "ecranvirtuel":
            guard !Available.everything else { return nil }
            let on = s.display != .physical
            return TVSetting(id: id, name: String(localized: "Écran virtuel"), help: noVirtual ? String(localized: "L'ordinateur n'a pas d'écran virtuel : ses écrans restent tels quels.") : SettingsText.virtualDisplayHelp,
                             value: rg(on ? "yes" : "no"), kind: .toggle(on)) { v in edit { $0.display = v == 1 ? .match : .physical } }
        // Son
        case "voies": return pick(id, (0 ..< 5).map { .init(name: rg("value.voies.\($0)"), help: tvHelp(id)) }, AudioChoice.allCases.firstIndex(of: s.audio), help: soundNote) { i in edit { $0.audio = AudioChoice.allCases[i] } }
        case "camera": return cameraShown ? pick(id, words(id, 2), s.camera1080 ? 1 : 0) { i in edit { $0.camera1080 = i == 1 } } : nil
        case "spatial": return flip(id, own.spatial, off: s.audio == .off) { own.set(id, $0 ? 1 : 0) }
        case "retard": return flip(id, own.late) { own.set(id, $0 ? 1 : 0) }
        // Commandes
        case "telesouris":
            // Le profil Bureau la met d'office : l'interrupteur le montre, sans se laisser changer.
            let desk = s.profile == .bureau
            return flip(id, desk || s.mouse == .desktop, off: desk) { on in edit { $0.mouse = on ? .desktop : .auto } }
        // L'un des deux reste toujours allumé : sinon, plus de menu.
        case "menuretour": return flip(id, own.backMenu, off: own.backMenu && !own.combo) { own.set(id, $0 ? 1 : 0) }
        case "menucombo": return flip(id, own.combo, off: own.combo && !own.backMenu) { own.set(id, $0 ? 1 : 0) }
        case "manette": return pick(id, words(id, 3), padIndex, help: padsRefused) { i in if PadView.choices[i] != settings.padView.shown { edit { $0.padView = PadView.choices[i] } } }
        case "vibrations": return flip(id, own.rumble) { own.set(id, $0 ? 1 : 0) }
        case "padsouris": return pick(id, words(id, 3, tv: true), own.padSpeed) { own.set(id, $0) }
        case "guide":
            // « Système » n'est plus proposé ; qui l'avait choisi le garde.
            let old = own.guide == 2 ? [TVSetting.Option(name: String(localized: "Système"))] : []
            return pick(id, words(id, 2, tv: true) + old, own.guide) { own.set(id, $0) }
        case "ordre": return pick(id, words(id, 2, tv: true), own.order) { own.set(id, $0) }
        // Connexion
        case "directe":
            // Absente face à une Station d'avant ; éteinte, avec la raison, si Admin ne l'autorise pas. Un appareil de
            // confiance l'autorise du même geste, pour tous les appareils ajoutés : la ligne le dit.
            guard shows(id) else { return nil }
            let usable = directAllowed || directGrant
            return flip(id, direct && directAllowed, off: !usable, help: !usable ? t("path.adm") : directForAll ? tvHelp(id) + " " + t("path.tous") : nil) { on in
                if on, !directAllowed { put("away", ["direct": true], "away.direct", true) }
                edit { $0.direct = on }
            }
        case "reconnexion": return flip(id, s.autoReconnect) { on in edit { $0.autoReconnect = on } }
        // Écrans et son
        case "virtuel": return station(id, "screen.trigger", ["apps", "all", "off"])
        case "jeudef": return station(id, "screen.on_mode_change", ["follow", "restore"])
        case "hdrpc": return flip(id, j.text("screen.hdr") != "never", off: still) { on in put("screen", ["hdr": on ? "auto" : "never"], "screen.hdr", on ? "auto" : "never") }
        case "gamma": return shows(id) ? station(id, "screen.hdr_desktop_gamma", ["2.2", "srgb"]) : nil
        case "sonpc": return station(id, "sound.trigger", ["apps", "all", "off"])
        case "qualite": return station(id, "sound.quality", ["standard", "hd", "studio"])
        // Veille
        case "reveil": return press(id, tvs("button.reveil"), help: wakeText) { act(.admin) }
        case "reveilpar":
            guard shows(id), !wakers.isEmpty else { return nil }
            let names = [rg("value.reveilpar.0")] + wakers.map(\.name)
            return pick(id, names.map { .init(name: $0, help: tvHelp(id)) }, (wakers.firstIndex { $0.id == wokenBy } ?? -1) + 1, help: wakerNote) { act(.wokenBy($0 == 0 ? nil : wakers[$0 - 1].id)) }
        case "reveille": return shows(id) ? flip(id, j.bool("waking.others") ?? true, off: still) { put("wake/others", ["enabled": $0], "waking.others", $0) } : nil
        case "eveille": return flip(id, j.bool("awake.session") ?? true, off: still) { put("awake", ["session": $0], "awake.session", $0) }
        case "demarrer": return shows(id) ? flip(id, j.bool("startup.with_computer") ?? true, off: still) { put("startup", ["with_computer": $0], "startup.with_computer", $0) } : nil
        // Applications
        case "ouvrir":
            // Une app choisie ailleurs : son nom, à garder ou à remplacer.
            let now = launchIndex, more = now == 3 ? [TVSetting.Option(name: launchName, help: tvHelp(id))] : []
            return pick(id, (0 ..< 3).map { .init(name: rg("apps.liste.\($0)"), help: tvHelp(id)) } + more, now, off: still || launchDevice == nil) { i in tvLaunch([nil, ["kind": "uri", "target": "steam://open/bigpicture"], tvPlaynite][safe: i] ?? nil) }
        case "fermer": return tvSub(id, "close_at_end")
        case "saufbureau": return tvSub(id, "skip_desktop")
        case "titres": return titles.map { t in flip(id, t.show, off: still) { act(.titlesShow($0)) } }
        case "titresinv": return titles.map { t in pick(id, words(id, 3), t.guests, off: still || !t.show) { act(.titlesGuests($0)) } }
        // Invités, prêt, vidéos
        case "partage": return flip(id, j.bool("share.enabled") ?? true, off: still) { put("share", ["enabled": $0], "share.enabled", $0) }
        case "parler": return flip(id, share.bool("share.guests_speak") ?? false, off: still || !inSession && !Available.everything) { put("share", ["guests_speak": $0], "", nil) }
        case "pretok": return flip(id, j.bool("lend.enabled") ?? false, off: still) { put("lend", ["enabled": $0], "lend.enabled", $0) }
        case "duree": return pick(id, words(id, 4), durationIndex, off: still) { i in let v: Any = [3600, 7200, 14400][safe: i].map { $0 as Any } ?? NSNull(); put("lend", ["duration": v], "lend.duration", v) }
        case "steam":
            guard shows(id) else { return nil }
            return pick(id, (0 ..< 2).map { i in .init(name: rg("value.steam.\(i)"), help: friends.list("friends").first?.text("name").map { rg("lend.steamT.\(i)", ["a": $0]) } ?? tvHelp(id)) }, j.bool("lend.steam") == true ? 1 : 0, off: still) { put("lend", ["steam": $0 == 1], "lend.steam", $0 == 1) }
        case "enreg": return flip(id, j.bool("recordings.allowed") ?? true, off: still) { put("recordings", ["allowed": $0], "recordings.allowed", $0) }
        case "gardervid": return pick(id, words(id, 4), keepIndex, off: still) { i in let v = [7, 30, 90, 0][i]; put("recordings", ["keep_days": v], "recordings.keep_days", v) }
        case "version", "canal", "relance": return tvUpdateRow(id)
        default: return nil
        }
    }

    private var customWords: String {
        let base = base.map { rg("profils.depuis", ["p": rg("profils.noms.\(Self.tvProfiles.firstIndex(of: $0) ?? 0)")]) }
        let gap = changes == 1 ? rg("profils.ecart1") : rg("profils.ecart", ["x": "\(changes)"])
        return [rg("profils.perso"), base].compactMap { $0 }.joined(separator: " ") + ", " + gap + "."
    }

    // MARK: Le débit et la taille

    static let tvRates = [5, 10, 15, 20, 25, 30, 40, 50, 60, 70, 80, 90, 100, 120, 150, 200, 250, 300, 400, 500, 650, 800, 1000, 1250, 1500, 2000, 2500]
    private var tvRate: TVSetting {
        let c = picture, range = ConnectionSettings.bitrateRange(c.codec), top = Double(range.upperBound), own = usualBase
        var steps = Self.tvRates.filter { range.contains($0) }
        if steps.last != range.upperBound { steps.append(range.upperBound) }
        var d = TVDial(steps: steps, now: c.mbps, unit: "Mbit/s", words: TVNumbers.grouped, part: { max(0, log(Double(max(5, $0)) / 5) / log(top / 5)) })
        if settings.profile == nil, c.mbps != own {
            d.again = (rg("debit.reprendre", ["x": TVNumbers.grouped(own)]), { byHand { $0.bitrateMbps = own; $0.pyrowaveRateFollows = $0.codec == .pyrowave } })
        }
        let help = [tvHelp("debit"), rateNote].compactMap { $0 }.joined(separator: " ")
        return TVSetting(id: "debit", name: tvName("debit"), help: help, value: TVNumbers.grouped(c.mbps) + " Mbit/s", kind: .dial(d)) { v in byHand { $0.bitrateMbps = v; $0.pyrowaveRateFollows = false } }
    }

    private var tvSize: TVSetting {
        let s = settings, off = s.display == .physical, own = tvHelp("def")
        if Available.everything {
            let now = s.display == .custom ? 2 : s.limit4K ? 1 : 0
            let custom = LinkFormat.dims(2560, 1440) + ". " + TVWords.first(rg("customResolution.help"))
            let helps: [String] = [own, LinkFormat.dims(3840, 2160), custom]
            return pick("def", helps.enumerated().map { i, h in TVSetting.Option(name: rg("value.def.\(i)"), help: h) }, now) { i in
                edit { ($0.display, $0.limit4K) = (i == 2 ? .custom : .match, i == 1); if i == 2 { ($0.customWidth, $0.customHeight) = (2560, 1440) } }
            }
        }
        // La télé s'arrête à la 4K : « Au plus 4K » n'y changerait rien, et une taille se choisit par son nom.
        let sizes = Self.tvSizes.filter { $0.0 < screen.width }
        let same = s.display != .custom || s.customWidth == screen.width && s.customHeight == screen.height
        let now = same ? 0 : sizes.firstIndex { $0.0 == s.customWidth && $0.1 == s.customHeight }.map { $0 + 1 }
        return pick("def", [.init(name: rg("value.def.0"), help: own)] + sizes.map { .init(name: LinkFormat.dims($0.0, $0.1), help: String(localized: "L'écran virtuel de l'ordinateur prend cette définition")) }, off ? nil : now,
                    off: off, help: off ? SettingsText.ownDefinition : nil) { i in
            let hz = s.display == .custom ? s.customRefresh : screen.hz
            edit {
                if i == 0, hz == screen.hz { $0.display = .match; return }
                let size = i == 0 ? (screen.width, screen.height) : sizes[i - 1]
                ($0.display, $0.customWidth, $0.customHeight, $0.customRefresh) = (.custom, size.0, size.1, hz)
            }
        }
    }

    private func tvPace(_ hz: Int) {
        edit {
            if $0.display != .custom {
                guard hz != 0 else { return }
                ($0.display, $0.customWidth, $0.customHeight) = (.custom, screen.width, screen.height)
            }
            $0.customRefresh = hz == 0 ? screen.hz : hz
            if hz == 0, $0.customWidth == screen.width, $0.customHeight == screen.height { $0.display = .match }
        }
    }

    private func tvFormat(_ codec: VideoCodec?) {
        guard let codec else {
            // Le format du profil : le seul écart, s'il y en avait un, disparaît.
            guard settings.profile == nil, let s = settings(for: base ?? .jeu) else { return }
            return byHand { $0.codec = s.codec; if $0.codec != .pyrowave, $0.pyrowaveRateFollows { $0.bitrateMbps = s.bitrateMbps }; $0.pyrowaveRateFollows = false }
        }
        let m = mode(settings)
        byHand {
            let was = $0.codec
            $0.codec = codec
            if !ConnectionSettings.decodes444(codec) { $0.yuv444 = false }
            // PyroWave demande dix fois plus de débit : on suit, dans un sens comme dans l'autre.
            guard (was == .pyrowave) != (codec == .pyrowave) else { return }
            $0.bitrateMbps = codec == .pyrowave ? PyroWaveRules.mbps(width: m.w, height: m.h, refresh: m.hz, yuv444: $0.yuv444) : CoreValues.mbpsAfterPyroWave($0.bitrateMbps)
            $0.pyrowaveRateFollows = codec == .pyrowave
        }
    }

    // MARK: Les applications

    private var tvPlaynite: [String: Any]? {
        apps.list("apps").first { (($0.text("target") ?? "") + " " + ($0.text("name") ?? "")).lowercased().contains("playnite") }.map { ["kind": $0.text("kind") ?? "app", "target": $0.text("target") ?? ""] } ?? ["kind": "app", "target": "playnite"]
    }
    private func tvLaunch(_ a: [String: Any]?) {
        guard let d = launchDevice, let id = d.text("id") else { return }
        act(.launch(device: id, a.map { $0.merging(["close_at_end": d.bool("launch.close_at_end") ?? true, "skip_desktop": d.bool("launch.skip_desktop") ?? true]) { $1 } }))
    }
    private func tvSub(_ id: String, _ key: String) -> TVSetting {
        let d = launchDevice, none = launchIndex == 0
        return flip(id, none ? launchDefaults : d?.bool("launch.\(key)") ?? false, off: readOnly || none || key == "close_at_end" && d?.bool("launch.can_close") == false) { on in
            guard let d, let device = d.text("id"), let kind = d.text("launch.kind") else { return }
            var l: [String: Any] = ["kind": kind, "target": d.text("launch.target") ?? "", "close_at_end": d.bool("launch.close_at_end") ?? false, "skip_desktop": d.bool("launch.skip_desktop") ?? false]
            l[key] = on
            act(.launch(device: device, l))
        }
    }

    // MARK: La mise à jour

    private func tvUpdateRow(_ id: String) -> TVSetting? {
        let going = stationTask != nil && !stationTaskFailed
        switch id {
        case "version":
            switch release {
            case let .ready(v, _): return press(id, rg("button.version.done"), off: going, help: [rg("stationUpdate.dispo", ["version": v]) + ".", releaseNote ?? tvHelp(id)].joined(separator: " ")) { act(.update) }
            case let .setup(v): return press(id, "", off: true, help: StationText.requiresSetup(v)) {}
            case .forbidden: return press(id, "", off: true, help: restartRefused) {}
            case .blocked: return press(id, "", off: true, help: StationText.blocked) {}
            case .none: return press(id, going ? stationTask ?? "" : busy == "version" ? rg("stationUpdate.cherche") : tvs("button.version"), off: going || !canUpdate, help: stationTaskFailed ? stationTask : canUpdate ? nil : restartRefused) { act(.check) }
            }
        case "canal":
            guard json.has("update.channel") else { return nil }
            return pick(id, words(id, 2), json.text("update.channel") == "beta" ? 1 : 0, off: readOnly) { let v = $0 == 1 ? "beta" : "stable"; put("update", ["channel": v], "update.channel", v) }
        default: return press(id, tvs("button.relance"), off: going || !canRestart, help: canRestart ? nil : restartRefused) { act(.restart) }
        }
    }

    // MARK: L'aperçu d'un choix

    /// L'ordinateur tel qu'il serait avec ce choix : l'aperçu le montre avant qu'on le prenne.
    func trying(_ section: RgSection, _ id: String, _ option: Int?, own: TVOwn) -> ComputerDesk {
        guard let option else { return self }
        final class Box { var s: ConnectionSettings; init(_ s: ConnectionSettings) { self.s = s } }
        let box = Box(settings)
        var d = self
        d.edit = { $0(&box.s) }
        d.put = { _, _, _, _ in }
        d.act = { a in
            switch a {
            case let .profile(p): if p != .auto || box.s.auto != nil { box.s.apply(p) }
            case let .hdr(on): box.s.hdr = on
            default: break
            }
        }
        d.tvRow(id, own)?.choose(option)
        var after = self
        after.settings = box.s
        return after
    }
}

enum TVWords {
    /// Sans les phrases qui donnent un raccourci du clavier.
    static func spoken(_ s: String) -> String { sentences(s).filter { !$0.contains("⌃") && !$0.contains("⌘") }.joined(separator: " ") }
    static func first(_ s: String) -> String { sentences(s).first ?? s }
    private static func sentences(_ s: String) -> [String] {
        var out: [String] = [], now = ""
        for w in s.split(separator: " ", omittingEmptySubsequences: false) { now += now.isEmpty ? w : " " + w; if w.hasSuffix(".") { out.append(now); now = "" } }
        return now.isEmpty ? out : out + [now]
    }
}
