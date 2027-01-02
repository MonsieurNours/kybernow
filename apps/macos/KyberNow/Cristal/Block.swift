// Le bloc de cristal de l'accueil et d'une session : son état, d'après
// l'ordinateur choisi. Le moteur est celui de `apps/apple/Block`
// (docs/plongee.md) ; ici, on lui dit seulement ce qui arrive.

import KyberKit
import SwiftUI

extension KN.Tint {
    var block: CrystalBlock.Tint { switch self { case .spectre: .spectre; case .glacier: .glacier; case .rubis: .rubis } }
}

extension Host {
    /// La teinte choisie pour cet ordinateur (fiche de « Votre ordinateur ») ; Spectre d'office.
    var crystal: KN.Tint { tint.flatMap(KN.Tint.init(rawValue:)).flatMap { KN.Tint.choices.contains($0) ? $0 : nil } ?? .spectre }
}

/// Ce que montre le bloc.
struct BlockScene: Equatable {
    var id: UUID?
    var stele = false
    var tint: KN.Tint = .spectre
    var alive = true
    /// À demi éteint, à côté d'un message : on n'est pas entré, mais il est là.
    var faded = false
    var dark = true
    var picture: CGImage?
    /// Les premiers pas : la part éclairée de la coupe, son ouverture, et une vie à part.
    var beam = 0.0
    var opening = 0.0
    var glow: Double?

    var life: Double { glow ?? (!alive ? 0 : faded ? Self.fadedLife : 1) }
    static let fadedLife = 0.42

    static func == (a: BlockScene, b: BlockScene) -> Bool {
        a.id == b.id && a.stele == b.stele && a.tint == b.tint && a.alive == b.alive && a.faded == b.faded && a.dark == b.dark && a.picture === b.picture
            && a.beam == b.beam && a.opening == b.opening && a.glow == b.glow
    }
}

@MainActor
final class BlockDriver: ObservableObject {
    let block: CrystalBlock
    private var shown: BlockScene?
    private var place: CrystalBlock.Place?

    init(_ layout: HomeLayout = HomeLayout(size: HomeLayout.reference, kind: .alone)) {
        block = CrystalBlock(place: layout.block)
    }

    /// L'image en direct, à la place de la dernière gardée ; nulle : celle-ci revient.
    func live(_ image: CGImage?) { block.setPicture(image ?? shown?.picture) }

    /// Le bloc prend l'état de `scene` ; un changement d'ordinateur le fait arriver de plus bas,
    /// ou d'`entry`. `glide` : il rejoint sa nouvelle place au lieu d'y sauter.
    func show(_ scene: BlockScene, at place: CrystalBlock.Place, animated: Bool = true, entry: CrystalBlock.Place? = nil, glide: Bool = false, ms: Double = 520) {
        let old = shown
        let moved = self.place.map { $0.x != place.x || $0.y != place.y || $0.side != place.side } ?? true
        let first = self.place == nil
        shown = scene
        self.place = place
        if old?.stele != scene.stele || old?.tint != scene.tint { block.setLook(scene.stele ? .stele : .block, scene.tint.block) }
        if old?.dark != scene.dark { block.setDark(scene.dark) }
        if old?.picture !== scene.picture || old == nil { block.setPicture(scene.picture) }
        if old?.life != scene.life { block.setLife(scene.life, ms: old == nil ? 0 : 700) }
        if old == nil || scene.opening != old!.opening {
            if scene.beam > 0 || scene.opening > 0 || old != nil { block.pose(beam: scene.beam, opening: scene.opening) }
        } else if old!.beam != scene.beam { block.beam(scene.beam, ms: 480) }
        if animated, let old, old.id != scene.id, old.id != nil {
            block.setPlace(entry ?? .init(x: place.x, y: place.y + 14, side: place.side * 0.9))
            block.move(to: place, ms: entry == nil ? 520 : 360)
        } else if moved {
            if glide, !first { block.move(to: place, ms: ms) } else { block.setPlace(place) }
        }
    }
}
