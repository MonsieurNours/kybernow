"""Chaque appel qui sort de l'appareil passe par RealNetwork (KyberKit)."""
import glob, re, sys

ROOT = sys.argv[1]
OUT = re.compile(r"\b(kn_console_new(?:_relay|_account)?|kn_account_(?:computers|finish_sign_in|lan_reach|probe|request_access|access_status|settings_fetch|settings_put"
                 r"|sign_in(?:_switching)?|sign_out|tv_code|tv_poll)|kn_relay_presence|kn_share_(?:join(?:_anywhere|_link)?|wait|watch|leave|cancel)"
                 r"|kn_lend_(?:borrow|cancel|leave|status|wait)|kn_invite_redeem|kn_ps_(?:search(?:_at)?|regist|wake|start|account|remote_open|handoff_(?:discover|send|receive))"
                 r"|kn_wake|kn_session_start|kn_journal_upload|kn_autotest_start|NWBrowser|NWConnection|NWListener|URLSession\.shared\.\w+|\w+\.load\(URLRequest)\(")
# Passent par une fonction qui porte le verrou, ou par une console faite sous lui.
UNDER = re.compile(r"\b(?:blocking|joining)\b|\bcall \{")
PLACES = ["apps/macos/KyberKit", "apps/macos/KyberNow", "apps/apple/Cristal", "apps/apple/Block", "apps/ios/KyberNowIOS", "apps/tvos/KyberNowTV"]

seen, bare = 0, []
for place in PLACES:
    for path in sorted(glob.glob(f"{ROOT}/{place}/**/*.swift", recursive=True)):
        text = open(path, encoding="utf-8").read()
        code = re.sub(r"//.*", lambda m: " " * len(m[0]), text)
        for m in OUT.finditer(code):
            seen += 1
            start = max(code.rfind("func ", 0, m.start()), code.rfind("init(", 0, m.start()), code.rfind("init?(", 0, m.start()))
            before = code[start:m.start()]
            if "RealNetwork" not in before and not UNDER.search(before):
                bare.append(f"{path[len(ROOT) + 1:]}:{text[:m.start()].count(chr(10)) + 1} {m[1]}")
for helper in ("AccountCore", "LendCore", "ShareCore"):
    text = open(f"{ROOT}/apps/macos/KyberKit/{helper}.swift", encoding="utf-8").read()
    body = text[re.search(r"func blocking\b", text).start():][:900]
    if "RealNetwork" not in body: bare.append(f"{helper}.swift : blocking")
if seen < 40: bare.append(f"{seen} appels vus seulement : la liste est à revoir")
for b in bare: print("ÉCHEC   sans RealNetwork :", b)
if bare: sys.exit(1)
print(f"ok      {seen} appels vers le réseau, tous sous RealNetwork")
