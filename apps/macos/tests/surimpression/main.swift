// Ce qui se dessine sur la vidéo peut-il dérégler ou bloquer un écran ? Sans
// Station : une fausse vidéo 4K étirée sur un écran entier, une surimpression
// ouverte et fermée en boucle, et le compte des rafraîchissements ratés.
//
//   surimpression --verifie                    règles d'arrêt seules, aucune fenêtre
//   surimpression --liste                      écrans branchés, aucune fenêtre
//   surimpression --mode temoin --ecran 5 --accord
//
// Une fenêtre couvre l'écran nommé : jamais sans l'accord de la personne qui
// s'en sert (`--accord`). L'essai ne change aucun réglage d'écran. Il s'arrête
// de lui-même au premier signe, et au plus tard après `--secondes` (8 d'office).

import AppKit
import Metal
import QuartzCore
import SwiftUI

// MARK: - Quand s'arrêter (sans écran : `--verifie`)

struct Judge {
    /// Rien de montré depuis tant de secondes alors que des images partent.
    static let silence = 0.25
    /// WindowServer dit l'écran bloqué : arrêt, toujours.
    static let fatal = "has become stuck"
    /// Les lignes qui ont précédé ou accompagné le blocage du 29/12/2026. Comptées ; elles
    /// n'arrêtent l'essai que si la vidéo seule (`temoin`) ne les produit pas.
    static let signs = ["Invalid actual_host_time", "timed out fence", "failed set_cursor_surface"]
    /// Combien il en faut pour s'arrêter. L'essai 13, sans blocage, a donné deux « timed out fence » en
    /// quatre minutes et des dizaines de « failed set_cursor_surface » : ceux-ci se comptent seulement.
    static let enough = ["Invalid actual_host_time": 1, "timed out fence": 5, "failed set_cursor_surface": Int.max]
    /// Celles que `temoin` a déjà montrées sur cet écran, ou toutes pendant `temoin`.
    var normal: Set<String> = []
    /// L'écran essayé, comme l'écrit le journal (« 0x5 ») ; vide : tous.
    var display = ""

    let start: Double
    var lastShown: Double
    var sentSince = 0
    var counts: [String: Int] = [:]
    private(set) var reason: String?

    init(start: Double) { self.start = start; lastShown = start }

    mutating func sent() { sentSince += 1 }
    mutating func shown(at t: Double) { if t > lastShown { lastShown = t; sentSince = 0 } }
    mutating func log(_ line: String) {
        if line.contains(Self.fatal) { counts[Self.fatal, default: 0] += 1; return stop("WindowServer : \(Self.fatal)") }
        for s in Self.signs where line.contains(s) {
            // L'horloge d'un autre écran n'est pas la nôtre ; les autres lignes ne nomment pas le leur.
            if line.contains("display: 0x"), !display.isEmpty, !line.contains("display: \(display) ") { continue }
            counts[s, default: 0] += 1
            if !normal.contains(s), counts[s]! >= Self.enough[s]! { stop("WindowServer : \(s), absent de la vidéo seule") }
        }
    }
    /// La première seconde ne compte pas : la fenêtre s'installe.
    mutating func check(at t: Double) {
        if t - start > 1, sentSince >= 5, t - max(lastShown, start + 1) > Self.silence { stop("rien de montré pendant \(Int((t - lastShown) * 1000)) ms") }
    }
    mutating func stop(_ why: String) { if reason == nil { reason = why } }
}

