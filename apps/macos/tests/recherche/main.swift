// Les règles de la recherche (KyberNow/Cristal/RechercheRegles.swift), sans écran.
import Foundation

/// Celui de l'app vit avec le cœur (Cristal/Titles.swift).
struct GameTitle: Equatable { let id, name, origin, source: String; let isApp: Bool }

var failed = 0
func check(_ what: String, _ ok: Bool) { if !ok { failed += 1 }; print(ok ? "ok     " : "ÉCHEC  ", what) }

let tower = UUID(), studio = UUID(), ps = UUID()
func game(_ h: UUID, _ at: String, _ id: String, _ name: String, opens: Bool = true) -> Found { Found(group: .titres, act: .title(h, id), name: name, detail: "\(at) · Steam", verb: "Ouvrir", words: "\(at) Steam", opens: opens) }
func set(_ row: String, _ name: String, _ words: String = "", app: Bool = false) -> Found { Found(group: .reglages, act: .setting(app: app, section: "image", row: row), name: name, detail: "Tour · Image", words: words + " Image") }
let all = [
    Found(group: .ordis, act: .computer(tower), name: "Tour", detail: "En ligne · Chez vous", words: "Windows 11"),
    Found(group: .ordis, act: .computer(studio), name: "Studio", detail: "Hors ligne · Chez vous", words: "macOS 27"),
    Found(group: .ordis, act: .console(ps), name: "PS5 du salon", detail: "En veille", words: "playstation console"),
    game(tower, "Tour", "1", "Épée d'Été"), game(tower, "Tour", "2", "Col de Minuit"), game(studio, "Studio", "9", "Col de Minuit"), game(studio, "Studio", "3", "Studio des rêves", opens: false),
    set("codec", "Format vidéo", "codec hevc h.264"), set("debit", "Débit", "mbps"), set("couleurs", "Couleurs", "hdr"), set("def", "Définition", "4k"), set("hz", "Images par seconde", "fps"), set("sync", "Synchronisation", "vsync"), set("langue", "Langue", "english", app: true),
] + Found.Action.allCases.map { Found(group: .actions, act: .action($0), name: $0.rawValue, words: $0 == .rejoindre ? "code partage" : "") }
let index = FoundIndex(all)
func look(_ q: String, _ recents: [String] = []) -> [(String, [String])] { index.sections(q, recents: recents).map { ($0.group.rawValue, $0.items.map(\.name)) } }
func names(_ q: String) -> [String] { look(q).flatMap(\.1) }

// 1. Rien de tapé.
check("sans dernier choix : ordinateurs et consoles, puis trois actions", look("").map(\.0) == ["ordis", "actions"] && look(" ")[1].1.count == 3)
let r = look("", [all[4].id, "ti:parti:x", all[1].id])
check("les derniers choix d'abord, sans celui qui n'existe plus, ni deux fois", r.map(\.0) == ["recents", "ordis", "actions"] && r[0].1 == ["Col de Minuit", "Studio"] && r[1].1 == ["Tour", "PS5 du salon"])
check("quatre derniers choix montrés, six gardés", look("", all.prefix(6).map(\.id))[0].1.count == 4 && FoundRecents.adding("z", to: ["a", "z", "b", "c", "d", "e", "f"]) == ["z", "a", "b", "c", "d", "e"])
check("un dernier choix ne garde aucun nom de titre", !all[3].id.contains("pée"))

// 2. L'ordre.
check("accents et majuscules", names("EPEE ete") == ["Épée d'Été"])
check("un début de nom passe devant un mot du milieu", names("stu").first == "Studio")
check("les mots des habitués", names("h.264") == ["Format vidéo"] && names("vsync") == ["Synchronisation"] && names("partage") == ["rejoindre"])
check("chaque mot compte", names("col zzz").isEmpty && names("playstation salon") == ["PS5 du salon"])
check("deux lettres au milieu d'un mot caché : rien", !names("ps").contains("Images par seconde") && names("ps").first == "PS5 du salon")
check("cinq réglages au plus, quatre du reste", look("image").first { $0.0 == "reglages" }?.1.count == 5)
check("le groupe de la meilleure réponse d'abord", look("langue").first?.0 == "reglages" && look("tour").first?.0 == "ordis")
check("le même jeu sur deux ordinateurs : les deux si son nom est tapé", names("col de").filter { $0 == "Col de Minuit" }.count == 2)
check("… une seule ligne quand il vient d'ailleurs", names("steam").filter { $0 == "Col de Minuit" }.count == 1)
check("un titre qui ne s'ouvre pas se voit", names("reves") == ["Studio des rêves"])

// 3. Le nom, autour de ce qui est tapé.
check("coupé au bon endroit, accents gardés", FoundIndex.cut("Épée d'Été", "ete").map { [$0.0, $0.1, $0.2] } == ["Épée d'", "Été", ""])
check("trouvé par un autre mot : rien à marquer", FoundIndex.cut("Format vidéo", "codec") == nil && FoundIndex.cut("Tour", "") == nil && FoundIndex.cut("PC", "pc du salon") == nil)

// 4. Les réglages que cet ordinateur n'a pas.
let rows = ["codec", "directe", "titres", "catalogue", "titresinv", "titrespret", "reveille", "reveilpar", "essaireveil", "demarrer", "cmd", "gamma", "steam", "agrandir", "nettete", "clavauto"]
func hidden(_ f: SettingsFacts) -> [String] { rows.filter { !f.shows($0) } }
check("un PC Windows à jour : tout, sauf le clavier des écrans tactiles", hidden(SettingsFacts()) == ["clavauto"])
check("une Station d'avant : ni connexion directe, ni jeux et apps", hidden(SettingsFacts(direct: false, titles: false)) == ["directe", "titres", "catalogue", "titresinv", "titrespret", "clavauto"])
check("personne pour réveiller, ni à réveiller", hidden(SettingsFacts(waker: false, sleeper: false)) == ["reveilpar", "essaireveil", "clavauto"])
check("ce que sa page n'a pas trouvé", hidden(SettingsFacts(absent: ["demarrer", "reveille"])) == ["reveille", "essaireveil", "demarrer", "clavauto"])
check("un Mac", hidden(SettingsFacts(isMac: true, isWindows: false)) == ["cmd", "gamma", "steam", "clavauto"])

print(failed == 0 ? "tout est bon" : "\(failed) échec(s)")
exit(failed == 0 ? 0 : 1)
