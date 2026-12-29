// Quand un son de l'interface se joue (KyberNow/Cristal/SonsRegles.swift). Rien ne s'entend.
import Foundation

var failed = 0, count = 0
func expect(_ ok: Bool, _ what: String) { count += 1; if !ok { failed += 1; print("ÉCHEC   \(what)") } }

struct Ear {
    var rules = SoundRules(), now = 100.0
    mutating func hear(_ s: UISound, after: TimeInterval = 5, on: Bool = true, session: Bool = false, mic: Bool = false, id: String? = nil) -> Float? {
        now += after
        return rules.volume(s, on: on, session: session, microphone: mic, id: id, now: now)
    }
}

for s in UISound.allCases {
    var e = Ear()
    expect(e.hear(s) == 1, "\(s) s'entend à l'accueil")
    expect(e.hear(s, on: false) == nil, "\(s) se tait, réglage coupé")
    expect(e.hear(s, mic: true) == nil && e.hear(s, session: true, mic: true) == nil, "\(s) se tait, micro allumé")
    expect(e.hear(s, session: true) == (s == .knock || s == .clap ? 0.25 : nil), "\(s) pendant une session")
}
var e = Ear()
expect(e.hear(.knock, id: "sam") == 1 && e.hear(.knock, id: "sam") == nil, "une demande frappe une fois")
expect(e.hear(.knock, after: 1, id: "léa") == 1, "une autre aussi, quatre secondes après")
expect(e.hear(.knock, after: 2, id: "hugo") == nil && e.hear(.knock, after: 9, id: "hugo") == nil, "trop tôt : elle ne frappe pas plus tard")
e = Ear()
expect(e.hear(.knock, mic: true, id: "sam") == nil && e.hear(.knock, id: "sam") == nil, "tue par le micro : elle ne frappe pas quand il se coupe")
e = Ear()
expect(e.hear(.notch) == 1 && e.hear(.notch, after: 0.03) == nil && e.hear(.notch, after: 0.04) == 1, "Cran : 60 ms d'écart")
expect(e.hear(.lamp) == 1 && e.hear(.notch, after: 0.3) == nil && e.hear(.notch, after: 0.5) == 1, "Cran ne coupe pas un autre son")
expect(e.hear(.pass) == 1 && e.hear(.snag, after: 0.1) == 1, "les autres se coupent")

e = Ear()
expect(e.rules.isNew("sam"), "une demande jamais dite")
_ = e.hear(.knock, on: false, id: "sam")
expect(!e.rules.isNew("sam"), "dite une fois, même en silence : pas de seconde notification")
_ = e.hear(.lamp)
e.rules.hush()
expect(e.hear(.notch, after: 0.1) == 1, "arrêté par le micro, un son ne retient plus Cran")

// Les fichiers : là, et de la durée annoncée.
let folder = URL(fileURLWithPath: CommandLine.arguments[1])
for s in UISound.allCases {
    guard let d = try? Data(contentsOf: folder.appendingPathComponent(s.rawValue + ".wav")), let at = d.range(of: Data("fmt ".utf8))?.upperBound, let data = d.range(of: Data("data".utf8))?.upperBound else { expect(false, "\(s) : fichier absent"); continue }
    func u32(_ i: Int) -> Double { Double(d[i ..< i + 4].reversed().reduce(0) { $0 << 8 | UInt32($1) }) }
    expect(abs(u32(data) / u32(at + 12) - s.length) < 0.01, "\(s) dure \(s.length) s")
}
if failed > 0 { print("\(failed) échec(s)"); exit(1) }
print("sons : \(count) vérifications, tout passe")
