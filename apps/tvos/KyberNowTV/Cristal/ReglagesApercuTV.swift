// L'aperçu des réglages à la télé, 1010 × 568, toujours à la même place : la
// même image des deux côtés de la coupe pour l'image, un grand schéma pour le
// reste, une fiche pour l'app. L'ordinateur en haut à gauche, la télé en bas à
// droite (docs/refonte-0.90/cristal/suite.js).

import KyberKit
import SwiftUI

// MARK: - L'image, avant et après

/// Ce que l'ordinateur montre et ce qui arrive ici, avec le réglage visé.
struct TVGlass: View {
    let desk: ComputerDesk
    let text: Bool
    /// L'agrandissement et sa netteté, à la place du débit et du format.
    var upscale: (on: Bool, sharpness: Int)?
    @State private var here: CGImage?
    @Environment(\.kn) private var kn
    private static let size = CGSize(width: 1010, height: 568)

    private struct Key: Hashable { var q = 0.0, net = false, small = 1.0, text = false, sharp: Int?, up = false }
    private var key: Key {
        if let upscale { return Key(sharp: upscale.on ? upscale.sharpness : nil, up: true) }
        let c = desk.picture, w: Double = switch c.codec { case .h264: 0.65; case .av1: 1.25; case .pyrowave: 0.45; default: 1 }
        let bpp = Double(c.mbps) * 1e6 / Double(max(1, c.width * c.height * c.hz)) * w
        let small = c.window ? 1 : min(1, (Double(c.width * c.height) / Double(max(1, desk.screen.width * desk.screen.height))).squareRoot())
        return Key(q: min(0.98, max(0.03, -0.03 + log2(max(0.006, bpp) / 0.006) * 0.125)), net: c.colours == 1, small: small, text: text)
    }

    var body: some View {
        let s = Self.size, cut = (s.width + s.height) * 0.47, k = key
        let left = k.up ? RgExample.shared.enlarged(sharp: nil, s) : RgExample.shared.source(text: text, s)
        let vivid = !k.up && desk.picture.colours == 2 && !text, beam = k.up ? 3 : 3.0 + (log2(max(5, Double(desk.picture.mbps)) / 5) - 3.6) * 0.42
        ZStack(alignment: .topLeading) {
            if let left { Image(decorative: left, scale: 1).resizable().interpolation(.high) }
            if let b = here ?? left {
                Image(decorative: b, scale: 1).resizable().interpolation(.high)
                    .contrast(vivid ? 1.1 : 1).saturation(vivid ? 1.22 : 1).brightness(vivid ? 0.03 : 0)
                    .mask { TVHalf(cut: cut) }
            }
            let line = Path { $0.move(to: CGPoint(x: cut + 20, y: -20)); $0.addLine(to: CGPoint(x: cut - s.height - 20, y: s.height + 20)) }, wide = max(1.5, beam)
            // Deux lueurs, chacune sous le trait : en chaîne, la seconde éclairerait la première.
            line.stroke(kn.fill, lineWidth: wide).blur(radius: 9)
            line.stroke(kn.sheath, lineWidth: wide).blur(radius: 3.5)
            line.stroke(kn.tint == .glacier ? KN.color(0xF1FBFF) : KN.color(0xF4F1FF), lineWidth: wide)
        }
        .overlay(alignment: .topLeading) { tag(k.up ? rg("upscaling.avant") : desk.name).padding(22) }
        .overlay(alignment: .bottomTrailing) { tag(k.up ? rg(k.sharp == nil ? "upscaling.avant" : "upscaling.apres") : rg("comparison.ici")).padding(22) }
        .task(id: k) {
            let made = await Task.detached(priority: .userInitiated) {
                k.up ? RgExample.shared.enlarged(sharp: k.sharp, s) : RgExample.shared.received(text: k.text, s, quality: k.q, full: k.net, small: k.small)
            }.value
            if !Task.isCancelled { here = made }
        }
    }

    private func tag(_ s: String) -> some View {
        KNText(s, .custom(26, weight: 600, leading: 1.2), color: .white, maxLines: 1)
            .padding(.horizontal, 18).padding(.vertical, 10)
            .background { RoundedRectangle(cornerRadius: 10, style: .circular).fill(KN.color(0x05070A, 0.85)) }
            .fixedSize()
    }
}

