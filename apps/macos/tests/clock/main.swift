// Essai de l'icône près de l'horloge et du premier lancement, sans rien afficher
// (KyberNow/Cristal/HorlogeRegles.swift, PremierRegles.swift).
import Foundation

var failures = 0, count = 0
func expect(_ ok: Bool, _ what: String, line: Int = #line) {
    count += 1
    if !ok { failures += 1; print("ÉCHEC (ligne \(line)) : \(what)") }
}

// L'icône : le premier état de la liste l'emporte.
func sign(rec: Bool = false, lent: Bool = false, session: Bool = false, update: Bool = false, _ online: [Bool?] = [true]) -> ClockSign {
    .of(recording: rec, lent: lent, session: session, update: update, online: online)
}
expect(sign() == .idle, "au repos")
expect(sign([]) == .idle, "sans ordinateur, l'icône ne dit rien d'inquiétant")
expect(sign([false, nil]) == .idle, "tant qu'on cherche, rien n'est arrêté")
expect(sign([false, false]) == .stopped, "aucun ordinateur en ligne")
expect(sign(update: true, [false]) == .update, "une mise à jour passe avant « aucun en ligne »")
expect(sign(session: true, update: true) == .session, "la session passe avant la mise à jour")
expect(sign(lent: true, session: true) == .lent, "le prêt passe avant la session")
expect(sign(rec: true, lent: true, session: true) == .recording, "l'enregistrement passe avant tout, sauf une demande")
expect(ClockSign.of(attention: true, recording: true, lent: true, session: true, update: true, online: []) == .attention, "une demande passe avant tout")

// Le panneau : sous l'icône, dans l'écran.
let area = CGRect(x: 0, y: 0, width: 1440, height: 870), size = CGSize(width: 392, height: 560)
let middle = ClockPlace.frame(size: size, anchor: CGRect(x: 900, y: 876, width: 24, height: 24), area: area)
expect(middle.midX == 912 && middle.maxY == 870, "centré sous l'icône")
expect(ClockPlace.frame(size: size, anchor: CGRect(x: 1410, y: 876, width: 24, height: 24), area: area).maxX == 1432, "contre le bord droit, à huit points")
expect(ClockPlace.frame(size: size, anchor: CGRect(x: 2, y: 876, width: 24, height: 24), area: area).minX == 8, "contre le bord gauche, à huit points")
expect(ClockPlace.frame(size: CGSize(width: 392, height: 2000), anchor: CGRect(x: 900, y: 876, width: 24, height: 24), area: area).height == 858, "jamais plus haut que l'écran")

// Les nombres en lettres.
expect(ClockWords.count(on: 2, off: 1) == "Deux en ligne, un hors ligne", "deux en ligne, un hors ligne")
expect(ClockWords.count(on: 0, off: 0) == nil, "rien tant qu'on cherche")
expect(ClockWords.count(on: 12, off: 0) == "12 en ligne", "en chiffres à partir de dix")
expect(ClockWords.around(3) == "Trois ordinateurs autour de vous", "trois ordinateurs")

let noon = Calendar.current.startOfDay(for: .now).addingTimeInterval(43200)
expect(ClockWords.when(noon.addingTimeInterval(-46000), now: noon) == "hier à 23 h 10", "hier, avec l'heure")
expect(ClockWords.when(noon.addingTimeInterval(-260000), now: noon) == "il y a 3 jours", "plus loin, comme partout")

// Le premier lancement.
@MainActor func defaults(_ name: String) -> UserDefaults { let n = "essai.horloge.\(name)"; UserDefaults().removePersistentDomain(forName: n); return UserDefaults(suiteName: n)! }
MainActor.assumeIsolated {
    let d = defaults("neuf"), run = FirstRun(defaults: d, demo: false)
    expect(!run.searches, "rien ne cherche avant d'avoir prévenu")
    expect(run.begin(fresh: true, onDiskImage: false) && run.page == .network, "le réseau d'abord")
    expect(!run.searches, "ni pendant que la page l'explique")
    let second = FirstRun(defaults: d, demo: false)
    expect(second.begin(fresh: true, onDiskImage: false) && second.page == .network, "quittée avant « Continuer » : la page revient")
    let copy = FirstRun(defaults: d, demo: false)
    expect(copy.begin(fresh: true, onDiskImage: true) && copy.page == .copy, "depuis l'image disque : la copie d'abord")
    copy.skipCopy()
    expect(copy.page == .network, "« Pas maintenant » mène au réseau")

    let old = defaults("ancien"), known = FirstRun(defaults: old, demo: false)
    expect(!known.begin(fresh: false, onDiskImage: false) && known.page == nil && known.searches, "qui avait déjà l'app ne voit rien, et la recherche part")
    expect(FirstRun(defaults: old, demo: false).searches, "retenu au lancement suivant")
    let updated = FirstRun(defaults: old, demo: false)
    expect(updated.begin(fresh: false, onDiskImage: true) && updated.page == .copy, "la copie se propose aussi à qui avait déjà l'app")
    updated.skipCopy()
    expect(updated.page == nil, "puis l'accueil")
    let demo = FirstRun(defaults: defaults("demo"), demo: true)
    expect(!demo.begin(fresh: true, onDiskImage: true) && demo.page == nil, "la démonstration ne montre rien toute seule")
}

