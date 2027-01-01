// Agrandir l'image reçue aux pixels de l'écran ou de la fenêtre
// (docs/agrandissement.md) : ordinateurs dont l'image arrive plus petite,
// consoles (la PS5 n'envoie pas plus de 1080p). MetalFX agrandit, un filtre de
// contours réglable rend plus net. Quand agrandir, avec quelle netteté et quand
// y renoncer : la règle du cœur (`UpscaleRule`).
//
// Trois passes à chaque image, sur la puce graphique, dans la commande de
// l'image :
// 1. YCbCr → RGB à la taille de l'image reçue, dans la chaîne de la couche
//    (sRGB 8 bits en SDR, PQ ou lumière linéaire en FP16 en HDR) ;
// 2. MetalFX « spatial » vers la taille affichée (FSR 1 d'AMD, image par
//    image : pas de vecteurs de mouvement dans une vidéo) ;
// 3. netteté (RCAS d'AMD FidelityFX, licence MIT) en recopiant dans le
//    tampon de l'écran, cerné de noir comme sans agrandissement.
//
// Pourquoi MetalFX seul : la super-résolution de VideoToolbox « à faible
// latence » refuse plus de 1280 pixels de côté, et l'autre ne fait que ×4
// et prend 413 ms par image en 1080p (M4 Max, 2026-11-03). Coûts mesurés :
// docs/agrandissement.md.
//
// Plateformes : Mac (macOS 13+), iPhone et iPad (iOS 16+), Apple TV
// (tvOS 27.2+, MetalFX n'y est pas avant ; sur l'Apple TV, seulement en SDR :
// en HDR, l'image passe par la couche vidéo du système, qui l'agrandit
// elle-même). Ailleurs, le rendu garde le filtre bilinéaire.

import Metal
#if canImport(MetalFX)
import MetalFX
#endif
import QuartzCore
#if os(macOS)
import IOKit.ps
#endif
@_implementationOnly import CKyberNow

/// Réglages de l'agrandissement (ceux de l'ordinateur ou de la console).
public struct UpscaleSettings: Equatable, Sendable {
    /// Netteté, de 0 (coupée) à 1.
    public var sharpness: Float
    /// Le profil de l'ordinateur, ou « console » : une coupure automatique se
    /// retient pour cet appareil et ce profil. Vide : elle ne se retient pas.
    public var profile: String
    /// La personne l'a allumé elle-même : une coupure ne se retient pas, chaque
    /// session a sa chance.
    public var chosen: Bool

    public init(sharpness: Float, profile: String = "", chosen: Bool = false) {
        self.sharpness = max(0, min(1, sharpness))
        self.profile = profile
        self.chosen = chosen
    }

    /// Netteté d'office, en %.
    public static let defaultSharpness = Int(kn_upscale_default_sharpness())
}

/// Ce que l'agrandissement fait en ce moment.
public struct UpscaleReport: Equatable, Sendable {
    public enum State: Equatable, Sendable {
        /// Image agrandie (taille affichée, en pixels).
        case active(width: Int, height: Int)
        /// L'image n'est pas plus petite que l'écran, ou de si peu que
        /// l'agrandir n'y gagnerait rien.
        case notNeeded
        /// Coupé : trop lent sur cet appareil (médiane mesurée, en ms).
        case tooSlow(ms: Double)
        /// Coupé : MetalFX n'est pas là ou refuse ce format.
        case unavailable
    }

    public var state: State
    /// Coût médian du dessin d'une image (nil : pas encore mesuré).
    public var gpuMs: Double?

    public init(state: State, gpuMs: Double?) {
        self.state = state
        self.gpuMs = gpuMs
    }
}

/// L'agrandissement est possible sur cet appareil (MetalFX là, et la puce
/// graphique le prend) : sinon, les réglages de la console ne le proposent pas.
public enum Upscaling {
    public static let available: Bool = {
        #if canImport(MetalFX)
        if #available(macOS 13.0, iOS 16.0, tvOS 27.2, *), let device = MTLCreateSystemDefaultDevice() {
            return MTLFXSpatialScalerDescriptor.supportsDevice(device)
        }
        #endif
        return false
    }()
}

/// La règle du cœur (`kybernow_core::upscale`), une par session ou par partie,
/// pour tous ses écrans : la puce graphique est la même. Tous les fils.
public final class UpscaleRule: @unchecked Sendable {
    private let rule: OpaquePointer