func verify() -> Never {
    var failures = 0
    func expect(_ ok: Bool, _ text: String) { if !ok { failures += 1 }; print((ok ? "ok      " : "ÉCHEC   ") + text) }
    var a = Judge(start: 0)
    for i in 1...600 { let t = Double(i) / 120; a.sent(); a.shown(at: t); a.check(at: t) }
    expect(a.reason == nil, "cinq secondes régulières : pas d'arrêt")
    for i in 1...60 { a.sent(); a.check(at: 5 + Double(i) / 120) }
    expect(a.reason?.hasPrefix("rien de montré") == true, "l'écran se tait : arrêt")
    var b = Judge(start: 0)
    for i in 1...60 { b.sent(); b.check(at: Double(i) / 120) }
    expect(b.reason == nil, "la fenêtre s'installe : pas d'arrêt")
    var c = Judge(start: 0)
    c.shown(at: 2); c.check(at: 4)
    expect(c.reason == nil, "rien d'envoyé : le silence est normal")
    var d = Judge(start: 0)
    d.log("Display 4 swap brightness: 485.839")
    expect(d.reason == nil, "ligne ordinaire du système : pas d'arrêt")
    d.display = "0x5"
    d.log("Invalid actual_host_time received from display: 0x4  new time: 1")
    expect(d.reason == nil && d.counts.isEmpty, "l'horloge d'un autre écran ne compte pas")
    d.log("Invalid actual_host_time received from display: 0x5  new time: 1")
    expect(d.reason != nil && d.counts.count == 1, "horloge de cet écran déréglée, absente de la vidéo seule : arrêt")
    var g = Judge(start: 0)
    for _ in 0..<200 { g.log("failed set_cursor_surface") }
    for _ in 0..<4 { g.log("timed out fence") }
    expect(g.reason == nil && g.counts["failed set_cursor_surface"] == 200, "ce que l'essai 13 a montré sans blocage : compté, sans arrêt")
    g.log("timed out fence")
    expect(g.reason != nil, "les barrières expirées s'accumulent : arrêt")
    var e = Judge(start: 0)
    e.normal = ["Invalid actual_host_time"]
    e.log("Invalid actual_host_time received from display: 0x5  new time: 1")
    expect(e.reason == nil && e.counts["Invalid actual_host_time"] == 1, "déjà là avec la vidéo seule : comptée, sans arrêt")
    e.log("[ Watchdog ] display 5 has become stuck after 10.00198s")
    expect(e.reason != nil, "écran dit bloqué : arrêt, toujours")
    print(failures == 0 ? "surimpression : tout est bon" : "surimpression : \(failures) échec(s)")
    exit(failures == 0 ? 0 : 1)
}

// MARK: - Les surimpressions

enum Mode: String, CaseIterable {
    case temoin, unie, encre, encreAnimee = "encre-animee", verre, verreAnime = "verre-anime", statistiques, statistiquesVives = "statistiques-vives"
    case metal, metalSynchro = "metal-synchro", integree, transparente, composee

    var says: String {
        switch self {
        case .temoin: "la vidéo seule"
        case .unie: "une couche opaque, sans SwiftUI"
        case .encre: "SwiftUI, encre translucide, contenu figé"
        case .encreAnimee: "la même, découverte par un masque animé"
        case .verre: "SwiftUI, ultraThinMaterial, contenu figé"
        case .verreAnime: "la même, masque animé (l'essai 12)"
        case .statistiques: "SwiftUI sans flou, redessinée une fois par seconde"
        case .statistiquesVives: "SwiftUI avec flou, redessinée à la cadence de l'écran"
        case .metal: "une seconde couche Metal, en fondu"
        case .metalSynchro: "la même, synchronisation basculée"
        case .integree: "dessinée par le rendu de la vidéo, une seule couche"
        case .transparente: "comme integree, avec la vue SwiftUI posée dessus, redessinée dix fois par seconde dans l'enveloppe de l'app"
        case .composee: "encre figée, sur une image toujours composée (un point transparent reste posé)"
        }
    }
}

struct Panel: View {
    let mode: Mode
    let opened: Date
    private static let shape = RoundedRectangle(cornerRadius: 10)

    var body: some View {
        switch mode {
        case .encreAnimee, .verreAnime:
            TimelineView(.animation) { t in
                let k = min(1, t.date.timeIntervalSince(opened) / 0.42)
                content(0).clipShape(Front(share: k))
            }
        case .statistiques: TimelineView(.periodic(from: opened, by: 1)) { t in content(t.date.timeIntervalSince(opened)) }
        // Comme de vraies mesures : dix fois par seconde, le cas qui a bloqué un écran quand la vue se voyait.
        case .transparente: TimelineView(.periodic(from: opened, by: 0.1)) { t in content(t.date.timeIntervalSince(opened)) }
        case .statistiquesVives: TimelineView(.animation) { t in content(t.date.timeIntervalSince(opened)) }
        default: content(0)
        }
    }

