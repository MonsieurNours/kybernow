// « Réglages de l'app » : ce qui vaut pour tous les ordinateurs, et ce que ce
// Mac sait faire. Les mêmes pièces que pour un ordinateur.

import GameController
import KyberKit
import SwiftUI

enum RgAppSection: String, CaseIterable {
    case comptes, general, appareil, manettes, raccourcis, playstation, majapp, apropos
    var icon: KN.Icon {
        switch self { case .comptes: .accounts; case .general: .reglages; case .appareil: .laptop; case .manettes: .sticks; case .raccourcis: .clavier; case .playstation: .pad; case .majapp: .update; case .apropos: .info }
    }
    var lines: [String] {
        switch self {
        case .comptes: ["icloud"]
        case .general: ["langue", "apparence", "sons", "ouverture", "accueil"]
        case .appareil: ["hdrcal", "quelmicro", "echo", "testpad"]
        case .manettes: []
        case .raccourcis: ["rappel"]
        case .playstation: ["psn", "consoles"]
        case .majapp: ["versionapp", "canalapp"]
        case .apropos: ["journal", "licences"]
        }
    }
}

/// Ce que les pages montrent, et ce qu'on leur demande.
struct AppDesk {
    struct Account: Identifiable { var id: String, name: String, email: String, relay: String, tint: KN.Tint = .spectre }
    struct Decoder: Identifiable { var id: String, on: Bool, detail: String }
    struct Line: Identifiable { var id: String, name: String, detail: String, paired: Bool }
    struct Relay { var text = "", line: String?, bad = false, ready = false, help: String?, canAsk = false, access: String? }

    /// L'appareil : ses raccourcis, et ce qui n'est qu'au Mac.
    var platform = ShortcutContext.Device.mac
    var mac: Bool { platform == .mac }
    /// Les réglages que seul cet appareil a, à la suite des autres.
    var more: (RgAppSection) -> [RgRow] = { _ in [] }
    var here = rg("thisDevice")
    var hereInline = rg("thisDeviceInline")
    var accounts: [Account] = []
    var signingIn = false
    var icloud = true
    var icloudNote: (text: String, warning: Bool)?
    var sync: Bool?
    var deviceCode: String?
    /// nil : Auto (la langue du Mac).
    var language: Int?
    var languageNote: String?
    var appearance: KNAppearance = .dark
    /// Les sons de l'interface ; la maquette les dessine éteints.
    var sounds = false
    var opensAtLogin = true
    var loginNote: String?
    var chip = ""
    var screen = ""
    var decoders: [Decoder] = []
    var hdr: String?
    var microphones: [String] = []
    var microphone = 0
    var echo = true
    var pad: String?
    var reminder = true
    var keys: [(String, String)] = []
    var keysLead = ""
    var psn: [Line] = []
    var consoles: [Line] = []
    var version = ""
    var system = ""
    var trial: String?
    var newest: String?
    var updates = true
    var searching = false
    var beta = false
    var journalBusy = false
    /// « Toujours accepter » : ceux dont les demandes passent sans question (docs/ecran-en-plus.md).
    struct Accepted: Identifiable { var id: String, name: String, detail: String, icon: KN.Icon = .laptop }
    var accepted: [Accepted] = []

    var set: (_ id: String, _ value: Int) -> Void = { _, _ in }
    var act: (Act) -> Void = { _ in }
    enum Act { case manage(String), dropAccepted(String), signOut(String), signIn(String), welcome, calibrate, shortcuts, update, journal, licences, addPSN, pair(String), console(String), send, loginSettings }

    func t(_ key: String, _ more: [String: String] = [:]) -> String { rg(key, ["moi": here, "lemoi": hereInline].merging(more) { $1 }) }

    func shows(_ id: String) -> Bool {
        switch id {
        case "ouverture", "quelmicro": return mac || !Available.everything && id == "quelmicro"
        case "hdrcal": return hdr != nil
        case "testpad": return !mac
        case "versionapp", "canalapp": return updates
        default: return true
        }
    }

    func search(_ text: String) -> [ComputerDesk.Hit] {
        let q = ComputerDesk.plain(text.trimmingCharacters(in: .whitespaces))
        guard !q.isEmpty else { return [] }
        var found: [(Int, ComputerDesk.Hit)] = []
        for s in RgAppSection.allCases {
            for id in s.lines where shows(id) {
                if let n = RgWords.rank(id, q) { found.append((n, .init(id: id, section: .image, title: rg("setting.\(id).label", ["version": version]), place: t("section.\(s.rawValue).title")))) }
            }
        }
        return found.enumerated().sorted { ($0.element.0, $0.offset) < ($1.element.0, $1.offset) }.prefix(11).map(\.element.1)
    }
}