    /// Où se retiennent les coupures, d'une session à l'autre (`[String]`, les profils).
    nonisolated(unsafe) static var memory = UserDefaults.standard
    static let memoryKey = "kybernow.upscale.cut"
    /// L'appareil est sur batterie : éteint tant que la personne n'a rien choisi.
    /// Sur iPhone et iPad, donné par l'app. Tous les fils.
    public nonisolated(unsafe) static var onBattery: () -> Bool = {
        #if os(macOS)
        guard let info = IOPSCopyPowerSourcesInfo()?.takeRetainedValue() else { return false }
        return IOPSGetProvidingPowerSourceType(info)?.takeUnretainedValue() as String? == kIOPSBatteryPowerValue
        #else
        return false
        #endif
    }

    private let lock = NSLock()
    private var profile = ""
    /// Cette session peut retenir sa coupure : rien n'a été choisi.
    private var keeps = false

    /// Sous `cutsLock` : une session et les réglages changent la même liste.
    private static let cutsLock = NSLock()

    private static func cuts<T>(_ body: (inout Set<String>) -> T) -> T {
        cutsLock.lock()
        defer { cutsLock.unlock() }
        let before = Set(memory.stringArray(forKey: memoryKey) ?? [])
        var now = before
        let out = body(&now)
        if now != before { memory.set(now.sorted(), forKey: memoryKey) }
        return out
    }

    /// Cet appareil n'a pas suivi dans ce profil, sans que rien ait été choisi.
    public static func isCut(_ profile: String) -> Bool { cuts { $0.contains(profile) } }

    /// La personne allume l'agrandissement, session ouverte ou non.
    public static func forget(_ profile: String) { cuts { _ = $0.remove(profile) } }

    /// L'agrandissement vient de se couper : à dire une fois (fil du GPU).
    var onCut: (() -> Void)?

    /// `console` : il se coupe plus tôt, selon la cadence de l'image.
    public init(console: Bool = false) {
        rule = console ? kn_upscale_new_console() : kn_upscale_new()
        if !Upscaling.available { kn_upscale_unavailable(rule) }
    }

    deinit { kn_upscale_free(rule) }

    /// Allumé pour cet ordinateur ? `choice` : ce que la personne a choisi, et qui
    /// gagne toujours ; nil tant qu'elle n'a rien touché. D'office, éteint en
    /// profil Jeu, sur batterie, et là où cet appareil n'a pas suivi. `base` : le
    /// profil dont part « Personnalisé » ; inconnu, éteint. Une console
    /// (« console ») ne regarde pas la batterie.
    public static func on(choice: Bool?, profile: String?, base: String?) -> Bool {
        kn_upscale_on(choice.map { $0 ? 1 : 0 } ?? -1, profile, base, profile != "console" && onBattery(), isCut(profile ?? base ?? ""))
    }

    /// Pourquoi il est éteint sans que la personne l'ait choisi, pour les
    /// réglages ; `cut` : il s'est coupé tout seul. nil : rien ne le retient.
    public static func held(choice: Bool?, profile: String?, base: String?) -> (help: String, cut: Bool)? {
        guard choice == nil else { return nil }
        let cut = isCut(profile ?? base ?? "")
        guard let t = kn_upscale_held(-1, profile, base, profile != "console" && onBattery(), cut) else { return nil }
        defer { kn_string_free(t) }
        return (String(cString: t), cut)
    }

    /// « Coupé tout seul : … », l'aide d'un réglage coupé pendant cette session.
    public static var cutHelp: String {
        guard let t = kn_upscale_held(-1, "console", nil, false, true) else { return "" }
        defer { kn_string_free(t) }
        return String(cString: t)
    }

    /// nil : éteint.
    public func set(_ s: UpscaleSettings?) {
        lock.lock()
        defer { lock.unlock() }
        kn_upscale_set(rule, s != nil, UInt8(((s?.sharpness ?? 0) * 100).rounded()))
        (profile, keeps) = (s?.profile ?? profile, s.map { !$0.chosen } ?? false)
    }

    /// La personne vient de le rallumer elle-même : une coupure s'efface. Jamais
    /// pour un changement de profil.
    public func retry() {
        lock.lock()
        defer { lock.unlock() }
        Self.forget(profile)
        kn_upscale_retry(rule)
    }

    /// Il s'est coupé pendant ce dessin : retenu si rien n'a été choisi, sans quoi
    /// les mêmes secondes lentes reviendraient à chaque session. Sur batterie, la
    /// puce ralentit : rien à retenir.
    private func remember() {
        lock.lock()
        defer { lock.unlock() }
        guard keeps, !profile.isEmpty, !Self.onBattery() else { return }
        Self.cuts { _ = $0.insert(profile) }
    }