    private func content(_ v: Double) -> some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(String(format: "%.1f ms", 9 + v.truncatingRemainder(dividingBy: 3))).font(.system(size: 50, weight: .semibold))
            ForEach(0..<8) { i in Text("Mesure \(i + 1)").font(.system(size: 14)).frame(maxWidth: .infinity, alignment: .leading) }
            Canvas { c, s in
                var p = Path()
                p.move(to: CGPoint(x: 0, y: s.height / 2))
                for x in stride(from: 0, through: s.width, by: 12) { p.addLine(to: CGPoint(x: x, y: s.height * (0.5 + 0.4 * sin(x / 40 + v)))) }
                c.stroke(p, with: .color(.white), lineWidth: 2)
            }
        }
        .foregroundStyle(.white).padding(24).frame(width: 855, height: 560)
        .background {
            if mode == .verre || mode == .verreAnime || mode == .statistiquesVives {
                Self.shape.fill(.ultraThinMaterial).environment(\.colorScheme, .dark)
                Self.shape.fill(Color(red: 0.03, green: 0.05, blue: 0.07).opacity(0.8))
            } else {
                Self.shape.fill(Color(red: 0.05, green: 0.08, blue: 0.1).opacity(0.94))
            }
        }
    }
}

/// Un front en diagonale, comme celui des panneaux de l'app.
struct Front: Shape {
    var share: Double
    func path(in r: CGRect) -> Path {
        let d = (r.width + r.height) * share
        return Path { p in p.move(to: r.origin); p.addLine(to: CGPoint(x: r.minX + d, y: r.minY)); p.addLine(to: CGPoint(x: r.minX, y: r.minY + d)); p.closeSubpath() }
    }
}

// MARK: - La fausse vidéo

final class MetalView: NSView {
    let metal = CAMetalLayer()
    override init(frame: NSRect) {
        super.init(frame: frame)
        // Comme MetalSurface : la couche est celle de la vue, opaque.
        metal.isOpaque = true
        metal.backgroundColor = CGColor(gray: 0, alpha: 1)
        layer = metal
        wantsLayer = true
    }
    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }
}

final class Film: @unchecked Sendable {
    static let source = """
    #include <metal_stdlib>
    using namespace metal;
    struct V { float4 at [[position]]; float2 uv; };
    vertex V v(uint i [[vertex_id]]) { float2 p = float2((i << 1) & 2, i & 2); return { float4(p * 2 - 1, 0, 1), p }; }
    fragment float4 f(V in [[stage_in]], constant float4 &u [[buffer(0)]]) {
        float2 p = in.uv; float t = u.x;
        float3 c = 0.5 + 0.5 * cos(t + p.xyx * float3(9, 7, 5) + float3(0, 2, 4));
        c *= 0.6 + 0.4 * step(0.5, fract((p.x + t * 0.05) * 24)) ;
        // Le panneau intégré : même place, même encre que la version SwiftUI.
        if (u.y > 0 && abs(p.x - 0.5) < 0.142 && abs(p.y - 0.5) < 0.165) c = mix(c, float3(0.05, 0.08, 0.1), 0.94 * u.y);
        return float4(c, 1);
    }
    fragment float4 g(V in [[stage_in]], constant float4 &u [[buffer(0)]]) { return float4(float3(0.05, 0.08, 0.1) * u.x, u.x); }
    """
    let device = MTLCreateSystemDefaultDevice()!
    let queue: MTLCommandQueue
    let main: MTLRenderPipelineState, over: MTLRenderPipelineState
    let line = DispatchQueue(label: "film", qos: .userInteractive)
    private let lock = NSLock()
    private var judge: Judge
    private var stopped = false
    private var open = false
    private var sent = 0, dropped = 0
    /// Le balayage le plus court de l'écran, en ms.
    var scan = 1000.0 / 60
    /// Écart entre deux images montrées, en ms : la cadence variable s'y lit.
    private var gaps: [Double] = []
    /// Envoi → écran, en ms : surimpression ouverte, puis fermée.
    private var lags: [Bool: [Double]] = [true: [], false: []]