@MainActor func ask(_ name: String, _ denied: @escaping () -> Bool) async -> (FirstRun, Int) {
    let run = FirstRun(defaults: defaults(name), demo: false)
    var started = 0
    _ = run.begin(fresh: true, onDiskImage: false)
    run.ask(start: { started += 1 }, denied: denied, pace: .milliseconds(5))
    run.ask(start: { started += 1 }, denied: denied, pace: .milliseconds(5))
    try? await Task.sleep(for: .milliseconds(400))
    return (run, started)
}
let (yes, starts) = await ask("oui") { false }
let (no, _) = await ask("non") { true }
await MainActor.run {
    expect(starts == 1 && yes.searches, "un second clic ne relance rien")
    expect(yes.page == .account, "accordé : le compte")
    expect(no.page == .refused, "refusé : la page du refus")
}

// Une demande attend : l'icône le dit, et sait où mener.
let pc = UUID(), mac = UUID()
expect(ClockAsk.all(live: [], lends: [(pc, []), (mac, [])]).isEmpty, "personne n'attend")
expect(ClockAsk.all(live: [], lends: [(pc, ["Sam"])]) == [ClockAsk(host: pc, person: "Sam", borrows: true, live: false)], "un emprunt demandé sans session ouverte")
expect(ClockAsk.all(live: [(pc, ["Léa"], ["Sam"])], lends: [(pc, ["Sam"]), (mac, ["Hugo"])]).map(\.person) == ["Léa", "Sam", "Hugo"], "celles d'une session d'abord, jamais deux fois la même")

// « Rendre l'ordinateur ».
expect(ClockLeave.of(live: true, borrower: true) == .giveBack, "un emprunt se rend, il ne se ferme pas seulement")
expect(ClockLeave.of(live: true, borrower: false) == .end && ClockLeave.of(live: false, borrower: true) == .dismiss, "le reste se ferme")

// Un double clic sur « Reprendre ».
await MainActor.run {
    var clock = 100.0, did: [String] = []
    let gate = ListGate { clock }
    gate.show(["pc takeBack now: false"])
    clock += 2
    gate.run { did.append("reprendre") }
    clock += 0.1
    gate.show(["pc takeBack now: true"])
    clock += 0.1
    gate.run { did.append("couper") }
    expect(did == ["reprendre"], "le second clic d'un double clic ne coupe pas l'ami")
    clock += 1
    gate.run { did.append("couper") }
    expect(did == ["reprendre", "couper"], "un vrai second clic, lui, passe")
}

// Un lien au tout premier lancement.
await MainActor.run {
    let run = FirstRun(defaults: defaults("lien"), demo: false)
    _ = run.begin(fresh: true, onDiskImage: false)
    run.leave()
    expect(run.page == nil && !run.searches, "le lien s'ouvre devant, et rien ne cherche encore")
    expect(run.begin(fresh: true, onDiskImage: false) && run.page == .network, "abandonné : les étapes reviennent")
    run.leave()
    expect(!run.begin(fresh: false, onDiskImage: false) && run.searches, "ordinateur ajouté : c'est fini, la recherche part")
}

// Ordinateurs et consoles : aucune recherche avant l'annonce.
await MainActor.run {
    let run = FirstRun(defaults: defaults("recherche"), demo: false)
    var searching: [String] = []
    _ = run.begin(fresh: true, onDiskImage: false)
    run.leave()
    run.whenAllowed { searching.append("accueil") }
    expect(searching.isEmpty, "un lien amène à l'accueil : rien ne cherche, consoles comprises")
    _ = run.begin(fresh: true, onDiskImage: false)
    expect(searching.isEmpty, "ni quand les étapes reviennent")
    run.ask(start: {}, denied: { false }, pace: .milliseconds(5))
    expect(searching == ["accueil"], "« Continuer » : la recherche part, une fois")
    run.whenAllowed { searching.append("retour") }
    expect(searching == ["accueil", "retour"], "ensuite, l'accueil cherche tout de suite")
}

