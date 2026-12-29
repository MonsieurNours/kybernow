// L'icône de la barre des menus : le tracé de la marque pour l'état du moment
// (brand/v3/produits/icones-systeme/mac/modeles). Une image modèle : macOS la
// teinte selon le fond de la barre.

import AppKit

func statusIcon(_ name: String) -> NSImage? {
    guard let folder = Bundle.main.resourceURL?.appendingPathComponent("icons") else { return nil }
    let image = NSImage(size: NSSize(width: 18, height: 18))
    for suffix in ["", "@2x"] {
        guard let data = try? Data(contentsOf: folder.appendingPathComponent("station-\(name)Template\(suffix).png")),
              let rep = NSBitmapImageRep(data: data) else { continue }
        rep.size = image.size
        image.addRepresentation(rep)
    }
    guard !image.representations.isEmpty else { return nil }
    image.isTemplate = true
    return image
}