private struct TVHalf: Shape {
    let cut: CGFloat
    func path(in r: CGRect) -> Path { var p = Path(); p.addLines([CGPoint(x: cut, y: 0), CGPoint(x: cut + r.width + r.height, y: 0), CGPoint(x: cut + r.width + r.height, y: r.height), CGPoint(x: cut - r.height, y: r.height)]); p.closeSubpath(); return p }
}

// MARK: - Les schémas

/// Le cadre d'un schéma : la plaque claire, la plaque de cristal, la coupe.
struct TVScheme: View {
    let left: String
    var right = ""
    let draw: (RgPen) -> Void
    @Environment(\.kn) private var kn
    @Environment(\.accessibilityReduceMotion) private var reduce
    @Environment(\.rgStill) private var still

    var body: some View {
        TimelineView(.animation(minimumInterval: 1 / 30, paused: reduce || still)) { time in
            Canvas { c, size in
                let w = size.width, h = size.height
                func plate(_ p: [CGPoint]) -> Path { var q = Path(); q.addLines(p); q.closeSubpath(); return q }
                let a = plate([.zero, CGPoint(x: 793, y: 0), CGPoint(x: 225, y: h), CGPoint(x: 0, y: h)])
                let b = plate([CGPoint(x: 793, y: 0), CGPoint(x: w, y: 0), CGPoint(x: w, y: h), CGPoint(x: 225, y: h)])
                let (s, e) = RgScene.ends(w, h, 135), (s2, e2) = RgScene.ends(w, h, 315)
                c.fill(a, with: .linearGradient(Gradient(stops: [.init(color: kn.plaster.opacity(0.15), location: 0), .init(color: kn.plaster.opacity(0), location: 0.66)]), startPoint: s, endPoint: e))
                c.fill(b, with: .linearGradient(Gradient(stops: [.init(color: kn.fill.opacity(0.38), location: 0), .init(color: kn.fill.opacity(0.09), location: 0.72)]), startPoint: s2, endPoint: e2))
                var cut = Path(); cut.move(to: CGPoint(x: 793, y: 0)); cut.addLine(to: CGPoint(x: 225, y: h))
                var lit = c
                lit.addFilter(.shadow(color: kn.sheath, radius: 5))
                lit.stroke(cut, with: .color(kn.beam), lineWidth: 2)
                draw(RgPen(c: c, kn: kn, u: 1, phase: reduce || still ? 12 : CGFloat(time.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 1.4) / 1.4 * 20)))
            }
        }
        .overlay(alignment: .topLeading) { name(left).padding(.leading, 30).padding(.top, 26) }
        .overlay(alignment: .bottomTrailing) { name(right).padding(.trailing, 30).padding(.bottom, 26) }
    }
    private func name(_ s: String) -> some View { KNText(s, .custom(29, weight: 620, leading: 1.35), maxLines: 1).fixedSize() }
}

/// Les mêmes traits qu'ailleurs, à la taille de la télé.
private extension RgPen {
    func say(_ x: CGFloat, _ y: CGFloat, _ s: String, _ kind: Word = .plain, _ align: TextAlignment = .leading, fit: CGFloat? = nil) { moved(x, y, 2).word(0, 0, s, kind, align, fit: fit.map { $0 / 2 }) }
    enum Flow { case go, back, thin, off }
    func flow(_ x: CGFloat, _ y: CGFloat, _ x2: CGFloat, _ y2: CGFloat, _ kind: Flow = .go) {
        var p = Path(); p.move(to: CGPoint(x: x, y: y)); p.addLine(to: CGPoint(x: x2, y: y2))
        switch kind {
        case .go: stroke(p, kn.accent, 4, dash: [6, 14], phase: 20 - phase)
        case .back: stroke(p, kn.accent, 4, dash: [6, 14], phase: phase)
        case .thin: stroke(p, kn.accent.opacity(0.75), 3, dash: [6, 14], phase: 20 - phase)
        case .off: stroke(p, kn.faint, 4, dash: [2, 14])
        }
    }
    func shot(_ on: Bool = true) -> (RgPen) -> Void { { p in if on { p.image(2.5, 2.5, 339, 201) } } }
    func computer(_ on: Bool = true, _ inside: ((RgPen) -> Void)? = nil) { screen(56, 110, 344, 206, on: on, inside ?? shot()) }
    func tv(_ inside: ((RgPen) -> Void)? = nil) { screen(610, 262, 344, 206, inside ?? shot()) }
    func bar(_ p: RgPen) { p.fill(p.rect(106, 76, 132, 52), kn.accent) }
}

