"""Chaque appel qui sort de l'appareil passe par RealNetwork (KyberKit), et chaque
verrou compte : ôtés un par un, l'essai doit le voir."""
import glob, re, sys

ROOT = sys.argv[1]
OUT = re.compile(r"\b(kn_console_new(?:_relay|_account)?|kn_account_(?:computers|finish_sign_in|lan_reach|probe|request_access|access_status|settings_fetch|settings_put"
                 r"|sign_in(?:_switching)?|sign_out|tv_code|tv_poll)|kn_relay_presence|kn_share_(?:join(?:_anywhere|_link)?|wait|watch|leave|cancel)"
                 r"|kn_lend_(?:borrow|cancel|leave|status|wait)|kn_invite_redeem|kn_ps_(?:search(?:_at)?|regist|wake|start|account|remote_open|handoff_(?:discover|send|receive))"
                 r"|kn_wake|kn_session_start|kn_journal_upload|kn_autotest_start|NearWatch|NWBrowser|NWConnection|NWListener|URLSession\.shared\.\w+|\w+\.load\(URLRequest)\(")
# Passent par une fonction qui porte le verrou, ou par une console faite sous lui.
UNDER = re.compile(r"\b(?:blocking|joining)\b|\bcall \{")
LOCK = re.compile(r"RealNetwork\.(?:allowed\b|reaches\([^()]*(?:\([^()]*\))?[^()]*\))")
# Des recherches qui tournent en boucle : elles ne partent même pas.
LOOPS = {"apps/macos/KyberNow/PlayStation.swift": ["func startSearching("]}
PLACES = ["apps/macos/KyberKit", "apps/macos/KyberNow", "apps/apple/Cristal", "apps/apple/Block", "apps/ios/KyberNowIOS", "apps/tvos/KyberNowTV"]
HELPERS = [f"apps/macos/KyberKit/{h}.swift" for h in ("AccountCore", "LendCore", "ShareCore")]


def body(code, at):
    at = code.index("{", at)
    depth = 0
    for i in range(at, len(code)):
        depth += {"{": 1, "}": -1}.get(code[i], 0)
        if not depth: return code[at:i]
    return code[at:]


def look(path, code):
    """Les appels vus dans ce fichier, et ceux que rien ne retient."""
    seen, bare = 0, []
    for m in OUT.finditer(code):
        seen += 1
        start = max(code.rfind("func ", 0, m.start()), code.rfind("init(", 0, m.start()), code.rfind("init?(", 0, m.start()))
        before = code[start:m.start()]
        if m[1] == "kn_console_new":
            ok = code.startswith("RealNetwork.nowhere", m.end()) or "guard RealNetwork.reaches(host) else" in before
        elif m[1] == "kn_console_new_relay":
            ok = "RealNetwork.allowed" in before
        else:
            ok = LOCK.search(before) or UNDER.search(before)
        if not ok: bare.append(f"{path}:{code[:m.start()].count(chr(10)) + 1} {m[1]}")
    for head in LOOPS.get(path, []):
        if not LOCK.search(body(code, code.index(head))): bare.append(f"{path} : {head}…)")
    if path in HELPERS and not LOCK.search(body(code, re.search(r"func blocking\b", code).start())): bare.append(f"{path} : blocking")
    return seen, bare


seen, bare, locks, blind = 0, [], 0, []
for place in PLACES:
    for file in sorted(glob.glob(f"{ROOT}/{place}/**/*.swift", recursive=True)):
        path = file[len(ROOT) + 1:]
        text = open(file, encoding="utf-8").read()
        code = re.sub(r"//.*", lambda m: " " * len(m[0]), text)
        n, b = look(path, code)
        seen += n
        bare += b
        if path.endswith("/RealNetwork.swift"): continue
        for m in LOCK.finditer(code):
            # Choisit ce que montre une démonstration ; le vrai verrou est dans KyberKit.
            if "le verrou est dans l'appel" in text[m.end():].split("\n", 1)[0]: continue
            locks += 1
            if len(look(path, code[:m.start()] + " " * len(m[0]) + code[m.end():])[1]) <= len(b):
                blind.append(f"{path}:{code[:m.start()].count(chr(10)) + 1}")
if seen < 40: bare.append(f"{seen} appels vus seulement : la liste est à revoir")
for b in bare: print("ÉCHEC   sans RealNetwork :", b)
for b in blind: print("ÉCHEC   ce verrou pourrait sauter sans être vu :", b)
if bare or blind: sys.exit(1)
print(f"ok      {seen} appels vers le réseau, tous sous RealNetwork ; {locks} verrous, chacun nécessaire")