    init() throws {
        let device = device
        queue = device.makeCommandQueue()!
        let lib = try device.makeLibrary(source: Self.source, options: nil)
        func pipe(_ name: String) throws -> MTLRenderPipelineState {
            let d = MTLRenderPipelineDescriptor()
            d.vertexFunction = lib.makeFunction(name: "v"); d.fragmentFunction = lib.makeFunction(name: name)
            d.colorAttachments[0].pixelFormat = .bgra8Unorm
            return try device.makeRenderPipelineState(descriptor: d)
        }
        main = try pipe("f")
        over = try pipe("g")
        judge = Judge(start: CACurrentMediaTime())
    }

    func with<T>(_ body: (inout Judge) -> T) -> T { lock.lock(); defer { lock.unlock() }; return body(&judge) }
    func setOpen(_ on: Bool) { lock.lock(); open = on; lock.unlock() }
    func halt() { lock.lock(); stopped = true; lock.unlock() }
    var halted: Bool { lock.lock(); defer { lock.unlock() }; return stopped }

    /// Une image dans `layer` (fil du film).
    func draw(_ layer: CAMetalLayer, _ pipeline: MTLRenderPipelineState, _ u: SIMD4<Float>, counts: Bool) {
        guard !halted, let d = layer.nextDrawable(), !halted, let c = queue.makeCommandBuffer() else { return }
        let pass = MTLRenderPassDescriptor()
        pass.colorAttachments[0].texture = d.texture
        pass.colorAttachments[0].loadAction = .clear
        pass.colorAttachments[0].clearColor = MTLClearColor(red: 0, green: 0, blue: 0, alpha: 0)
        pass.colorAttachments[0].storeAction = .store
        guard let e = c.makeRenderCommandEncoder(descriptor: pass) else { return }
        var u = u
        e.setRenderPipelineState(pipeline)
        e.setFragmentBytes(&u, length: MemoryLayout<SIMD4<Float>>.stride, index: 0)
        e.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
        e.endEncoding()
        if counts {
            let at = CACurrentMediaTime()
            lock.lock(); let was = open; sent += 1; judge.sent(); lock.unlock()
            d.addPresentedHandler { [self] p in
                lock.lock(); defer { lock.unlock() }
                guard p.presentedTime > 0 else { dropped += 1; return }
                if judge.lastShown > judge.start, p.presentedTime > judge.lastShown { gaps.append((p.presentedTime - judge.lastShown) * 1000) }
                judge.shown(at: p.presentedTime)
                lags[was]!.append((p.presentedTime - at) * 1000)
            }
        }
        c.present(d)
        c.commit()
    }

    func report() -> String {
        lock.lock(); defer { lock.unlock() }
        func q(_ v: [Double], _ k: Double) -> String { v.isEmpty ? "–" : String(format: "%.1f", v.sorted()[min(v.count - 1, Int(Double(v.count) * k))]) }
        // Un écart qui n'est pas un multiple du balayage le plus court : l'écran a attendu l'image.
        let free = gaps.filter { g in let n = g / scan; return abs(n - n.rounded()) > 0.08 }.count
        let vrr = gaps.isEmpty ? "–" : "\(free * 100 / gaps.count) % d'écarts libres (cadence variable), écart médian \(q(gaps, 0.5)) ms, au plus \(q(gaps, 1)) ms"
        return "cadence : \(vrr)\n\(sent) images envoyées, \(dropped) écartées ; envoi → écran, médiane et 95e centile : fermée \(q(lags[false]!, 0.5)) et \(q(lags[false]!, 0.95)) ms, ouverte \(q(lags[true]!, 0.5)) et \(q(lags[true]!, 0.95)) ms"
    }
}

// MARK: - L'essai

@MainActor
final class Trial: NSObject {
    let mode: Mode, screen: NSScreen, seconds: Double, rate: Double, beat: Double
    let film: Film
    let picture = MetalView(frame: .zero)
    var second: MetalView?
    var window: NSWindow?
    var host: NSView?
    var timer: DispatchSourceTimer?
    var link: CADisplayLink?
    var last = 0.0, refreshes = 0, missed = 0, longest = 0.0, turns = 0
    var isOpen = false
    let alive = DispatchSemaphore(value: 0)
    let log = Process()