extension ComputerDesk {
    /// Le grand schéma d'une rubrique ; `aim` : le choix visé, montré avant d'être pris.
    @MainActor @ViewBuilder func tvScene(_ s: RgSection, _ id: String, _ option: Int?) -> some View {
        let pick = { (row: String, now: Int) in id == row ? option ?? now : now }
        switch s {
        case .son: tvSound(pick("voies", AudioChoice.allCases.firstIndex(of: settings.audio) ?? 0))
        case .commandes: tvControls(pick("manette", padIndex))
        case .connexion: tvChain
        case .ecrans: tvDisplays(pick("virtuel", ["apps", "all", "off"].firstIndex(of: json.text("screen.trigger") ?? "") ?? 0), pick("sonpc", ["apps", "all", "off"].firstIndex(of: json.text("sound.trigger") ?? "") ?? 0))
        case .veille: tvWake
        case .apps: tvApps(pick("ouvrir", launchIndex))
        case .invites: tvGuests
        case .pret: tvLend(pick("duree", durationIndex))
        case .videos: tvVideos(pick("gardervid", keepIndex))
        case .maj: tvUpdate
        default: EmptyView()
        }
    }

    private func tvSound(_ i: Int) -> some View {
        TVScheme(left: name, right: here) { p in
            p.computer { $0.image(2.5, 2.5, 339, 201) }
            p.tv()
            let far = i == 4
            if far { p.moved(430, 210, 2.2).waves(0, 0) } else { p.flow(412, 236, 598, 344) }
            let spots: [(CGFloat, CGFloat)] = [(586, 300), (978, 300), (782, 236), (586, 420), (978, 420), (660, 520), (904, 520), (782, 520)]
            for (x, y) in spots.prefix([6, 2, 6, 8, 0][i]) { p.fill(p.rect(x - 9, y - 9, 18, 18), p.kn.accent) }
            p.say(56, 372, rg(far ? "scene.son" : "scene.muet"), .quiet)
            if !far { p.say(954, 208, rg("scene.son") + " · " + rg("value.voies.\(i)"), .strong, .trailing) }
        }
    }

    private func tvControls(_ pad: Int) -> some View {
        let rows: [(KN.Icon, String, String)] = [
            (.tv, tvs("cmd.0"), tvs(settings.profile == .bureau || settings.mouse == .desktop ? "cmd.1" : "cmd.2")),
            (.pad, tvs("cmd.3"), rg("scene.recus.manette.\(pad)")), (.clavier, tvs("cmd.4"), rg("scene.recus.immersif.1"))]
        return TVScheme(left: name, right: here) { p in
            for (i, r) in rows.enumerated() {
                let y = CGFloat(168 + i * 112)
                p.say(56, y + 9, r.2, .strong)
                p.flow(652, y, 446, y, .go)
                p.say(868, y + 9, r.1, .plain, .trailing)
                p.icon(r.0, 892, y - 31, 2.6, on: true)
            }
        }
    }

    private var tvChain: some View {
        let d = last?.chain ?? []
        return TVScheme(left: name, right: here) { p in
            var a: CGFloat = 56
            let k = min(100.8, 898 / max(1, d.reduce(0, +)))
            for (i, m) in d.enumerated() {
                let w = m * k, y = CGFloat(112 + i * 64), words = rg("scene.etapes.\(i)") + " " + LinkFormat.decimal(m) + " ms"
                p.fill(p.rect(a, y, w, 30), i == 3 ? p.kn.beam : i > 3 ? p.kn.accent : p.kn.plaster)
                p.say(i < 3 ? a + w + 16 : a - 16, y + 24, words, .strong, i < 3 ? .leading : .trailing)
                a += w
            }
        }
    }

    private func tvDisplays(_ screen: Int, _ sound: Int) -> some View {
        let bare = screen == 2
        return TVScheme(left: name, right: here) { p in
            for x: CGFloat in [56, 240] { p.screen(x, 100, 164, 100, on: bare) { if bare { $0.image(2.5, 2.5, 159, 95) } } }
            if !bare {
                p.say(56, 252, rg("scene.eteints"), .quiet)
                let r = p.rect(56, 292, 210, 130)
                p.fill(r, p.kn.surface); p.stroke(r, p.kn.muted, 1.5)
                p.image(59, 295, 204, 124)
                p.say(56, 466, rg("scene.cree"), .strong)
            }
            if bare { p.flow(420, 170, 598, 330) } else { p.flow(284, 358, 596, 358) }
            p.tv()
            if sound != 2 {
                p.say(954, 222, rg("scene.son"), .strong, .trailing)
                if bare { p.flow(420, 206, 598, 366, .thin) } else { p.flow(284, 392, 596, 392, .thin) }
            }
        }
    }

