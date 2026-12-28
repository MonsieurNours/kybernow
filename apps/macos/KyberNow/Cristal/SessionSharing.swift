// « Partager » : le partage, le prêt et l'enregistrement, trois onglets d'un
// seul panneau (docs/refonte-0.90/SESSION.md).

import KyberKit
import SwiftUI

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.session(key, values) }

struct SharingFacts {
    enum Tab: String, CaseIterable { case share, lend, record }
    struct Ask: Identifiable { let id: String; let title: String; let detail: String; var answers = true }
    struct Guest: Identifiable { let id: String; let name: String; let role: String; let detail: String; let pads: Bool; let keyboard: Bool }

    var name: String
    var tab: Tab = .share
    /// Pourquoi l'onglet ne sert pas aujourd'hui (Station trop ancienne, coupé dans Admin).
    var refused: String?
    var busy = false
    var error: String?

    var code: String?
    var link: String?
    /// Le lien du relais se prépare ; pas encore joignable de dehors.
    var waiting = false
    var note: String?
    /// « Lien copié. », ou l'adresse à copier à la main.
    var copied: String?
    var asks: [Ask] = []
    var guests: [Guest] = []
    var full: String?
    var speak: Bool?

    var lendCode: String?
    var lendLink: String?
    var duration = 1
    var steam = 0

    /// Le temps écoulé, quand on enregistre.
    var recording: String?
}

enum SharingAction {
    case tab(SharingFacts.Tab), create, copy, answer(String, Bool), right(String, pads: Bool, on: Bool), remove(String), speak(Bool), stop
    case duration(Int), steam(Int), createLend, copyLend, cancelLend, record(Bool)
}

struct SharingPanel: View {
    let facts: SharingFacts
    var maxHeight: CGFloat = 722
    let close: () -> Void
    let act: (SharingAction) -> Void
    @Environment(\.kn) private var kn

    private var title: String {
        switch facts.tab {
        case .share: t("share.share", ["n": facts.name])
        case .lend: t("lend.lend", ["n": facts.name])
        case .record: t("recording.recordTheSession")
        }
    }

    var body: some View {
        SessionPanel(title: title, maxHeight: maxHeight, close: close) {
            VStack(alignment: .leading, spacing: 0) {
                PanelChoice(label: t("group.share"), options: [
                    .init(id: SharingFacts.Tab.share, title: t("sharePages.share")), .init(id: .lend, title: t("sharePages.lend")), .init(id: .record, title: t("sharePages.record")),
                ], selection: facts.tab, wide: true) { act(.tab($0)) }
                    .padding(.bottom, 16.5)
                if let no = facts.refused {
                    intro(no)
                } else {
                    switch facts.tab {
                    case .share: share
                    case .lend: lend
                    case .record: record
                    }
                }
                if let e = facts.error { KNText(e, .custom(13.2, leading: 1.35), color: kn.bad).padding(.top, 9.24) }
            }
        }
    }

    private func intro(_ text: String) -> some View { KNText(text, .panelText, color: SessionInk.quiet).padding(.bottom, 10.5) }

    // MARK: Partager

    @ViewBuilder private var share: some View {
        if let code = facts.code {
            CodeCard(code: code, link: facts.link, waiting: facts.waiting, help: t("share.joinWithACodeIn"), note: facts.note, copied: facts.copied,
                     copy: { act(.copy) }, other: (t("share.newCode"), { act(.create) }), enabled: !facts.busy)
            ForEach(facts.asks) { ask in AskRow(ask: ask, enabled: !facts.busy) { act(.answer(ask.id, $0)) } }
            VStack(alignment: .leading, spacing: 0) {
                KNText(t("share.guests"), .part).accessibilityAddTraits(.isHeader)
                if facts.guests.isEmpty { KNText(t("share.nobodyYet"), .panelText, color: SessionInk.quiet) }
                ForEach(facts.guests) { g in guest(g) }
                if let full = facts.full { KNText(full, .custom(13.2, leading: 1.35), color: SessionInk.quiet).padding(.top, 7.5) }
            }
            .padding(.top, 13).padding(.bottom, 9)
            .frame(maxWidth: .infinity, alignment: .leading)
            .overlay(alignment: .top) { SessionInk.line.frame(height: 1) }
            if let speak = facts.speak {
                PanelRow(name: t("share.letGuestsSpeak")) { PanelSwitch(label: t("share.letGuestsSpeak"), on: speak, enabled: !facts.busy) { act(.speak($0)) } }
            }
            PanelButton(title: t("share.stopSharing"), enabled: !facts.busy) { act(.stop) }
        } else {
            intro(t("share.someoneWatchesOrPlaysWith"))
            PanelButton(title: t("share.createACode"), kind: .primary, enabled: !facts.busy) { act(.create) }
        }
    }

