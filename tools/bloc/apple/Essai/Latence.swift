// Ce que le bloc coûte à une vidéo sous lui : une surface Metal plein cadre, qui
// présente 57 images par seconde à sa propre cadence, sans attendre l'écran,
// réglée comme celle de la session (VideoRenderer), et le temps entre l'envoi de
// l'image et son arrivée à l'écran, donné par le système. 57 et non 60 : chaque
// manche passe par toutes les phases du rafraîchissement, au lieu d'une au hasard. Manche par manche : une
// file d'attente allongée une fois par le bloc se verrait sur toute la manche.

import SwiftUI

#if canImport(AppKit)
import AppKit
import Metal
import QuartzCore

struct LatenceView: View { var body: some View { Banc().ignoresSafeArea() } }

private struct Banc: NSViewRepresentable {
    func makeNSView(context: Context) -> BancView { BancView() }
    func updateNSView(_ v: BancView, context: Context) {}
}

private final class BancView: NSView {
    private let device = MTLCreateSystemDefaultDevice()!
    private lazy var queue = device.makeCommandQueue()!
    private let video = CAMetalLayer()
    private let fil = DispatchQueue(label: "video", qos: .userInteractive)
    private var horloge: DispatchSourceTimer?
    private let lock = NSLock()
    private var temps: [(quand: Double, ms: Double)] = []
    private var bloc: CrystalBlock?
    private var vue: CrystalBlockView?

    override func viewDidMoveToWindow() {
        guard let window, horloge == nil else { return }
        wantsLayer = true
        video.device = device
        // Comme la vraie session (KyberKit/VideoRenderer.swift) : format, couleur, opacité, sans synchro verticale.
        video.isOpaque = true
        video.pixelFormat = .bgra8Unorm
        video.colorspace = CGColorSpace(name: CGColorSpace.sRGB)
        video.framebufferOnly = true
        layer!.addSublayer(video)
        video.displaySyncEnabled = CommandLine.arguments.contains("--synchro")
        let h = DispatchSource.makeTimerSource(flags: .strict, queue: fil)
        h.schedule(deadline: .now(), repeating: 1 / 57, leeway: .nanoseconds(0))
        h.setEventHandler { [weak self] in self?.tick() }
        h.activate()
        horloge = h
        Task { await self.run() }
    }

    override func layout() {
        super.layout()
        video.frame = bounds
        video.drawableSize = CGSize(width: bounds.width * 2, height: bounds.height * 2)
        vue?.frame = bounds
    }

    private func tick() {
        guard let d = video.nextDrawable(), let c = queue.makeCommandBuffer() else { return }
        let p = MTLRenderPassDescriptor()
        p.colorAttachments[0].texture = d.texture
        p.colorAttachments[0].loadAction = .clear
        p.colorAttachments[0].clearColor = MTLClearColor(red: 0.1, green: 0.2, blue: 0.3 + 0.01 * Double(Int.random(in: 0 ... 9)), alpha: 1)
        c.makeRenderCommandEncoder(descriptor: p)?.endEncoding()
        let t = CACurrentMediaTime()
        d.addPresentedHandler { [weak self] d in
            guard let self, d.presentedTime > 0 else { return }
            self.lock.withLock { self.temps.append((t, (d.presentedTime - t) * 1000)) }
        }
        c.present(d)
        c.commit()
    }

    @MainActor private func run() async {
        func dort(_ s: Double) async { try? await Task.sleep(for: .seconds(s)) }
        func dit(_ nom: String, _ l: [Double]) {
            guard l.count > 10 else { return print("LATENCE \(nom) : rien") }
            print(String(format: "LATENCE %@ : moyenne %.2f ms, médiane %.2f, 95 %% sous %.2f (%d images)", nom, l.reduce(0, +) / Double(l.count), l[l.count / 2], l[l.count * 95 / 100], l.count))
        }
        if let window {
            if CommandLine.arguments.contains("--plein"), let e = NSScreen.screens.last {
                // Tout un écran, sans changer d'espace : le chemin direct de la vidéo, sans compositeur.
                window.styleMask = [.borderless]
                window.setFrame(e.frame, display: true)
            }
        }
        devant()
        await dort(1)
        // Le vrai scénario : le bloc est à l'accueil depuis un moment, puis une connexion, le fondu devant la vidéo, et il part. Un
        // bloc créé juste avant fausserait tout : son premier dessin fait manquer une échéance au système, qui met deux secondes à
        // se resserrer. Témoin : une couche de couleur, avec le même fondu. En alternance, trois fois.
        // `--avant=1` : le bloc d'une session, créé au clic, une seconde avant l'image ; celui de l'accueil est là depuis longtemps.
        let avant = CommandLine.arguments.compactMap { $0.hasPrefix("--avant=") ? Double($0.dropFirst(8)) : nil }.first ?? 3
        let accueil = CrystalBlockView(CrystalBlock(place: .init(x: 150, y: 150, side: 150)))
        if avant < 3 {
            accueil.frame = CGRect(x: 0, y: 0, width: 300, height: 300)
            addSubview(accueil)
            await dort(3)
            accueil.isHidden = true
        }
        var l: [String: [Double]] = [:]
        for i in 0 ..< 6 {
            let avec = i % 2 == 0, v: NSView, fin: Double
            if avec {
                let b = CrystalBlock(place: .init(x: 300, y: 300, side: 300)), c = CrystalBlockView(b)
                var la = false
                b.onPhase = { la = $0 == .gone }
                c.frame = bounds
                addSubview(c)
                (bloc, vue, v) = (b, c, c)
                await dort(avant)
                b.open(); b.videoReady()
                while !la { await dort(0.005) }
                fin = CACurrentMediaTime()
            } else {
                v = NSView(frame: bounds)
                v.wantsLayer = true
                v.layer?.backgroundColor = CGColor(red: 0.2, green: 0.1, blue: 0.4, alpha: 1)
                addSubview(v)
                await dort(1)
                let a = CABasicAnimation(keyPath: "opacity")
                a.fromValue = 1; a.toValue = 0; a.duration = 0.42
                v.layer?.opacity = 0
                v.layer?.add(a, forKey: "fondu")
                await dort(0.42)
                v.isHidden = true
                fin = CACurrentMediaTime()
            }
            await dort(3)
            for (t, ms) in lock.withLock({ temps }) {
                for (moment, de, à) in [("1 pendant le fondu", -0.4, 0.0), ("2 première seconde", 0.0, 1.0), ("3 ensuite", 1.0, 3.0)] where t >= fin + de && t < fin + à {
                    l["\(moment), \(avec ? "bloc" : "témoin")", default: []].append(ms)
                }
            }
            v.removeFromSuperview()
            await dort(1)
        }
        for k in l.keys.sorted() { dit(k, l[k]!.sorted()) }
        print("LATENCE fin")
        exit(0)
    }
}
#else
struct LatenceView: View { var body: some View { Text("Mac seulement") } }
#endif
