// Une image ternie comme dans les maquettes : `grayscale(g) brightness(b)`,
// calculé sur les valeurs codées, au pixel près. Les filtres de SwiftUI
// n'arrivent pas au même gris. Le résultat est gardé avec l'image d'origine.

import CoreImage
import SwiftUI

enum KNPicture {
    private static let context = CIContext(options: [.workingColorSpace: NSNull(), .outputColorSpace: NSNull()])
    private static let made = NSMapTable<CGImage, NSMutableDictionary>.weakToStrongObjects()
    private static let lock = NSLock()

    static func dimmed(_ image: CGImage, gray g: CGFloat, brightness b: CGFloat) -> CGImage {
        let key = "\(g)|\(b)" as NSString
        return lock.withLock {
            if let i = made.object(forKey: image)?[key] { return i as! CGImage }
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
            let d = made.object(forKey: image) ?? NSMutableDictionary()
            d[key] = cg
            made.setObject(d, forKey: image)
            return cg
        }
    }
}
