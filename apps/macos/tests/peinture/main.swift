// Peindre la barre et les statistiques dans une texture, sans rien afficher :
// quelles façons rendent la vue entière, et en combien de temps ?
// La fenêtre est créée, jamais affichée.
import AppKit
import KyberKit
import Metal
import QuartzCore
import SwiftUI

@MainActor enum Paint {
    static let size = CGSize(width: 3008, height: 1692)
    static let scale = 3840.0 / 3008
    static let dir = ProcessInfo.processInfo.environment["KYBERNOW_BAR_SNAPSHOTS"]

    static func time(_ name: String, _ n: Int = 12, _ body: () -> CGImage?) {
        var times: [Double] = [], last: CGImage?
        for _ in 0..<n { let t = CACurrentMediaTime(); last = body(); times.append((CACurrentMediaTime() - t) * 1000) }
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

    static func run() async {
        let app = AppModel.shared
        let s = SessionController(host: app.store.ordered.first!, store: app.store, opening: .first(home: nil)) { _ in }
        s.demoHeadless()
        s.demoEverything(recording: false)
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
        window.contentView = nil
        host.removeFromSuperview()
        host.layoutSubtreeIfNeeded()
        if let l = host.layer { whole(l, "carenderer-hors-fenetre") }
        withExtendedLifetime(window) {}
        exit(0)
    }
}

setbuf(stdout, nil)
MainActor.assumeIsolated {
    NSApplication.shared.setActivationPolicy(.prohibited)
    Theme.registerFonts()
    Task { @MainActor in await Paint.run() }
    NSApplication.shared.run()
}
