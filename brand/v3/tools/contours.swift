// Noms et étiquettes des logos en contours (brand/v3/source/contours.json),
// depuis les polices variables de brand/v3/fonts, par CoreText : aucun outil à
// installer. À relancer seulement si la police ou les graisses changent.
//
//   swift brand/v3/tools/contours.swift
//
// Unité : 100 = le corps ; y vers le bas, ligne de base à 0. Le crénage de la
// police est appliqué (comme un navigateur), l'interlettrage ne l'est pas : la
// mise en page l'ajoute (generer.mjs, « logo »).
import AppKit
import CoreText

let racine = URL(fileURLWithPath: CommandLine.arguments[0]).deletingLastPathComponent().deletingLastPathComponent()
let jetons = try! JSONSerialization.jsonObject(with: Data(contentsOf: racine.appendingPathComponent("source/jetons.json"))) as! [String: Any]
let logo = jetons["logo"] as! [String: Any], etiquette = logo["tag"] as! [String: Any]
func nombre(_ d: [String: Any], _ k: String) -> Double { (d[k] as! NSNumber).doubleValue }

func axe(_ s: String) -> NSNumber { NSNumber(value: s.utf8.reduce(0) { $0 << 8 | Int($1) }) }
func police(_ fichier: String, _ wght: Double, _ wdth: Double) -> CTFont {
    let url = racine.appendingPathComponent("fonts/\(fichier).ttf") as CFURL
    let d = (CTFontManagerCreateFontDescriptorsFromURL(url) as! [CTFontDescriptor])[0]
    let v = [axe("wght"): wght, axe("wdth"): wdth] as CFDictionary
    return CTFontCreateWithFontDescriptor(CTFontDescriptorCreateCopyWithAttributes(d, [kCTFontVariationAttribute: v] as CFDictionary), 100, nil)
}
func f(_ v: CGFloat) -> String {
    var s = String(format: "%.3f", Double(v))
    while s.hasSuffix("0") { s.removeLast() }
    if s.hasSuffix(".") { s.removeLast() }
    return s == "-0" ? "0" : s
}

/// Le texte en contours : { d, avance, glyphes, montee, descente }.
func contour(_ texte: String, _ p: CTFont) -> [String: Any] {
    let ligne = CTLineCreateWithAttributedString(NSAttributedString(string: texte, attributes: [NSAttributedString.Key(kCTFontAttributeName as String): p]))
    var lettres: [[String: Any]] = []
    for run in CTLineGetGlyphRuns(ligne) as! [CTRun] {
        let n = CTRunGetGlyphCount(run)
        var g = [CGGlyph](repeating: 0, count: n), pos = [CGPoint](repeating: .zero, count: n)
        CTRunGetGlyphs(run, CFRange(location: 0, length: n), &g); CTRunGetPositions(run, CFRange(location: 0, length: n), &pos)
        for i in 0..<n {
            var d = ""
            CTFontCreatePathForGlyph(p, g[i], nil)?.applyWithBlock { e in
                let q = e.pointee.points
                func pt(_ k: Int) -> String { "\(f(q[k].x)) \(f(-q[k].y))" }
                switch e.pointee.type {
                case .moveToPoint: d += "M" + pt(0)
                case .addLineToPoint: d += "L" + pt(0)
                case .addQuadCurveToPoint: d += "Q" + pt(0) + " " + pt(1)
                case .addCurveToPoint: d += "C" + pt(0) + " " + pt(1) + " " + pt(2)
                case .closeSubpath: d += "Z"
                @unknown default: break
                }
            }
            lettres.append(["x": Double(f(pos[i].x))!, "d": d])
        }
    }
    let large = CTLineGetTypographicBounds(ligne, nil, nil, nil)
    return ["texte": texte, "avance": Double(f(large))!, "montee": Double(f(CTFontGetAscent(p)))!, "descente": Double(f(CTFontGetDescent(p)))!, "lettres": lettres]
}

let large = nombre(logo, "width")
var sortie: [String: Any] = [
    "$comment": "Produit par brand/v3/tools/contours.swift : ne pas retoucher. 100 = le corps, ligne de base à 0.",
    "kyber": contour("Kyber", police("Archivo-wdth-wght", nombre(logo, "kyberWeight"), large)),
    "now": contour("Now", police("Archivo-wdth-wght", nombre(logo, "nowWeight"), large)),
]
for p in ["station", "link", "share", "admin"] {
    sortie[p] = contour(p.uppercased(), police("MartianMono-wdth-wght", nombre(etiquette, "weight"), 100))
}
let json = try! JSONSerialization.data(withJSONObject: sortie, options: [.sortedKeys, .prettyPrinted, .withoutEscapingSlashes])
try! (json + Data("\n".utf8)).write(to: racine.appendingPathComponent("source/contours.json"))
print("contours.json : \(json.count) octets")