    private var tvWake: some View {
        let state = waking?.state ?? .repos, asleep = !alive || state == .ligne, awake = json.bool("awake.session") ?? true, helper = waking?.by ?? wakers.last?.name
        return TVScheme(left: name, right: here) { p in
            if asleep {
                p.screen(40, 96, 270, 164, on: state == .ligne) { if state == .ligne { $0.image(2.5, 2.5, 265, 159) } }
                if state != .ligne { p.moved(175, 178, 2.6).moon(0, 0) }
                p.say(40, 318, state == .ligne ? rg("wake.ligne", ["c": name]) : rg("scene.veille"), state == .ligne ? .strong : .quiet)
                if let helper {
                    let going = state == .envoi || state == .attente
                    p.screen(402, 214, 206, 128) { $0.fill($0.rect(70, 48, 66, 32), p.kn.accent) }
                    p.say(632, 250, helper, .strong, fit: 340)
                    p.flow(390, 254, 322, 214, going ? .go : state == .ligne ? .thin : .off)
                    p.flow(690, 372, 620, 330, going || state == .ligne ? .thin : .off)
                }
                p.screen(702, 318, 268, 164) { $0.image(2.5, 2.5, 263, 159) }
            } else {
                p.computer(awake) { if awake { $0.image(2.5, 2.5, 339, 201) } }
                if !awake { p.moved(228, 212, 3).moon(0, 0); p.say(56, 372, rg("scene.veille"), .quiet) }
                p.flow(598, 344, 412, 236)
                p.tv { p.bar($0) }
                p.say(954, 222, rg("scene.reveil"), .strong, .trailing)
            }
        }
    }

    private func tvApps(_ a: Int) -> some View {
        let words = a == 0 ? rg("scene.rien") : a == launchIndex && a == 3 ? launchName : rg("apps.liste.\(a)")
        return TVScheme(left: name, right: here) { p in
            let inside: (RgPen) -> Void = { s in
                switch a {
                case 0:
                    for i in 0 ..< 3 { s.stroke(s.rect(22, CGFloat(22 + i * 46), 28, 28), s.kn.faint, 1.2) }
                    s.fill(s.rect(10, 186, 324, 10), s.kn.muted)
                case 1:
                    s.fill(s.rect(2.5, 2.5, 339, 201), s.kn.accent.opacity(0.26))
                    for i in 0 ..< 4 { s.fill(s.rect(CGFloat(26 + i * 76), 58, 64, 92), i == 0 ? s.kn.accent : s.kn.muted) }
                default:
                    s.fill(s.rect(2.5, 2.5, 339, 201), s.kn.accent.opacity(0.26))
                    s.fill(s.rect(18, 20, 68, 166), s.kn.muted)
                    for i in 0 ..< 8 { let r = s.rect(CGFloat(108 + i % 4 * 56), CGFloat(24 + (i > 3 ? 84 : 0)), 42, 70); if i == 0 { s.fill(r, s.kn.accent) } else { s.stroke(r, s.kn.faint, 1.2) } }
                }
            }
            p.computer(true, inside)
            p.flow(412, 236, 598, 344)
            p.tv(inside)
            p.say(56, 372, words, .strong)
        }
    }

    private var tvGuests: some View {
        let on = json.bool("share.enabled") ?? true, list = guests.filter { !$0.pending }
        return TVScheme(left: name) { p in
            p.computer()
            if on, !list.isEmpty {
                p.flow(412, 236, 640, 344)
                for (i, g) in list.prefix(2).enumerated() {
                    let x = CGFloat(724 + i * 150)
                    p.moved(x, 330, 5).person(0, 0)
                    p.say(x, 486, g.name, .strong, .center, fit: 146)
                    p.say(x, 520, rg("guests.roles.\(g.role)"), .quiet, .center, fit: 146)
                }
            } else {
                p.moved(500, 290, 3).cross(0, 0)
                p.say(954, 400, rg("guests.personne"), .quiet, .trailing)
            }
        }
    }

