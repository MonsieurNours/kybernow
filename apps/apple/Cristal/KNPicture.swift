// Une image ternie comme dans les maquettes : `grayscale(g) brightness(b)`,
// calculé sur les valeurs codées, au pixel près. Les filtres de SwiftUI
// n'arrivent pas au même gris. Le résultat est gardé avec l'image d'origine.

import CoreImage
import SwiftUI

enum KNPicture {
    private static let context = CIContext(options: [.workingColorSpace: NSNull(), .outputColorSpace: NSNull()])
    private static let made = NSMapTable<CGImage, NSMutableDictionary>.weakToStrongObjects()
    private static let lock = NSLock()

    /// Déjà faite ? Ne calcule jamais, n'attend jamais un calcul.
    static func ready(_ image: CGImage, gray g: CGFloat, brightness b: CGFloat) -> CGImage? {
        lock.withLock { made.object(forKey: image)?["\(g)|\(b)" as NSString].map { $0 as! CGImage } }
    }

    /// Lit toute l'image : hors du fil de l'interface (`KNDimmedPicture`).
    static func dimmed(_ image: CGImage, gray g: CGFloat, brightness b: CGFloat) -> CGImage {
        if let i = ready(image, gray: g, brightness: b) { return i }
        // Matrice de `grayscale()` (Filter Effects), puis la clarté en facteur.
        let k = 1 - g
        func row(_ r: CGFloat, _ gr: CGFloat, _ bl: CGFloat) -> CIVector { CIVector(x: r * b, y: gr * b, z: bl * b, w: 0) }
        let input = CIImage(cgImage: image, options: [.colorSpace: NSNull()])
        let out = input.applyingFilter("CIColorMatrix", parameters: [
            "inputRVector": row(0.2126 + 0.7874 * k, 0.7152 - 0.7152 * k, 0.0722 - 0.0722 * k),
            "inputGVector": row(0.2126 - 0.2126 * k, 0.7152 + 0.2848 * k, 0.0722 - 0.0722 * k),
            "inputBVector": row(0.2126 - 0.2126 * k, 0.7152 - 0.7152 * k, 0.0722 + 0.9278 * k),
        ])
        guard let cg = context.createCGImage(out, from: input.extent, format: .RGBA8, colorSpace: image.colorSpace ?? CGColorSpace(name: CGColorSpace.sRGB)!) else { return image }
        lock.withLock {
            let d = made.object(forKey: image) ?? NSMutableDictionary()
            d["\(g)|\(b)" as NSString] = cg
            made.setObject(d, forKey: image)
        }
        return cg
    }
}

/// Une image, telle quelle ou ternie. La ternie se calcule à part : la première
/// fois, sa place reste sombre un instant ; d'une teinte à l'autre, l'ancienne attend.
struct KNDimmedPicture: View {
    let image: CGImage
    let dim: (gray: CGFloat, brightness: CGFloat)?
    @State private var last: (of: CGImage, image: CGImage)?

    private struct Key: Equatable { let image: ObjectIdentifier; let gray, brightness: CGFloat? }

    private var shown: CGImage? {
        guard let dim else { return image }
        return KNPicture.ready(image, gray: dim.gray, brightness: dim.brightness) ?? (last?.of === image ? last?.image : nil)
    }

    var body: some View {
        ZStack {
            if let shown { Image(decorative: shown, scale: 1).resizable().interpolation(.high).aspectRatio(contentMode: .fill) } else { KN.color(0x10151C) }
        }
        .task(id: Key(image: ObjectIdentifier(image), gray: dim?.gray, brightness: dim?.brightness)) {
            // Montrée telle quelle, elle attend sa version ternie : rien ne clignote quand l'ordinateur s'éteint.
            guard let dim else { return last = (image, image) }
            let image = image
            let made = await Task.detached(priority: .userInitiated) { KNPicture.dimmed(image, gray: dim.gray, brightness: dim.brightness) }.value
            last = (image, made)
        }
    }
}
