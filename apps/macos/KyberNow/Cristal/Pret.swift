// Le prêt de l'ordinateur (docs/pret.md ; maquettes : scène « pret ») : ce que
// voit l'hôte et ce que voit l'ami, sur l'accueil et dans la fenêtre d'un
// emprunt. Une seule colonne pour tous les moments ; les fins, elles, sont
// plein cadre, sur la dernière image.

import CoreImage
import KyberKit
import SwiftUI

/// Un texte du prêt (`settings.lend`).
func lend(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.settings("lend.\(key)", values) }

/// Un temps qui file : la barre, et « 1:58 » dans une phrase.
struct LendClock {
    var end: Date
    /// La durée entière, pour la part qui reste.
    var total: TimeInterval
    /// Le préavis : ambre.
    var warns = false
    func left(_ now: Date) -> TimeInterval { max(0, end.timeIntervalSince(now)) }
    func part(_ now: Date) -> Double { total > 0 ? min(1, left(now) / total) : 0 }
}

/// Un moment du prêt, dit d'une façon.
struct LendFacts {
    var dot: KNDot.State = .on
    var state: String
    var system: String?
    /// `%t` : le temps qui reste.
    var title: String
    var text: String?
    var small: String?
    var clock: LendClock?
    /// La barre se voit ; sinon le temps ne se lit que dans la phrase.
    var bar = true
    /// L'ordinateur se prépare : on ne sait pas combien de temps.
    var working = false
    var actions: [HomeAction] = []
    /// Le bloc est éteint.
    var dark = false
}

struct LendColumn: View {
    let facts: LendFacts
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        if let c = facts.clock { TimelineView(.periodic(from: .now, by: 1)) { column(c, $0.date) } } else { column(nil, .now) }
    }

    private func words(_ s: String, _ c: LendClock?, _ now: Date) -> String {
        c.map { s.replacingOccurrences(of: "%t", with: LinkFormat.countdown($0.left(now).rounded(.up))) } ?? s
    }

    private func column(_ c: LendClock?, _ now: Date) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .firstTextBaseline, spacing: 10 * u) {
                KNDot(state: facts.dot, text: 16 * u).alignmentGuide(.firstTextBaseline) { $0[.bottom] }
                KNText(facts.state, .body(16, weight: 600), maxLines: 1)
                if let s = facts.system { KNText(s, .body(), color: kn.muted, maxLines: 1) }
            }
            .accessibilityElement(children: .combine)
            ComputerName(words(facts.title, c, now), size: 54, width: 658, leading: 1.02).padding(.top, 12 * u).padding(.bottom, 14 * u).accessibilityAddTraits(.isHeader)
            if let t = facts.text { KNText(words(t, c, now), .body(18), color: kn.textSecond).frame(maxWidth: 576 * u, alignment: .leading) }
            if let c, facts.bar { LendBar(part: c.part(now), warns: c.warns).frame(width: 440 * u, height: 12 * u).padding(.top, 22 * u) }
            if facts.working { LendWorking().frame(width: 300 * u, height: 8 * u).padding(.top, (facts.text == nil ? 14 : 28) * u) }
            if let t = facts.small { KNText(t, .body(), color: kn.muted).padding(.top, 12 * u) }
            if !facts.actions.isEmpty { HStack(spacing: 10 * u) { ForEach(facts.actions) { HeroButton(action: $0) } }.padding(.top, 26 * u) }
        }
        .environment(\.knOutline, kn.lineStrong)
        .accessibilityElement(children: .contain)
    }
}

/// Le temps qui reste, en biais aux deux bouts.
struct LendBar: View {
    let part: Double
    var warns = false
    @Environment(\.kn) private var kn
    @Environment(\.accessibilityReduceMotion) private var reduce
    var body: some View {
        GeometryReader { g in
            ZStack(alignment: .leading) {
                kn.text.opacity(0.16)
                (warns ? kn.warn : kn.accent).frame(width: g.size.width * part)
            }
        }
        .clipShape(LendSlant())
        .animation(reduce ? nil : .linear(duration: 1), value: part)
        .accessibilityHidden(true)
    }
}

private struct LendSlant: Shape {
    func path(in r: CGRect) -> Path {
        Path { $0.addLines([CGPoint(x: r.minX + 12 / 12 * r.height, y: r.minY), CGPoint(x: r.maxX, y: r.minY), CGPoint(x: r.maxX - r.height, y: r.maxY), CGPoint(x: r.minX, y: r.maxY)]); $0.closeSubpath() }
    }
}