    init(_ mode: Mode, _ screen: NSScreen, seconds: Double, rate: Double, beat: Double) throws {
        (self.mode, self.screen, self.seconds, self.rate, self.beat) = (mode, screen, seconds, rate, beat)
        film = try Film()
        // Pendant `temoin`, tout se compte et rien n'arrête, sauf un écran bloqué ou muet.
        let known = Set((option("--normal") ?? "").split(separator: ",").map(String.init))
        // « Immédiat » est ce que l'on cherche à prendre sur le fait : lui s'arrête au premier signe.
        film.with { $0.normal = mode == .temoin && !immediate ? Set(Judge.signs) : known; $0.display = "0x" + String(id(screen), radix: 16) }
        film.scan = 1000 / Double(max(1, screen.maximumFramesPerSecond))
    }

    /// Le journal de WindowServer d'abord : sans lui, l'essai ne voit pas venir le blocage, et ne commence pas.
    func begin() {
        log.executableURL = URL(fileURLWithPath: "/usr/bin/log")
        log.arguments = ["stream", "--style", "compact", "--level", "default", "--predicate", "process == \"WindowServer\""]
        let pipe = Pipe()
        log.standardOutput = pipe
        log.standardError = FileHandle.nullDevice
        let film = film
        var heard = false, rest = Data()
        pipe.fileHandleForReading.readabilityHandler = { h in
            let data = h.availableData
            guard !data.isEmpty else { return }
            if !heard { heard = true; DispatchQueue.main.async { MainActor.assumeIsolated { self.show() } } }
            rest.append(data)
            guard let cut = rest.lastIndex(of: 10) else { return }
            let lines = String(decoding: rest[..<cut], as: UTF8.self)
            rest = Data(rest[(cut + 1)...])
            // La ligne d'en-tête reprend le filtre, jamais un des signes.
            for l in lines.split(separator: "\n") { film.with { $0.log(String(l)) } }
        }
        do { try log.run() } catch { print("journal du système illisible : essai abandonné"); exit(2) }
        DispatchQueue.main.asyncAfter(deadline: .now() + 5) { [self] in
            guard window == nil else { return }
            log.terminate()
            print("journal du système muet : essai abandonné, aucune fenêtre ouverte")
            exit(2)
        }
    }

    func show() {
        guard window == nil else { return }
        let w = NSWindow(contentRect: screen.frame, styleMask: .borderless, backing: .buffered, defer: false)
        w.setFrame(screen.frame, display: false)
        w.backgroundColor = .black
        w.isReleasedWhenClosed = false
        w.level = .screenSaver
        let box = NSView(frame: NSRect(origin: .zero, size: screen.frame.size))
        w.contentView = box
        picture.frame = box.bounds
        prepare(picture.metal, opaque: true)
        box.addSubview(picture)
        build(in: box)
        window = w
        film.with { j in
            let (normal, display) = (j.normal, j.display)
            j = Judge(start: CACurrentMediaTime())
            (j.normal, j.display) = (normal, display)
        }
        w.orderFrontRegardless()
        let l = picture.displayLink(target: self, selector: #selector(refreshed))
        l.add(to: .main, forMode: .common)
        link = l
        play()
        guardMain()
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) { [weak self] in self?.turn() }
        DispatchQueue.main.asyncAfter(deadline: .now() + seconds) { [weak self] in self?.end("durée prévue") }
    }

    private func prepare(_ m: CAMetalLayer, opaque: Bool) {
        m.device = film.device
        m.pixelFormat = .bgra8Unorm
        m.framebufferOnly = true
        m.isOpaque = opaque
        m.displaySyncEnabled = !immediate
        m.colorspace = CGColorSpace(name: CGColorSpace.sRGB)
        // Toujours 3840 × 2160, étirée au cadre comme dans l'app.
        m.drawableSize = opaque ? CGSize(width: 3840, height: 2160) : CGSize(width: 1920, height: 1080)
    }

