// Le peintre des surfaces de session (Cristal/SurfacesPeintes.swift), seul : ni cœur, ni Station,
// ni fenêtre affichée. La vraie interface passe par tests/peinture, qui demande l'app construite.
import AppKit
import KyberKit
import Metal
import QuartzCore
import SwiftUI

final class Model: ObservableObject {
    @Published var bar = false
    @Published var number = 11.8
    @Published var on = false
    @Published var notice: String?
    @Published var card = false
    var barFrame = CGRect.zero
}

struct Screen: View {
    @ObservedObject var m: Model
    var body: some View {
        ZStack(alignment: .top) {
            Color.clear
            if m.bar {
                HStack(spacing: 20) {
                    Text(String(format: "%.1f ms", m.number)).font(.system(size: 20, weight: .semibold))
                    Capsule().fill(m.on ? .green : .gray).frame(width: 40, height: 22).overlay(Circle().fill(.white).padding(2).offset(x: m.on ? 9 : -9))
                    Canvas { c, s in c.fill(Path(CGRect(x: 0, y: s.height * 0.3, width: s.width * m.number / 100, height: 6)), with: .color(.white)) }.frame(width: 200, height: 30)
                }
                .padding(.horizontal, 20).frame(height: 60).background(RoundedRectangle(cornerRadius: 10).fill(.black.opacity(0.9)))
                .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { m.barFrame = $0 }
            }
            if let n = m.notice {
                Text(n).foregroundStyle(.white).padding(16).background(.black.opacity(0.92), in: .rect(cornerRadius: 8)).padding(.top, 120)
            }
            if m.card {
                // Un fond découpé et vide de texte par endroits, comme la liste des raccourcis.
                HStack(spacing: 120) { Text("Ctrl"); Text("Alt") }.padding(60)
                    .background { Rectangle().fill(.black.opacity(0.97)).mask(RoundedRectangle(cornerRadius: 12)) }.padding(.top, 300)
            }
        }
        .foregroundStyle(.white)
        .frame(width: 1200, height: 700)
    }
}

@MainActor enum Trial {
    static var failures = 0
    static func expect(_ ok: Bool, _ what: String) { if !ok { failures += 1 }; print((ok ? "ok      " : "ÉCHEC   ") + what) }

    static func run() async {
        guard MTLCreateSystemDefaultDevice() != nil else { print("Pas de Metal ici : rien d'essayé."); exit(2) }
        let m = Model(), box = NSView(frame: CGRect(x: 0, y: 0, width: 1200, height: 700)), k: CGFloat = 1.277
        let window = NSWindow(contentRect: box.frame, styleMask: .borderless, backing: .buffered, defer: false)
        window.contentView = box
        let host = NSHostingView(rootView: Screen(m: m))
        host.frame = box.bounds
        let veil = PaintVeil(host)
        box.addSubview(veil)
        var shown: [OverlayPiece] = [], turns = 0, longest = 0.0
        let p = SurfacePainter(host, tint: .glacier)
        p.scale = { k }
        p.wanted = { [.init(id: "barre", frame: m.barFrame, shown: m.bar)] }
        p.push = { a, _ in shown = a }
        p.measure = { turns += 1; longest = max(longest, $0) }
        veil.isClear = true
        func wait(_ s: Double) async { let end = CACurrentMediaTime() + s; while CACurrentMediaTime() < end { box.layoutSubtreeIfNeeded(); try? await Task.sleep(for: .milliseconds(25)) } }
        func change(_ body: () -> Void) async { body(); await wait(0.12); p.poke(); await wait(0.45); p.poke(); await wait(0.45) }
        /// Pixels qui diffèrent de la vue dessinée d'un coup, et part d'encre la plus faible.
        func compare() -> (off: Int, ink: Int) {
            var off = 0, least = 100
            for q in shown where q.gesture?.opening != false {
                let w = q.texture.width, h = q.texture.height
                let c = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)!
                c.translateBy(x: 0, y: CGFloat(h)); c.scaleBy(x: k, y: -k); c.translateBy(x: -q.frame.minX, y: -q.frame.minY)
                host.layer?.render(in: c)
                var got = [UInt8](repeating: 0, count: w * h * 4), ink = 0
                q.texture.getBytes(&got, bytesPerRow: w * 4, from: MTLRegionMake2D(0, 0, w, h), mipmapLevel: 0)
                let want = UnsafeRawBufferPointer(start: c.data!, count: w * h * 4)
                for i in got.indices { if abs(Int(got[i]) - Int(want[i])) > 12 { off += 1 }; if i % 4 == 3, got[i] > 0 { ink += 1 } }
                least = min(least, ink * 100 / max(1, w * h))
            }
            return (off / 4, least)
        }

