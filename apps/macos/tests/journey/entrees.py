"""Ce que l'essai du parcours ne voit pas : qui l'ouvre, et avec quelles précautions."""
import glob, re, sys

APP = sys.argv[1]
read = lambda p: re.sub(r"//.*", "", open(f"{APP}/{p}", encoding="utf-8").read())
bad = []


def body(text, head):
    at = text.index("{", text.index(head))
    depth = 0
    for i in range(at, len(text)):
        depth += {"{": 1, "}": -1}.get(text[i], 0)
        if not depth: return text[at:i]


# Un parcours ouvert d'ailleurs termine la bienvenue, qui le cacherait.
app = read("KyberNowApp.swift")
if "welcome.finish()" not in body(app, "private func enter()"): bad.append("enter() ne termine pas la bienvenue")
for f in ("func add(link", "func join(link", "func signIn(", "func open(_ url", "func openInvite("):
    b = body(app, f)
    if "journey." in b and "enter()" not in b[:b.index("journey.")]: bad.append(f"{f}…) ouvre un parcours sans enter()")
for p in ("SessionController.swift", "Cristal/ReglagesVrai.swift"):
    if re.search(r"journey\.(signIn|add|join|borrow|open|choose)\(", read(p)): bad.append(f"{p} ouvre un parcours sans passer par AppModel")

# Un ordinateur trouvé ne se choisit que par la porte (ListGate).
seen = 0
for path in glob.glob(f"{APP}/**/*.swift", recursive=True):
    text = read(path[len(APP) + 1:])
    for m in re.finditer(r"app\.add\(link: \w+\.candidate\)|model\.choose\(\w+\.candidate\)|pairing = PairTarget\(found: \w+\)|model\.start\(target\)|handoff\.choose\(\w+\)", text):
        seen += 1
        if "gate.run {" not in text[max(0, m.start() - 60):m.start()] and "ParcoursModel" not in path:
            bad.append(f"{path[len(APP) + 1:]} : {m[0]} sans gate.run")
if seen < 8: bad.append(f"{seen} choix vus seulement : la liste est à revoir")

# « Dans Admin » ne recopie jamais l'empreinte reçue.
check = body(read("Cristal/Parcours.swift"), "struct CheckComputer")
if check.count("fingerprint: model.seen") != 1 or "FingerprintGroups(fingerprint: nil" not in check: bad.append("la vignette « Dans Admin » recopie l'empreinte reçue")

for b in bad: print("ÉCHEC  ", b)
if bad: sys.exit(1)
print(f"ok      entrées du parcours, {seen} choix sous la porte, vignette neutre")