// La copie dans Applications.
let files = FileManager.default, place = files.temporaryDirectory.appendingPathComponent("essai-copie-\(UUID().uuidString)")
let source = place.appendingPathComponent("volume/KyberNow Link.app"), folder = place.appendingPathComponent("Applications")
try files.createDirectory(at: source.appendingPathComponent("Contents"), withIntermediateDirectories: true)
try files.createDirectory(at: folder, withIntermediateDirectories: true)
try Data("neuve".utf8).write(to: source.appendingPathComponent("Contents/version"))
func marked(_ u: URL) -> Bool { getxattr(u.path, "com.apple.quarantine", nil, 0, 0, 0) > 0 }
let mark = "0081;00000000;Essai;"
setxattr(source.path, "com.apple.quarantine", mark, mark.utf8.count, 0, 0)
var problem: String?
await MainActor.run { AppCopy.toApplications(from: source, folder: folder, opens: false) { problem = $0 } }
try? await Task.sleep(for: .milliseconds(400))
expect((try? String(contentsOf: folder.appendingPathComponent("KyberNow Link.app/Contents/version"), encoding: .utf8)) == "neuve" && problem == nil, "l'app est copiée")
expect(marked(folder.appendingPathComponent("KyberNow Link.app")), "sans signature valable, la marque « téléchargée » reste")
expect((try? files.contentsOfDirectory(atPath: folder.path)) == ["KyberNow Link.app"], "rien d'autre ne reste dans le dossier")
await MainActor.run { AppCopy.toApplications(from: source, folder: place.appendingPathComponent("absent"), opens: false) { problem = $0 } }
try? await Task.sleep(for: .milliseconds(400))
expect(problem != nil, "un dossier où l'on ne peut pas écrire : dit, rien de copié")
// Une app d'essai ne prend pas la place de l'app de tous les jours.
func app(_ at: String, _ id: String) throws -> URL {
    let u = place.appendingPathComponent(at)
    try files.createDirectory(at: u.appendingPathComponent("Contents"), withIntermediateDirectories: true)
    try PropertyListSerialization.data(fromPropertyList: ["CFBundleIdentifier": id, "CFBundlePackageType": "APPL"], format: .xml, options: 0).write(to: u.appendingPathComponent("Contents/Info.plist"))
    return u
}
let trial = try app("essai/KyberNow essai.app", "fr.exemple.link.essai"), daily = try app("jours/KyberNow Link.app", "fr.exemple.link"), newer = try app("neuve/KyberNow Link.app", "fr.exemple.link")
problem = nil
await MainActor.run { AppCopy.toApplications(from: trial, folder: daily.deletingLastPathComponent(), opens: false) { problem = $0 } }
try? await Task.sleep(for: .milliseconds(400))
expect(problem != nil && NSDictionary(contentsOf: daily.appendingPathComponent("Contents/Info.plist"))?["CFBundleIdentifier"] as? String == "fr.exemple.link", "une app d'essai ne remplace pas l'app de tous les jours")
expect(!AppCopy.replaces(trial, place.appendingPathComponent("vide/KyberNow Link.app")), "ni ne prend son nom quand la place est libre")
expect(AppCopy.replaces(newer, daily), "une nouvelle version de la même app, si")
// Ni une version plus récente, ni sans pouvoir revenir en arrière.
func versioned(_ at: String, _ v: String, _ build: String) throws -> URL {
    let u = try app(at, "fr.exemple.link")
    try PropertyListSerialization.data(fromPropertyList: ["CFBundleIdentifier": "fr.exemple.link", "CFBundleShortVersionString": v, "CFBundleVersion": build], format: .xml, options: 0).write(to: u.appendingPathComponent("Contents/Info.plist"))
    return u
}
let old = try versioned("a/KyberNow Link.app", "0.9.9", "99"), fresh = try versioned("b/KyberNow Link.app", "0.10.0", "100"), again = try versioned("c/KyberNow Link.app", "0.10.0", "101")
expect(AppCopy.newer(fresh, than: old) == "0.10.0" && AppCopy.newer(old, than: fresh) == nil, "0.10.0 passe après 0.9.9")
expect(AppCopy.newer(again, than: fresh) == "0.10.0" && AppCopy.newer(fresh, than: fresh) == nil, "à version égale, la construction décide")
problem = nil
await MainActor.run { AppCopy.toApplications(from: old, folder: fresh.deletingLastPathComponent(), opens: false) { problem = $0 } }
try? await Task.sleep(for: .milliseconds(400))
expect(problem?.contains("0.10.0") == true && AppCopy.newer(fresh, than: old) != nil, "une version plus récente reste, et on le dit")
struct Stuck: Error {}
let failedMove: Void? = try? AppCopy.swap(old, fresh) { _, _ in throw Stuck() }
expect(failedMove == nil && files.fileExists(atPath: fresh.appendingPathComponent("Contents/Info.plist").path) && AppCopy.newer(fresh, than: old) != nil, "la nouvelle ne passe pas : l'ancienne revient à sa place")
await MainActor.run {
    expect(!FirstRun.offersCopy(URL(fileURLWithPath: "/private/var/AppTranslocation/x/KyberNow essai.app"), trial: true), "et la page « Copiez » ne se propose pas")
    expect(FirstRun.offersCopy(URL(fileURLWithPath: "/private/var/AppTranslocation/x/KyberNow Link.app"), trial: false), "sauf pour la vraie app")
}
try? files.removeItem(at: place)

if failures > 0 { print("\(failures) échec(s)"); exit(1) }
print("horloge et premier lancement : \(count) vérifications, tout passe")
