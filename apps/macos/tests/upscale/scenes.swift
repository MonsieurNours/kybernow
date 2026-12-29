// Pages et images de l'essai : dessinées à la taille de l'écran (la
// référence) et à la taille reçue, à la même mise en page, puis converties
// comme VideoToolbox les donne.
import AppKit
import CoreVideo
import VideoToolbox

struct Page {
    let width: Int, height: Int
    /// BGRA, une ligne après l'autre.
    var pixels: [UInt8]

    /// Luminance BT.709, de 0 à 255.
    var luma: [Float] {
        var out = [Float](repeating: 0, count: width * height)
        for i in 0..<out.count {
            out[i] = 0.0722 * Float(pixels[i * 4]) + 0.7152 * Float(pixels[i * 4 + 1]) + 0.2126 * Float(pixels[i * 4 + 2])
        }
        return out
    }
}

enum Scene: String, CaseIterable {
    case page, code, bureau, jeu, jeu2

    var isText: Bool { self == .page || self == .code || self == .bureau }

    /// `density` : pixels par point.
    func draw(width: Int, height: Int, density: Double) -> Page {
        var pixels = [UInt8](repeating: 0, count: width * height * 4)
        pixels.withUnsafeMutableBytes { raw in
            let c = CGContext(data: raw.baseAddress, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
                              space: CGColorSpace(name: CGColorSpace.sRGB)!,
                              bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)!
            c.interpolationQuality = .high
            guard isText else {
                let path = "docs/refonte-0.90/cristal/img/\(rawValue).webp"
                guard let image = NSImage(contentsOfFile: path)?.cgImage(forProposedRect: nil, context: nil, hints: nil) else { fatalError("image absente : \(path)") }
                c.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
                return
            }
            c.translateBy(x: 0, y: CGFloat(height))
            c.scaleBy(x: density, y: -density)
            NSGraphicsContext.current = NSGraphicsContext(cgContext: c, flipped: true)
            write(Double(width) / density, Double(height) / density)
        }
        return Page(width: width, height: height, pixels: pixels)
    }

    private static let words = "session image ordinateur réglage fenêtre return const struct le la de et pour dans une débit écran async fn let mut if else valeur texte qui reste net petit mot".split(separator: " ").map(String.init)

    private func write(_ w: Double, _ h: Double) {
        var seed: UInt32 = 77
        func next(_ n: Int) -> Int { seed = seed &* 1_103_515_245 &+ 12345; return Int((seed >> 12) & 0xFFFFF) % n }
        func rect(_ x: Double, _ y: Double, _ w: Double, _ h: Double, _ c: NSColor) { c.setFill(); NSRect(x: x, y: y, width: w, height: h).fill() }
        func grey(_ v: Double) -> NSColor { NSColor(srgbRed: v, green: v, blue: v * 1.02, alpha: 1) }
        func text(_ s: String, _ x: Double, _ y: Double, _ size: Double, _ c: NSColor, mono: Bool = false) {
            (s as NSString).draw(at: NSPoint(x: x, y: y), withAttributes: [
                .font: mono ? NSFont.monospacedSystemFont(ofSize: size, weight: .regular) : NSFont.systemFont(ofSize: size), .foregroundColor: c,
            ])
        }
        func line(_ n: Int) -> String { (0..<n).map { _ in Self.words[next(Self.words.count)] }.joined(separator: " ") }
        switch self {
        case .page:
            rect(0, 0, w, h, .white)
            rect(0, 0, 220, h, grey(0.95))
            for i in 0..<Int(h / 24) { text(line(2), 16, 12 + Double(i) * 24, 12, grey(0.3)) }
            for i in 0..<Int(h / 19) { text(line(max(4, Int(w / 80))), 250, 10 + Double(i) * 19, 13, i % 7 == 0 ? NSColor(srgbRed: 0, green: 0.35, blue: 0.8, alpha: 1) : grey(0.08)) }
        case .code:
            rect(0, 0, w, h, NSColor(srgbRed: 0.118, green: 0.122, blue: 0.149, alpha: 1))
            let colours = [(0.86, 0.87, 0.89), (0.78, 0.47, 0.87), (0.38, 0.69, 0.94), (0.6, 0.76, 0.47), (0.88, 0.42, 0.46)].map { NSColor(srgbRed: $0.0, green: $0.1, blue: $0.2, alpha: 1) }
            for i in 0..<Int(h / 18) {
                var x = 30 + Double(next(4)) * 22
                while x < w - 120 { let s = line(1); text(s, x, 8 + Double(i) * 18, 12, colours[next(5)], mono: true); x += Double(s.count + 1) * 7.3 }
            }
        default:
            NSGradient(starting: NSColor(srgbRed: 0.24, green: 0.35, blue: 0.6, alpha: 1), ending: NSColor(srgbRed: 0.86, green: 0.6, blue: 0.43, alpha: 1))!
                .draw(in: NSRect(x: 0, y: 0, width: w, height: h), angle: 60)
            for i in 0..<4 {
                let x = 60 + Double(i) * w / 5, y = 70 + Double(i) * 60
                rect(x, y, w * 0.4, h * 0.5, grey(0.96)); rect(x, y, w * 0.4, 28, grey(0.88))
                for l in 0..<Int(h * 0.5 / 20 - 2) { text(line(8), x + 14, y + 40 + Double(l) * 20, 13, grey(0.12)) }
            }
        }
    }
}

