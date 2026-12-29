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
try? files.removeItem(at: place)

if failures > 0 { print("\(failures) échec(s)"); exit(1) }
print("horloge et premier lancement : \(count) vérifications, tout passe")