/// On attend, sans savoir combien : un trait qui passe.
struct LendWorking: View {
    @Environment(\.kn) private var kn
    @Environment(\.knFrozen) private var frozen
    @Environment(\.accessibilityReduceMotion) private var reduce
    var body: some View {
        TimelineView(.animation(paused: reduce || frozen != nil)) { t in
            GeometryReader { g in
                let w = g.size.width, k = reduce || frozen != nil ? 0 : t.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 1.3) / 1.3
                // Un dégradé de deux fois et demie la largeur, plein sur 40 %, qui défile.
                ZStack(alignment: .leading) {
                    kn.line
                    kn.accent.frame(width: w).offset(x: w * CGFloat(k) * 2.5)
                    kn.accent.frame(width: w).offset(x: w * CGFloat(k - 1) * 2.5)
                }
            }
        }
        .clipShape(RoundedRectangle(cornerRadius: 2, style: .circular))
        .accessibilityHidden(true)
    }
}

// MARK: - Les moments

extension LendFacts {
    // L'ami, à l'accueil.
    @MainActor static func friend(_ c: BorrowedComputer, app: AppModel) -> LendFacts {
        let s = app.borrowed.states[c.id] ?? .checking, h = c.hostName, full = app.sessions.isFull
        var f = LendFacts(state: "", title: c.title)
        func ask(_ title: String) -> HomeAction { HomeAction(id: "borrow", title: title, kind: .primary, enabled: !full, help: full ? LinkText.computersLimit : nil) { app.borrow(c) } }
        switch s {
        case .checking: (f.dot, f.state, f.actions) = (.waiting, LinkText.status(nil), [ask(lend("borrow"))])
        case .offline: (f.dot, f.state, f.text, f.dark) = (.off, lend("offline"), lend("theComputerIsSwitchedOff"), true)
            f.actions = [HomeAction(id: "retry", title: Ecran.link("home.retry"), icon: .update) { Task { await app.borrowed.refresh(c) } }]
        case let .refused(why):
            (f.dot, f.state, f.text, f.actions) = (.warning, lend("available"), why, [ask(lend("borrow"))])
            // Sa Station a changé : le retirer, puis l'ajouter de nouveau.
            if app.borrowed.changed.contains(c.id) {
                f.actions = [HomeAction(id: "remove", title: LendText.removeComputer) {
                    #if os(iOS) || os(tvOS)
                    app.removing = .borrowed(c)
                    #else
                    app.removeBorrowed(c)
                    #endif
                }]
            }
        case let .status(st):
            switch st.state {
            case .free: (f.state, f.text, f.actions) = (lend("available"), slot(st.slot), [ask(lend("borrow"))])
            case .busy: (f.dot, f.state, f.text, f.actions) = (.waiting, lend("busy"), lend("isUsingItYouCan", ["h": h]), [ask(lend("ask", ["h": h]))])
            case .lent where st.mine: (f.state, f.text, f.actions) = (lend("lentBy", ["h": h]), nil, [ask(lend("comeBack"))])
            case .lent: (f.dot, f.state, f.text) = (.waiting, lend("lentToSomeoneElse"), lend("comeBackALittleLater"))
            case .locked: (f.dot, f.state, f.text) = (.waiting, lend("locked"), lend("hasToOpenTheirWindows", ["h": h]))
            case .off: (f.dot, f.state, f.text, f.dark) = (.off, lend("lendingOff"), lend("isntLendingThisComputerAt", ["h": h]), true)
            }
        }
        if let live = app.sessions.all.first(where: { $0.borrowSource?.computer == c.id }) {
            f.actions = [HomeAction(id: "show", title: Ecran.link("home.showSession"), kind: .primary) { live.bringToFront() }]
        }
        return f
    }

    /// « Votre créneau : samedi, de 14 h à 18 h. »
    @MainActor static func slot(_ s: LendSlot?) -> String? {
        guard let s, let n = s.next else { return nil }
        if s.now { return LendText.slot(s).map { $0 + "." } }
        let from = LinkFormat.clock(n.start), to = LinkFormat.clock(n.end), day = LinkFormat.weekday(n.start)
        return lend("yourTimeSlot", ["creneau": LanguageChoice.effective == "fr" ? "\(day), de \(from) à \(to)" : "\(day), \(from) to \(to)"])
    }

