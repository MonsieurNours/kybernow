"""Ce que l'essai du prêt ne voit pas : les écrans et la session qui s'en servent."""
import re, sys

APP = sys.argv[1]
read = lambda p: re.sub(r"//.*", "", open(f"{APP}/{p}", encoding="utf-8").read())
app, session = read("KyberNowApp.swift"), read("SessionController.swift")
pret, dialogs, card = read("Cristal/Pret.swift"), read("Cristal/PretDialogues.swift"), read("Cristal/PretSession.swift")
bad = []


def need(ok, what):
    if not ok: bad.append(what)


farewell = pret[pret.index("struct LendFarewellView"):]
need("alwaysDark: true" in farewell[:farewell.index("private struct Words")], "les fins de prêt suivent le thème clair")
need("needsPassword.contains(computer.id)" in app, "« Emprunter » ne redemande pas un mot de passe refusé")
need("lendModel?.heartbeat(view)" in app, "le code créé à l'accueil ne suit pas les vues reçues")
need('j.bool("steam") == true' in dialogs, "Steam listé sans être permis")
need("gate.run {" in card and "gate.show(" in card, "la carte de l'hôte répond dès qu'elle arrive")
need(re.search(r"LendAskActions\(request: a\.request, keys: true\) \{ yes in gate\.run", dialogs), "la demande à l'accueil répond dès qu'elle arrive")
need("BorrowedStore.probe" in dialogs and "LendCompare(name: i.host, fingerprint: i.fingerprint)" in dialogs, "un compte d'ami par adresse part sans comparer l'empreinte")
need("app.borrowed.proof(of: c.invite)" in dialogs and "guard proof == .sure" in dialogs, "« Emprunter » envoie le mot de passe sans comparer l'empreinte")
for a in ("../../ios/KyberNowIOS", "../../tvos/KyberNowTV"):
    borrow = read(f"{a}/AppModel.swift")
    borrow = borrow[borrow.index("func borrow("):][:900]
    need("!borrowed.needsPassword.contains(computer.id), let password" in borrow, f"{a[6:]} : un mot de passe refusé repart au lieu d'être redemandé")
for p in ("HomeView.swift", "../../ios/KyberNowIOS/Cristal/HomeBoard.swift"):
    need(re.search(r"answersBorrow\(c, changed: (app\.)?borrowed\.changed\.contains\(c\.id\)\)", read(p)), f"{p} : une Station qui a changé propose encore « Emprunter »")
need("computer.invite.fingerprint != nil" in app, "« Emprunter » part sans empreinte comparée")
need("c.invite.fingerprint != nil && app.borrowed.password" in read("Cristal/HomeHero.swift"), "jamais comparé, avec son mot de passe : « Emprunter » n'est pas proposé")
need('id: "retry"' in pret, "hors ligne, pas de « Réessayer »")
for h in ("onIdle = ", "onIdleEnd = "): need("engine." + h in session, f"{h}n'est pas branché : l'avis d'inactivité")
need(session.index("engine.onIdle = ") < session.index("engine.start(") , "onIdle posé après le départ : la Station ne saurait pas")
need("idleHere != nil" in session, "l'avis d'inactivité resterait caché pendant la partie")

for b in bad: print("ÉCHEC  ", b)
if bad: sys.exit(1)
print("ok      écrans et session du prêt")