    private func tvLend(_ i: Int) -> some View {
        let on = json.bool("lend.enabled") ?? false, lent = borrower != nil
        return TVScheme(left: name) { p in
            p.computer(on) { if lent || !on { $0.image(2.5, 2.5, 339, 201) } }
            if on, !lent { p.moved(228, 213, 4.4).key(-8, 0) }
            if on { p.flow(412, 236, 560, 322, lent ? .go : .off) } else { p.moved(480, 280, 3).cross(0, 0) }
            p.moved(626, 330, 5).person(0, 0, on: lent)
            p.say(626, 486, borrower?.name ?? "", .strong, .center, fit: 180)
            p.clock(846, 340, 78, ring: 96, Self.deg[i])
            p.say(846, 486, rg("value.duree.\(i)"), .strong, .center)
        }
    }

    private func tvVideos(_ i: Int) -> some View {
        let n = [3, 6, 9, 14][i]
        return TVScheme(left: name) { p in
            for k in 0 ..< 14 {
                let h = CGFloat(120 + [40, 110, 70][k % 3] + k % 5 * 14), r = p.rect(56 + CGFloat(k) * 65.2, 430 - h, 46, h)
                if k >= 14 - n { p.fill(r, k == 13 ? p.kn.accent : p.kn.muted) } else { p.stroke(r, p.kn.faint, 1.2) }
            }
            p.stroke(p.path("M56 446h898"), p.kn.faint, 1.6)
            p.say(56, 490, rg("value.gardervid.\(i)"), .strong)
            p.say(954, 490, today, .quiet, .trailing)
        }
    }

    private var tvUpdate: some View {
        let going = stationTask != nil, mine = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "", tint = tint
        return TVScheme(left: name, right: here) { p in
            let a = p.moved(80, 104, 4.6)
            a.facets(KN.Mark.topLeftFacets[tint] ?? [])
            a.fill(a.path(KN.Mark.bottomRight), p.kn.plaster)
            p.say(80, 372, "Station " + (stationVersion ?? "–"), .strong)
            let b = p.moved(712, 232, 4.6)
            b.fill(b.path(KN.Mark.topLeft), p.kn.plaster)
            b.facets(KN.Mark.bottomRightFacets[tint] ?? [])
            p.say(932, 206, "Link " + (linkVersion ?? mine), .strong, .trailing)
            p.flow(328, 230, 690, 340, going ? .back : .go)
        }
    }
}

// MARK: - Les fiches de l'app

/// Une fiche : le dégradé de plâtre, et son contenu.
struct TVSheet<Content: View>: View {
    var align = Alignment.leading
    var insets = EdgeInsets(top: 54, leading: 60, bottom: 54, trailing: 60)
    @ViewBuilder let content: () -> Content
    @Environment(\.kn) private var kn
    var body: some View {
        let (s, e) = RgScene.ends(1010, 568, 135)
        content().padding(insets).frame(width: 1010, height: 568, alignment: align)
            .background {
                Canvas { c, size in
                    c.fill(Path(CGRect(origin: .zero, size: size)), with: .linearGradient(Gradient(stops: [.init(color: kn.plaster.opacity(0.11), location: 0), .init(color: kn.plaster.opacity(0), location: 0.58)]), startPoint: s, endPoint: e))
                }
            }
    }
}

struct TVSheetTitle: View {
    let text: String
    var size: CGFloat = 42
    init(_ text: String, size: CGFloat = 42) { (self.text, self.size) = (text, size) }
    var body: some View { KNText(text, .custom(size, weight: 640, width: 125, leading: 1.06, tracking: -0.018), wrap: .balance) }
}

/// Des faits, un par ligne.
struct TVFacts: View {
    let title: String
    let rows: [(String, String)]
    @Environment(\.kn) private var kn
    var body: some View {
        TVSheet {
            VStack(alignment: .leading, spacing: 0) {
                TVSheetTitle(title).padding(.bottom, 26)
                ForEach(Array(rows.enumerated()), id: \.offset) { _, r in
                    HStack(alignment: .top, spacing: 30) {
                        KNText(r.0, .custom(28, leading: 1.35), color: kn.muted, maxLines: 1).fixedSize()
                        KNText(r.1, .custom(28, weight: 560, leading: 1.35), align: .trailing).frame(maxWidth: .infinity, alignment: .trailing)
                    }
                    .padding(.vertical, 15).padding(.top, 2)
                    .overlay(alignment: .top) { kn.line.frame(height: 2) }
                }
            }
        }
    }
}
