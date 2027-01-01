// Peindre la barre et les statistiques dans une texture, sans rien afficher :
// quelles façons rendent la vue entière, et en combien de temps ?
// La fenêtre est créée, jamais affichée.
import AppKit
@testable import KyberKit
import Metal
import QuartzCore
import SwiftUI

/// Ce que le bloc a dit, depuis son fil.
final class Steps: @unchecked Sendable {
    private let lock = NSLock()
    private var list: [(cover: Double, carried: Bool, at: CGRect)] = []
    func add(_ c: Double, _ k: Bool, _ r: CGRect) { lock.lock(); list.append((c, k, r)); lock.unlock() }
    var all: [(cover: Double, carried: Bool, at: CGRect)] { lock.lock(); defer { lock.unlock() }; return list }
}

@MainActor enum Paint {
    static let size = CGSize(width: 3008, height: 1692)
    static let scale = 3840.0 / 3008
    static let dir = ProcessInfo.processInfo.environment["KYBERNOW_BAR_SNAPSHOTS"]

    static func time(_ name: String, _ n: Int = 12, _ body: () -> CGImage?) {
        var times: [Double] = [], last: CGImage?
        for _ in 0..<n { let t = SurfacePainter.busy(); last = body(); times.append((SurfacePainter.busy() - t) * 1000) }
        times.sort()
        // Une image vide se voit à sa seule couleur.
        var filled = 0
        if let last {
            let w = 200, h = 120
            var px = [UInt32](repeating: 0, count: w * h)
            let c = CGContext(data: &px, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue)!
            c.draw(last, in: CGRect(x: 0, y: 0, width: w, height: h))
            filled = px.filter { $0 != 0 }.count * 100 / px.count
            if let dir { try? NSBitmapImageRep(cgImage: last).representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: dir).appendingPathComponent(name + ".png")) }
        }
        print(String(format: "%@ : médiane %.1f ms, plus long %.1f ms, %d %% rempli, %d × %d", name, times[n / 2], times[n - 1], filled, last?.width ?? 0, last?.height ?? 0))
    }

    static func context(_ r: CGRect) -> CGContext {
        CGContext(data: nil, width: Int((r.width * scale).rounded(.up)), height: Int((r.height * scale).rounded(.up)), bitsPerComponent: 8, bytesPerRow: 0,
                  space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)!
    }

    static var failures = 0
    static func expect(_ ok: Bool, _ text: String) { if !ok { failures += 1 }; print((ok ? "ok      " : "ÉCHEC   ") + text) }

    /// Transparente, la vue répond-elle encore : souris, lecteur d'écran, clavier ?
    static func use(_ s: SessionController, _ host: ChromeHostingView, _ window: NSWindow) async {
        func click(_ p: CGPoint) async {
            let at = host.convert(host.isFlipped ? p : CGPoint(x: p.x, y: size.height - p.y), to: nil)
            for kind in [NSEvent.EventType.mouseMoved, .leftMouseDown, .leftMouseUp] {
                if let e = NSEvent.mouseEvent(with: kind, location: at, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber, context: nil, eventNumber: 1, clickCount: 1, pressure: kind == .leftMouseDown ? 1 : 0) { window.sendEvent(e) }
                try? await Task.sleep(for: .milliseconds(120))
            }
        }
        /// Ce que lit un lecteur d'écran : par la même porte que VoiceOver, depuis un autre fil.
        func spoken() async -> [String] {
            await withCheckedContinuation { done in
                Thread.detachNewThread {
                    var names: [String] = [], left = 3000
                    func get(_ e: AXUIElement, _ k: String) -> CFTypeRef? { var v: CFTypeRef?; return AXUIElementCopyAttributeValue(e, k as CFString, &v) == .success ? v : nil }
                    func walk(_ e: AXUIElement) {
                        guard left > 0 else { return }
                        left -= 1
                        let said = [kAXTitleAttribute, kAXDescriptionAttribute, kAXValueAttribute].compactMap { get(e, $0) as? String }.first { !$0.isEmpty }
                        if let said { names.append("\(get(e, kAXRoleAttribute) as? String ?? "?") \(said)") }
                        for c in get(e, kAXChildrenAttribute) as? [AXUIElement] ?? [] { walk(c) }
                    }
                    let app = AXUIElementCreateApplication(getpid())
                    AXUIElementSetMessagingTimeout(app, 3)
                    let windows = get(app, kAXWindowsAttribute) as? [AXUIElement] ?? []
                    (windows.isEmpty ? [app] : windows).forEach(walk)
                    done.resume(returning: names)
                }
            }
        }
        // La fenêtre existe pour de bon, mais hors de tous les écrans, et l'app ne passe pas devant.
        let right = NSScreen.screens.map(\.frame.maxX).max() ?? 0, top = NSScreen.screens.map(\.frame.maxY).max() ?? 0
        window.setFrameOrigin(NSPoint(x: right + 4000, y: top + 4000))
        func away() -> Bool { !NSScreen.screens.contains { $0.frame.intersects(window.frame) } }
        guard away() else { print("à voir     la fenêtre d'essai toucherait un écran : pas ouverte"); return }
        window.orderFrontRegardless()
        guard away() else { window.orderOut(nil); expect(false, "la fenêtre d'essai est venue sur un écran"); return }
        defer { window.orderOut(nil) }
        // SwiftUI ne construit son arbre que si quelqu'un l'écoute, comme VoiceOver.
        NSApp.accessibilitySetValue(true, forAttribute: NSAccessibility.Attribute(rawValue: "AXEnhancedUserInterface"))
        // Opaque d'abord : le témoin de l'essai lui-même.
        var results: [(closed: Bool, names: [String])] = []
        for alpha in [1.0, 0] {
            host.superview?.alphaValue = alpha
            s.openPanel(.state)
            try? await Task.sleep(for: .milliseconds(500))
            _ = await spoken()
            try? await Task.sleep(for: .milliseconds(300))
            let names = await spoken()
            await click(CGPoint(x: s.panelRect.maxX - 27, y: s.panelRect.minY + 27))
            results.append((s.panel == nil, names))
        }
        print("opaque : clic \(results[0].closed ? "reçu" : "perdu"), \(results[0].names.count) éléments nommés")
        guard results[0].closed else { return expect(false, "même opaque, le clic n'arrive pas : l'essai ne dit rien") }
        expect(results[1].closed, "transparente, un clic sur la croix ferme le panneau")
        print("lecteur d'écran, opaque : \(results[0].names.count) éléments : \(results[0].names.prefix(10).joined(separator: " | "))")
        if results[0].names.count < 5 { print("à voir     VoiceOver : rien à lire ici, même opaque") } else {
            expect(results[1].names == results[0].names, "transparente, le lecteur d'écran lit les mêmes \(results[1].names.count) éléments")
        }
        // La manette et le clavier passent par la même conduite : aller à une commande, l'ouvrir.
        s.setBar(false)
        s.trialPad("combo")
        try? await Task.sleep(for: .milliseconds(400))
        s.trialPad("droite"); s.trialPad("a")
        try? await Task.sleep(for: .milliseconds(400))
        expect(s.panel != nil, "transparente, une commande choisie sans souris ouvre son panneau (\(s.panel?.rawValue ?? "aucun"))")
        s.trialPad("combo")
        try? await Task.sleep(for: .milliseconds(400))
        s.toggleBar()
        s.openPanel(.state)
        s.toggleBar()
        s.toggleBar()
        try? await Task.sleep(for: .milliseconds(300))
        expect(s.barVisible && s.keyMode, "la barre s'ouvre au clavier")
        s.openPanel(.state)
        try? await Task.sleep(for: .milliseconds(500))
    }

    /// L'image de démonstration : un dégradé et des bandes, en 4:2:0.
    static func video() -> CVPixelBuffer {
        var b: CVPixelBuffer?
        CVPixelBufferCreate(nil, 3840, 2160, kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange, [kCVPixelBufferIOSurfacePropertiesKey: [:], kCVPixelBufferMetalCompatibilityKey: true] as CFDictionary, &b)
        CVPixelBufferLockBaseAddress(b!, [])
        for plane in 0..<2 {
            let base = CVPixelBufferGetBaseAddressOfPlane(b!, plane)!.assumingMemoryBound(to: UInt8.self), row = CVPixelBufferGetBytesPerRowOfPlane(b!, plane)
            let h = CVPixelBufferGetHeightOfPlane(b!, plane)
            for y in 0..<h { for x in 0..<3840 {
                base[y * row + x] = plane == 0 ? UInt8(40 + (x / 24 + y / 24) % 2 * 60 + 100 * x / 3840) : UInt8(x % 2 == 0 ? 100 + 60 * y / h : 170 - 70 * x / 3840)
            } }
        }
        CVPixelBufferUnlockBaseAddress(b!, [])
        return b!
    }

    /// Le peintre de l'app et la passe de la vidéo, du début à la fin.
    static func film(_ s: SessionController, _ host: NSView) async {
        let painter = SurfacePainter(host, tint: s.host.crystal)
        var pieces: [OverlayPiece] = []
        painter.scale = { CGFloat(scale) }
        painter.wanted = { [.init(id: "barre", frame: s.barRect, shown: s.barVisible), .init(id: "panneau", frame: s.panelRect, shown: s.panel != nil, command: s.panelCommand)] }
        // Sans moteur, le témoin du micro se dessine dans la vue : pas dans l'app, pas ici.
        painter.push = { here, _ in pieces = here.filter { !($0.frame.minX < 14 && $0.frame.width < 60) } }
        /// Tours de boucle jusqu'à ce que la peinture soit à jour ; le temps de chacun.
        func settle() -> [Double] {
            var turns: [Double] = [], quiet = 0
            painter.measure = { turns.append($0) }
            painter.poke()
            while quiet < 4, turns.count < 400 { painter.tick(); quiet = painter.idle ? quiet + 1 : 0 }
            painter.measure = nil
            return turns
        }
        // Le bord d'une icône posé juste entre deux pixels s'arrondit selon la découpe : six pixels, pas plus.
        let edges = 24
        // Une lueur floue coupée en bandes diffère de quelques niveaux (11 au pire, mesuré) : invisible, tolérée.
        /// La peinture faite par morceaux est-elle celle qu'on ferait d'un coup ?
        func exact() -> Int {
            var off = 0
            // Celle qui part garde sa dernière peinture : la vue, elle, est déjà vide.
            for p in pieces where p.gesture?.opening != false {
                let w = p.texture.width, h = p.texture.height
                let c = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)!
                c.translateBy(x: 0, y: CGFloat(h)); c.scaleBy(x: scale, y: -scale); c.translateBy(x: -p.frame.minX, y: -p.frame.minY)
                host.layer?.render(in: c)
                var got = [UInt8](repeating: 0, count: w * h * 4)
                p.texture.getBytes(&got, bytesPerRow: w * 4, from: MTLRegionMake2D(0, 0, w, h), mipmapLevel: 0)
                let want = UnsafeRawBufferPointer(start: c.data!, count: w * h * 4)
                var rows: [Int: Int] = [:], worst = 0, minX = w, maxX = 0
                for i in 0..<got.count { let e = abs(Int(got[i]) - Int(want[i])); if e > 12 { off += 1; rows[i / 4 / w, default: 0] += 1; worst = max(worst, e); minX = min(minX, i / 4 % w); maxX = max(maxX, i / 4 % w) } }
                if off > edges { print("    \(w) × \(h) : au pire \(worst), colonnes \(minX) à \(maxX), lignes \(rows.sorted { $0.key < $1.key }.prefix(14).map { "\($0.key):\($0.value)" }.joined(separator: " "))") }
            }
            return off
        }
        func say(_ what: String, _ t: [Double]) {
            let o = t.sorted()
            print(String(format: "%@ : %d tours ; fil principal, d'affilée : médiane %.1f ms, 95 %% sous %.1f, au plus %.1f ; %.1f ms en tout", what, t.count, o[o.count / 2], o[o.count * 95 / 100], o.last ?? 0, t.reduce(0, +)))
        }
        painter.poke()
        say("ouverture de la barre et des statistiques", settle())
        expect(pieces.count == 2, "deux surfaces : la barre et les statistiques")
        expect(exact() <= edges, "peintes par tranches comme d'un seul coup (\(exact()) écarts)")
        say("rien n'a changé", settle())
        // La feuille montrée n'est jamais rendue pour être repeinte, même après dix peintures abandonnées.
        let sheets = OverlayCanvas()
        var held = sheets.sheet(200, 50)
        memset(held!.context.data!, 0x7F, held!.context.bytesPerRow * 50)
        var again = false
        for _ in 0..<10 { let other = sheets.sheet(200, 50); if other === held { again = true } }
        expect(!again && held!.context.data!.load(as: UInt8.self) == 0x7F && sheets.count == 2, "la feuille montrée reste intacte (\(sheets.count) feuilles)")
        weak var shown = held
        held = nil
        expect(sheets.sheet(200, 50) != nil && sheets.count == 2 && shown != nil, "rendue, elle ressert")
        let steps: [(String, () -> Void)] = [
            ("une seconde de mesures", { s.trialMeasures(23.4) }), ("une autre", { s.trialMeasures(9.1) }),
            ("le micro", { s.toggleMicrophone() }), ("« Garder à l'écran »", { s.figuresPinned.toggle() }), ("et retour", { s.figuresPinned.toggle() }),
            ("un autre panneau", { s.openPanel(.sound) }), ("retour aux statistiques", { s.openPanel(.state) }),
        ]
        // Au hasard, toujours le même : cinquante changements, la peinture comparée à chaque fois.
        var seed: UInt64 = 29_12_2026, wrong = 0, most = 0, longest = 0.0, sum = 0.0
        func dice(_ n: Int) -> Int { seed = seed &* 6364136223846793005 &+ 1442695040888963407; return Int(seed >> 33) % n }
        func stress() async {
            let parts: [SessionBarPart] = [.computer, .state, .picture, .sound, .controls, .share]
            for i in 0..<50 {
                var did = ""
                switch dice(6) {
                case 0: let p = parts[dice(parts.count)]; did = "panneau \(p.rawValue)"; s.openPanel(p)
                case 1: did = "son"; s.soundMuted.toggle()
                case 2: did = "épingler"; s.figuresPinned.toggle()
                case 3: did = "copié"; s.copied = s.copied == nil ? "Lien copié." : nil
                default: did = "mesures"; s.trialMeasures(Double(dice(400)) / 10)
                }
                for _ in 0..<3 { host.layoutSubtreeIfNeeded(); try? await Task.sleep(for: .milliseconds(60)) }
                // Comme dans l'app : on regarde pendant que les gestes finissent.
                _ = settle()
                for _ in 0..<4 { host.layoutSubtreeIfNeeded(); try? await Task.sleep(for: .milliseconds(60)) }
                let t = settle()
                longest = max(longest, t.max() ?? 0); sum += t.reduce(0, +)
                let off = exact()
                most = max(most, off); if off > edges { wrong += 1; print("    \(i), \(did) : \(off) écarts") }
            }
        }

        for (name, act) in steps {
            act()
            for _ in 0..<8 { host.layoutSubtreeIfNeeded(); try? await Task.sleep(for: .milliseconds(60)) }
            say(name, settle())
            let off = exact()
            expect(off <= edges, "\(name) : la peinture est à jour (\(off) écarts)")
        }

        // Un avis pendant que la barre est là, puis seul, puis parti : il passe aussi dans l'image.
        func wait() async { for _ in 0..<8 { host.layoutSubtreeIfNeeded(); try? await Task.sleep(for: .milliseconds(60)) } }
        s.setBar(false)
        await wait(); _ = settle()
        try? await Task.sleep(for: .milliseconds(500)); _ = settle()
        expect(pieces.isEmpty, "barre fermée : plus rien dans l'image (\(pieces.count))")
        s.showHint(.notice("L'image a été relancée.", .displays), after: 0, for: 60)
        await wait()
        say("un avis", settle())
        expect(pieces.count == 1 && pieces[0].frame.width > 100 && pieces[0].frame.width < 900, "un avis seul : \(pieces.map(\.frame))")
        expect(exact() <= edges, "l'avis est à jour")
        s.figuresPinned = true
        await wait(); _ = settle()
        expect(pieces.count == 2, "avec les chiffres gardés à l'écran : deux surfaces (\(pieces.count))")
        s.dismissHint(); s.figuresPinned = false
        await wait(); _ = settle()
        try? await Task.sleep(for: .milliseconds(500)); _ = settle()
        expect(pieces.isEmpty, "tout est parti (\(pieces.count))")
        s.openPanel(.state)
        await wait(); _ = settle()
        expect(pieces.count == 2, "la barre et les statistiques, sans rien de plus (\(pieces.map { $0.frame }))")

        await stress()
        expect(wrong == 0, "cinquante changements au hasard : \(wrong) peinture(s) fausse(s), \(most / 4) pixel(s) de bord au plus")
        s.openPanel(.state)
        for _ in 0..<8 { host.layoutSubtreeIfNeeded(); try? await Task.sleep(for: .milliseconds(60)) }
        _ = settle()

        guard let renderer = VideoRenderer(), let device = VideoRenderer.sharedDevice, let queue = device.makeCommandQueue() else { return expect(false, "Metal") }
        renderer.markerScale = CGFloat(scale)
        let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: 3840, height: 2160, mipmapped: false)
        d.usage = [.renderTarget, .shaderRead]; d.storageMode = .shared
        let target = device.makeTexture(descriptor: d)!, frame = video(), layout = VideoRenderer.layout(CVPixelBufferGetPixelFormatType(frame))!
        func draw(_ name: String, _ list: [OverlayPiece], n: Int = 40, save: Bool = true) -> [UInt8] {
            renderer.trialOverlays(list)
            var ms: [Double] = []
            for _ in 0..<n {
                let c = queue.makeCommandBuffer()!
                _ = renderer.draw(frame, layout: layout, into: target, commands: c, upscaling: true)
                c.commit(); c.waitUntilCompleted()
                ms.append((c.gpuEndTime - c.gpuStartTime) * 1000)
            }
            ms.sort()
            print(String(format: "passe vidéo, %@ : GPU médiane %.2f ms", name, ms[n / 2]))
            let row = 3840 * 4
            var bytes = [UInt8](repeating: 0, count: row * 2160)
            target.getBytes(&bytes, bytesPerRow: row, from: MTLRegionMake2D(0, 0, 3840, 2160), mipmapLevel: 0)
            if save, let dir, let image = bytes.withUnsafeMutableBytes({ CGContext(data: $0.baseAddress, width: 3840, height: 2160, bitsPerComponent: 8, bytesPerRow: row, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)?.makeImage() }) {
                try? NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: dir).appendingPathComponent("passe-\(name).png"))
            }
            return bytes
        }
        let plain = draw("sans surface", [])
        let still = draw("ouvertes, encre seule", pieces.map { var p = $0; p.gesture = nil; p.frosted = false; return p })
        _ = draw("ouvertes", pieces.map { var p = $0; p.gesture = nil; return p })
        _ = draw("sans surface (reprise)", [], save: false)
        // Le pointeur de l'ordinateur et l'image du bloc : moitié haute rouge, moitié basse bleue.
        func image(_ w: Int, _ h: Int) -> CGImage {
            let c = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)!
            c.setFillColor(CGColor(srgbRed: 0, green: 0, blue: 1, alpha: 1)); c.fill(CGRect(x: 0, y: 0, width: w, height: h / 2))
            c.setFillColor(CGColor(srgbRed: 1, green: 0, blue: 0, alpha: 1)); c.fill(CGRect(x: 0, y: h / 2, width: w, height: h - h / 2))
            return c.makeImage()!
        }
        /// Bleu, vert, rouge du pixel sous ce point de la vue.
        func at(_ b: [UInt8], _ x: Double, _ y: Double) -> [Int] { let i = (Int(y * scale) * 3840 + Int(x * scale)) * 4; return b[i..<i + 3].map(Int.init) }
        func near(_ a: [Int], _ b: [Int], _ e: Int = 3) -> Bool { zip(a, b).allSatisfy { abs($0 - $1) <= e } }
        renderer.setPointer(OverlayPointer().piece(image(64, 64), CGRect(x: 200, y: 900, width: 32, height: 32), scale: scale))
        let arrow = draw("pointeur", [])
        expect(near(at(arrow, 216, 906), [0, 0, 255]) && near(at(arrow, 216, 926), [255, 0, 0]) && near(at(arrow, 240, 916), at(plain, 240, 916), 0), "le pointeur de l'ordinateur est dans l'image, à sa place et à l'endroit")
        renderer.setPointer(nil)
        // Le vrai bloc, sans fenêtre : son image passe dans la vidéo et s'y efface.
        let block = CrystalBlock(place: HomeLayout(size: size, kind: .alone).block), fade = OverlayFade(), said = Steps()
        block.attach { NSScreen.main?.displayLink(target: $0, selector: $1) }
        block.resize(size, scale: 1)
        block.setPicture(image(1600, 900))
        block.setCarrier { image, at, cover in
            let carried = fade.step(image, at: at, cover: cover)
            said.add(cover, carried, at)
            return carried
        }
        var gone = false
        block.onPhase = { if $0 == .gone { gone = true } }
        block.open(); block.videoReady()
        renderer.setFade(fade)
        var layerOut = false
        let limit = CACurrentMediaTime() + 12
        while !gone, CACurrentMediaTime() < limit {
            if !said.all.isEmpty { _ = draw("fondu", [], n: 1, save: false) }
            if said.all.contains(where: { $0.carried }) { layerOut = layerOut || (block.layer.sublayers ?? []).allSatisfy(\.isHidden) }
            try? await Task.sleep(for: .milliseconds(12))
        }
        let all = said.all, first = all.firstIndex { $0.carried } ?? all.count
        print("fondu du bloc : \(all.count) images, portées par la vidéo dès la \(first + 1)e, opacité \(String(format: "%.2f", all.dropFirst(first).first?.cover ?? -1))")
        expect(gone && first < all.count && layerOut, "l'image du bloc passe dans la vidéo, et sa couche s'en va")
        let r = all.first?.at ?? .zero
        expect(abs(r.width - size.width) < 1 && abs(r.midY - size.height / 2) < 1, "à la place de l'image")
        _ = fade.step(image(1600, 900), at: CGRect(origin: .zero, size: size), cover: 0.5)
        let half = draw("fondu à mi-chemin", []), over = at(plain, 700, 300), under = at(plain, 700, 1400)
        let high: [Int] = [over[0] / 2, over[1] / 2, (over[2] + 255) / 2], low: [Int] = [(under[0] + 255) / 2, under[1] / 2, under[2] / 2]
        let upright = near(at(half, 700, 300), high) && near(at(half, 700, 1400), low)
        expect(upright, "à mi-chemin, moitié bloc, moitié vidéo, à l'endroit")
        fade.end()
        expect(draw("fondu fini", [], save: false) == plain, "fini, il ne reste rien dans l'image")
        renderer.setFade(nil)
        // Le geste, figé à trois instants.
        for ms in [80.0, 160, 260] {
            _ = draw("ouverture à \(Int(ms)) ms", pieces.map { var p = $0
                if let g = p.gesture { let v = g.at(ms); p.gesture = .init(start: CACurrentMediaTime(), duration: 1e6, fromEnd: g.fromEnd, opening: g.opening) { _ in v } }
                return p
            })
        }
        // La passe pose-t-elle la peinture au point près ? La peinture de SwiftUI, composée par le processeur sur la même image.
        var worst = 0, off = 0, seen = 0
        for p in pieces {
            let x0 = Int((p.frame.minX * scale).rounded()), y0 = Int((p.frame.minY * scale).rounded()), w = p.texture.width, h = p.texture.height
            var ink = [UInt8](repeating: 0, count: w * h * 4)
            p.texture.getBytes(&ink, bytesPerRow: w * 4, from: MTLRegionMake2D(0, 0, w, h), mipmapLevel: 0)
            for y in stride(from: 0, to: h, by: 3) { for x in stride(from: 0, to: w, by: 3) where x0 + x < 3840 && y0 + y < 2160 {
                let i = (y * w + x) * 4, o = ((y0 + y) * 3840 + x0 + x) * 4, a = Double(ink[i + 3]) / 255
                // La barre est sous le panneau : on ne compare que là où une seule surface se tient.
                if p.frame != pieces.last?.frame, pieces.last!.frame.contains(CGPoint(x: Double(x0 + x) / scale, y: Double(y0 + y) / scale)) { continue }
                for k in 0..<3 {
                    let e = abs(Int((Double(ink[i + k]) + Double(plain[o + k]) * (1 - a)).rounded()) - Int(still[o + k]))
                    worst = max(worst, e); seen += 1; if e > 2 { off += 1 }
                }
            } }
        }
        expect(off * 1000 < seen, "la passe rend la peinture telle quelle : \(off) écarts de plus de 2 niveaux sur \(seen), au pire \(worst)")
    }

    /// Le vrai chemin de l'app : `mount`, `updateCompositing`, `followPainter`, les horloges du peintre. Chaque
    /// surface paraît dans l'image, telle que la vue la dessine, puis en part.
    static func whole(_ app: AppModel) async {
        let s = SessionController(host: app.store.ordered.first!, store: app.store, opening: .first(home: nil)) { _ in }
        s.share.demo = true
        await s.share.openIfNeeded()
        s.demoHeadless()
        s.figuresPinned = false
        let box = NSView(frame: CGRect(origin: .zero, size: size)), window = NSWindow(contentRect: box.frame, styleMask: [.borderless], backing: .buffered, defer: false)
        window.contentView = box
        var here: [OverlayPiece] = [], home: [OverlayPiece] = []
        let host = s.trialMount(in: box, button: false) { here = $0; home = $1 }
        func wait(_ seconds: Double) async {
            let end = CACurrentMediaTime() + seconds
            while CACurrentMediaTime() < end { box.layoutSubtreeIfNeeded(); try? await Task.sleep(for: .milliseconds(30)) }
        }
        await wait(1)
        expect(s.trialVeil?.alphaValue == 0 && host.alphaValue == 1, "l'enveloppe est transparente, la vue reste entière")
        expect(here.isEmpty, "rien d'ouvert, rien dans l'image")
        /// L'encre d'une surface : part de pixels peints, et écart avec la vue.
        func look(_ p: OverlayPiece) -> (ink: Int, off: Int) {
            let w = p.texture.width, h = p.texture.height
            let c = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)!
            c.translateBy(x: 0, y: CGFloat(h)); c.scaleBy(x: scale, y: -scale); c.translateBy(x: -p.frame.minX, y: -p.frame.minY)
            host.layer?.render(in: c)
            var got = [UInt8](repeating: 0, count: w * h * 4)
            p.texture.getBytes(&got, bytesPerRow: w * 4, from: MTLRegionMake2D(0, 0, w, h), mipmapLevel: 0)
            let want = UnsafeRawBufferPointer(start: c.data!, count: w * h * 4)
            var ink = 0, off = 0
            for i in 0..<got.count { if i % 4 == 3, got[i] > 0 { ink += 1 }; if abs(Int(got[i]) - Int(want[i])) > 12 { off += 1 } }
            return (ink * 100 / max(1, w * h), off)
        }
        func surface(_ name: String, count: Int = 1, _ show: () async -> Void, _ hide: () -> Void) async {
            await show()
            await wait(1.6)
            let seen = here.filter { $0.gesture?.opening != false }.map { ($0.frame, look($0)) }
            expect(seen.count == count && seen.allSatisfy { $0.1.ink > 40 && $0.1.off <= 40 }, "\(name) : \(seen.map { "\(Int($0.0.width)) × \(Int($0.0.height)), encre \($0.1.ink) %, \($0.1.off) écarts" })")
            hide()
            await wait(2.2)
            expect(here.isEmpty, "\(name) : parti de l'image (\(here.count))")
        }
        await surface("un avis", { s.showHint(.notice("L'image a été relancée.", .displays), after: 0, for: 60) }, { s.dismissHint() })
        await surface("l'avis d'un titre", { s.showHint(.notice("Hades II s'ouvre sur Tour du bureau.", .pad), after: 0, for: 60) }, { s.dismissHint() })
        await surface("« Le réseau ralentit »", { s.showHint(.weak(80, 24), after: 0, for: 60) }, { s.dismissHint() })
        await surface("la demande d'un invité", {
            s.share.demoAddGuest(name: "Nadia", app: "ios", pending: true, viaRelay: true)
            if let g = s.share.requests.last { s.showHint(.request(g), after: 0, for: 60) }
        }, { s.dismissHint() })
        await surface("la question de la fenêtre", { s.show(follow: FollowShown(kind: .question, text: Ecran.session("taille.theGameChangesResolutionIt"))) }, { s.show(follow: nil) })
        await surface("la taille de la fenêtre", { s.followSize = "2560 × 1440" }, { s.followSize = nil })
        await surface("les chiffres gardés", { s.figuresPinned = true }, { s.figuresPinned = false })
        await surface("les raccourcis", { s.toggleShortcuts() }, { s.toggleShortcuts() })
        await surface("la barre et les statistiques", count: 2, { s.openPanel(.state) }, { s.setBar(false) })
        // Détachés de la fenêtre, les textes changent sans le dire : les chiffres doivent suivre quand même.
        s.openPanel(.state)
        await wait(1.6)
        for v in [37.2, 8.4, 91.6] {
            s.trialMeasures(v)
            await wait(1.1)
            let off = here.map { look($0).off }
            expect(here.count == 2 && off.allSatisfy { $0 <= 40 }, "latence \(v) ms : la barre et les statistiques sont à jour (\(off) écarts)")
        }
        s.setBar(false)
        await wait(2)
        await surface("la barre et le partage", count: 2, { s.openPanel(.share) }, { s.setBar(false) })
        await surface("une demande de prêt", { s.demoLendRequest(name: "Léa"); s.trialLendCard() }, { s.trialLendCard(gone: true) })
        expect((s.trialVeil as? PaintVeil)?.isDetached == true, "après tout cela, macOS ne reçoit toujours rien de la vue")
        withExtendedLifetime(window) {}

        // Le bouton flottant, dans sa propre vue et sur l'écran principal.
        let b = SessionController(host: app.store.ordered.first!, store: app.store, opening: .first(home: nil)) { _ in }
        b.demoHeadless()
        let other = NSView(frame: box.frame), second = NSWindow(contentRect: box.frame, styleMask: [.borderless], backing: .buffered, defer: false)
        second.contentView = other
        _ = b.trialMount(in: other, button: true) { here = $0; home = $1 }
        await wait(1.5)
        expect(home.count == 1 && home[0].frame.width > 40, "le bouton flottant, sur l'écran principal : \(home.map(\.frame))")
        var bytes = [UInt8](repeating: 0, count: (home.first?.texture.width ?? 1) * (home.first?.texture.height ?? 1) * 4)
        home.first?.texture.getBytes(&bytes, bytesPerRow: home[0].texture.width * 4, from: MTLRegionMake2D(0, 0, home[0].texture.width, home[0].texture.height), mipmapLevel: 0)
        expect(bytes.enumerated().filter { $0.offset % 4 == 3 && $0.element > 0 }.count * 100 / max(1, bytes.count / 4) > 60, "et il se voit")
        // L'écran de la barre bloqué, pas celui du bouton.
        b.trialStuck = true
        await wait(1)
        expect(home.count == 1 && here.isEmpty && b.trialVeil?.alphaValue == 1, "écran de la barre bloqué : le bouton reste dans l'image, la vue se montre (\(home.count), \(here.count))")
        expect((b.trialVeil as? PaintVeil)?.isClear == false && b.trialVeil?.subviews.first?.layer?.superlayer === b.trialVeil?.layer, "ses couches sont revenues dans la fenêtre")
        b.trialStuck = false
        await wait(1)
        expect(home.count == 1 && b.trialVeil?.alphaValue == 0, "débloqué : tout repasse dans l'image")
        withExtendedLifetime(second) {}
    }

    /// De la connexion à la fin : le vrai bloc, les vraies vues, et l'image que l'écran recevrait.
    static func stage(_ app: AppModel, picture: CGImage) async {
        let size = CGSize(width: 1512, height: 850), k: CGFloat = 2
        let lock = NSLock()
        nonisolated(unsafe) var shots: [MTLTexture] = [], frames = 0
        // Un seul bloc photographié à la fois : celui d'avant peut encore se dessiner.
        var previous: DiveScene?
        func open(_ look: CGImage?) -> (SessionController, ChromeHostingView, DiveScene, NSWindow) {
            let s = SessionController(host: app.store.ordered.first!, store: app.store, opening: .first(home: nil)) { _ in }
            s.share.demo = true; s.lend.demo = true
            let box = NSView(frame: CGRect(origin: .zero, size: size)), w = NSWindow(contentRect: box.frame, styleMask: [.borderless], backing: .buffered, defer: false)
            w.contentView = box
            // Une vraie fenêtre, mais hors de tous les écrans : SwiftUI dessine comme dans l'app.
            let right = NSScreen.screens.map(\.frame.maxX).max() ?? 0, top = NSScreen.screens.map(\.frame.maxY).max() ?? 0
            w.setFrameOrigin(NSPoint(x: right + 4000, y: top + 4000))
            let away = { !NSScreen.screens.contains { $0.frame.intersects(w.frame) } }
            if away() { w.orderFrontRegardless(); if !away() { w.orderOut(nil); expect(false, "la fenêtre d'essai est venue sur un écran") } }
            let (chrome, scene) = s.trialStage(in: box, picture: look, scale: k)
            previous?.top.shot = nil
            previous = scene
            scene.top.shot = { w, h in
                lock.lock(); defer { lock.unlock() }
                frames += 1
                if shots.first?.width != w || shots.first?.height != h { shots = [] }
                if shots.count < 4 {
                    let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: w, height: h, mipmapped: false)
                    d.usage = .renderTarget; d.storageMode = .shared
                    if let t = VideoRenderer.sharedDevice?.makeTexture(descriptor: d) { shots.append(t) }
                } else { shots.append(shots.removeFirst()) }
                return shots.last
            }
            scene.block.attach { NSScreen.main?.displayLink(target: $0, selector: $1) }
            return (s, chrome, scene, w)
        }
        func wait(_ w: NSWindow, _ seconds: Double) async {
            let end = CACurrentMediaTime() + seconds
            while CACurrentMediaTime() < end { w.contentView?.layoutSubtreeIfNeeded(); try? await Task.sleep(for: .milliseconds(10)) }
        }
        func pixels() -> [UInt8] {
            lock.lock(); defer { lock.unlock() }
            // L'avant-dernière : la dernière peut être encore en cours de dessin. Au repos, c'est la même.
            guard let shot = shots.dropLast().last ?? shots.last else { return [] }
            var b = [UInt8](repeating: 0, count: shot.width * shot.height * 4)
            shot.getBytes(&b, bytesPerRow: shot.width * 4, from: MTLRegionMake2D(0, 0, shot.width, shot.height), mipmapLevel: 0)
            return b
        }
        func save(_ name: String) {
            var b = pixels()
            guard let dir, !b.isEmpty else { return }
            let w = Int(size.width * k), h = Int(size.height * k)
            if let i = b.withUnsafeMutableBytes({ CGContext(data: $0.baseAddress, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)?.makeImage() }) {
                try? NSBitmapImageRep(cgImage: i).representation(using: .jpeg, properties: [.compressionFactor: 0.9])?.write(to: URL(fileURLWithPath: dir).appendingPathComponent("scene-\(name).jpg"))
            }
        }
        /// Octets qui diffèrent entre la peinture montrée et la vue, et la part du texte qui dépasse du cadre.
        func stray(_ s: SessionController, _ host: NSView) -> Int {
            guard let b = s.painter?.trialPieces.max(by: { $0.texture.width * $0.texture.height < $1.texture.width * $1.texture.height }) else { return -1 }
            let w = Int(size.width * k), h = Int(size.height * k), x0 = Int((b.frame.minX * k).rounded()), y0 = Int((b.frame.minY * k).rounded())
            let c = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)!
            c.translateBy(x: 0, y: CGFloat(h)); c.scaleBy(x: k, y: -k)
            host.layer?.render(in: c)
            let bw = b.texture.width, bh = b.texture.height
            var got = [UInt8](repeating: 0, count: bw * bh * 4), off = 0
            b.texture.getBytes(&got, bytesPerRow: bw * 4, from: MTLRegionMake2D(0, 0, bw, bh), mipmapLevel: 0)
            let want = c.data!.assumingMemoryBound(to: UInt8.self)
            for y in 88..<h { for x in 0..<w {
                let o = (y * w + x) * 4, inside = x >= x0 && y >= y0 && x < x0 + bw && y < y0 + bh, i = inside ? ((y - y0) * bw + x - x0) * 4 : 0
                for n in 0..<4 where abs(Int(want[o + n]) - (inside ? Int(got[i + n]) : 0)) > 12 { off += 1 }
            } }
            return off
        }
        /// macOS ne reçoit rien de la vue.
        func clear(_ s: SessionController) -> Bool { (s.trialVeil as? PaintVeil)?.isDetached == true }

        var (s, chrome, scene, w) = open(picture)
        expect(clear(s) && s.pageShown == 1 && s.painter?.showing == true, "avant même la première image du bloc, les étapes sont peintes et macOS ne reçoit rien de la vue (page \(s.pageShown))")
        // Le tout premier bloc lit ses textures : long sans optimisation.
        let limit = CACurrentMediaTime() + 60
        while frames == 0, CACurrentMediaTime() < limit { await wait(w, 0.1) }
        await wait(w, 1.2)
        expect(scene.carries && frames > 20, "le bloc porte les textes (\(frames) images)")
        save("1-connexion")
        let before = pixels()
        await wait(w, 0.25)
        expect(pixels() != before, "la lumière de l'étape avance")
        s.trialStep(.firstImages)
        await wait(w, 0.9)
        save("2-premieres-images")
        let steps = stray(s, chrome)
        expect(steps >= 0 && steps < 1500, "les étapes tracées sont entières et à jour, à la lumière près (\(steps) octets)")
        // Le fil principal, étapes en marche.
        var turns: [Double] = []
        s.painter?.measure = { turns.append($0) }
        await wait(w, 2)
        s.painter?.measure = nil
        turns.sort()
        print(String(format: "étapes en marche : %.0f relevés par seconde, médiane %.2f ms, 95 %% sous %.2f, au plus %.2f", Double(turns.count) / 2, turns[turns.count / 2], turns[turns.count * 95 / 100], turns.last ?? 0))
        var probe = LayerScan(), scans: [Double] = [], full: [Double] = []
        for i in 0..<60 { let t = SurfacePainter.busy(); _ = probe.changes(of: chrome.layer!, all: i % 2 == 0); if i % 2 == 0 { full.append(SurfacePainter.busy() - t) } else { scans.append(SurfacePainter.busy() - t) } }
        print(String(format: "un relevé : %.2f ms, %.2f avec l'empreinte de tous les textes", scans.sorted()[15] * 1000, full.sorted()[15] * 1000))
        // Une image du bloc, avec et sans textes, sur la puce graphique.
        let times = NSLock()
        nonisolated(unsafe) var ms: [Double] = []
        scene.block.onRender = { t in times.lock(); ms.append(t); times.unlock() }
        await wait(w, 0.8)
        let with = times.withLock { let m = ms.sorted(); ms = []; return m.isEmpty ? 0 : m[m.count / 2] }
        scene.block.setTop(nil)
        await wait(w, 0.8)
        let alone = times.withLock { let m = ms.sorted(); return m.isEmpty ? 0 : m[m.count / 2] }
        scene.block.onRender = nil
        print(String(format: "une image du bloc : %.2f ms de puce graphique avec les textes, %.2f sans", with, alone))
        scene.trace(false, scale: k); scene.trace(true, scale: k); s.updateCompositing()
        await wait(w, 0.3)

        // La plongée : le texte s'efface, puis l'image seule.
        s.trialReveal()
        var seen: [(Double, Int)] = []
        let began = CACurrentMediaTime()
        while CACurrentMediaTime() - began < 0.6 {
            await wait(w, 0.03)
            seen.append((CACurrentMediaTime() - began, s.painter?.showing == true ? 1 : 0))
            if seen.count == 3 { save("3-plongee-90ms") }
            if seen.count == 10 { save("4-plongee-300ms") }
        }
        let gone = seen.first { $0.1 == 0 }?.0 ?? 9
        expect(gone > 0.15 && gone < 0.35, String(format: "le texte a fini de s'effacer %.0f ms après la première image", gone * 1000))
        expect(clear(s), "pendant la plongée, macOS ne reçoit toujours rien de la vue")
        await wait(w, 2.5)
        expect(scene.isHidden && clear(s), "on est entré : le bloc est parti, et toujours rien de la vue")
        // L'image coupée, portée par la vidéo.
        s.trialCut()
        await wait(w, 1)
        expect(s.pageShown == StagePageKey.cut && s.painter?.showing == true && clear(s), "l'image coupée : tracée, elle aussi (page \(s.pageShown))")
        // L'échec, puis la fin.
        s.trialFail("la Station ne répond pas")
        await wait(w, 1.6)
        expect(s.pageShown == 2 && scene.carries && clear(s), "un échec : dans l'image du bloc (page \(s.pageShown))")
        save("5-echec")
        let failed = stray(s, chrome)
        expect(failed >= 0 && failed < 60, "et c'est la page entière (\(failed) octets)")
        let quiet = frames
        await wait(w, 1)
        expect(frames - quiet < 4, "l'échec lu, plus rien ne se redessine (\(frames - quiet) images en une seconde)")
        withExtendedLifetime((s, w)) {}

        (s, chrome, scene, w) = open(picture)
        s.trialReveal()
        await wait(w, 2.5)
        s.end()
        await wait(w, 0.95)
        expect(s.pageShown == 3 && scene.carries && clear(s), "la fin : « Session terminée » dans l'image du bloc (page \(s.pageShown))")
        save("6-fin")
        withExtendedLifetime((s, w)) {}
        // La fin d'un emprunt, plein cadre sur la dernière image floue, contre la même page dessinée par SwiftUI, filtres compris.
        (s, chrome, scene, w) = open(picture)
        let bye = LendFarewell(title: "Nadia a repris l'ordinateur.", text: "Vos jeux sont fermés.", actions: [HomeAction(id: "a", title: "Fermer", kind: .primary) {}])
        s.trialPage(.farewell(bye, picture))
        let turned = CACurrentMediaTime()
        var work = 0.0
        s.painter?.measure = { work += $0 }
        while s.painter?.trialPieces.contains(where: { $0.frame.width > size.width * 0.9 }) != true, CACurrentMediaTime() - turned < 5 { await wait(w, 0.02) }
        let delay = (CACurrentMediaTime() - turned) * 1000
        s.painter?.measure = nil
        // Le travail, pas la montre : un Mac chargé étire l'attente.
        expect(work < 250, String(format: "une page plein cadre : %.0f ms de travail, parue en %.0f ms", work, delay))
        await wait(w, 0.6)
        save("8-emprunt")
        let drawn = pixels()
        func plain(_ name: String, _ v: some View) -> [UInt8] {
            let r = ImageRenderer(content: v.environment(\.kn, KNPalette(dark: true, tint: s.host.crystal)).environment(\.colorScheme, .dark).frame(width: size.width, height: size.height))
            r.scale = k
            let pw = Int(size.width * k), ph = Int(size.height * k)
            var b = [UInt8](repeating: 0, count: pw * ph * 4)
            guard let i = r.cgImage else { return b }
            b.withUnsafeMutableBytes { p in CGContext(data: p.baseAddress, width: pw, height: ph, bitsPerComponent: 8, bytesPerRow: pw * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)?.draw(i, in: CGRect(x: 0, y: 0, width: pw, height: ph)) }
            if let dir { try? NSBitmapImageRep(cgImage: i).representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: dir).appendingPathComponent("swiftui-\(name).png")) }
            return b
        }
        func gap(_ a: [UInt8], _ b: [UInt8]) -> (mean: Double, far: Int) {
            guard a.count == b.count, !a.isEmpty else { return (255, a.count) }
            var sum = 0, far = 0
            for i in stride(from: 0, to: a.count, by: 7) where i % 4 != 3 { let e = abs(Int(a[i]) - Int(b[i])); sum += e; if e > 24 { far += 1 } }
            return (Double(sum) / Double(a.count / 7 * 3 / 4), far)
        }
        let told = gap(drawn, plain("emprunt", StageContent(page: .farewell(bye, picture), kind: .alone, tint: .spectre, overPicture: true)))
        expect(told.mean < 1.5 && told.far < 4000, String(format: "la fin d'un emprunt : comme SwiftUI la dessine (écart moyen %.2f niveaux, %d loin)", told.mean, told.far))
        withExtendedLifetime((s, w)) {}
        // Les boutons, cliqués là où ils sont tracés, la vue détachée.
        func click(_ w: NSWindow, _ host: NSView, _ p: CGPoint) async {
            let at = host.convert(host.isFlipped ? p : CGPoint(x: p.x, y: size.height - p.y), to: nil)
            for kind in [NSEvent.EventType.mouseMoved, .leftMouseDown, .leftMouseUp] {
                if let e = NSEvent.mouseEvent(with: kind, location: at, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: w.windowNumber, context: nil, eventNumber: 1, clickCount: 1, pressure: kind == .leftMouseDown ? 1 : 0) { w.sendEvent(e) }
                await wait(w, 0.15)
            }
        }
        /// Le bouton au trait de la page (« Annuler », « Revenir à l'accueil »), d'après sa couche.
        func outlined(_ host: NSView) -> CGRect? {
            var found: CGRect?
            func visit(_ l: CALayer, _ at: CGPoint) {
                let f = l.frame.offsetBy(dx: at.x, dy: at.y)
                if l.borderWidth > 0, f.width > 60, f.height > 30 { found = f }
                (l.sublayers ?? []).forEach { visit($0, CGPoint(x: f.minX - l.bounds.minX, y: f.minY - l.bounds.minY)) }
            }
            (host.layer?.sublayers ?? []).forEach { visit($0, .zero) }
            return found
        }
        (s, chrome, scene, w) = open(picture)
        await wait(w, 0.8)
        if let b = outlined(chrome) {
            let traced = clear(s) && s.painter?.trialPieces.contains { $0.frame.contains(CGPoint(x: b.midX, y: b.midY)) } == true
            await click(w, chrome, CGPoint(x: b.midX, y: b.midY))
            await wait(w, 0.3)
            expect(traced && !s.isLive, "« Annuler », pendant la connexion, arrête tout (\(s.phase))")
        } else { expect(false, "« Annuler » introuvable") }
        withExtendedLifetime((s, w)) {}
        (s, chrome, scene, w) = open(picture)
        var again = 0
        s.trialRetry = { again += 1 }
        await wait(w, 0.4)
        s.trialFail("la Station ne répond pas")
        await wait(w, 1.4)
        if let b = outlined(chrome) {
            await click(w, chrome, CGPoint(x: b.minX - 60, y: b.midY))
            await wait(w, 0.3)
            expect(clear(s) && again == 1, "« Réessayer », sur un échec : un départ et un seul (\(again))")
            await click(w, chrome, CGPoint(x: b.midX, y: b.midY))
            await wait(w, 0.3)
            expect(s.phase == .ended, "« Revenir à l'accueil » ferme la session (\(s.phase))")
        } else { expect(false, "les boutons de l'échec introuvables") }
        withExtendedLifetime((s, w)) {}

        // L'écran n'affiche plus rien pendant la connexion : le bloc s'arrête et le dit, comme la vidéo.
        (s, chrome, scene, w) = open(picture)
        // Ses images à lui : un bloc d'avant peut encore se dessiner.
        nonisolated(unsafe) var own = 0
        let shot = scene.top.shot
        scene.top.shot = { own += 1; return shot?($0, $1) }
        await wait(w, 0.6)
        var alerts = 0
        let answer = scene.onStuck
        scene.onStuck = { alerts += 1 }
        scene.watch.trialBlind = true
        let blind = CACurrentMediaTime()
        while alerts == 0, CACurrentMediaTime() - blind < 8 { await wait(w, 0.05) }
        let after = CACurrentMediaTime() - blind, stopped = own
        await wait(w, 0.6)
        expect(alerts == 1 && own - stopped < 3, String(format: "rien d'affiché : dit après %.1f s, et plus d'image envoyée (%d)", after, own - stopped))
        scene.watch.trialBlind = false
        // Ici la fenêtre n'est pas en plein écran : l'app répond de reprendre.
        answer?()
        await wait(w, 0.6)
        expect(own - stopped > 10 && s.isLive, "pas en plein écran : le bloc reprend, la connexion continue (\(own - stopped) images)")
        withExtendedLifetime((s, w)) {}

        // Sortie du plein écran par cette garde : la page le dit, avec de quoi y revenir, et « Annuler » n'a pas bougé.
        let cancel = outlined(chrome)
        s.trialLeft()
        await wait(w, 0.8)
        let both = stray(s, chrome)
        expect(both >= 0 && both < 1500 && clear(s) && outlined(chrome).map { $0.minX > (cancel?.maxX ?? 9999) && $0.minY == cancel?.minY } == true, "la page dit la sortie, « Plein écran » à côté d'« Annuler » (\(both) octets)")
        save("9-sortie")

        // L'écran change pendant la connexion, sans réglage caché : sa cadence décide, tout de suite ; et macOS, qui a
        // pu annoncer un instant une cadence fixe, est relu une fois l'écran posé, sans rien redire.
        let defaults = UserDefaults.standard, registered = defaults.volatileDomain(forName: UserDefaults.registrationDomain)
        defaults.setVolatileDomain(registered.filter { $0.key != "surfacesPeintes" }, forName: UserDefaults.registrationDomain)
        (s, chrome, scene, w) = open(picture)
        s.trialScreen(variable: true, tell: true)
        await wait(w, 0.1)
        let atOnce = s.tracing
        await wait(w, 1.2)
        s.trialScreen(variable: false, tell: true)
        await wait(w, 0.1)
        let fixed = !s.tracing && !clear(s)
        s.trialScreen(variable: true, tell: false)
        await wait(w, 0.3)
        let still = !s.tracing
        await wait(w, 1.2)
        expect(SurfacePainter.asked == nil && atOnce && fixed, "écran changé pendant la connexion : le tracé suit aussitôt, dans les deux sens (\(atOnce), \(fixed))")
        expect(still && s.tracing && clear(s), "cadence fixe annoncée un instant : relue 0,8 s après, le tracé revient (\(still), \(s.tracing))")
        defaults.setVolatileDomain(registered, forName: UserDefaults.registrationDomain)
        withExtendedLifetime((s, w)) {}

        // Une reprise : le nouveau flux est branché, sans image encore. Ce qui est tracé doit continuer de bouger.
        if let old = VideoRenderer(), let new = VideoRenderer() {
            let surface = MetalSurface(frame: CGRect(x: 0, y: 0, width: 640, height: 360)), canvas = OverlayCanvas()
            func piece() -> OverlayPiece { OverlayPiece(sheet: canvas.sheet(64, 64)!, frame: CGRect(x: 10, y: 10, width: 32, height: 32)) }
            func frame() -> DecodedFrame { DecodedFrame(buffer: video(), pts: 0, received: mach_absolute_time(), decoded: mach_absolute_time()) }
            func settle(_ t: Double = 0.4) async { try? await Task.sleep(for: .seconds(t)) }
            surface.show(old)
            old.submit(frame())
            await settle()
            surface.overlays = [piece()]
            await settle()
            let first = old.drawnAt
            surface.show(new)
            await settle()
            surface.overlays = [piece()]
            await settle()
            expect(max(old.drawnAt, new.drawnAt) > first + 0.3, "flux repris, sans image encore : la capsule se redessine")
            new.submit(frame())
            await settle()
            let there = new.drawnAt, late = old.drawnAt
            surface.overlays = [piece()]
            await settle()
            expect(there > first && new.drawnAt > there && old.drawnAt == late, "sa première image arrivée, le nouveau rendu mène seul")
            surface.show(nil)
        }
        // Aucune image gardée : le bloc seul.
        (s, chrome, scene, w) = open(nil)
        await wait(w, 1)
        expect(s.pageShown == 1 && clear(s), "sans dernière image : les étapes aussi")
        save("7-sans-image")
        withExtendedLifetime((s, chrome, w)) {}
    }

    /// La souris et le clavier partent du fil principal : combien attendent-ils, statistiques ouvertes ?
    static func delay(_ app: AppModel) async {
        func measure(_ name: String, painted: Bool, panel: Bool) async {
            let s = SessionController(host: app.store.ordered.first!, store: app.store, opening: .first(home: nil)) { _ in }
            s.demoHeadless()
            let box = NSView(frame: CGRect(origin: .zero, size: size)), window = NSWindow(contentRect: box.frame, styleMask: [.borderless], backing: .buffered, defer: false)
            window.contentView = box
            _ = s.trialMount(in: box, button: false) { _, _ in }
            if !painted { s.trialUnpaint() }
            if panel { s.openPanel(.state) }
            try? await Task.sleep(for: .seconds(1.5))
            let lock = NSLock()
            nonisolated(unsafe) var waits: [Double] = [], live = true
            // Mille fois par seconde, comme une souris de jeu.
            Thread.detachNewThread {
                while live {
                    let t = CACurrentMediaTime()
                    DispatchQueue.main.async { let w = (CACurrentMediaTime() - t) * 1000; lock.lock(); waits.append(w); lock.unlock() }
                    usleep(1000)
                }
            }
            var turns = 0, spent = 0.0
            s.painter?.measure = { turns += 1; spent += $0 }
            for i in 0..<6 { s.trialMeasures(9 + Double(i) * 1.7); try? await Task.sleep(for: .seconds(1)) }
            live = false
            try? await Task.sleep(for: .milliseconds(100))
            lock.lock(); let o = waits.sorted(); lock.unlock()
            print(String(format: "attente de la souris, %@ : médiane %.2f ms, 99 %% sous %.1f, au plus %.1f ; peintre : %d tours et %.1f ms par seconde", name, o[o.count / 2], o[o.count * 99 / 100], o.last ?? 0, turns / 6, spent / 6))
            if painted, panel { expect(turns < 6 * 60, "une seconde de mesures ne fait pas tourner le peintre sans arrêt") }
            withExtendedLifetime(window) {}
        }
        await measure("rien d'ouvert", painted: true, panel: false)
        await measure("statistiques, ancien affichage", painted: false, panel: true)
        await measure("statistiques, dans l'image", painted: true, panel: true)
    }

    static func run() async {
        let app = AppModel.shared, env = ProcessInfo.processInfo.environment
        let c = context(CGRect(x: 0, y: 0, width: 1600, height: 900))
        for i in 0..<9 { c.setFillColor(CGColor(srgbRed: 0.1 + 0.08 * Double(i), green: 0.3, blue: 0.6 - 0.05 * Double(i), alpha: 1)); c.fill(CGRect(x: i * 240, y: 0, width: 240, height: 1200)) }
        // `KYBERNOW_STAGE_IMAGE` : une dernière image, pour les captures ; `KYBERNOW_STAGE=1` : ce seul essai.
        let given = env["KYBERNOW_STAGE_IMAGE"].flatMap { CGImageSourceCreateWithURL(URL(fileURLWithPath: $0) as CFURL, nil) }.flatMap { CGImageSourceCreateImageAtIndex($0, 0, nil) }
        await Paint.stage(app, picture: given ?? c.makeImage()!)
        if env["KYBERNOW_STAGE"] != nil { print(failures == 0 ? "Étapes : tout est juste." : "\(failures) ÉCHEC(S)"); exit(failures == 0 ? 0 : 1) }
        await Paint.whole(app)
        await Paint.delay(app)
        let s = SessionController(host: app.store.ordered.first!, store: app.store, opening: .first(home: nil)) { _ in }
        s.demoHeadless()
        s.demoEverything(recording: false)
        s.figuresPinned = false
        let host = ChromeHostingView(rootView: SessionChrome(session: s))
        host.session = s
        host.frame = CGRect(origin: .zero, size: size)
        // L'enveloppe est transparente ; la vue, dessous, reste entière pour qui la peint.
        let veil = NSView(frame: host.frame)
        veil.wantsLayer = true
        veil.alphaValue = 0
        veil.addSubview(host)
        let window = NSWindow(contentRect: host.frame, styleMask: [.borderless], backing: .buffered, defer: false)
        window.contentView = veil
        host.layoutSubtreeIfNeeded()
        s.openPanel(.state)
        for _ in 0..<12 { host.layoutSubtreeIfNeeded(); try? await Task.sleep(for: .milliseconds(100)) }
        let bar = s.barRect, panel = s.panelRect
        print("barre \(bar), panneau \(panel), vue retournée \(host.isFlipped)")
        let r = bar.union(panel).insetBy(dx: -2, dy: -2).integral
        func inView(_ r: CGRect) -> CGRect { host.isFlipped ? r : CGRect(x: r.minX, y: size.height - r.maxY, width: r.width, height: r.height) }
        for (name, area) in [("tout", r), ("barre", bar), ("panneau", panel)] {
            time("cache-\(name)") {
                let c = context(area)
                guard let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: c.width, pixelsHigh: c.height, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0) else { return nil }
                rep.size = area.size
                host.cacheDisplay(in: inView(area), to: rep)
                return rep.cgImage
            }
            time("couche-\(name)") {
                let c = context(area)
                c.translateBy(x: 0, y: CGFloat(c.height)); c.scaleBy(x: scale, y: -scale)
                c.translateBy(x: -area.minX, y: -area.minY)
                host.layer?.render(in: c)
                return c.makeImage()
            }
        }
        // Le même contenu, une seconde fois, hors de toute fenêtre.
        time("image-panneau") {
            let r = ImageRenderer(content: FiguresPanel(facts: s.figureFacts, maxHeight: 722, close: {}) { _ in }.environment(\.sessionFlat, true).environment(\.kn, KNPalette(dark: true, tint: s.host.crystal)).environment(\.colorScheme, .dark))
            r.scale = scale
            return r.cgImage
        }
        // CARenderer : la puce graphique dessine l'arbre de couches lui-même.
        let device = MTLCreateSystemDefaultDevice()!, queue = device.makeCommandQueue()!
        let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: Int(size.width * scale), height: Int(size.height * scale), mipmapped: false)
        d.usage = [.renderTarget, .shaderRead]; d.storageMode = .shared
        let target = device.makeTexture(descriptor: d)!
        func whole(_ layer: CALayer, _ name: String) {
            let ca = CARenderer(mtlTexture: target, options: [kCARendererMetalCommandQueue: queue])
            ca.layer = layer
            ca.bounds = CGRect(origin: .zero, size: size)
            time(name) {
                ca.beginFrame(atTime: CACurrentMediaTime(), timeStamp: nil)
                ca.addUpdate(ca.bounds)
                ca.render()
                ca.endFrame()
                let c = queue.makeCommandBuffer()!; c.commit(); c.waitUntilCompleted()
                let row = target.width * 4
                var bytes = [UInt8](repeating: 0, count: row * target.height)
                target.getBytes(&bytes, bytesPerRow: row, from: MTLRegionMake2D(0, 0, target.width, target.height), mipmapLevel: 0)
                return bytes.withUnsafeMutableBytes { CGContext(data: $0.baseAddress, width: target.width, height: target.height, bitsPerComponent: 8, bytesPerRow: row, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)?.makeImage() }
            }
            ca.layer = nil
        }
        if let l = host.layer { whole(l, "carenderer-dans-la-fenetre") }
        await use(s, host, window)
        await film(s, host)
        window.contentView = nil
        host.removeFromSuperview()
        host.layoutSubtreeIfNeeded()
        if let l = host.layer { whole(l, "carenderer-hors-fenetre") }
        withExtendedLifetime(window) {}
        s.figuresPinned = false
        exit(failures == 0 ? 0 : 1)
    }
}

setbuf(stdout, nil)
MainActor.assumeIsolated {
    NSApplication.shared.setActivationPolicy(.prohibited)
    Theme.registerFonts()
    // Hors des écrans, aucune cadence ne décide : tracé demandé.
    UserDefaults.standard.register(defaults: ["surfacesPeintes": true])
    Task { @MainActor in await Paint.run() }
    NSApplication.shared.run()
}
