// Le niveau fixe (docs/plongee.md, « Repli ») : le bloc fermé en images, puis un
// fondu vers la dernière image de l'ordinateur. Des couches de Core Animation :
// ni Metal, ni textures. Sur le fil du bloc seulement.

import CoreGraphics
import KyberNowBlock
import QuartzCore

final class CrystalBlockStill {
    let layer = CALayer()
    /// Où la session montre la vidéo ; sinon l'image remplit la surface.
    var stage: CGRect?
    private let assets: CrystalBlockLibrary.Assets
    private let back = CALayer(), plaster = CALayer(), off = CALayer(), crystal = CALayer(), front = CALayer()
    private var shown: [String] = []

    init(_ assets: @escaping CrystalBlockLibrary.Assets) {
        self.assets = assets
        layer.masksToBounds = true
        for l in [back, plaster, off, crystal, front] { layer.addSublayer(l) }
        front.masksToBounds = true
    }

    /// Un changement de couches sans animation, appliqué tout de suite, hors du fil de l'interface.
    static func quietly(_ body: () -> Void) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        body()
        CATransaction.commit()
        CATransaction.flush()
    }

    func setPicture(_ image: CGImage?) {
        Self.quietly { back.contents = image; front.contents = image }
    }

    func show(_ f: KnBlockFrame, _ look: CrystalBlockEngine.Look, _ place: KnBlockPlace, _ size: CGSize, veil: Float, gone: Bool) {
        var f = f
        let names = look.names(live: false)
        Self.quietly {
            if shown != names {
                shown = names
                for (l, i) in [(plaster, 3), (crystal, 4), (off, 7)] { l.contents = CrystalBlockLibrary.image(names[i], assets) }
            }
            layer.superlayer?.isHidden = gone
            layer.opacity = f.cover
            layer.frame = CGRect(origin: .zero, size: size)
            layer.backgroundColor = look.dark ? CGColor(srgbRed: 5 / 255, green: 7 / 255, blue: 10 / 255, alpha: 1) : CGColor(srgbRed: 242 / 255, green: 245 / 255, blue: 246 / 255, alpha: 1)
            back.frame = layer.bounds
            back.contentsGravity = .resizeAspectFill
            back.opacity = veil
            let s = place.side * (look.stele ? 0.8 : 1), alive = f.n.7
            for l in [plaster, off, crystal] { l.frame = CGRect(x: place.x - s / 2, y: place.y - s / 2, width: s, height: s) }
            crystal.opacity = alive
            plaster.opacity = 0.5 + 0.5 * alive
            front.frame = stage ?? layer.bounds
            front.contentsGravity = stage == nil ? .resizeAspectFill : .resizeAspect
            front.backgroundColor = stage == nil || front.contents == nil ? nil : CGColor(gray: 0, alpha: 1)
            front.opacity = kn_block_still_picture(&f)
        }
    }
}