/// L'image telle que le décodeur la donne : NV12, plage vidéo, BT.709.
func buffer(_ page: Page) -> CVPixelBuffer {
    var out: CVPixelBuffer?
    let attributes = [kCVPixelBufferIOSurfacePropertiesKey: [:], kCVPixelBufferMetalCompatibilityKey: true] as CFDictionary
    CVPixelBufferCreate(nil, page.width, page.height, kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange, attributes, &out)
    let b = out!
    CVPixelBufferLockBaseAddress(b, [])
    let y = CVPixelBufferGetBaseAddressOfPlane(b, 0)!.assumingMemoryBound(to: UInt8.self), yRow = CVPixelBufferGetBytesPerRowOfPlane(b, 0)
    let c = CVPixelBufferGetBaseAddressOfPlane(b, 1)!.assumingMemoryBound(to: UInt8.self), cRow = CVPixelBufferGetBytesPerRowOfPlane(b, 1)
    let luma = page.luma
    page.pixels.withUnsafeBufferPointer { p in
        for j in 0..<page.height { for i in 0..<page.width { y[j * yRow + i] = UInt8((16 + luma[j * page.width + i] * 219 / 255).rounded()) } }
        for j in 0..<page.height / 2 {
            for i in 0..<page.width / 2 {
                var blue: Float = 0, red: Float = 0
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let k = (2 * j + dy) * page.width + 2 * i + dx
                    blue += (Float(p[k * 4]) - luma[k]) / 1.8556; red += (Float(p[k * 4 + 2]) - luma[k]) / 1.5748
                }
                c[j * cRow + 2 * i] = UInt8(max(16, min(240, 128 + blue / 4 * 224 / 255))); c[j * cRow + 2 * i + 1] = UInt8(max(16, min(240, 128 + red / 4 * 224 / 255)))
            }
        }
    }
    CVPixelBufferUnlockBaseAddress(b, [])
    for (k, v) in [(kCVImageBufferYCbCrMatrixKey, kCVImageBufferYCbCrMatrix_ITU_R_709_2), (kCVImageBufferColorPrimariesKey, kCVImageBufferColorPrimaries_ITU_R_709_2),
                   (kCVImageBufferTransferFunctionKey, kCVImageBufferTransferFunction_ITU_R_709_2)] { CVBufferSetAttachment(b, k, v, .shouldPropagate) }
    return b
}