    private func guest(_ g: SharingFacts.Guest) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            KNText("*\(g.name)* · \(g.role)", .panelText, maxLines: 2)
            KNText(g.detail, .custom(13.2, leading: 1.35), color: SessionInk.quiet)
            Flow(spacing: 6, line: 6) {
                PanelPill(title: t("share.controllers"), icon: g.pads ? .ok : .pad, on: g.pads, enabled: !facts.busy) { act(.right(g.id, pads: true, on: !g.pads)) }
                PanelPill(title: t("share.keyboardAndMouse"), icon: g.keyboard ? .ok : .sessionClavier, on: g.keyboard, enabled: !facts.busy) { act(.right(g.id, pads: false, on: !g.keyboard)) }
                PanelPill(title: t("share.remove"), bare: true, enabled: !facts.busy) { act(.remove(g.id)) }
            }
            .padding(.top, 7.5)
        }
        .padding(.top, 7.5)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(verbatim: "\(g.name), \(g.role)"))
    }

    // MARK: Prêter

    @ViewBuilder private var lend: some View {
        ForEach(facts.asks) { ask in AskRow(ask: ask, enabled: !facts.busy) { act(.answer(ask.id, $0)) } }
        if let code = facts.lendCode {
            CodeCard(code: code, link: facts.lendLink, waiting: facts.waiting, help: t("lend.forOneSessionValidFor"), note: facts.note, copied: facts.copied,
                     copy: { act(.copyLend) }, other: (t("lend.cancelCode"), { act(.cancelLend) }), enabled: !facts.busy)
            intro(t("lend.yourFriendPlaysAloneOn"))
        } else {
            intro(t("lend.yourFriendPlaysAloneOn"))
            PanelStack(name: t("lend.duration"), ruled: false) { DurationChoice(selection: facts.duration) { act(.duration($0)) } }
            PanelStack(name: t("lend.steamAccount")) {
                PanelChoice(label: t("lend.steamAccount"), options: [.init(id: 0, title: t("lend.theirSteamAccount")), .init(id: 1, title: t("lend.yourSteamAccount"))],
                            selection: facts.steam, wide: true) { act(.steam($0)) }
            }
            KNText(t("lend.theySeeNeitherYourDesktop"), .custom(13.2, leading: 1.35), color: SessionInk.quiet).padding(.top, 9.24)
            PanelButton(title: t("share.createACode"), kind: .primary, enabled: !facts.busy) { act(.createLend) }
        }
    }

    // MARK: Enregistrer

    @ViewBuilder private var record: some View {
        intro(t("recording.thePictureAndSoundGo"))
        if let time = facts.recording {
            HStack(spacing: 14.25) {
                Circle().fill(kn.bad).frame(width: 12.2, height: 12.2).frame(width: 26.73, height: 26.73)
                KNText(time, .figure(23.94), color: .white, maxLines: 1)
            }
            .frame(height: 32.32)
            .padding(.bottom, 8.55)
            .accessibilityElement(children: .combine)
        }
        PanelButton(title: t(facts.recording == nil ? "recording.record" : "recording.stopRecording"), icon: facts.recording == nil ? .rec : nil, kind: .primary, enabled: !facts.busy) {
            act(.record(facts.recording == nil))
        }
    }
}

/// Trois durées sur une ligne, « Jusqu'à ce que je reprenne » dessous.
private struct DurationChoice: View {
    let selection: Int
    let pick: (Int) -> Void
    @Environment(\.kn) private var kn
    private let names = ["n1Hour", "n2Hours", "n4Hours", "untilITakeItBack"]