    private func build(in box: NSView) {
        let place = NSRect(x: (box.bounds.width - 855) / 2, y: (box.bounds.height - 560) / 2, width: 855, height: 560)
        switch mode {
        case .temoin, .integree: return
        case .transparente:
            // La même enveloppe que l'app : la vue reste entière, dessous.
            let v = NSHostingView(rootView: AnyView(EmptyView()))
            v.frame = box.bounds
            v.isHidden = true
            let veil = PaintVeil(v)
            veil.isClear = true
            box.addSubview(veil)
            host = v
            return
        case .unie:
            let v = NSView(frame: place)
            v.wantsLayer = true
            v.layer?.backgroundColor = CGColor(red: 0.05, green: 0.08, blue: 0.1, alpha: 1)
            host = v
        case .metal, .metalSynchro:
            let v = MetalView(frame: box.bounds)
            v.metal.backgroundColor = nil
            prepare(v.metal, opaque: false)
            second = v
            host = v
        default:
            // Toute la fenêtre, comme la couche de l'interface de l'app.
            host = NSHostingView(rootView: AnyView(EmptyView()))
            host?.frame = box.bounds
        }
        if mode == .composee {
            let dot = NSView(frame: NSRect(x: 0, y: 0, width: 1, height: 1))
            dot.wantsLayer = true
            dot.layer?.backgroundColor = CGColor(gray: 0, alpha: 0.02)
            box.addSubview(dot)
        }
        guard let host else { return }
        host.isHidden = true
        box.addSubview(host)
    }

    private func play() {
        let film = film, layer = picture.metal, over = second?.metal, mode = mode
        let start = CACurrentMediaTime()
        let t = DispatchSource.makeTimerSource(flags: .strict, queue: film.line)
        t.schedule(deadline: .now(), repeating: 1 / rate, leeway: .nanoseconds(0))
        var share: Float = 0
        t.setEventHandler { [opened = Opened.shared] in
            guard !film.halted else { return }
            let on = opened.value
            share = on ? min(1, share + 1 / 50) : max(0, share - 1 / 50)
            film.draw(layer, film.main, SIMD4(Float(CACurrentMediaTime() - start), mode == .integree || mode == .transparente ? share : 0, 0, 0), counts: true)
            if let over, on || share > 0 { film.draw(over, film.over, SIMD4(share * 0.94, 0, 0, 0), counts: false) }
        }
        t.resume()
        timer = t
    }

    @objc private func refreshed(_ l: CADisplayLink) {
        alive.signal()
        if last > 0 {
            let gap = l.timestamp - last, one = 1 / Double(max(1, screen.maximumFramesPerSecond))
            refreshes += 1
            if gap > one * 1.5 { missed += Int((gap / one).rounded()) - 1; longest = max(longest, gap) }
        }
        last = l.timestamp
        let now = CACurrentMediaTime()
        if let why = film.with({ j in j.check(at: now); return j.reason }) { end(why) }
    }

    /// Hors du fil principal : s'il se tait 500 ms, plus aucune image ne part ; 500 ms encore, le programme s'en va.
    private func guardMain() {
        let film = film, alive = alive
        Thread.detachNewThread {
            _ = alive.wait(timeout: .now() + 2)
            while !film.halted {
                if alive.wait(timeout: .now() + 0.5) == .success { continue }
                film.halt()
                print("ARRÊT : l'horloge de l'écran ou le fil principal se tait depuis 500 ms. \(film.report())")
                if alive.wait(timeout: .now() + 0.5) == .timedOut { _exit(3) }
            }
        }
    }

    private func turn() {
        guard window != nil, !film.halted, mode != .temoin else { return }
        isOpen.toggle()
        turns += 1
        film.setOpen(isOpen)
        Opened.shared.value = isOpen
        if let h = host as? NSHostingView<AnyView> { h.rootView = isOpen ? AnyView(Panel(mode: mode, opened: Date())) : AnyView(EmptyView()) }
        if mode == .metalSynchro { second?.metal.displaySyncEnabled = !isOpen }
        // Fermée, elle sort de la composition, comme dans l'app.
        host?.isHidden = !isOpen
        DispatchQueue.main.asyncAfter(deadline: .now() + beat) { [weak self] in self?.turn() }
    }

    private func end(_ why: String) {
        guard let w = window else { return }
        film.halt()
        timer?.cancel()
        link?.invalidate()
        host?.isHidden = true
        w.orderOut(nil)
        w.close()
        window = nil
        log.terminate()
        let counts = film.with { $0.counts }, stopped = film.with { $0.reason } != nil
        print("\(stopped ? "ARRÊT" : "fin") : \(why)")
        print("\(mode.rawValue) (\(mode.says)) : \(turns) ouvertures et fermetures, \(refreshes) rafraîchissements lus, \(missed) ratés, plus long trou \(String(format: "%.1f", longest * 1000)) ms")
        print(film.report())
        for (k, n) in counts.sorted(by: { $0.key < $1.key }) { print("WindowServer, \(k) : \(n)") }
        print("NORMAL=" + counts.keys.sorted().joined(separator: ","))
        exit(stopped ? 1 : 0)
    }
}