/// L'image passée par l'encodeur de la Station Mac (HEVC, `mbps` à 60 images
/// par seconde), `times` fois de suite.
func compressed(_ source: CVPixelBuffer, mbps: Double, times: Int = 8) -> CVPixelBuffer {
    final class Box { var decoder: VTDecompressionSession?; var last: CVPixelBuffer? }
    let box = Box(), w = Int32(CVPixelBufferGetWidth(source)), h = Int32(CVPixelBufferGetHeight(source))
    var made: VTCompressionSession?
    VTCompressionSessionCreate(allocator: nil, width: w, height: h, codecType: kCMVideoCodecType_HEVC, encoderSpecification: nil, imageBufferAttributes: nil,
                               compressedDataAllocator: nil, outputCallback: nil, refcon: nil, compressionSessionOut: &made)
    let session = made!
    for (k, v) in [(kVTCompressionPropertyKey_RealTime, true as CFTypeRef), (kVTCompressionPropertyKey_AllowFrameReordering, false as CFTypeRef),
                   (kVTCompressionPropertyKey_ExpectedFrameRate, 60 as CFTypeRef), (kVTCompressionPropertyKey_AverageBitRate, Int(mbps * 1e6) as CFTypeRef)] {
        VTSessionSetProperty(session, key: k, value: v)
    }
    for i in 0..<times {
        VTCompressionSessionEncodeFrame(session, imageBuffer: source, presentationTimeStamp: CMTime(value: Int64(i), timescale: 60), duration: .invalid, frameProperties: nil, infoFlagsOut: nil) { _, _, sample in
            guard let sample, let format = CMSampleBufferGetFormatDescription(sample) else { return }
            if box.decoder == nil {
                let wanted = [kCVPixelBufferPixelFormatTypeKey: kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange, kCVPixelBufferMetalCompatibilityKey: true] as CFDictionary
                VTDecompressionSessionCreate(allocator: nil, formatDescription: format, decoderSpecification: nil, imageBufferAttributes: wanted, outputCallback: nil, decompressionSessionOut: &box.decoder)
            }
            VTDecompressionSessionDecodeFrame(box.decoder!, sampleBuffer: sample, flags: [], infoFlagsOut: nil) { _, _, image, _, _ in if let image { box.last = image } }
        }
        VTCompressionSessionCompleteFrames(session, untilPresentationTimeStamp: .invalid)
    }
    return box.last!
}

/// Ce que l'œil voit, face à la même page dessinée à la taille de l'écran.
struct Quality {
    /// Bruit sur les lettres et les contours (dB), ressemblance (0 à 1).
    var psnr: Double, ssim: Double
    /// Force des contours face à la référence (1 : la même).
    var edges: Double
    /// Ce qui dépasse les valeurs voisines de la référence : le liseré.
    var halo: Double
}

func quality(_ got: [Float], _ want: Page) -> Quality {
    let w = want.width, h = want.height, r = want.luma
    var error = 0.0, similar = 0.0, edgeWant = 0.0, edgeGot = 0.0, halo = 0.0, blocks = 0.0
    for by in stride(from: 8, to: h - 16, by: 8) {
        for bx in stride(from: 8, to: w - 16, by: 8) {
            var low: Float = 255, high: Float = 0, a = 0.0, b = 0.0, aa = 0.0, bb = 0.0, ab = 0.0, e = 0.0, g1 = 0.0, g2 = 0.0, over = 0.0
            for y in by..<by + 8 { for x in bx..<bx + 8 { let v = r[y * w + x]; low = min(low, v); high = max(high, v) } }
            guard high - low > 38 else { continue }
            for y in by..<by + 8 {
                for x in bx..<bx + 8 {
                    let i = y * w + x, p = Double(r[i]), q = Double(got[i])
                    a += p; b += q; aa += p * p; bb += q * q; ab += p * q; e += (p - q) * (p - q)
                    g1 += abs(p - Double(r[i + 1])) + abs(p - Double(r[i + w])); g2 += abs(q - Double(got[i + 1])) + abs(q - Double(got[i + w]))
                    var lo = r[i], hi = r[i]
                    for dy in -2...2 { for dx in -2...2 { let v = r[i + dy * w + dx]; lo = min(lo, v); hi = max(hi, v) } }
                    over += max(0, q - Double(hi), Double(lo) - q)
                }
            }
            a /= 64; b /= 64
            let va = aa / 64 - a * a, vb = bb / 64 - b * b, cv = ab / 64 - a * b
            similar += (2 * a * b + 6.5) * (2 * cv + 58.5) / ((a * a + b * b + 6.5) * (va + vb + 58.5))
            error += e; edgeWant += g1; edgeGot += g2; halo += over / 64; blocks += 1
        }
    }
    return Quality(psnr: 10 * log10(255 * 255 / (error / (blocks * 64))), ssim: similar / blocks, edges: edgeGot / edgeWant, halo: halo / blocks)
}