    // L'ami, dans la fenêtre de l'emprunt.
    static func waiting(_ h: String, computer: String, since: Date, cancel: @escaping () -> Void) -> LendFacts {
        LendFacts(dot: .waiting, state: computer, title: lend("waitingFor", ["h": h]), text: lend("withoutAnAnswerTheRequest", ["t": "%t"]),
                  clock: LendClock(end: since.addingTimeInterval(120), total: 120), actions: [HomeAction(id: "cancel", title: lend("cancel"), run: cancel)])
    }
    static func preparing(computer: String, cancel: @escaping () -> Void) -> LendFacts {
        LendFacts(dot: .waiting, state: computer, title: lend("gettingTheComputerReady"), working: true, actions: [HomeAction(id: "cancel", title: lend("cancel"), run: cancel)])
    }
    static func declined(_ h: String, computer: String, close: HomeAction) -> LendFacts {
        LendFacts(dot: .off, state: computer, title: lend("declined", ["h": h]), text: lend("youCanAskAnotherTime"), actions: [close])
    }
    static func unanswered(_ h: String, computer: String, again: @escaping () -> Void, close: HomeAction) -> LendFacts {
        LendFacts(dot: .off, state: computer, title: lend("didntAnswer", ["h": h]), text: lend("theRequestLasted2Minutes"),
                  actions: [HomeAction(id: "again", title: lend("askAgain"), kind: .primary, run: again), close])
    }

    // L'hôte.
    @MainActor static func host(_ v: LendView, _ host: Host, app: AppModel) -> LendFacts? {
        guard let b = v.borrower, v.isLent else { return nil }
        let a = b.name
        func take(_ now: Bool, _ title: String) -> HomeAction {
            HomeAction(id: "takeback", title: title) { Task { if let error = await app.store.takeBack(host, now: now) { app.show(error, warning: true) } } }
        }
        if v.state == .preparing { return LendFacts(dot: .waiting, state: host.name, title: lend("gettingTheComputerReadyFor", ["a": a])) }
        if let n = v.notice, v.state == .ending || n.reason == .takenBack {
            return LendFacts(dot: .waiting, state: host.name, title: lend("takingBackIn2", ["t": "%t"]), text: lend("isSavingTheirGame", ["a": a]),
                             clock: LendClock(end: n.at, total: 120, warns: true), actions: [take(true, lend("takeBackRightNow"))])
        }
        if !b.connected, let gone = app.store.lendGone[host.id] {
            return LendFacts(dot: .warning, state: lend("lentTo", ["a": a]), title: lend("isNoLongerConnected", ["a": a]), text: lend("theLoanStaysOpenFor"),
                             clock: LendClock(end: gone.addingTimeInterval(900), total: 900), actions: [take(true, lend("takeBackTheComputer"))])
        }
        return LendFacts(state: host.name, title: lend("lentTo", ["a": a]), text: b.until.map { lend("until", ["t": LinkFormat.clock($0)]) + "." }, small: lend("willHave2MinutesTo", ["a": a]),
                         clock: b.until.map { LendClock(end: $0, total: $0.timeIntervalSince(b.since ?? .now)) }, actions: [take(false, lend("takeBackTheComputer"))])
    }

    /// L'ordinateur est de nouveau à l'hôte. Repris, rendu ou fini tout seul : la Station
    /// ne le dit pas, on n'affirme donc rien.
    @MainActor static func back(_ host: Host, app: AppModel) -> LendFacts {
        let windows = (app.store.status[host.id]?.info?.os ?? host.os ?? "").contains("Windows")
        return LendFacts(state: host.name, title: lend("theComputerIsYoursAgain"), text: windows ? lend("yourWindowsSessionStayedOpen") : nil,
                         actions: [HomeAction(id: "connect", title: lend("connect"), kind: .primary) { app.lendBack = nil; app.connect(host) }])
    }
}

/// Un lien donne une autre empreinte que celle qu'on connaît : on garde la nôtre.
enum BorrowTrust {
    static func changed(_ host: String) -> String {
        String(localized: "Ce lien ne vient pas de l'ordinateur que vous connaissez chez \(host). Si \(host) a réinstallé KyberNow Station, retirez cet ordinateur, puis ajoutez-le de nouveau.")
    }
}

// MARK: - Les fins, plein cadre

/// « Camille a repris l'ordinateur. » : sur la dernière image, floue et sombre.
struct LendFarewell {
    var title: String
    var text: String?
    var clock: LendClock?
    var actions: [HomeAction]
    static var gaveBack: String { lend("youGaveTheComputerBack") }
}

