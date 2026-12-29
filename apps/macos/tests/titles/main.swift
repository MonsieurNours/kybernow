import Foundation

/// Celui de l'app vit avec le cœur (Cristal/Titles.swift).
struct GameTitle: Equatable {
    let id: String, name: String, origin: String, source: String
    let isApp: Bool
    let cover: URL?, art: URL?
}

var failed = 0
func check(_ what: String, _ ok: Bool) { if !ok { failed += 1 }; print(ok ? "ok     " : "ÉCHEC  ", what) }

func title(_ id: String, _ name: String, _ origin: String = "steam") -> GameTitle {
    GameTitle(id: id, name: name, origin: origin, source: origin == "epic" ? "Epic Games" : "Steam", isApp: false, cover: nil, art: nil)
}
let all = [title("1", "Épée d’Été"), title("2", "Col de Minuit", "epic"), title("3", "Protocole 9"), title("4", "Ｃol géant")]
let list = TitleList(heading: "Jeux et apps", resume: all[1], titles: all)

// 1. La rangée : celui que l'on reprend n'y est pas deux fois ; sans lui, tous.
check("les autres, sans celui que l'on reprend", list.others.map(\.id) == ["1", "3", "4"])
check("rien à reprendre : tous", TitleList(heading: "", titles: all).others.count == 4)

// 2. « Tout voir » : sans accents ni majuscules, dans l'ordre de l'accueil.
func found(_ words: String, _ source: String = "") -> [String] { TitleSearch(words: words, source: source).found(list).map(\.id) }
check("rien de tapé : tous", found("") == ["1", "2", "3", "4"] && found("  ") == ["1", "2", "3", "4"])
check("accents et majuscules", found("epee ete") == ["1"] && found("ÉPÉE") == ["1"])
check("au milieu d'un mot, et lettres pleine chasse", found("col") == ["2", "3", "4"])
check("le nom du magasin compte", found("epic") == ["2"] && found("col epic") == ["2"])
check("une origine", found("", "epic") == ["2"] && found("col", "steam") == ["3", "4"])
check("rien", found("zzz").isEmpty && found("col zzz").isEmpty)

// 3. Un clic.
func click(_ launch: Bool = true, lent: Bool = false, online: Bool? = true, wake: Bool = true) -> TitleChoice { .of(canLaunch: launch, lent: lent, online: online, canWake: wake) }
check("allumé : la session s'ouvre avec lui", click() == .open)
check("pas encore de réponse : la connexion le dira", click(online: nil) == .open)
check("endormi : gardé, et réveillé s'il peut l'être", click(online: false) == .keep(wake: true) && click(online: false, wake: false) == .keep(wake: false))
check("un invité n'ouvre rien, allumé ou endormi", click(false) == .nothing && click(false, online: false) == .nothing)
check("prêté : rien", click(lent: true) == .nothing && click(lent: true, online: false) == .nothing)

// 4. Le titre gardé.
let now = Date()
func kept(_ left: TimeInterval = 60, online: Bool = true, lent: Bool = false, busy: Bool = false) -> Bool { TitleChoice.opensKept(until: now.addingTimeInterval(left), now: now, online: online, lent: lent, busy: busy) }
check("l'ordinateur répond à temps", kept())
check("trop tard", !kept(-1) && !kept(0))
check("prêté entre-temps, reparti, ou une session ouverte", !kept(lent: true) && !kept(online: false) && !kept(busy: true))

print(failed == 0 ? "tout est bon" : "\(failed) échec(s)")
exit(failed == 0 ? 0 : 1)