    enum Draw: Equatable { case plain, wait(Double), sharp(Float) }

    func picture(screen: Int, source: (Int, Int), shown: (Int, Int)) -> Draw {
        func side(_ v: Int) -> UInt32 { UInt32(clamping: v) }
        let d = kn_upscale_picture(rule, side(screen), CACurrentMediaTime(), side(source.0), side(source.1), side(shown.0), side(shown.1))
        return switch d.how {
        case UInt32(KN_UPSCALE_DRAW_SHARP): .sharp(d.sharpness)
        case UInt32(KN_UPSCALE_DRAW_WAIT): .wait(d.wait)
        default: .plain
        }
    }

    /// Une image vient d'être agrandie, en `ms` de puce graphique, sans la barre
    /// ni les panneaux : ne rien dire tant qu'une surface est ouverte, ni pour
    /// une image gardée (`Upscaler.holds`).
    func drawn(ms: Double) {
        let before = kn_upscale_is_cut(rule), told = kn_upscale_drawn(rule, CACurrentMediaTime(), ms)
        if !before, kn_upscale_is_cut(rule) { remember() }
        if told {
            KyberLog.video.notice("agrandissement coupé : \(String(format: "%.1f", ms), privacy: .public) ms par image, l'appareil ne suit pas")
            onCut?()
        }
    }

    #if DEBUG
    /// Démonstration : du 1080p sur un écran 4K ; `cut` : l'appareil ne suit pas.
    /// Rend la netteté du dessin (nil : étiré).
    @discardableResult
    public func demo(cut: Bool = false) -> Float? {
        let draw = picture(screen: 0, source: (1920, 1080), shown: (3840, 2160))
        if cut { for i in 0..<400 { _ = kn_upscale_drawn(rule, Double(i) / 60, 14) } }
        return if case let .sharp(s) = draw { s } else { nil }
    }
    #endif

    /// MetalFX refuse ces images.
    func refused() { kn_upscale_unavailable(rule) }

    func forget(screen: Int) { kn_upscale_forget(rule, UInt32(clamping: screen)) }

    /// Où en est l'agrandissement d'un écran ; nil : coupé par la personne, ou
    /// pas encore d'image.
    public func report(screen: Int = 0) -> UpscaleReport? {
        let s = kn_upscale_state(rule, UInt32(clamping: screen)), ms = s.ms > 0 ? s.ms : nil
        return switch s.kind {
        case UInt32(KN_UPSCALE_ACTIVE): UpscaleReport(state: .active(width: Int(s.width), height: Int(s.height)), gpuMs: ms)
        case UInt32(KN_UPSCALE_FITS), UInt32(KN_UPSCALE_NEAR): UpscaleReport(state: .notNeeded, gpuMs: nil)
        case UInt32(KN_UPSCALE_TOO_SLOW): UpscaleReport(state: .tooSlow(ms: s.ms), gpuMs: ms)
        case UInt32(KN_UPSCALE_UNAVAILABLE): UpscaleReport(state: .unavailable, gpuMs: nil)
        default: nil
        }
    }

    /// L'aide sous le réglage, dans la langue de l'app ; nil : ne pas le proposer.
    public func help(screen: Int = 0, window: Bool) -> String? {
        guard let t = kn_upscale_text(rule, UInt32(clamping: screen), window) else { return nil }
        defer { kn_string_free(t) }
        return String(cString: t)
    }

    /// Pourquoi une image de cette taille ne serait pas agrandie sur cet
    /// écran ; nil : elle le serait.
    public static func pointless(width: Int, height: Int, on screen: (width: Int, height: Int)) -> String? {
        guard let t = kn_upscale_plan(UInt32(clamping: width), UInt32(clamping: height), UInt32(clamping: screen.width), UInt32(clamping: screen.height)) else { return nil }
        defer { kn_string_free(t) }
        return String(cString: t)
    }

    /// « L'agrandissement s'est coupé : … »
    public static var cutNotice: String {
        guard let t = kn_upscale_cut_notice() else { return "" }
        defer { kn_string_free(t) }
        return String(cString: t)
    }
}

/// Réglages de la passe de netteté (passe 3), lus par le nuanceur.
struct UpscalerSharpenUniforms {
    /// 0 : coupée ; 1 : la plus forte (RCAS à 0 stop).
    var sharpness: Float
    /// Valeurs au-delà de 1 (lumière linéaire) : crête locale.
    var hdr: Int32
    /// Coin haut gauche de la zone d'affichage, en pixels du tampon.
    var origin: SIMD2<Int32>
}

