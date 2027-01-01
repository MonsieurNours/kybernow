// Agrandissement net de l'image (docs/agrandissement.md), hors écran, par le
// vrai rendu de l'app.
//   sans argument : ce qui doit rester vrai ;
//   nettete [page|code|bureau|jeu|jeu2] : la table de mesures ;
//   cout : ce que chaque image coûte, au rythme d'une session ;
//   fenetre : une vraie fenêtre, une demi-minute : le retard jusqu'à l'écran,
//     et une image immobile qui redevient nette quand la fenêtre s'arrête.
import AppKit
import Metal
import VideoToolbox
import QuartzCore
import os

enum KyberLog { static let video = Logger(subsystem: "test", category: "video") }

setvbuf(stdout, nil, _IOLBF, 0)
let renderer = VideoRenderer()!, device = renderer.commandQueue.device
var failures = 0

func check(_ ok: Bool, _ what: String) {
    print(ok ? "  ok   \(what)" : "  RATÉ \(what)")
    if !ok { failures += 1 }
}

func target(_ width: Int, _ height: Int, _ format: MTLPixelFormat = .bgra8Unorm) -> MTLTexture {
    let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: format, width: width, height: height, mipmapped: false)
    d.usage = [.renderTarget, .shaderRead]
    d.storageMode = .shared
    return device.makeTexture(descriptor: d)!
}

func rule(_ sharpness: Float?) -> UpscaleRule {
    let r = UpscaleRule()
    r.set(sharpness.map { UpscaleSettings(sharpness: $0) })
    return r
}

/// Dessine l'image comme en session ; rend le temps de l'appel à la fin du GPU (ms).
@discardableResult
func draw(_ image: CVPixelBuffer, into t: MTLTexture, _ rule: UpscaleRule?) -> Double {
    renderer.setUpscale(rule)
    let start = CACurrentMediaTime(), commands = renderer.commandQueue.makeCommandBuffer()!
    precondition(renderer.draw(image, layout: VideoRenderer.layout(CVPixelBufferGetPixelFormatType(image))!, into: t, commands: commands, upscaling: true))
    commands.commit()
    commands.waitUntilCompleted()
    precondition(commands.status == .completed, "\(String(describing: commands.error))")
    return (commands.gpuEndTime - start) * 1000
}

func seen(_ image: CVPixelBuffer, _ width: Int, _ height: Int, _ rule: UpscaleRule?) -> Page {
    let t = target(width, height)
    draw(image, into: t, rule)
    var p = Page(width: width, height: height, pixels: [UInt8](repeating: 0, count: width * height * 4))
    p.pixels.withUnsafeMutableBytes { t.getBytes($0.baseAddress!, bytesPerRow: width * 4, from: MTLRegionMake2D(0, 0, width, height), mipmapLevel: 0) }
    return p
}

/// Reçue, écran, pixels par point de l'ordinateur.
typealias Case = (from: (Int, Int), to: (Int, Int), density: Double)

let cases: [Case] = [
    ((1920, 1080), (3840, 2160), 1), ((2560, 1440), (3840, 2160), 1), ((1920, 1080), (2560, 1440), 1),
    ((3840, 2160), (5120, 2880), 2), ((2560, 1440), (5120, 2880), 1), ((1920, 1080), (6016, 3384), 1),
]

