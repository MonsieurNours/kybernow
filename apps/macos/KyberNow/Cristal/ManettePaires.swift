// Le Mac montre les manettes avec leur nom (GameController) ; le cœur, qui les lit
// lui-même, dit ce que les jeux en voient (`PadReading`), sans nom. Les deux listes se
// rejoignent ici. Sans interface ; essai : apps/macos/tests/manette.

import Foundation

/// Ce qui distingue deux manettes des deux côtés.
enum PadKind: Equatable {
    /// Gâchettes adaptatives : une DualSense.
    case dualsense
    /// Un pavé tactile, sans elles : une DualShock 4.
    case dualshock
    case other
}

extension PadReading {
    /// Pour chaque manette montrée, ce que le cœur en dit. Deux manettes du même genre se
    /// valent, dans leur ordre ; un genre dont le compte ne tombe pas juste (l'une vient
    /// d'arriver) ne reçoit rien : on ne promet pas à l'une ce que fait l'autre.
    func paired(_ kinds: [PadKind]) -> [Pad?] {
        func kind(_ p: Pad) -> PadKind {
            let has = Set(p.features.map(\.key))
            return has.contains("adaptiveTriggers") ? .dualsense : has.contains("touchpad") ? .dualshock : .other
        }
        var out = [Pad?](repeating: nil, count: kinds.count)
        for k in [PadKind.dualsense, .dualshock, .other] {
            let here = kinds.indices.filter { kinds[$0] == k }, there = pads.filter { kind($0) == k }
            guard here.count == there.count else { continue }
            for (i, p) in zip(here, there) { out[i] = p }
        }
        return out
    }
}