extension VideoRenderer.ColorConversion {
    /// Les mêmes couleurs à l'écran : l'image déjà convertie reste bonne.
    func same(as o: Self) -> Bool {
        matrix == o.matrix && offset == o.offset && mode == o.mode && headroom == o.headroom && white == o.white && peak == o.peak
    }
}

#if canImport(MetalFX)
@available(macOS 13.0, iOS 16.0, tvOS 27.2, *)
final class Upscaler {
    private let device: MTLDevice
    private let library: MTLLibrary?
    private var sharpenPipelines: [MTLPixelFormat: MTLRenderPipelineState] = [:]
    private var scaler: MTLFXSpatialScaler?
    private var key: Key?
    private var input: MTLTexture?
    private var output: MTLTexture?
    /// Formats que MetalFX refuse (un échec n'est pas retenté à chaque image).
    private var refused = Set<MTLPixelFormat>()

    private struct Key: Equatable {
        var format: MTLPixelFormat
        var inW: Int, inH: Int, outW: Int, outH: Int
        var hdr: Bool
    }

    struct Textures {
        let input: MTLTexture
        let output: MTLTexture
        let scaler: MTLFXSpatialScaler
        let sharpen: MTLRenderPipelineState
    }

    init?(device: MTLDevice) {
        guard MTLFXSpatialScalerDescriptor.supportsDevice(device) else { return nil }
        self.device = device
        do {
            library = try device.makeLibrary(source: Self.shader, options: nil)
        } catch {
            KyberLog.video.error("netteté de l'agrandissement : \(error.localizedDescription, privacy: .public)")
            library = nil
        }
    }

    // MARK: L'image agrandie, gardée
    //
    // Une barre qui s'anime sur une vidéo immobile redessine l'écran sans que
    // l'image change : les passes 1 et 2 (3 ms en 4K) ne se refont pas. Dans
    // l'ordre, sur le fil de rendu : `prepare`, puis, si `holds` est faux, les
    // deux passes et `keep` ; la passe 3 ensuite, dans tous les cas.

    /// L'image que portent les textures et ses couleurs. Elle est tenue : le
    /// décodeur ne réemploie pas sa mémoire pour une autre tant qu'elle est là.
    private var held: (image: CVPixelBuffer, color: VideoRenderer.ColorConversion)?

    /// Les textures de `prepare` portent déjà cette image, avec ces couleurs :
    /// rien à refaire que la passe 3. La même image, c'est le même tampon.
    func holds(_ image: CVPixelBuffer, color: VideoRenderer.ColorConversion) -> Bool {
        held.map { $0.image === image && $0.color.same(as: color) } ?? false
    }

    /// Les passes 1 et 2 de cette image viennent d'entrer dans une commande, qui
    /// sera envoyée. Sinon, `forget`.
    func keep(_ image: CVPixelBuffer, color: VideoRenderer.ColorConversion) { held = (image, color) }

    /// La commande n'est pas partie, ou l'agrandissement s'arrête : les textures
    /// ne valent plus rien, et l'image n'est plus tenue.
    func forget() { held = nil }

    /// L'image agrandie, sans la netteté ni les bandes noires, à la taille
    /// affichée ; nil : aucune. Privée, lisible par un nuanceur avec un
    /// échantillonneur, dans une commande de la même file : le flou d'une
    /// surface peut la lire. Dans le format et les couleurs de la couche.
    var enlarged: MTLTexture? { held == nil ? nil : output }