func sharpness(_ only: String?) {
    print("scène\ttaille\timage\tnetteté\tPSNR\tSSIM\tcontours\tliseré")
    for c in cases {
        for scene in Scene.allCases where only == nil || only == scene.rawValue {
            // Les images de jeu n'ont que 1080 lignes : le même rapport, plus petit.
            var (sw, sh, tw, th) = (c.from.0, c.from.1, c.to.0, c.to.1)
            if !scene.isText {
                let r = Double(tw) / Double(sw)
                (tw, th, sw, sh) = (1920, 1080, Int(960 / r) * 2, Int(540 / r) * 2)
            }
            let want = scene.draw(width: tw, height: th, density: c.density * Double(tw) / Double(sw))
            let raw = buffer(scene.draw(width: sw, height: sh, density: c.density))
            for (name, image) in [("nette", raw), ("HEVC", compressed(raw, mbps: 24 * Double(sw * sh) / Double(1920 * 1080)))] {
                for s in [nil, 0, 0.2, 0.4, 0.6, 1] as [Float?] {
                    let q = quality(seen(image, tw, th, rule(s)).luma, want)
                    print(String(format: "%@\t%d→%d\t%@\t%@\t%.2f\t%.4f\t%.3f\t%.2f", scene.rawValue, sh, th, name, s.map { "\(Int($0 * 100)) %" } ?? "étirée", q.psnr, q.ssim, q.edges, q.halo))
                }
            }
        }
    }
}

func cost() {
    for c in cases {
        for (format, chain) in [(MTLPixelFormat.bgra8Unorm, "SDR"), (.rgba16Float, "HDR")] {
            for hz in [60.0, 120.0] {
                let image = buffer(Scene.page.draw(width: c.from.0, height: c.from.1, density: c.density)), t = target(c.to.0, c.to.1, format)
                var line = "\(c.from.0)×\(c.from.1) → \(c.to.0)×\(c.to.1), \(chain), \(Int(hz)) i/s :"
                for (name, r) in [("étirée", nil), ("agrandie", rule(0.4))] {
                    var times: [Double] = [], next = CACurrentMediaTime()
                    // Une rafale courte, puis du repos : rien ne tourne en continu.
                    for _ in 0..<Int(hz * 1.5) {
                        next += 1 / hz
                        let wait = next - CACurrentMediaTime()
                        if wait > 0 { usleep(UInt32(wait * 1e6)) }
                        times.append(draw(image, into: t, r))
                    }
                    let o = times.dropFirst(20).sorted()
                    sleep(2)
                    line += String(format: "  %@ %.2f ms (p95 %.2f)", name, o[o.count / 2], o[o.count * 95 / 100])
                }
                print(line)
            }
        }
    }
}

/// Une image PQ BT.2020 : des bandes de luminances connues, un trait fin dans chacune.
func bands(_ width: Int, _ height: Int, _ levels: [Double]) -> CVPixelBuffer {
    var out: CVPixelBuffer?
    CVPixelBufferCreate(nil, width, height, kCVPixelFormatType_420YpCbCr10BiPlanarVideoRange,
                        [kCVPixelBufferIOSurfacePropertiesKey: [:], kCVPixelBufferMetalCompatibilityKey: true] as CFDictionary, &out)
    let b = out!
    CVPixelBufferLockBaseAddress(b, [])
    let y = CVPixelBufferGetBaseAddressOfPlane(b, 0)!.assumingMemoryBound(to: UInt16.self), yRow = CVPixelBufferGetBytesPerRowOfPlane(b, 0) / 2
    let c = CVPixelBufferGetBaseAddressOfPlane(b, 1)!.assumingMemoryBound(to: UInt16.self), cRow = CVPixelBufferGetBytesPerRowOfPlane(b, 1) / 2
    for j in 0..<height { for i in 0..<width { y[j * yRow + i] = UInt16(64 + 876 * levels[i * levels.count / width]) << 6 } }
    for j in 0..<height / 2 { for i in 0..<width { c[j * cRow + i] = 512 << 6 } }
    CVPixelBufferUnlockBaseAddress(b, [])
    for (k, v) in [(kCVImageBufferYCbCrMatrixKey, kCVImageBufferYCbCrMatrix_ITU_R_2020), (kCVImageBufferColorPrimariesKey, kCVImageBufferColorPrimaries_ITU_R_2020),
                   (kCVImageBufferTransferFunctionKey, kCVImageBufferTransferFunction_SMPTE_ST_2084_PQ)] { CVBufferSetAttachment(b, k, v, .shouldPropagate) }
    return b
}