/// Lu par le fil du film, écrit par le fil principal.
final class Opened: @unchecked Sendable {
    static let shared = Opened()
    private let lock = NSLock()
    private var on = false
    var value: Bool {
        get { lock.lock(); defer { lock.unlock() }; return on }
        set { lock.lock(); on = newValue; lock.unlock() }
    }
}

// MARK: - La commande

setbuf(stdout, nil)
let args = CommandLine.arguments
func option(_ name: String) -> String? { args.firstIndex(of: name).flatMap { args.indices.contains($0 + 1) ? args[$0 + 1] : nil } }
func id(_ s: NSScreen) -> UInt32 { s.deviceDescription[NSDeviceDescriptionKey("NSScreenNumber")] as? UInt32 ?? 0 }

/// Dans l'enveloppe transparente de l'app, une vue SwiftUI garde-t-elle clics, clavier et lecteur d'écran ? Une petite fenêtre, trois secondes.
@MainActor final class Use: ObservableObject {
    @Published var clicks = 0
    @Published var slid = 0.0
    @Published var hovered = false
    struct Sheet: View {
        @ObservedObject var use: Use
        var body: some View {
            VStack {
                Button("Statistiques") { use.clicks += 1 }.frame(width: 200, height: 60).contentShape(Rectangle()).onHover { use.hovered = $0 }
                Slider(value: $use.slid, in: 0...1).accessibilityLabel("Volume").frame(width: 200)
            }.frame(width: 300, height: 200)
        }
    }
    static func run() {
        let use = Use(), host = NSHostingView(rootView: Sheet(use: use)), box = NSView(frame: NSRect(x: 0, y: 0, width: 300, height: 200))
        host.frame = box.bounds
        let veil = PaintVeil(host)
        box.addSubview(veil)
        let w = NSWindow(contentRect: NSRect(x: 120, y: 120, width: 300, height: 200), styleMask: [.titled], backing: .buffered, defer: false)
        w.title = "Essai KyberNow"
        w.contentView = box
        w.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        NSApp.accessibilitySetValue(true, forAttribute: NSAccessibility.Attribute(rawValue: "AXEnhancedUserInterface"))
        func names() -> [String] {
            var out: [String] = []
            func walk(_ e: Any?, _ depth: Int) {
                guard depth < 20, let a = e as? NSAccessibilityProtocol else { return }
                if let l = a.accessibilityLabel(), !l.isEmpty { out.append(l) }
                a.accessibilityChildren()?.forEach { walk($0, depth + 1) }
            }
            walk(host, 0)
            return out
        }
        func click() {
            for (i, kind) in [NSEvent.EventType.leftMouseDown, .leftMouseUp].enumerated() {
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.1 * Double(i)) {
                    if let e = NSEvent.mouseEvent(with: kind, location: NSPoint(x: 150, y: 118), modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: w.windowNumber, context: nil, eventNumber: 1, clickCount: 1, pressure: i == 0 ? 1 : 0) { NSApp.postEvent(e, atStart: false) }
                }
            }
        }
        func measure() {
            var seen: [(Int, [String])] = []
            for (i, clear) in [false, true].enumerated() {
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.5 + 1.2 * Double(i)) { veil.isClear = clear; use.clicks = 0; _ = names(); click() }
                DispatchQueue.main.asyncAfter(deadline: .now() + 1.5 + 1.2 * Double(i)) { seen.append((use.clicks, names())) }
            }
            DispatchQueue.main.asyncAfter(deadline: .now() + 3.2) {
                print("opaque : \(seen[0].0) clic reçu, éléments lus : \(seen[0].1)")
                print("transparente : \(seen[1].0) clic reçu, éléments lus : \(seen[1].1)")
                guard seen[0].0 == 1 else { print("à voir : même opaque, le clic n'arrive pas ici"); exit(2) }
                let ok = seen[1].0 == 1 && seen[1].1 == seen[0].1
                print(ok ? "ok      transparente, la vue garde ses clics et ce que lit VoiceOver" : "ÉCHEC   transparente, la vue perd quelque chose")
                exit(ok ? 0 : 1)
            }
        }
        // Une machine chargée met parfois plus d'une demi-seconde à servir la fenêtre : on ne mesure qu'après un premier clic reçu.
        func warm(_ left: Int) {
            use.clicks = 0
            click()
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) {
                if use.clicks > 0 { return measure() }
                guard left > 0 else { print("à voir : même opaque, le clic n'arrive pas ici"); exit(2) }
                warm(left - 1)
            }
        }
        veil.isClear = false
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { warm(20) }
    }
}

