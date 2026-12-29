// La fenêtre de l'image disque : son fond et sa mise en page (.DS_Store), écrits
// sans outil tiers et sans piloter le Finder. Lancé par image-disque.sh.
//
//     swift image-disque.swift <volume monté> <nom de l'app>
//
// Maquette : « Installer Link », l'image disque (docs/refonte-0.90/SYSTEME.md).
// L'app en bas à gauche, le dossier en haut à droite, le trait à 45° entre les deux.

import AppKit

let volume = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true), appName = CommandLine.arguments[2]
let size = CGSize(width: 640, height: 400)
/// Le dessin de l'icône tient dans 81 % de son carré : 128 pour les 104 points de la maquette.
let icon = 128
/// La barre de titre du Finder, comprise dans la hauteur de la fenêtre.
let titleBar = 32.0
/// Centre des icônes, depuis le haut à gauche du fond.
let places = [appName: CGPoint(x: 172, y: 268), "Applications": CGPoint(x: 468, y: 79)]

func fail(_ s: String) -> Never { FileHandle.standardError.write(Data("image disque : \(s)\n".utf8)); exit(1) }

// MARK: Le fond, à un et deux pixels par point

func color(_ hex: UInt32) -> CGColor { CGColor(srgbRed: CGFloat(hex >> 16 & 255) / 255, green: CGFloat(hex >> 8 & 255) / 255, blue: CGFloat(hex & 255) / 255, alpha: 1) }

func background(_ scale: CGFloat) -> NSBitmapImageRep {
    let w = Int(size.width * scale), h = Int(size.height * scale), space = CGColorSpace(name: CGColorSpace.sRGB)!
    guard let c = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0, space: space, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue) else { fail("dessin impossible") }
    c.translateBy(x: 0, y: CGFloat(h))
    c.scaleBy(x: scale, y: -scale)
    // 135° comme en CSS : la longueur couvre les deux coins.
    let half = (size.width + size.height) / 4, mid = CGPoint(x: size.width / 2, y: size.height / 2)
    c.drawLinearGradient(CGGradient(colorsSpace: space, colors: [color(0xF7F9FA), color(0xDEE4E8)] as CFArray, locations: [0, 1])!,
                         start: CGPoint(x: mid.x - half, y: mid.y - half), end: CGPoint(x: mid.x + half, y: mid.y + half), options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
    c.setStrokeColor(color(0xA3B0B8))
    c.setLineWidth(2)
    c.move(to: CGPoint(x: 234, y: 256)); c.addLine(to: CGPoint(x: 391, y: 99))
    c.move(to: CGPoint(x: 378, y: 98)); c.addLine(to: CGPoint(x: 392, y: 98)); c.addLine(to: CGPoint(x: 392, y: 112))
    c.strokePath()
    guard let image = c.makeImage() else { fail("dessin impossible") }
    let rep = NSBitmapImageRep(cgImage: image)
    rep.size = size
    return rep
}

let folder = volume.appendingPathComponent(".fond", isDirectory: true), picture = folder.appendingPathComponent("fond.tiff")
try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
guard let tiff = NSBitmapImageRep.representationOfImageReps(in: [background(1), background(2)], using: .tiff, properties: [.compressionMethod: NSBitmapImageRep.TIFFCompression.lzw.rawValue]) else { fail("fond illisible") }
try tiff.write(to: picture)

// « KyberNow Link », sans « .app », sauf si la personne montre toutes les extensions.
try FileManager.default.setAttributes([.extensionHidden: true], ofItemAtPath: volume.appendingPathComponent(appName).path)

// MARK: Le lien vers le fond

/// L'ancien « alias », que le Finder lit encore ici. Hors du SDK de Swift : cherché à la main.
func alias(_ path: String) -> Data {
    typealias New = @convention(c) (UnsafePointer<CChar>?, UnsafePointer<CChar>, UInt32, UnsafeMutablePointer<UnsafeMutablePointer<UnsafeMutableRawPointer?>?>, UnsafeMutablePointer<UInt8>?) -> Int32
    typealias Size = @convention(c) (UnsafeMutablePointer<UnsafeMutableRawPointer?>?) -> Int
    let all = UnsafeMutableRawPointer(bitPattern: -2)
    guard let a = dlsym(all, "FSNewAliasFromPath"), let b = dlsym(all, "GetHandleSize") else { fail("alias indisponible sur ce macOS") }
    var handle: UnsafeMutablePointer<UnsafeMutableRawPointer?>?
    let code = unsafeBitCast(a, to: New.self)(nil, path, 0, &handle, nil)
    guard code == 0, let handle, let bytes = handle.pointee else { fail("alias : \(code)") }
    return Data(bytes: bytes, count: unsafeBitCast(b, to: Size.self)(handle))
}