func checks() {
    // Plein écran sur un écran à cadence variable : la synchronisation reste allumée, même éteinte au réglage.
    let layer = CAMetalLayer()
    renderer.attach(to: layer)
    func synced(_ asked: Bool, _ followed: Bool) -> Bool {
        (renderer.vsync, renderer.followed) = (asked, followed)
        renderer.waitUntilIdle()
        return layer.displaySyncEnabled
    }
    check(synced(true, false) && !synced(false, false) && synced(false, true) && synced(true, true) && !synced(false, false), "synchronisation : le réglage, sauf sur un écran qui suit nos images")
    renderer.vsync = true
    renderer.attach(to: nil)
    func again(_ ms: Double, _ fps: Double, gesture: Bool = false) -> Bool { VideoRenderer.redraws(silence: ms / 1000, rate: 120, video: fps == 0 ? 0 : 1 / fps, gesture: gesture) }
    check(!again(16, 60) && again(26, 60) && !again(33, 30) && again(51, 30), "le pointeur seul part avec la vidéo, sauf si elle se tait")
    check(again(8, 0) && again(8, 30, gesture: true) && again(80, 10), "image immobile, geste ou vidéo très lente : redessiné sans attendre")
    print("Netteté, 1080p sur un écran 4K")
    for scene in [Scene.page, .code, .bureau] {
        let want = scene.draw(width: 3840, height: 2160, density: 2), image = buffer(scene.draw(width: 1920, height: 1080, density: 1))
        let plain = quality(seen(image, 3840, 2160, nil).luma, want), sharp = quality(seen(image, 3840, 2160, rule(0.4)).luma, want)
        check(sharp.ssim > plain.ssim + 0.03 && sharp.psnr > plain.psnr + 0.8 && sharp.edges > plain.edges + 0.15,
              String(format: "%@ : lettres %.1f → %.1f dB, ressemblance %.3f → %.3f", scene.rawValue, plain.psnr, sharp.psnr, plain.ssim, sharp.ssim))
    }

    print("Changer de profil en session : les lettres ne bougent pas")
    for (w, h) in [(3840, 2160), (2560, 1440)] {
        let image = buffer(Scene.page.draw(width: 1920, height: 1080, density: 1))
        let (a, b) = (seen(image, w, h, nil).luma, seen(image, w, h, rule(0.4)).luma)
        // Le décalage qui fait le mieux passer l'une sur l'autre, en pixels de l'écran.
        var (xx, yy, xd, yd) = (0.0, 0.0, 0.0, 0.0)
        for y in 1..<h - 1 { for x in 1..<w - 1 {
            let i = y * w + x, gx = Double(a[i + 1] - a[i - 1]) / 2, gy = Double(a[i + w] - a[i - w]) / 2, d = Double(b[i] - a[i])
            xx += gx * gx; yy += gy * gy; xd += gx * d; yd += gy * d
        } }
        check(abs(xd / xx) < 0.1 && abs(yd / yy) < 0.1, String(format: "%d × %d : décalage de %.3f et %.3f pixel", w, h, xd / xx, yd / yy))
    }

    print("Rien à agrandir : l'image d'avant, au bit près")
    let page = Scene.page.draw(width: 1920, height: 1080, density: 1), image = buffer(page)
    for (what, w, h) in [("à la taille de l'écran", 1920, 1080), ("un pixel de plus", 1921, 1081), ("dans une petite fenêtre", 1280, 720), ("un dixième de plus", 2112, 1188)] {
        check(seen(image, w, h, rule(0.4)).pixels == seen(image, w, h, nil).pixels, what)
    }
    check(seen(image, 3840, 2160, rule(nil)).pixels == seen(image, 3840, 2160, nil).pixels, "coupé par la personne")
    let black = seen(image, 3840, 2400, rule(0.4))
    check((0..<3840 * 120 * 4).allSatisfy { $0 % 4 == 3 || black.pixels[$0] == 0 }, "bandes noires gardées")

    print("Une coupure se retient d'une session à l'autre")
    let suite = "fr.leslignesclaires.kybernow.essai-agrandir"
    UpscaleRule.memory = UserDefaults(suiteName: suite)!
    defer { UserDefaults.standard.removePersistentDomain(forName: suite) }
    UpscaleRule.memory.removePersistentDomain(forName: suite)
    func settings(_ profile: String, choice: Bool?) -> UpscaleSettings? {
        UpscaleRule.on(choice: choice, profile: profile, base: nil) ? UpscaleSettings(sharpness: 0.4, profile: profile, chosen: choice == true) : nil
    }
    func session(_ profile: String, choice: Bool? = nil) -> UpscaleRule {
        let r = UpscaleRule(console: profile == "console")
        r.set(settings(profile, choice: choice))
        return r
    }
    func drawn(_ r: UpscaleRule) -> Bool { if case .sharp = r.picture(screen: 0, source: (1920, 1080), shown: (3840, 2160)) { true } else { false } }
    func slow(_ r: UpscaleRule) { for _ in 0..<270 { r.drawn(ms: 14); usleep(16_000) } }
    UpscaleRule.onBattery = { false }
    defer { UpscaleRule.onBattery = { false } }

    let chosen = session("max", choice: true)
    var told = 0
    chosen.onCut = { told += 1 }
    slow(chosen)
    check(!drawn(chosen) && told == 1 && !UpscaleRule.isCut("max"), "allumé à la main : coupé dans la session, dit, pas retenu")
    check(drawn(session("max", choice: true)) && drawn(session("max")), "la session suivante a sa chance")
    UpscaleRule.onBattery = { true }
    check(!UpscaleRule.on(choice: nil, profile: "bureau", base: nil) && UpscaleRule.on(choice: true, profile: "bureau", base: nil), "sur batterie : éteint, sauf choix")
    check(UpscaleRule.held(choice: nil, profile: "bureau", base: nil).map { !$0.cut && !$0.help.isEmpty } == true && UpscaleRule.held(choice: nil, profile: "jeu", base: nil) == nil, "sur batterie : les réglages disent pourquoi")
    check(!drawn(session("console")) && drawn(session("console", choice: true)) && UpscaleRule.held(choice: nil, profile: "console", base: nil)?.cut == false, "une console suit la même règle")
    UpscaleRule.onBattery = { false }
    let tired = session("console")
    check(drawn(tired), "console branchée : allumé d'office")
    UpscaleRule.onBattery = { true }
    slow(tired)
    check(!drawn(tired) && !UpscaleRule.isCut("console"), "coupé sur batterie : pas retenu")
    UpscaleRule.onBattery = { false }
    for profile in ["max", "console"] {
        slow(session(profile))
        check(UpscaleRule.isCut(profile) && !drawn(session(profile)) && UpscaleRule.held(choice: nil, profile: profile, base: nil)?.help == UpscaleRule.cutHelp, "\(profile), rien de choisi : retenu, et les réglages le disent")
        check(drawn(session(profile, choice: true)), "\(profile) : un choix gagne toujours")
    }
    check(drawn(session("bureau")), "un autre profil garde sa chance")
    UpscaleRule.forget("max")
    check(drawn(session("max")) && UpscaleRule.isCut("console"), "allumé hors session : oublié, pour ce profil seul")
    let again = session("console")
    again.set(settings("console", choice: true))
    again.retry()
    check(drawn(again) && !UpscaleRule.isCut("console"), "allumé pendant la partie : oublié")

    print("Image gardée d'un tracé à l'autre")
    let up = Upscaler(device: device)!, other = buffer(page)
    let sdr = VideoRenderer.color(image, fullRange: false, deep: false)
    var brighter = sdr
    brighter.headroom = 2
    func ready(_ width: Int = 3840, _ height: Int = 2160) -> Bool { up.prepare(format: .bgra8Unorm, input: 1920, 1080, output: width, height, hdr: false) != nil }
    check(ready() && !up.holds(image, color: sdr) && up.enlarged == nil, "rien au départ")
    up.keep(image, color: sdr)
    check(ready() && up.holds(image, color: sdr) && up.enlarged?.width == 3840, "la même image, au tracé suivant")
    check(up.enlarged?.usage.contains(.shaderRead) == true, "lisible par le flou d'une surface")
    check(!up.holds(other, color: sdr) && !up.holds(image, color: brighter), "une autre image, ou d'autres couleurs : à refaire")
    check(ready(2560, 1440) && !up.holds(image, color: sdr) && up.enlarged == nil, "une autre taille : à refaire")
    up.keep(image, color: sdr)
    up.forget()
    check(!up.holds(image, color: sdr), "commande jamais partie : à refaire")

    print("Une barre s'anime sur une image immobile")
    // Le vrai rendu : la barre avance, la vidéo ne change pas.
    let canvas = OverlayCanvas(), calm = rule(0.4)
    let sheet = canvas.sheet(1400, 80)!
    sheet.context.setFillColor(CGColor(srgbRed: 0.04, green: 0.06, blue: 0.08, alpha: 0.89))
    sheet.context.fill(CGRect(x: 0, y: 0, width: 1400, height: 80))
    let still = buffer(page), t = target(3840, 2160)
    func frame(_ image: CVPixelBuffer, _ share: Double?) -> (pixels: [UInt8], gpu: Double) {
        renderer.trialOverlays(share.map { s in [OverlayPiece(sheet: sheet, frame: CGRect(x: 1220, y: 0, width: 1400, height: 80),
                                                              gesture: .init(start: CACurrentMediaTime(), duration: 1e6, fromEnd: false, opening: true) { _ in (1480 * s, 1) })] } ?? [])
        renderer.setUpscale(calm)
        let c = renderer.commandQueue.makeCommandBuffer()!
        _ = renderer.draw(image, layout: VideoRenderer.layout(CVPixelBufferGetPixelFormatType(image))!, into: t, commands: c, upscaling: true)
        c.commit()
        c.waitUntilCompleted()
        var p = [UInt8](repeating: 0, count: 3840 * 2160 * 4)
        t.getBytes(&p, bytesPerRow: 3840 * 4, from: MTLRegionMake2D(0, 0, 3840, 2160), mipmapLevel: 0)
        return (p, (c.gpuEndTime - c.gpuStartTime) * 1000)
    }
    let bare = frame(still, nil).pixels
    var fresh: [Double] = [], kept: [Double] = [], same = true, moved = true, before4: [UInt8] = []
    for i in 1...12 {
        let f = frame(still, Double(i) / 12)
        kept.append(f.gpu)
        // Sous la barre (80 lignes), l'image est celle d'avant au bit près.
        same = same && f.pixels[(3840 * 80 * 4)...] == bare[(3840 * 80 * 4)...]
        moved = moved && f.pixels[..<(3840 * 80 * 4)] != before4[...]
        before4 = Array(f.pixels[..<(3840 * 80 * 4)])
        fresh.append(frame(buffer(page), Double(i) / 12).gpu)
        _ = frame(still, nil)
    }
    fresh.sort(); kept.sort()
    check(same && renderer.upscaledLast, "l'image agrandie ne bouge pas d'un bit autour de la barre")
    check(moved, "la barre avance à chaque tracé")
    check(kept[6] < fresh[6] * 0.7, String(format: "image immobile %.2f ms de GPU, image neuve %.2f ms", kept[6], fresh[6]))
    check(frame(still, nil).pixels == bare, "la barre partie, l'image d'avant")

    print("L'appareil ne suit pas")
    let slow = rule(0.4)
    var said = 0
    slow.onCut = { said += 1 }
    draw(image, into: target(3840, 2160), slow)
    for _ in 0..<270 { slow.drawn(ms: 14); usleep(16_000) }
    check(said == 1, "dit une fois (\(said))")
    if case .tooSlow = slow.report()?.state {} else { check(false, "état « coupé »") }
    check(seen(image, 3840, 2160, slow).pixels == seen(image, 3840, 2160, nil).pixels, "image étirée ensuite")
    check(slow.help(window: false) != nil && !UpscaleRule.cutNotice.isEmpty, "texte : \(UpscaleRule.cutNotice)")
    // La même lenteur, 7 ms à 80 images par seconde : une console se coupe, pas un ordinateur.
    let (game, desk) = (UpscaleRule(console: true), rule(0.4))
    for r in [game, desk] { _ = r.picture(screen: 0, source: (1920, 1080), shown: (3840, 2160)) }
    for _ in 0..<330 { for r in [game, desk] { r.drawn(ms: 7) }; usleep(12_000) }
    if case .tooSlow = game.report()?.state {} else { check(false, "console : coupé à 7 ms par image") }
    check(desk.report()?.state == .active(width: 3840, height: 2160), "ordinateur : gardé à 7 ms par image")
    slow.set(nil)
    slow.set(UpscaleSettings(sharpness: 0.4))
    if case .tooSlow = slow.report()?.state {} else { check(false, "coupé même si un profil le rallume") }
    slow.retry()
    check(slow.report() == nil || slow.report()?.state == .active(width: 3840, height: 2160), "rallumé par la personne")

    print("HDR, couche \(VideoRenderer.hdrLayer.rawValue)")
    let levels = [0.1, 0.3, 0.508, 0.58, 0.75, 0.9, 1.0], hdr = bands(1960, 1080, levels)
    renderer.edrHeadroom = 8
    func read(_ r: UpscaleRule?) -> [[Float]] {
        let t = target(3920, 2160, VideoRenderer.hdrPixelFormat)
        draw(hdr, into: t, r)
        guard t.pixelFormat == .rgba16Float else { return [] }
        var row = [Float16](repeating: 0, count: 3920 * 4)
        t.getBytes(&row, bytesPerRow: 3920 * 8, from: MTLRegionMake2D(0, 1080, 3920, 1), mipmapLevel: 0)
        return levels.indices.map { i in (0..<3).map { Float(row[(i * 560 + 280) * 4 + $0]) } }
    }
    let before = read(nil), after = read(rule(0.4))
    for (i, level) in levels.enumerated() where i < before.count {
        let off = zip(before[i], after[i]).map { abs($0 - $1) / max($0, 0.01) }.max()!
        check(off < (VideoRenderer.hdrLayer == .linear ? 0.03 : 0.01), String(format: "PQ %.3f : %.4f → %.4f", level, before[i][0], after[i][0]))
    }

    print("Formats du décodeur")
    for (format, name) in [(kCVPixelFormatType_444YpCbCr8BiPlanarVideoRange, "4:4:4"), (kCVPixelFormatType_444YpCbCr10BiPlanarVideoRange, "4:4:4 10 bits"), (kCVPixelFormatType_420YpCbCr8BiPlanarFullRange, "4:2:0 pleine plage")] {
        var converted: CVPixelBuffer?
        CVPixelBufferCreate(nil, 1920, 1080, format, [kCVPixelBufferIOSurfacePropertiesKey: [:], kCVPixelBufferMetalCompatibilityKey: true] as CFDictionary, &converted)
        var transfer: VTPixelTransferSession?
        VTPixelTransferSessionCreate(allocator: nil, pixelTransferSessionOut: &transfer)
        VTPixelTransferSessionTransferImage(transfer!, from: image, to: converted!)
        let want = Scene.page.draw(width: 3840, height: 2160, density: 2)
        let q = quality(seen(converted!, 3840, 2160, rule(0.4)).luma, want)
        check(q.ssim > 0.88, String(format: "%@ : ressemblance %.3f", name, q.ssim))
    }
}