    var body: some View {
        // Sur une ligne si les quatre y tiennent ; sinon la dernière passe dessous.
        ViewThatFits(in: .horizontal) {
            KNShareRow { ForEach(0..<4, id: \.self) { cell($0) } }
            VStack(spacing: 0) {
                KNShareRow { ForEach(0..<3, id: \.self) { cell($0) } }
                cell(3)
            }
        }
        .background(SessionInk.well, in: RoundedRectangle(cornerRadius: 7))
        .overlay { RoundedRectangle(cornerRadius: 7).strokeBorder(SessionInk.line, lineWidth: 1).allowsHitTesting(false) }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(verbatim: t("lend.duration")))
    }

    private func cell(_ i: Int) -> some View {
        let on = i == selection, title = t("lend.\(names[i])")
        return KNPressable(action: { pick(i) }, radius: 7, focusGap: -3) { s in
            KNText(title, .custom(14.1, weight: 550, leading: 1.35), color: on ? .white : s.hover ? kn.text : SessionInk.quiet, maxLines: 1).fixedSize()
                .padding(.horizontal, 11.562)
                .frame(maxWidth: .infinity, minHeight: 44)
                .background {
                    if on { RoundedRectangle(cornerRadius: 7).fill(SessionInk.chosen).overlay(alignment: .bottom) { kn.accent.frame(height: 2).padding(.horizontal, 11.562).padding(.bottom, 5) } }
                }
        }
        .accessibilityLabel(Text(verbatim: title))
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// Une demande qui attend une réponse.
private struct AskRow: View {
    let ask: SharingFacts.Ask
    let enabled: Bool
    let answer: (Bool) -> Void
    @Environment(\.kn) private var kn
    var body: some View {
        HStack(spacing: 7.5) {
            VStack(alignment: .leading, spacing: 0) {
                KNText(ask.title, .custom(15, weight: 600, leading: 1.25))
                KNText(ask.detail, .custom(13.05, leading: 1.3), color: SessionInk.quiet)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if ask.answers {
                PanelButton(title: t("common.decline"), enabled: enabled) { answer(false) }
                PanelButton(title: t("common.accept"), kind: .primary, enabled: enabled) { answer(true) }
            }
        }
        .padding(.vertical, 10.5).padding(.horizontal, 12)
        .background(KN.color(KN.Fixed.sessionLine, 0.12), in: RoundedRectangle(cornerRadius: 8))
        .overlay(alignment: .leading) { kn.accent.frame(width: 2) }
        .clipShape(RoundedRectangle(cornerRadius: 8))
        .padding(.horizontal, -3)
        .padding(.bottom, 13.5)
        .accessibilityElement(children: .contain)
    }
}

/// Le code, son QR code, « Copier le lien » et ce qui l'annule ou le remplace.
private struct CodeCard: View {
    let code: String
    let link: String?
    let waiting: Bool
    let help: String
    let note: String?
    let copied: String?
    let copy: () -> Void
    let other: (title: String, act: () -> Void)
    let enabled: Bool

    var body: some View {
        HStack(alignment: .top, spacing: 18) {
            Group {
                if let link, !waiting { SessionQR(link: link) } else {
                    RoundedRectangle(cornerRadius: 8).fill(Color.black.opacity(0.3)).overlay { ProgressView().controlSize(.small) }
                }
            }
            .frame(width: 114, height: 114)
            VStack(alignment: .leading, spacing: 0) {
                KNText(code, .custom(26.25, weight: 500, leading: 1, tracking: -0.04, mono: true), color: .white, maxLines: 1)
                    .padding(.top, 2.625).padding(.bottom, 9.19)
                    .accessibilityLabel(Text(verbatim: "\(t("share.code")) \(code)"))
                KNText(help, .custom(13.2, leading: 1.32), color: SessionInk.quiet)
                if let note { KNText(note, .custom(13.2, leading: 1.32), color: SessionInk.quiet).padding(.top, 5) }
                Flow(spacing: 7.5, line: 0) {
                    PanelButton(title: t("share.copyLink"), inset: 0.85, enabled: enabled && !waiting, action: copy)
                    PanelButton(title: other.title, kind: .bare, inset: 0.85, enabled: enabled, action: other.act)
                }
                .padding(.top, 10.5)
                if let copied { KNText(copied, .custom(13.2, leading: 1.32)).textSelection(.enabled).padding(.top, 5) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.bottom, 13.5)
    }
}

/// Un QR code net, encre sur blanc, avec sa marge.
private struct SessionQR: View {
    let link: String
    @State private var kept: (link: String, image: CGImage)?
    var body: some View {
        let image = kept?.link == link ? kept?.image : Share.qrImage(for: link)
        RoundedRectangle(cornerRadius: 8).fill(.white)
            .overlay { if let image { Image(decorative: image, scale: 1).interpolation(.none).resizable().padding(6) } }
            .onAppear { if let image, kept?.link != link { kept = (link, image) } }
            .accessibilityElement()
            .accessibilityLabel(Text(verbatim: t("share.qrCodeForTheShare")))
            .accessibilityAddTraits(.isImage)
    }
}
