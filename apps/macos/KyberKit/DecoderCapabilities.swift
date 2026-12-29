// Ce que la machine sait décoder en matériel, mesuré une fois au lancement.
//
// VideoToolbox dit si un codec est décodé en matériel, mais pas pour le
// 4:4:4 : on décode pour de bon une petite image HEVC 4:4:4 (64 × 64), en
// exigeant le décodeur matériel. Ainsi l'app ne propose que ce que la
// machine affiche sans peine, sur n'importe quel Mac, iPhone, iPad ou
// Apple TV (le même code sert partout). PyroWave, décodé par le GPU, est
// vérifié de même : une image de test décodée et relue.

import CoreMedia
import Foundation
import VideoToolbox

public struct DecoderCapabilities: Sendable {
    public let h264: Bool
    public let hevc: Bool
    /// HEVC 4:4:4 décodé en matériel (texte net, le profil Bureau et Max).
    public let hevc444: Bool
    /// AV1 en matériel (puces M3 et suivantes). Sans lui, l'app ne propose
    /// pas l'AV1.
    public let av1: Bool
    /// HEVC Main 10 décodé en matériel (HDR, docs/hdr.md).
    public let hevc10: Bool
    /// PyroWave décodé sur le GPU (docs/pyrowave.md) : GPU Apple7 et
    /// suivants (A14, M1), vérifié en décodant une image de test.
    public let pyrowave: Bool

    /// L'appareil décode le HDR : HEVC Main 10, ou AV1 (les décodeurs AV1
    /// d'Apple lisent le profil Main, 10 bits compris) ; le rendu sait
    /// l'afficher partout (`VideoRenderer`, chaîne HDR). `Capabilities.hdr` du cœur.
    public var hdr: Bool {
        #if DEBUG && targetEnvironment(simulator)
        // Le simulateur n'a pas de décodeur matériel : `-hdrScreen YES` le compte comme HDR (captures).
        if HDRDisplay.forced == true { return true }
        #endif
        return hevc10 || av1
    }

    public static let current = DecoderCapabilities.probe()

    /// À appeler au lancement, hors du fil principal : sonde les décodeurs
    /// (20 à 80 ms, dont le décodage 4:4:4 ; PyroWave compile ses pipelines,
    /// voir docs/pyrowave.md) et compile le pipeline Metal du
    /// rendu (30 à 150 ms), pour que ni l'accueil ni le premier flux
    /// n'attendent.
    public static func prepare() {
        _ = current
        VideoRenderer.warmUp()
    }

    /// Résumé lisible pour les réglages.
    public var summary: String {
        var parts: [String] = []
        if hevc { parts.append(hevc444 ? String(localized: "HEVC (4:4:4 compris)", bundle: .kyberKit) : "HEVC") }
        if h264 { parts.append("H.264") }
        if av1 { parts.append("AV1") }
        if hdr { parts.append("HDR") }
        if pyrowave { parts.append("PyroWave") }
        return parts.isEmpty ? String(localized: "aucun décodeur matériel", bundle: .kyberKit) : parts.joined(separator: ", ")
    }

    /// Simulateur (sans la famille Apple7) : `-demoPyroWaveDecodes YES` le
    /// compte comme décodant PyroWave, pour voir l'interface (captures).
    private static var demoPyroWave: Bool {
        #if DEBUG && targetEnvironment(simulator)
        return UserDefaults.standard.bool(forKey: "demoPyroWaveDecodes")
        #else
        return false
        #endif
    }

    private static func probe() -> DecoderCapabilities {
        #if DEBUG && targetEnvironment(simulator)
        // La vitrine montre ce que lit un appareil ; un simulateur ne décode rien.
        let env = ProcessInfo.processInfo.environment
        if env["KYBERNOW_VITRINE"] != nil || env["KYBERNOW_VITRINE_SUITE"] != nil {
            return DecoderCapabilities(h264: true, hevc: true, hevc444: true, av1: false, hevc10: true, pyrowave: true)
        }
        #endif
        let caps = DecoderCapabilities(
            h264: VTIsHardwareDecodeSupported(kCMVideoCodecType_H264),
            hevc: VTIsHardwareDecodeSupported(kCMVideoCodecType_HEVC),
            hevc444: VTIsHardwareDecodeSupported(kCMVideoCodecType_HEVC) && decodes(sample444),
            av1: VTIsHardwareDecodeSupported(kCMVideoCodecType_AV1),
            hevc10: VTIsHardwareDecodeSupported(kCMVideoCodecType_HEVC) && decodes(sampleMain10),
            pyrowave: PyroWaveDecoder.probe() || demoPyroWave
        )
        KyberLog.video.notice("décodeurs matériels : \(caps.summary, privacy: .public)")
        return caps
    }

    /// Image grise HEVC Main 4:4:4 (Annex B : VPS, SPS, PPS, image IDR).
    private static let sample444 = Data(base64Encoded: "AAAAAUABDAH//wQIAAADAJ4oAAADAAAeugJAAAAAAUIBAQQIAAADAJ4oAAADAAAekAQQILLdSSZXgLQEAAADAAQAAAMABCAAAAABRAHBcoYMAiQAAAEoAa8FmP1cmYIz")!

    /// Image grise HEVC Main 10, 64 × 64, étiquetée BT.2020 / PQ (VPS, SPS, PPS, SEI, image IDR).
    private static let sampleMain10 = Data(base64Encoded: "AAAAAUABDAH//wIgAAADALAAAAMAAAMAHgvAkAAAAAFCAQECIAAAAwCwAAADAAADAB6gFCBBwY7YgL7kWRS/8ufxP6wFqBAQSAQAAAABRAHAcvBTJAAAAAFOAQUyR1ZK3FxMQz+U78URPNFDqAEAAAMAAQMAAAMAAQIAAIcACwAAAwAAAwAABZYMA5E/AQ3/////gAAAAAEoAa8QidDohj7/vF1EQwT8jSuHC0iQF7z6FHkWn9lT")!

    /// Décode pour de bon une image HEVC, en exigeant le décodeur matériel.
    private static func decodes(_ sample: Data) -> Bool {
        sample.withUnsafeBytes { raw -> Bool in
            let all = raw.bindMemory(to: UInt8.self)
            let nals = VideoDecoder.nalUnits(all)
            let sets = nals.filter { (32...34).contains(($0[0] >> 1) & 0x3F) }.map { Data($0) }
            let picture = nals.filter { !(32...34).contains(($0[0] >> 1) & 0x3F) }
            guard sets.count == 3, !picture.isEmpty,
                  let format = VideoDecoder.format(codec: .hevc, parameterSets: sets),
                  let session = VideoDecoder.makeSession(format: format, pixelFormat: nil, requireHardware: true),
                  let sample = VideoDecoder.sample(picture, format: format)
            else { return false }
            defer { VTDecompressionSessionInvalidate(session) }
            var ok = false
            let status = VTDecompressionSessionDecodeFrame(session, sampleBuffer: sample, flags: [], infoFlagsOut: nil) { status, _, image, _, _ in
                ok = status == noErr && image != nil
            }
            VTDecompressionSessionWaitForAsynchronousFrames(session)
            return status == noErr && ok
        }
    }
}