/// Étirée et agrandie en alternance, une seconde chacune : la charge du Mac
/// pèse autant sur les deux.
@MainActor func live() {
    let app = NSApplication.shared
    app.setActivationPolicy(.accessory)
    // Petite, et loin de l'écran où l'on travaille quand il y en a un autre.
    let screen = NSScreen.screens.first { $0 != NSScreen.main } ?? NSScreen.main!, corner = screen.visibleFrame.origin
    let window = NSWindow(contentRect: NSRect(x: corner.x + 40, y: corner.y + 40, width: 960, height: 540), styleMask: [.titled, .resizable], backing: .buffered, defer: false)
    window.title = "Essai KyberNow : agrandissement"
    let parent = NSView(frame: window.contentLayoutRect)
    parent.wantsLayer = true
    window.contentView = parent
    let surface = MetalSurface(frame: parent.bounds)
    surface.autoresizingMask = [.width, .height]
    parent.addSubview(surface)
    window.orderFrontRegardless()
    let images = [Scene.page, .code].map { buffer($0.draw(width: 640, height: 360, density: 0.5)) }
    let sharp = rule(0.4)
    var lags: [Bool: [Double]] = [true: [], false: []], p95 = lags
    surface.show(renderer)
    func wait(_ s: Double) { RunLoop.current.run(until: Date(timeIntervalSinceNow: s)) }
    func send(_ i: Int) { let now = mach_absolute_time(); renderer.submit(DecodedFrame(buffer: images[i % 2], pts: UInt64(i), received: now, decoded: now)) }
    wait(0.5)
    renderer.onPresentStats = { s in DispatchQueue.main.async { if s.presented > 30 { lags[renderer.upscaledLast]!.append(s.p50Ms); p95[renderer.upscaledLast]!.append(s.p95Ms) } } }
    for second in 0..<12 {
        renderer.setUpscale(second % 2 == 0 ? nil : sharp)
        wait(0.1)
        for i in 0..<60 { send(i); wait(1.0 / 60) }
        renderer.reportPresentationNow()
        wait(1)
    }
    func mean(_ a: [Double]) -> Double { a.reduce(0, +) / Double(max(1, a.count)) }
    let size = surface.convertToBacking(surface.bounds).size
    print(String(format: "Fenêtre de %.0f × %.0f, image de 640 × 360 : de l'envoi à l'écran, étirée %.1f ms (p95 %.1f), agrandie %.1f ms (p95 %.1f)",
                 size.width, size.height, mean(lags[false]!), mean(p95[false]!), mean(lags[true]!), mean(p95[true]!)))
    renderer.onPresentStats = nil
    // Plus aucune image : la fenêtre bouge, puis s'arrête.
    renderer.setUpscale(sharp)
    wait(0.5)
    check(renderer.upscaledLast, "image immobile agrandie")
    var stretched = 0
    for i in 1...30 {
        window.setContentSize(NSSize(width: window.frame.width - 6, height: window.frame.height - 4))
        wait(1.0 / 60)
        if i > 3, !renderer.upscaledLast { stretched += 1 }
    }
    check(stretched > 20, "étirée pendant le geste (\(stretched) fois sur 27)")
    wait(0.4)
    check(renderer.upscaledLast, "nette de nouveau après le geste, sans nouvelle image")
    window.orderOut(nil)
}

let arguments = Array(CommandLine.arguments.dropFirst())
switch arguments.first {
case "nettete": sharpness(arguments.dropFirst().first)
case "cout": cost()
case "fenetre":
    MainActor.assumeIsolated { live() }
    exit(failures == 0 ? 0 : 1)
default:
    checks()
    print(failures == 0 ? "Agrandissement : tout est juste." : "Agrandissement : \(failures) essai(s) raté(s).")
    exit(failures == 0 ? 0 : 1)
}