struct RgAppPage: View {
    let desk: AppDesk
    let section: RgAppSection
    var start = Start()
    /// L'état d'ouverture des détails (vitrine).
    struct Start { var relay: AppDesk.Relay?, signOut: String?, pads: PadsShot? }
    @StateObject private var probe = AccountRelayModel()
    @State private var other = false
    @State private var leaving: String?
    @State private var trying = false
    @Environment(\.rgPhone) private var phone
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            RgHeader(title: desk.t("section.\(section.rawValue).title"), help: desk.t("section.\(section.rawValue).help")) {}
            switch section {
            case .comptes: accounts
            case .general: RgList(rows: general)
            case .appareil: device
            case .manettes: RgPads(still: start.pads)
            case .raccourcis: shortcuts
            case .playstation: RgList(rows: playstation)
            case .majapp: RgList(rows: updates)
            case .apropos: about
            }
        }
        .onAppear { leaving = start.signOut; other = start.relay != nil }
    }

    // MARK: Lignes

    private func row(_ id: String, _ c: some View, help: String? = nil, below: AnyView? = nil) -> RgRow {
        RgRow(id: id, title: rg("setting.\(id).label", ["version": desk.version]), help: help ?? desk.t("setting.\(id).help"), later: false, control: AnyView(c), below: below)
    }
    private func toggle(_ id: String, _ on: Bool, note: (String, Bool)? = nil) -> RgRow {
        var r = row(id, RgSwitch(label: rg("setting.\(id).label"), on: on) { desk.set(id, $0 ? 1 : 0) }, below: note.map { n in n.1 ? AnyView(RgWarn(n.0)) : AnyView(RgHelp(n.0, size: 14.5)) })
        r.beside = true
        return r
    }
    private func choice(_ id: String, _ titles: [String], _ i: Int?) -> RgRow { row(id, RgChoice(label: rg("setting.\(id).label"), titles: titles, selection: i) { desk.set(id, $0) }) }

    // MARK: Comptes

    @ViewBuilder private var accounts: some View {
        VStack(spacing: 0) {
            ForEach(desk.accounts) { a in
                RgColumns(alignment: .center, spacing: 10, gap: 10) {
                    HStack(spacing: 10 * u) {
                    KNMiniBlock(side: 58 * u).environment(\.kn, kn.with(tint: a.tint)).padding(.trailing, 8 * u)
                    VStack(alignment: .leading, spacing: 0) {
                        KNText(a.name, .custom(18, weight: 620), maxLines: 1)
                        KNText(a.email, .custom(15, leading: 1.4), color: kn.muted, maxLines: 1)
                        KNText(a.relay, .custom(13, leading: 1.4, tracking: -0.02, mono: true), color: kn.muted, maxLines: 1)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    RgControls {
                        if leaving == a.id {
                            KNText(desk.t("app.sortirQ"), .custom(15), color: kn.textSecond, maxLines: phone ? nil : 1)
                            KNButton(rg("app.sortir"), size: .small) { leaving = nil; desk.act(.signOut(a.id)) }
                            KNButton(rg("app.annuler"), kind: .bare, size: .small) { leaving = nil }
                        } else {
                            KNButton(rg("app.gerer"), size: .small) { desk.act(.manage(a.id)) }
                            KNButton(rg("app.sortir"), kind: .bare, size: .small) { leaving = a.id }
                        }
                    }
                }
                .padding(.vertical, (phone ? 14 : 0) * u)
                .frame(minHeight: 96 * u - 1).padding(.bottom, 1).overlay(alignment: .bottom) { kn.line.frame(height: 1) }
                .knPiece(settles: true)
            }
        }
        .padding(.top, 1).overlay(alignment: .top) { kn.line.frame(height: 1) }
        .padding(.bottom, 14 * u)
        RgControls(spacing: 8) {
            KNButton(rg("app.ajouter"), icon: .plus) { desk.act(.signIn("")) }.disabled(desk.signingIn)
            KNButton(rg("app.relais") + "…", kind: .bare) { other.toggle() }.disabled(desk.signingIn)
            if desk.signingIn { KNText(AccountText.signingIn, .custom(15), color: kn.muted, maxLines: 1).padding(.leading, 8 * u) }
        }
        .knPiece(settles: true)
        if other { relay.transition(.opacity) }
        VStack(spacing: 0) {
            var rows = [toggle("icloud", desk.icloud, note: desk.icloudNote.map { ($0.text, $0.warning) })]
            let _ = {
                if let s = desk.sync { rows.append(RgRow(id: "synchro", title: Accounts.syncSettingsTitle, help: Accounts.syncSettingsHelp, beside: true, control: AnyView(RgSwitch(label: Accounts.syncSettingsTitle, on: s) { desk.set("synchro", $0 ? 1 : 0) }))) }
                if let c = desk.deviceCode { rows.append(RgRow(id: "code", title: AccountText.deviceCode(c), help: AccountText.deviceCodeHelp)) }
            }()
            RgList(rows: rows)
        }
        .overlay(alignment: .top) { if !other { kn.line.frame(height: 1) } }
        .padding(.top, (other ? 0 : 16) * u)
    }

    private var relayNow: AppDesk.Relay {
        if let r = start.relay { return r }
        return .init(text: probe.text, line: probe.line, bad: probe.isWarning, ready: probe.canContinue, help: probe.help, canAsk: probe.canRequestAccess, access: probe.accessLine)
    }

    private var relay: some View {
        let r = relayNow
        return VStack(alignment: .leading, spacing: 6 * u) {
            RgColumns(alignment: .bottom, spacing: 10, gap: 10) {
                KNField(title: rg("app.relais"), prompt: rg("app.relaisE"), text: start.relay == nil ? $probe.text : .constant(r.text), bad: r.bad, mono: true) { probe.submit { desk.act(.signIn($0.relay)) } }.rgWidth(340)
                KNButton(rg("app.continuer"), kind: .primary) { if let p = probe.probe { other = false; desk.act(.signIn(p.relay)) } }.disabled(start.relay == nil && !r.ready)
            }
            KNText(r.line ?? rg("app.relaisT", ["relais": Accounts.defaultRelay]), .custom(15), color: r.bad ? kn.bad : kn.muted)
            if let h = r.help { KNText(h, .custom(15), color: kn.muted) }
            if r.canAsk { KNButton(AccountText.requestAccess, size: .small) { probe.requestAccess() } }
            if let a = r.access { KNText(a, .custom(15), color: kn.textSecond) }
        }
        .padding(.top, 14 * u)
        .onChange(of: probe.text) { _, _ in probe.changed() }
        .onAppear { probe.resumeAccess() }.onDisappear { probe.stopAccess() }
    }

    // MARK: Général

    private var general: [RgRow] {
        let auto = String(localized: "Auto"), names = (0..<2).map { rg("value.langue.\($0)") }
        // La maquette ne montre que les deux langues : Auto reste, c'est le choix d'office.
        var lang = Available.everything ? choice("langue", names, desk.language) : choice("langue", [auto] + names, desk.language.map { $0 + 1 } ?? 0)
        if let n = desk.languageNote { lang.help = n }
        let looks = [rg("value.apparence.0"), rg("value.apparence.1")]
        var all = [lang, Available.everything ? choice("apparence", looks, desk.appearance == .light ? 0 : 1) : choice("apparence", [String(localized: "Système")] + looks, desk.appearance == .system ? 0 : desk.appearance == .light ? 1 : 2)]
        all.append(toggle("sons", desk.sounds))
        guard desk.shows("ouverture") else {
            all.append(row("accueil", KNButton(rg("button.accueil.label"), size: .small) { desk.act(.welcome) }))
            return all + desk.more(.general)
        }
        var login = toggle("ouverture", desk.opensAtLogin)
        if let n = desk.loginNote { login.below = AnyView(HStack(spacing: 14 * u) { RgWarn(n).frame(maxWidth: .infinity, alignment: .leading); KNButton(String(localized: "Ouvrir les réglages"), size: .small) { desk.act(.loginSettings) } }) }
        all.append(login)
        all.append(row("accueil", KNButton(rg("button.accueil.label"), size: .small) { desk.act(.welcome) }))
        return all
    }

    // MARK: Ce Mac

    @ViewBuilder private var device: some View {
        RgColumns(spacing: 36) {
            VStack(alignment: .leading, spacing: 0) {
                RgTitle(desk.t("app.decode"))
                KNText(rg("app.decodeT"), .custom(15), color: kn.muted).padding(.top, 4 * u).padding(.bottom, 10 * u)
                HStack(spacing: 20 * u) {
                    KNText(desk.chip, .custom(15.5), color: kn.muted, maxLines: 1).fixedSize()
                    Spacer(minLength: 0)
                    KNText(desk.screen, .custom(15.5), maxLines: 1)
                }
                .frame(minHeight: 46 * u)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            VStack(spacing: 0) {
                ForEach(0..<2, id: \.self) { r in
                    HStack(spacing: 0) {
                        ForEach(0..<2, id: \.self) { c in
                            if let d = desk.decoders[safe: r * 2 + c] {
                                HStack(alignment: .top, spacing: 10 * u) {
                                    KNDot(state: d.on ? .on : .off, text: 17 * u).padding(.top, 7 * u).frame(width: 14 * u, alignment: .leading)
                                    VStack(alignment: .leading, spacing: 2 * u) {
                                        KNText(d.id, .custom(17, weight: 620), maxLines: 1)
                                        KNText(d.detail, .custom(14.5), color: kn.muted, maxLines: 1)
                                    }
                                }
                                .padding(.horizontal, 18 * u).padding(.vertical, 16 * u).frame(maxWidth: .infinity, alignment: .leading)
                                .overlay(alignment: .leading) { if c == 1 { kn.line.frame(width: 1) } }
                                .overlay(alignment: .top) { if r == 1 { kn.line.frame(height: 1) } }
                                .accessibilityElement(children: .combine)
                            }
                        }
                    }
                }
            }
            .background { let r = RoundedRectangle(cornerRadius: 14 * u, style: .circular); r.fill(kn.surface).overlay { r.strokeBorder(kn.line, lineWidth: 1) } }
            .rgWidth(440)
        }
        .padding(.bottom, 19 * u).overlay(alignment: .bottom) { kn.line.frame(height: 1) }
        .knPiece(settles: true)
        RgList(rows: deviceRows)
    }

    private var deviceRows: [RgRow] {
        var all: [RgRow] = []
        if let h = desk.hdr {
            var r = row("hdrcal", RgControls { RgState(h); KNButton(rg("button.hdrcal.label"), size: .small) { desk.act(.calibrate) } })
            r.later = true
            all.append(r)
        }
        // Peu de micros : tous à portée, sur toute la largeur s'il le faut.
        let few = desk.microphones.joined().count < 60 && desk.microphones.count <= 4, long = few && desk.microphones.joined().count > 30
        var which = row("quelmicro", few ? AnyView(RgChoice(label: rg("setting.quelmicro.label"), titles: desk.microphones, selection: desk.microphone, wide: long, padding: KN.Size.fieldPadding) { desk.set("quelmicro", $0) })
            : AnyView(RgPicker(label: rg("setting.quelmicro.label"), titles: desk.microphones, selection: desk.microphone) { desk.set("quelmicro", $0) }))
        which.stack = long
        if desk.shows("quelmicro") { all.append(which) }
        all.append(toggle("echo", desk.echo))
        if desk.shows("testpad") {
            all.append(row("testpad", KNButton(rg("button.testpad.label"), size: .small) { trying.toggle() }.disabled(desk.pad == nil),
                           help: desk.pad.map { rg("setting.testpad.help", ["manette": $0]) } ?? String(localized: "Aucune manette branchée") + ".", below: trying ? AnyView(RgPadTry()) : nil))
        }
        if !desk.accepted.isEmpty {
            var a = RgRow(id: "acceptes", title: Near.word("accepted"), help: Near.word("accepted_help"), control: AnyView(VStack(spacing: 0) { ForEach(desk.accepted) { acceptedLine($0) } }.padding(.top, 8 * u)))
            a.stack = true
            all.append(a)
        }
        return all + desk.more(.appareil)
    }

    private func acceptedLine(_ a: AppDesk.Accepted) -> some View {
        HStack(spacing: 14 * u) {
            KNIcon(a.icon, side: KNIcon.side(for: 20) * u, color: kn.muted)
            if phone {
                VStack(alignment: .leading, spacing: 2 * u) {
                    KNText(a.name, .strong())
                    KNText(a.detail, .custom(15), color: kn.muted)
                }
                .frame(maxWidth: .infinity, alignment: .leading).padding(.vertical, 9 * u)
            } else {
                KNText(a.name, .strong(), maxLines: 1).frame(width: 190 * u, alignment: .leading)
                KNText(a.detail, .custom(15), color: kn.muted, maxLines: 1).frame(maxWidth: .infinity, alignment: .leading)
            }
            KNButton(Near.word("accepted_drop"), size: .small) { desk.act(.dropAccepted(a.id)) }
                .accessibilityLabel(Text(verbatim: "\(Near.word("accepted_drop")), \(a.name)"))
        }
        .frame(minHeight: 55 * u).padding(.top, 1).overlay(alignment: .top) { kn.line.frame(height: 1) }
        .accessibilityElement(children: .contain)
    }

    // MARK: Raccourcis

    @ViewBuilder private var shortcuts: some View {
        KNText(desk.keysLead, .custom(20, weight: 600, width: 112)).padding(.bottom, 10 * u).knPiece(settles: true)
        VStack(spacing: 0) {
            if phone { ForEach(desk.keys.indices, id: \.self) { key($0) } } else { ForEach(Array(stride(from: 0, to: desk.keys.count, by: 2)), id: \.self) { i in
                HStack(spacing: 40 * u) { key(i); if i + 1 < desk.keys.count { key(i + 1) } else { Color.clear.frame(maxWidth: .infinity, maxHeight: 1) } }
            } }
        }
        .overlay(alignment: .top) { kn.line.frame(height: 1) }
        .padding(.bottom, 6 * u)
        RgList(rows: [toggle("rappel", desk.reminder)] + (Available.everything ? [] : [RgRow(id: "tous", title: Shortcuts.texts(.settings(desk.platform)).entry, help: Shortcuts.texts(.settings(desk.platform)).tooltip, control: AnyView(KNButton(Shortcuts.texts(.settings(desk.platform)).see, size: .small) { desk.act(.shortcuts) }))]))
    }

    private func key(_ i: Int) -> some View {
        HStack(spacing: 16 * u) {
            KNText(desk.keys[i].0, .custom(16, weight: 500, leading: 1, mono: true), maxLines: 1).frame(width: 38 * u, height: 38 * u)
                .background { let r = RoundedRectangle(cornerRadius: 7 * u, style: .circular); r.fill(kn.relief).overlay(alignment: .bottom) { kn.line.frame(height: 3 * u) }.clipShape(r).overlay { r.strokeBorder(kn.lineStrong, lineWidth: 1) } }
            KNText(desk.keys[i].1, .custom(16), maxLines: 1)
        }
        .frame(maxWidth: .infinity, minHeight: 57 * u, alignment: .leading).padding(.bottom, 1).overlay(alignment: .bottom) { kn.line.frame(height: 1) }
        .accessibilityElement(children: .combine).knPiece(settles: true)
    }

    // MARK: PlayStation

    private var playstation: [RgRow] {
        var a = row("psn", VStack(alignment: .leading, spacing: 10 * u) {
            VStack(spacing: 0) { ForEach(desk.psn) { line($0, .accounts, nil) } }.padding(.top, 8 * u)
            RgControls(spacing: 8) {
                KNButton(rg("app.ajouterPsn"), icon: .plus, size: .small) { desk.act(.addPSN) }
                KNButton(rg("app.envoyer"), kind: .bare, size: .small) { desk.act(.send) }.disabled(desk.psn.isEmpty)
            }
        })
        a.stack = true
        var b = row("consoles", VStack(spacing: 0) { ForEach(desk.consoles) { c in line(c, .pad, c.paired) } }.padding(.top, 8 * u).padding(.bottom, 10 * u))
        b.stack = true
        return [a, b]
    }

    private func line(_ l: AppDesk.Line, _ icon: KN.Icon, _ paired: Bool?) -> some View {
        // Associée, la ligne entière ouvre la console : à la souris, au clavier, au lecteur d'écran.
        Group {
            if paired == true {
                KNPressable(action: { desk.act(.console(l.id)) }, radius: 8 * u) { s in
                    lineBody(l, icon, paired).background { RoundedRectangle(cornerRadius: 8 * u, style: .circular).fill(s.hover ? kn.surface : .clear).padding(.horizontal, -8 * u) }
                }
                .accessibilityLabel(Text(verbatim: "\(l.name), \(l.detail), \(rg("app.associee"))"))
            } else { lineBody(l, icon, paired).accessibilityElement(children: .contain) }
        }
        .padding(.top, 1).overlay(alignment: .top) { kn.line.frame(height: 1) }
    }

    private func lineBody(_ l: AppDesk.Line, _ icon: KN.Icon, _ paired: Bool?) -> some View {
        HStack(spacing: 14 * u) {
            KNIcon(icon, side: KNIcon.side(for: 20) * u, color: kn.muted)
            if phone {
                VStack(alignment: .leading, spacing: 0) { KNText(l.name, .strong(), maxLines: 1); KNText(l.detail, .custom(15), color: kn.muted, maxLines: 1) }.frame(maxWidth: .infinity, alignment: .leading)
            } else {
                KNText(l.name, .strong(), maxLines: 1).frame(width: 190 * u, alignment: .leading)
                KNText(l.detail, .custom(15), color: kn.muted, maxLines: 1).frame(maxWidth: .infinity, alignment: .leading)
            }
            if paired == true { RgState(rg("app.associee"), dot: .on, color: kn.textSecond, weight: 400) } else if paired == false { KNButton(rg("app.associer"), size: .small) { desk.act(.pair(l.id)) } }
        }
        .frame(minHeight: 55 * u)
    }

    // MARK: Mises à jour, À propos

    private var updates: [RgRow] {
        [row("versionapp", RgControls {
            RgState(desk.newest.map { rg("stationUpdate.dispo", ["version": $0]) } ?? rg("app.derniere"), dot: desk.newest == nil ? .on : .waiting)
            KNButton(desk.searching ? rg("stationUpdate.cherche") : rg(desk.newest == nil ? "button.versionapp.label" : "button.version.done"), kind: desk.newest == nil ? .outline : .primary, size: .small) { desk.act(.update) }.disabled(desk.searching)
        }), choice("canalapp", (0..<2).map { rg("value.canalapp.\($0)") }, desk.beta ? 1 : 0)]
    }

    @ViewBuilder private var about: some View {
        HStack(spacing: 22 * u) {
            KNMark(product: .link, side: 84 * u)
            VStack(alignment: .leading, spacing: 0) {
                KNText("KyberNow Link", .custom(26, weight: 620, width: 118, tracking: -0.02), maxLines: 1)
                KNText([desk.version, desk.system, desk.trial].compactMap { $0 }.joined(separator: " · "), .custom(13.76, tracking: -0.02, mono: true), maxLines: 1).textSelection(.enabled)
            }
        }
        .padding(.top, 6 * u).padding(.bottom, 23 * u).frame(maxWidth: .infinity, alignment: .leading).overlay(alignment: .bottom) { kn.line.frame(height: 1) }
        .knPiece(settles: true)
        RgList(rows: [row("journal", KNButton(desk.journalBusy ? JournalText.preparing : rg("button.journal.label"), size: .small) { desk.act(.journal) }.disabled(desk.journalBusy)), row("licences", KNButton(rg("button.licences.label"), size: .small) { desk.act(.licences) })])
    }
}

/// iPhone et iPad, en attendant leur page « Manettes » : chaque bouton s'allume quand on l'appuie.
private struct RgPadTry: View {
    @State private var held: Set<String> = []
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    private static let names = ["✕", "○", "□", "△", "L1", "R1", "L2", "R2"]
    var body: some View {
        RgControls(spacing: 6) {
            ForEach(Self.names, id: \.self) { n in
                let on = held.contains(n)
                KNText(n, .custom(15, mono: true), color: on ? kn.onFill : kn.text, maxLines: 1).frame(minWidth: 52 * u, minHeight: 48 * u)
                    .background { let r = RoundedRectangle(cornerRadius: 8 * u, style: .circular); r.fill(on ? kn.fill : .clear).overlay { r.strokeBorder(kn.lineStrong, lineWidth: 1) } }
            }
        }
        .padding(.top, 8 * u)
        .task {
            guard !Available.everything else { return }
            while !Task.isCancelled {
                var now: Set<String> = []
                if let p = GCController.current?.extendedGamepad ?? GCController.controllers().first?.extendedGamepad {
                    let b: [(String, Bool)] = [("✕", p.buttonA.isPressed), ("○", p.buttonB.isPressed), ("□", p.buttonX.isPressed), ("△", p.buttonY.isPressed), ("L1", p.leftShoulder.isPressed), ("R1", p.rightShoulder.isPressed), ("L2", p.leftTrigger.isPressed), ("R2", p.rightTrigger.isPressed)]
                    now = Set(b.filter(\.1).map(\.0))
                }
                if now != held { held = now }
                try? await Task.sleep(for: .milliseconds(16))
            }
        }
    }
}