/// La même image, floue et assombrie d'avance : le dessin d'une couche hors de l'écran ignore les filtres de SwiftUI.
@MainActor private enum SoftPicture {
    private static var last: (from: CGImage, blur: CGFloat, soft: CGImage)?
    /// `blur` : en part de la largeur.
    static func make(_ picture: CGImage, blur: CGFloat) -> CGImage? {
        if let last, last.from === picture, abs(last.blur - blur) < 1e-4 { return last.soft }
        let k = min(1, 960 / CGFloat(max(1, picture.width))), small = CIImage(cgImage: picture).transformed(by: CGAffineTransform(scaleX: k, y: k))
        let out = small.clampedToExtent().applyingGaussianBlur(sigma: blur * small.extent.width).cropped(to: small.extent)
        // Sans gestion des couleurs : les mêmes nombres sRGB que SwiftUI.
        let dim = out.applyingFilter("CIColorMatrix", parameters: ["inputRVector": CIVector(x: 0.42, y: 0, z: 0, w: 0), "inputGVector": CIVector(x: 0, y: 0.42, z: 0, w: 0), "inputBVector": CIVector(x: 0, y: 0, z: 0.42, w: 0)])
        guard let soft = CIContext(options: [.workingColorSpace: NSNull()]).createCGImage(dim, from: small.extent) else { return nil }
        last = (picture, blur, soft)
        return soft
    }
}

struct LendFarewellView: View {
    let facts: LendFarewell
    let picture: CGImage?
    @Environment(\.knUnit) private var u
    @Environment(\.knPainted) private var painted

    var body: some View {
        ZStack {
            GeometryReader { g in
                if painted, let soft = picture.flatMap({ SoftPicture.make($0, blur: 18 * u / max(1, g.size.width)) }) {
                    Image(decorative: soft, scale: 1).resizable().aspectRatio(contentMode: .fill).frame(width: g.size.width * 1.06, height: g.size.height * 1.06)
                        .frame(width: g.size.width, height: g.size.height)
                } else if let picture {
                    Image(decorative: picture, scale: 1).resizable().aspectRatio(contentMode: .fill).frame(width: g.size.width, height: g.size.height).clipped()
                        .blur(radius: 18 * u, opaque: true).brightness(0).colorMultiply(Color(white: 0.42)).scaleEffect(1.06)
                } else { KN.color(0x05070A) }
            }
            .clipped().accessibilityHidden(true)
            if let c = facts.clock { TimelineView(.periodic(from: .now, by: 1)) { words(c, $0.date) } } else { words(nil, .now) }
        }
        // La scène est sombre dans les deux thèmes.
        .knTheme(.spectre, overPicture: true, alwaysDark: true)
        .environment(\.colorScheme, .dark)
    }

    private func words(_ c: LendClock?, _ now: Date) -> some View { Words(facts: facts, clock: c, now: now) }

    private struct Words: View {
        let facts: LendFarewell
        let clock: LendClock?
        let now: Date
        @Environment(\.kn) private var kn
        @Environment(\.knUnit) private var u
        var body: some View {
            VStack(spacing: 0) {
                KNLogo(size: 22, product: .share, wedge: KN.color(0x1E2832)).padding(.bottom, 34 * u)
                KNText(facts.title, .title(58, leading: 1.06, tracking: -0.03), wrap: .balance, align: .center).frame(maxWidth: 1160 * u).accessibilityAddTraits(.isHeader)
                if let t = facts.text {
                    KNText(clock.map { t.replacingOccurrences(of: "%t", with: LinkFormat.countdown($0.left(now).rounded(.up))) } ?? t, .body(20), color: kn.textSecond, align: .center)
                        .frame(maxWidth: 600 * u).padding(.top, 16 * u)
                }
                if let c = clock { LendBar(part: c.part(now)).frame(width: 440 * u, height: 12 * u).padding(.top, 22 * u) }
                HStack(spacing: 10 * u) { ForEach(facts.actions) { HeroButton(action: $0) } }.padding(.top, 26 * u)
            }
            .environment(\.knOutline, KN.color(0xE3EDF0, 0.42))
            .accessibilityElement(children: .contain)
        }
    }
}

/// « Vos ordinateurs », au-dessus des siens quand celui d'un ami est choisi.
struct LendYours: View {
    @Environment(\.kn) private var kn
    var body: some View { KNText(lend("yourComputers"), .body(15, weight: 600), color: kn.muted, maxLines: 1).accessibilityAddTraits(.isHeader) }
}

#if DEBUG
enum LendDemo {
    static func lentView(notice: Bool) -> LendView {
        LendView(enabled: true, state: notice ? .ending : .lent,
                 borrower: LendBorrower(name: "Léa", kind: .friend, app: "ios", since: Date().addingTimeInterval(-1800),
                                        until: Calendar.current.date(bySettingHour: 18, minute: 0, second: 0, of: Date())),
                 notice: notice ? LendNotice(reason: .takenBack, at: Date().addingTimeInterval(102)) : nil)
    }
}
#endif