/// L'image part sans attendre l'écran, comme « Affichage des images : Immédiat ».
let immediate = args.contains("--immediat")

/// Un numéro, ou « variable » : le premier écran à cadence variable qui n'est pas celui du Mac.
@MainActor func named(_ s: String) -> UInt32? {
    s == "variable" ? NSScreen.screens.first { $0.maximumRefreshInterval - $0.minimumRefreshInterval > 0.0005 && CGDisplayIsBuiltin(id($0)) == 0 }.map(id) : UInt32(s)
}

func cadence(_ s: NSScreen) -> String {
    let slow = s.maximumRefreshInterval > 0 ? Int((1 / s.maximumRefreshInterval).rounded()) : 0
    return slow > 0 && slow < s.maximumFramesPerSecond ? "\(slow) à \(s.maximumFramesPerSecond) Hz variable" : "\(s.maximumFramesPerSecond) Hz fixe"
}

if args.contains("--verifie") { verify() }

MainActor.assumeIsolated {
    if args.contains("--liste") {
        for s in NSScreen.screens { print("écran \(id(s)) : \(Int(s.frame.width)) × \(Int(s.frame.height)) points à \(Int(s.backingScaleFactor))x, \(cadence(s)), \(s.localizedName)") }
        exit(0)
    }
    if args.contains("--usage") {
        guard args.contains("--accord") || ProcessInfo.processInfo.environment["CI"] != nil else {
            print("Une petite fenêtre va s'ouvrir trois secondes : ajoutez --accord une fois l'accord de l'utilisateur obtenu.")
            exit(2)
        }
        NSApplication.shared.setActivationPolicy(.regular)
        Use.run()
        NSApplication.shared.run()
    }
    guard let mode = option("--mode").flatMap(Mode.init(rawValue:)), let wanted = option("--ecran").flatMap(named),
          let screen = NSScreen.screens.first(where: { id($0) == wanted }) else {
        print("surimpression --mode <mode> --ecran <numéro> --accord [--secondes 8] [--images 60] [--rythme 1] [--immediat]")
        for m in Mode.allCases { print("  \(m.rawValue) : \(m.says)") }
        exit(2)
    }
    guard args.contains("--accord") else {
        print("Une fenêtre va couvrir l'écran \(wanted) : ajoutez --accord une fois l'accord de son utilisateur obtenu.")
        exit(2)
    }
    // Cette app règle elle aussi les écrans : elle fausserait l'essai, et a touché l'écran central le 29/12.
    guard NSRunningApplication.runningApplications(withBundleIdentifier: "pro.betterdisplay.BetterDisplay").isEmpty else {
        print("BetterDisplay est ouvert : à quitter avant l'essai.")
        exit(2)
    }
    let seconds = min(30, max(2, option("--secondes").flatMap(Double.init) ?? 8))
    print("écran \(wanted) : \(Int(screen.frame.width)) × \(Int(screen.frame.height)) points, \(cadence(screen)) ; \(mode.rawValue)\(immediate ? ", image immédiate" : ""), \(Int(seconds)) s au plus")
    NSApplication.shared.setActivationPolicy(.accessory)
    do {
        let trial = try Trial(mode, screen, seconds: seconds, rate: min(240, max(10, option("--images").flatMap(Double.init) ?? 60)),
                              beat: min(5, max(0.2, option("--rythme").flatMap(Double.init) ?? 1)))
        trial.begin()
        withExtendedLifetime(trial) { NSApplication.shared.run() }
    } catch { print("Metal : \(error)"); exit(2) }
}