// MARK: .DS_Store

extension Data {
    mutating func u32(_ v: Int) { Swift.withUnsafeBytes(of: UInt32(v).bigEndian) { append(contentsOf: $0) } }
    mutating func code(_ s: String) { append(contentsOf: Array(s.utf8)) }
    mutating func pad(to n: Int) { if count < n { append(Data(count: n - count)) } }
}

struct Entry {
    let file: String, id: String, type: String, value: Data
    static func blob(_ file: String, _ id: String, _ d: Data) -> Entry { var v = Data(); v.u32(d.count); v.append(d); return Entry(file: file, id: id, type: "blob", value: v) }
    static func long(_ file: String, _ id: String, _ n: Int) -> Entry { var v = Data(); v.u32(n); return Entry(file: file, id: id, type: "long", value: v) }
    var data: Data {
        var d = Data()
        let name = Array(file.utf16)
        d.u32(name.count)
        for c in name { Swift.withUnsafeBytes(of: c.bigEndian) { d.append(contentsOf: $0) } }
        d.code(id); d.code(type); d.append(value)
        return d
    }
}

func plist(_ v: [String: Any]) throws -> Data { try PropertyListSerialization.data(fromPropertyList: v, format: .binary, options: 0) }

var entries: [Entry] = [
    .blob(".", "bwsp", try plist(["ShowStatusBar": false, "ShowPathbar": false, "ShowToolbar": false, "ShowTabView": false, "ShowSidebar": false, "ContainerShowSidebar": false, "SidebarWidth": 0,
                                  "WindowBounds": "{{240, 220}, {\(Int(size.width)), \(Int(size.height + titleBar))}}"])),
    .blob(".", "icvp", try plist(["viewOptionsVersion": 1, "arrangeBy": "none", "gridOffsetX": 0.0, "gridOffsetY": 0.0, "gridSpacing": 100.0, "iconSize": Double(icon), "textSize": 13.0, "labelOnBottom": true,
                                  "showIconPreview": false, "showItemInfo": false, "backgroundType": 2, "backgroundColorRed": 1.0, "backgroundColorGreen": 1.0, "backgroundColorBlue": 1.0,
                                  "backgroundImageAlias": alias(picture.path)])),
    .blob(".", "pBBk", try picture.bookmarkData()),
    .long(".", "vSrn", 1),
]
for (name, p) in places {
    var d = Data()
    d.u32(Int(p.x)); d.u32(Int(p.y)); d.u32(0xFFFF_FFFF); d.u32(0xFFFF_0000)
    entries.append(.blob(name, "Iloc", d))
}
entries.sort { ($0.file.lowercased(), $0.id) < ($1.file.lowercased(), $1.id) }

// Un seul nœud de 4 Ko suffit : en-tête (0), description (0x20), table des blocs (0x800), nœud (0x1000).
var node = Data()
node.u32(0); node.u32(entries.count)
for e in entries { node.append(e.data) }
guard node.count <= 4096 else { fail("mise en page trop longue (\(node.count) octets)") }
var tree = Data()
for v in [2, 0, entries.count, 1, 0x1000] { tree.u32(v) }
var table = Data()
table.u32(3); table.u32(0)
for v in [0x80B, 0x25, 0x100C] { table.u32(v) }
table.pad(to: 8 + 256 * 4)
table.u32(1); table.append(4); table.code("DSDB"); table.u32(1)
// Les morceaux libres, par taille : tout ce que les quatre blocs n'occupent pas.
for power in 0 ..< 32 {
    let free: Int? = (6 ... 10).contains(power) || (13 ... 30).contains(power) ? 1 << power : nil
    table.u32(free == nil ? 0 : 1)
    if let free { table.u32(free) }
}
guard table.count <= 2048 else { fail("table des blocs trop longue") }
var file = Data()
file.u32(1); file.code("Bud1"); file.u32(0x800); file.u32(0x800); file.u32(0x800); file.append(Data(count: 16))
file.pad(to: 4 + 0x20); file.append(tree)
file.pad(to: 4 + 0x800); file.append(table)
file.pad(to: 4 + 0x1000); file.append(node)
file.pad(to: 4 + 0x2000)
try file.write(to: volume.appendingPathComponent(".DS_Store"))
