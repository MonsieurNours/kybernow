// Rend les cas de référence avec le moteur Metal, et mesure le temps d'un rendu.
//   cas <références> <produits de brand/v3> <sortie> [largeur hauteur]
// Avec une taille : pas de rendu gardé, seulement les temps à cette taille.
import CoreGraphics
import Foundation
import ImageIO
import KyberNowBlock
import Metal
import UniformTypeIdentifiers

struct Reference: Decodable {
    struct Case: Decodable {
        struct Values: Decodable {
            let x, y, s, feu, ouv, vie, fond, voile: Double
            let part, fixe, image, lueur: Double?
            let images: Int?
            let forme: String?
            let teinte: String
            let jour: Bool
            let ptr: [Double]
        }
        let nom: String
        let textures: Int
        let valeurs: Values
    }
    let taille: [Int], entree: String, cas: [Case]
}

@main
struct Cas {
    static func main() throws {
        let a = CommandLine.arguments, refs = URL(fileURLWithPath: a[1]), products = URL(fileURLWithPath: a[2]), out = URL(fileURLWithPath: a[3])
        try FileManager.default.createDirectory(at: out, withIntermediateDirectories: true)
        let data = try JSONDecoder().decode(Reference.self, from: Data(contentsOf: refs.appendingPathComponent("reference.json")))
        let own = a.count < 6, W = own ? data.taille[0] : Int(a[4])!, H = own ? data.taille[1] : Int(a[5])!
        let L = Double(W), K = Double(H)
        let source = CGImageSourceCreateWithURL(refs.appendingPathComponent(data.entree) as CFURL, nil)!, image = CGImageSourceCreateImageAtIndex(source, 0, nil)!
        for size in [960, 480] {
            let e = CrystalBlockEngine(try CrystalBlockLibrary { name in
                for d in ["plongee/textures/\(size)", "plongee/images", "stele"] {
                    let u = products.appendingPathComponent("\(d)/\(name).webp")
                    if FileManager.default.fileExists(atPath: u.path) { return u }
                }
                return nil
            })
            if size == 960 { print(e.library.device.name, "\(W) × \(H)") }
            let picture = e.library.makePicture(image)!
            for c in data.cas where c.textures == size {
                let v = c.valeurs, stele = v.forme == "stele", tint: UInt8 = v.teinte == "glacier" ? 1 : stele ? 2 : 0
                let b = kn_block_new(stele ? 1 : 0, tint, !v.jour, KnBlockPlace(x: v.x * L, y: v.y * K, side: v.s * K / (stele ? 1 : 0.965)))
                defer { kn_block_free(b) }
                kn_block_set_surface(b, L, K, 1)
                kn_block_set_veil(b, v.voile)
                kn_block_set_pictures(b, v.images == 1)
                kn_block_set_fixed(b, v.fixe == 1)
                kn_block_set_part(b, v.part ?? 1, 0)
                kn_block_set_alive(b, v.vie == 1)
                kn_block_lean(b, v.ptr[0], v.ptr[1], true)
                kn_block_pose(b, v.feu, v.ouv)
                let has = v.fond > 0 || v.image == 1
                if has { kn_block_set_picture(b, Double(image.width), Double(image.height)) }
                e.setPicture(has ? picture : nil)
                var f = KnBlockFrame()
                kn_block_tick(b, 0, &f)
                f.fade = 0
                if v.fond == 0 { f.n.8 = 0 }
                if let p = v.lueur { f.n.32 = Float(p); f.n.33 = 1 }
                let look = CrystalBlockEngine.Look(stele: stele, glacier: v.teinte == "glacier", dark: !v.jour)
                try e.library.prepare(look, live: v.images != 1)
                let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: CrystalBlockLibrary.pixelFormat, width: Int(f.width), height: Int(f.height), mipmapped: false)
                d.usage = [.renderTarget, .shaderRead]
                let t = e.library.device.makeTexture(descriptor: d)!
                var times: [Double] = []
                for _ in 0 ..< 12 {
                    let c = try e.draw(f, look, to: t)!
                    c.waitUntilCompleted()
                    times.append((c.gpuEndTime - c.gpuStartTime) * 1000)
                }
                print(c.nom.padding(toLength: 24, withPad: " ", startingAt: 0), String(format: "%6.2f ms", times.sorted()[times.count / 2]))
                guard own else { continue }
                var px = [UInt8](repeating: 0, count: W * H * 4)
                t.getBytes(&px, bytesPerRow: W * 4, from: MTLRegionMake2D(0, 0, W, H), mipmapLevel: 0)
                for i in stride(from: 0, to: px.count, by: 4) { px.swapAt(i, i + 2) }
                let g = CGImage(width: W, height: H, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: W * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.noneSkipLast.rawValue), provider: CGDataProvider(data: Data(px) as CFData)!, decode: nil, shouldInterpolate: false, intent: .defaultIntent)!
                let w = CGImageDestinationCreateWithURL(out.appendingPathComponent(c.nom + ".png") as CFURL, UTType.png.identifier as CFString, 1, nil)!
                CGImageDestinationAddImage(w, g, nil)
                CGImageDestinationFinalize(w)
            }
        }
    }
}