    /// Les textures et le scaler pour cette taille (refaits si elle change).
    /// `hdr` : valeurs au-delà de 1 (couche en lumière linéaire).
    func prepare(format: MTLPixelFormat, input inW: Int, _ inH: Int, output outW: Int, _ outH: Int, hdr: Bool) -> Textures? {
        guard !refused.contains(format), let sharpen = sharpenPipeline(format) else { return nil }
        let wanted = Key(format: format, inW: inW, inH: inH, outW: outW, outH: outH, hdr: hdr)
        if key != wanted || scaler == nil {
            scaler = nil
            held = nil
            let d = MTLFXSpatialScalerDescriptor()
            d.colorTextureFormat = format
            d.outputTextureFormat = format
            d.inputWidth = inW
            d.inputHeight = inH
            d.outputWidth = outW
            d.outputHeight = outH
            d.colorProcessingMode = hdr ? .hdr : .perceptual
            guard let s = d.makeSpatialScaler(device: device) else {
                KyberLog.video.error("MetalFX refuse \(inW)×\(inH) → \(outW)×\(outH) en format \(format.rawValue) : filtre bilinéaire")
                refused.insert(format)
                return nil
            }
            let i = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: format, width: inW, height: inH, mipmapped: false)
            i.usage = s.colorTextureUsage.union(.renderTarget)
            i.storageMode = .private
            let o = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: format, width: outW, height: outH, mipmapped: false)
            o.usage = s.outputTextureUsage.union(.shaderRead)
            o.storageMode = .private
            guard let it = device.makeTexture(descriptor: i), let ot = device.makeTexture(descriptor: o) else { return nil }
            s.colorTexture = it
            s.outputTexture = ot
            s.inputContentWidth = inW
            s.inputContentHeight = inH
            scaler = s
            input = it
            output = ot
            if key?.inW != inW || key?.inH != inH || key?.outW != outW || key?.outH != outH {
                KyberLog.video.notice("agrandissement MetalFX : \(inW)×\(inH) → \(outW)×\(outH)\(hdr ? ", HDR" : "", privacy: .public)")
            }
            key = wanted
        }
        guard let scaler, let input, let output else { return nil }
        return Textures(input: input, output: output, scaler: scaler, sharpen: sharpen)
    }

    private func sharpenPipeline(_ format: MTLPixelFormat) -> MTLRenderPipelineState? {
        if let p = sharpenPipelines[format] { return p }
        guard let library else { return nil }
        let desc = MTLRenderPipelineDescriptor()
        desc.vertexFunction = library.makeFunction(name: "kn_up_vertex")
        desc.fragmentFunction = library.makeFunction(name: "kn_up_sharpen")
        desc.colorAttachments[0].pixelFormat = format
        do {
            let p = try device.makeRenderPipelineState(descriptor: desc)
            sharpenPipelines[format] = p
            return p
        } catch {
            KyberLog.video.error("netteté de l'agrandissement : \(error.localizedDescription, privacy: .public)")
            return nil
        }
    }

    typealias SharpenUniforms = UpscalerSharpenUniforms

    /// RCAS (FidelityFX, AMD, licence MIT), sur l'image agrandie lue pixel à
    /// pixel (la zone d'affichage a sa taille exacte). En lumière linéaire,
    /// la crête prise est la plus forte des voisines (au moins 1).
    private static let shader = """
    #include <metal_stdlib>
    using namespace metal;

    struct UpOut { float4 position [[position]]; };
    struct Sharpen { float sharpness; int hdr; int2 origin; };

    vertex UpOut kn_up_vertex(uint id [[vertex_id]]) {
        float2 p = float2((id << 1) & 2, id & 2);
        UpOut out;
        out.position = float4(p * 2.0 - 1.0, 0.0, 1.0);
        return out;
    }

    fragment float4 kn_up_sharpen(UpOut in [[stage_in]],
                                  texture2d<float, access::read> img [[texture(0)]],
                                  constant Sharpen &u [[buffer(0)]]) {
        int2 size = int2(img.get_width(), img.get_height());
        int2 p = clamp(int2(in.position.xy) - u.origin, int2(0), size - 1);
        float3 e = img.read(uint2(p)).rgb;
        if (u.sharpness <= 0.0) { return float4(e, 1.0); }
        float3 b = img.read(uint2(clamp(p + int2(0, -1), int2(0), size - 1))).rgb;
        float3 d = img.read(uint2(clamp(p + int2(-1, 0), int2(0), size - 1))).rgb;
        float3 f = img.read(uint2(clamp(p + int2(1, 0), int2(0), size - 1))).rgb;
        float3 h = img.read(uint2(clamp(p + int2(0, 1), int2(0), size - 1))).rgb;
        float3 mn4 = min(min(b, d), min(f, h));
        float3 mx4 = max(max(b, d), max(f, h));
        float peak = u.hdr != 0 ? max(1.0, max(max(mx4.r, mx4.g), mx4.b)) : 1.0;
        float3 hitMin = mn4 / (4.0 * mx4 + 1e-5);
        float3 hitMax = (peak - mx4) / (4.0 * mn4 - 4.0 * peak - 1e-5);
        float3 lobeRGB = max(-hitMin, hitMax);
        const float limit = 0.25 - 1.0 / 16.0;
        float lobe = max(-limit, min(max(max(lobeRGB.r, lobeRGB.g), lobeRGB.b), 0.0)) * u.sharpness;
        float3 c = (lobe * (b + d + f + h) + e) / (4.0 * lobe + 1.0);
        return float4(max(c, 0.0), 1.0);
    }
    """
}
#endif
