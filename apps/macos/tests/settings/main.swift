import Foundation

var failed = 0
func check(_ what: String, _ ok: Bool) { if !ok { failed += 1 }; print(ok ? "ok     " : "ÉCHEC  ", what) }

// 1. « Mettre à jour » hors de chez soi, d'après le droit dit par la Station.
func release(may: Bool, away: Bool, installable: Bool = true, setup: Bool = false, version: String? = "0.91", available: Bool = true) -> StationRelease {
    .of(available: available, version: version, installable: installable, requiresSetup: setup, mayUpdate: may, away: away)
}
check("de loin, avec le droit : le bouton est là, et l'on prévient", release(may: true, away: true) == .ready("0.91", away: true))
check("chez soi, avec le droit", release(may: true, away: false) == .ready("0.91", away: false))
check("sans le droit : dit, pas de bouton", release(may: false, away: true) == .forbidden("0.91"))
check("rien de neuf", release(may: true, away: true, available: false) == .none && release(may: true, away: true, version: "") == .none)

// 2. Rien n'est définitif : après un échec ou un refus, la lecture suivante ouvre.
func gate(_ s: String?, read: Bool = false, failed: String? = nil, alive: Bool = true) -> StationGate { .of(alive: alive, settings: s, read: read, failed: failed) }
check("pas encore lu : on attend", gate(nil) == .loading)
check("première lecture ratée : dite", gate(nil, failed: "coupé") == .failed("coupé"))
check("puis lue : ouverte", gate("open", read: true) == .open)
check("sans confiance, puis confiance donnée dans Admin", gate("not_trusted") == .untrusted && gate("open", read: true) == .open)
check("droit donné, réglages pas encore lus : on attend, sans verrou", gate("open") == .loading)
check("éteint passe avant tout", gate("open", read: true, alive: false) == .offline)

// 3. Les droits, d'après la Station.
check("invitation, Station trop ancienne", gate("invited") == .invited && gate("station_too_old") == .tooOld)
check("prêté : se lit, ne se change pas", gate("lent", read: true) == .lent && StationGate.lent.isReadable && !StationGate.untrusted.isReadable)

// 4. L'installateur, ou un paquet refusé.
check("avec l'installateur, même avec le droit", release(may: true, away: false, installable: false, setup: true) == .setup("0.91"))
check("l'installateur passe avant « installable »", release(may: true, away: false, setup: true) == .setup("0.91"))
check("publiée mais pas installable d'ici", release(may: true, away: false, installable: false) == .blocked("0.91"))

// 5. Une vidéo reçue : le nom et le contenu.
for n in ["Partie 1.mp4", "PARTIE.MP4", "été à 14 h 20.mp4"] { check("s'ouvre : \(n)", ReceivedVideo.name(n)) }
for n in ["virus.command", "virus.mp4.command", "partie.mp4/../x.app", "../partie.mp4", ".partie.mp4", "partie.mov", "mp4", "", "partie\u{202E}4pm.mp4", "a:b.mp4"] { check("ne s'ouvre pas : \(n.debugDescription)", !ReceivedVideo.name(n)) }
let dir = FileManager.default.temporaryDirectory.appending(path: "kn-settings-\(getpid())")
try! FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
defer { try? FileManager.default.removeItem(at: dir) }
func file(_ n: String, _ d: Data) -> URL { let u = dir.appending(path: n); try! d.write(to: u); return u }
let mp4 = Data([0, 0, 0, 0x18]) + Data("ftypisom".utf8) + Data(count: 12)
check("un vrai MP4", ReceivedVideo.opens(file("vraie.mp4", mp4)))
check("un script nommé .mp4", !ReceivedVideo.opens(file("fausse.mp4", Data("#!/bin/sh\nrm".utf8))))
check("un MP4 nommé .command", !ReceivedVideo.opens(file("vraie.command", mp4)))
check("un dossier nommé .mp4", { let u = dir.appending(path: "dossier.mp4"); try! FileManager.default.createDirectory(at: u, withIntermediateDirectories: true); return !ReceivedVideo.opens(u) }())
check("vide", !ReceivedVideo.opens(file("vide.mp4", Data())))

// 6. Deux changements rapprochés.
var c = RgChanges()
c.read(RgJSON(["screen": ["trigger": "apps", "hdr": "auto"], "lend": ["enabled": false]]), since: 0)
let one = c.begin("screen.trigger", "off"), two = c.begin("lend.enabled", true)
check("les deux se voient tout de suite", c.shown.text("screen.trigger") == "off" && c.shown.bool("lend.enabled") == true)
c.refused(one)
check("le refus du premier garde le second", c.shown.text("screen.trigger") == "apps" && c.shown.bool("lend.enabled") == true)
c.accepted(two)
check("accepté, il reste sans attendre la relecture", c.known.bool("lend.enabled") == true && !c.isWaiting)
let a = c.begin("screen.hdr", "never"), b = c.begin("screen.hdr", "auto")
c.accepted(b); c.accepted(a)
check("le même réglage deux fois : le dernier clic gagne", c.shown.text("screen.hdr") == "auto")
let since = c.turn, d = c.begin("screen.trigger", "all")
c.read(RgJSON(["screen": ["trigger": "apps", "hdr": "auto"], "lend": ["enabled": true]]), since: since)
c.accepted(d)
check("une lecture partie avant n'efface pas ce qui a suivi", c.shown.text("screen.trigger") == "all")
c.read(RgJSON(["screen": ["trigger": "off"]]), since: c.turn)
check("une lecture à jour fait foi", c.shown.text("screen.trigger") == "off" && !c.shown.has("lend"))

print(failed == 0 ? "réglages : tout passe" : "\(failed) échec(s)")
exit(failed == 0 ? 0 : 1)