        let d = UserDefaults.standard, asked = ["YES": true, "NO": false, "1": true]
        expect(SurfacePainter.asked == nil && SurfacePainter.traces(variable: true) && !SurfacePainter.traces(variable: false), "d'office : allumé sur un écran à cadence variable, éteint ailleurs")
        for (text, on) in asked {
            d.setVolatileDomain(["surfacesPeintes": text], forName: UserDefaults.argumentDomain)
            expect(SurfacePainter.asked == on && SurfacePainter.traces(variable: !on) == on, "-surfacesPeintes \(text) au lancement : \(on ? "allumé" : "éteint") sur tous les écrans")
        }
        d.setVolatileDomain([:], forName: UserDefaults.argumentDomain)
        await wait(0.5)
        expect(veil.alphaValue == 0 && host.alphaValue == 1, "l'enveloppe est transparente, la vue reste entière")
        await change { m.bar = true }
        expect(shown.count == 1 && compare().ink > 80, "la barre est dans l'image")
        await change { m.notice = "L'image a été relancée." }
        expect(shown.count == 2 && compare().ink > 80, "un avis aussi, sans qu'on l'ait annoncé (\(shown.count))")
        await change { m.card = true }
        expect(shown.count == 3 && compare().ink > 80, "un fond découpé compte entier, pas seulement ses textes (\(shown.map { "\(Int($0.frame.width)) × \(Int($0.frame.height))" }))")
        turns = 0
        p.poke()
        await wait(1)
        expect(turns > 0 && turns < 40, "sans changement, le peintre s'arrête (\(turns) tours)")
        // Un fondu dont les images tardent (Mac chargé) : deux relevés pareils en route ne sont pas la fin.
        p.poke()
        for i in 1...6 { m.number = Double(i) * 3; try? await Task.sleep(for: .milliseconds(140)) }
        await wait(0.9)
        expect(compare().off <= 6, "changements espacés, une seule demande au début : la peinture finit juste")
        turns = 0
        await wait(1.2)
        expect(turns == 0, "puis plus aucun relevé (\(turns))")
        var seed: UInt64 = 29_12_2026, wrong = 0
        func dice(_ n: Int) -> Int { seed = seed &* 6364136223846793005 &+ 1442695040888963407; return Int(seed >> 33) % n }
        for _ in 0..<30 {
            await change {
                switch dice(5) {
                case 0: m.on.toggle()
                case 1: m.notice = m.notice == nil ? "Lien copié." : nil
                case 2: m.card.toggle()
                default: m.number = Double(dice(900)) / 10
                }
            }
            if compare().off > 6 { wrong += 1 }
        }
        expect(wrong == 0, "trente changements au hasard : \(wrong) peinture(s) fausse(s)")
        // L'écran de la barre bloqué, pas celui de la pastille : elle reste dans l'image.
        await change { m.bar = true; m.notice = "Reste." }
        let badge = NSHostingView(rootView: Circle().fill(.white).frame(width: 48, height: 48))
        badge.frame = CGRect(x: 0, y: 0, width: 48, height: 48)
        box.addSubview(badge)
        p.wanted = { [.init(id: "barre", frame: m.barFrame, shown: m.bar), .init(id: "pastille", frame: CGRect(x: 12, y: 12, width: 48, height: 48), shown: true, view: badge, home: true)] }
        var home: [OverlayPiece] = []
        p.push = { a, b in (shown, home) = (a, b) }
        await change {}
        expect(shown.count == 2 && home.count == 1, "la barre, l'avis, et la pastille sur l'écran principal (\(shown.count), \(home.count))")
        await change { p.here = false }
        expect(shown.isEmpty && home.count == 1, "écran de la barre bloqué : la pastille reste (\(shown.count), \(home.count))")
        await change { p.here = true }
        expect(shown.count == 2 && home.count == 1, "et tout revient (\(shown.count), \(home.count))")
        p.wanted = { [.init(id: "barre", frame: m.barFrame, shown: m.bar), .init(id: "pastille", frame: CGRect(x: 12, y: 12, width: 48, height: 48), shown: false, view: badge, home: true)] }
        await change { m.bar = false; m.notice = nil; m.card = false }
        await wait(0.5)
        expect(shown.isEmpty && home.isEmpty && !p.showing, "tout est parti")
        print(String(format: "plus long tour : %.1f ms de fil principal", longest))
        print(failures == 0 ? "Peintre : tout est juste." : "Peintre : \(failures) échec(s).")
        expect(veil.isDetached, "macOS ne reçoit rien de la vue, du début à la fin")
        veil.isClear = false
        expect(host.layer?.superlayer === veil.layer, "rendue, elle revient dans la fenêtre")
        withExtendedLifetime(window) {}
        exit(failures == 0 ? 0 : 1)
    }
}

setbuf(stdout, nil)
MainActor.assumeIsolated {
    NSApplication.shared.setActivationPolicy(.prohibited)
    Task { @MainActor in await Trial.run() }
    NSApplication.shared.run()
}
