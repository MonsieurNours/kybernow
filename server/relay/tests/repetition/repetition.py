#!/usr/bin/env python3
"""La marche à suivre de docs/relais-public-0-90.md, répétée en entier sur un relais d'essai, avec Docker.

Les commandes ne sont pas recopiées ici : elles sont lues dans la page et lancées telles quelles, dans l'ordre. Deux
choses changent : l'image de la 0.90 vient d'un registre local (elle n'est pas publiée), et `<date>` est la date de la
sauvegarde. Le domaine est `relais.test`, le certificat du relais vient d'une autorité d'essai. Aucun secret, aucun
lien avec un vrai relais.

    repetition.py <dossier de travail> <image de la 0.90> <programme des essais d'Admin>

Prévu pour la machine jetable de .github/workflows/relais-repetition.yml : le script pose un relais Docker, écrit en
root et ne nettoie rien. Il s'arrête à la première chose qui ne va pas.
"""
import http.cookies, html, json, os, re, socket, ssl, subprocess, sys, time, urllib.parse, urllib.request
from pathlib import Path

ICI = Path(__file__).resolve().parent
DEPOT = ICI.parents[3]
RELAIS = DEPOT / "server/relay"
PAGE = DEPOT / "docs/relais-public-0-90.md"
DOMAINE, PORT = "relais.test", 18443
AVANT, APRES = "0.13.5", "0.90.0"
OFFICIELLE = "ghcr.io/monsieurnours/kybernow-relay"
MDP = "cheval agrafe pile"

travail, IMAGE, ADMIN = Path(sys.argv[1]).resolve(), sys.argv[2], sys.argv[3]
LOCALE = IMAGE.rsplit(":", 1)[0]
R = travail / "relais"  # le dossier du relais, celui de docker-compose.yml
bilan: list[str] = []


class Souci(Exception):
    pass


def dit(texte: str) -> None:
    print("✓ " + texte, flush=True)
    bilan.append("- " + texte)


def lance(*args, cwd=None, entree=None, code=0) -> str:
    dossier = str(cwd or R)
    # docker-compose.yml lit PWD, que seul un terminal tient à jour.
    r = subprocess.run([str(a) for a in args], cwd=dossier, env=os.environ | {"PWD": dossier}, input=entree, text=True, capture_output=True)
    if code is not None and r.returncode != code:
        raise Souci(f"✗ {' '.join(map(str, args))} : code {r.returncode}\n{r.stdout}{r.stderr}")
    return r.stdout + r.stderr


def attends(f, quoi: str, secondes: float = 90, pas: float = 0.5):
    fin, dernier = time.monotonic() + secondes, None
    while time.monotonic() < fin:
        try:
            if v := f():
                return v
        except Exception as e:  # pas encore prêt
            dernier = e
        time.sleep(pas)
    raise Souci(f"✗ jamais vu : {quoi} ({dernier})")


# --- Les commandes de la page ---------------------------------------------------------------------------------


def commandes() -> dict[str, list[str]]:
    """Les blocs `sh` de la page, sous leur titre."""
    blocs: dict[str, list[str]] = {}
    titre, bloc = "", None
    for ligne in PAGE.read_text().splitlines():
        if bloc is None and ligne.startswith("#"):
            titre = ligne.lstrip("# ").strip()
        elif ligne.startswith("```"):
            if bloc is None:
                bloc = [] if ligne == "```sh" else False
            else:
                if bloc is not False:
                    blocs.setdefault(titre, []).append("\n".join(bloc))
                bloc = None
        elif isinstance(bloc, list):
            bloc.append(ligne)
    return blocs


BLOCS = commandes()
faits: set[tuple[str, int]] = set()


def bloc(titre: str, n: int = 0, quand: str = "") -> str:
    """Lance un bloc de la page, comme le ferait la personne : dans le même terminal, une ligne après l'autre."""
    trouve = [t for t in BLOCS if t.startswith(titre)]
    assert len(trouve) == 1, f"« {titre} » : {trouve}, la page a changé"
    texte = BLOCS[trouve[0]][n]
    faits.add((trouve[0], n))
    # « mettre dans .env : X=Y » se fait à la main : ici, par sed.
    texte = re.sub(r"^# mettre dans \.env : (\w+)=(\S+)$", r"sed -i 's|^\1=.*|\1=\2|' .env; grep -qx '\1=\2' .env", texte, flags=re.M)
    texte = texte.replace(f"{OFFICIELLE}:{APRES}", IMAGE).replace("<date>", quand)
    assert "kybernow.app" not in texte and OFFICIELLE + ":latest" not in texte, "une commande vise le vrai relais"
    print(f"\n── {trouve[0]} ({n + 1})\n{texte}\n──", flush=True)
    variables = travail / "variables"
    variables.touch()
    script = f". '{variables}'\nset -eo pipefail\n{texte}\ndeclare -p QUAND F > '{variables}' 2>/dev/null || true\n"
    r = subprocess.run(["bash", "-c", script], cwd=R, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    print(r.stdout, flush=True)
    if r.returncode:
        raise Souci(f"✗ {trouve[0]} : code {r.returncode}")
    return r.stdout


def quand() -> str:
    return re.search(r'QUAND="([^"]+)"', (travail / "variables").read_text())[1]


# --- Un petit navigateur --------------------------------------------------------------------------------------


class Navigateur:
    """Des pages et des formulaires, sans script : cookies gardés, certificat vérifié."""

    def __init__(self):
        self.pot: dict[str, str] = {}
        self.tls = ssl.create_default_context(cafile=str(travail / "ca.pem"))

    def demande(self, methode: str, chemin: str, corps: dict | None = None):
        donnees = urllib.parse.urlencode(corps).encode() if corps is not None else b""
        tete = [f"{methode} {chemin} HTTP/1.1", f"Host: {DOMAINE}", "Connection: close", "Accept-Language: fr", "Accept: text/html"]
        if self.pot:
            tete.append("Cookie: " + "; ".join(f"{k}={v}" for k, v in self.pot.items()))
        if corps is not None:
            tete += [f"Origin: https://{DOMAINE}", "Sec-Fetch-Site: same-origin", "Content-Type: application/x-www-form-urlencoded", f"Content-Length: {len(donnees)}"]
        with socket.create_connection(("127.0.0.1", PORT), 10) as brut, self.tls.wrap_socket(brut, server_hostname=DOMAINE) as s:
            s.sendall("\r\n".join(tete).encode() + b"\r\n\r\n" + donnees)
            recu = b""
            while m := s.recv(65536):
                recu += m
        entetes, _, page = recu.partition(b"\r\n\r\n")
        lignes = entetes.decode("latin1").split("\r\n")
        champs = [(k.strip().lower(), v.strip()) for k, _, v in (x.partition(":") for x in lignes[1:])]
        if ("transfer-encoding", "chunked") in champs:
            suite, page = page, b""
            while suite:
                taille, _, suite = suite.partition(b"\r\n")
                n = int(taille, 16)
                if not n:
                    break
                page, suite = page + suite[:n], suite[n + 2:]
        for k, v in champs:
            if k == "set-cookie":
                for nom, c in http.cookies.SimpleCookie(v).items():
                    if c["max-age"] == "0" or not c.value:
                        self.pot.pop(nom, None)
                    else:
                        self.pot[nom] = c.value
        return int(lignes[0].split()[1]), dict(champs), page.decode("utf-8", "replace")

    def va(self, chemin: str, corps: dict | None = None):
        """Suit les redirections ; rend le code, l'adresse finale et la page."""
        code, champs, page = self.demande("POST" if corps is not None else "GET", chemin, corps)
        for _ in range(5):
            if code not in (302, 303):
                break
            chemin = champs["location"].removeprefix(f"https://{DOMAINE}")
            code, champs, page = self.demande("GET", chemin)
        return code, chemin, page

    def envoie(self, page: str, ou: str, **reponses):
        """Remplit et envoie le formulaire qui part vers `ou`."""
        for m in re.finditer(r"<form\b([^>]*)>(.*?)</form>", page, re.S):
            vers = html.unescape(re.search(r'action="([^"]*)"', m[1])[1])
            if vers.split("?")[0] != ou or "data-passkey" in m[1]:
                continue
            corps = {}
            for champ in re.findall(r"<input\b[^>]*>", m[2]):
                a = {k: html.unescape(v) for k, v in re.findall(r'([\w-]+)="([^"]*)"', champ)}
                if "name" in a and (a.get("type") not in ("radio", "checkbox") or re.search(r"\schecked\b", champ)):
                    corps[a["name"]] = a.get("value", "")
            return self.va(vers, corps | reponses)
        raise AssertionError(f"pas de formulaire vers {ou}")

    def connecte(self, adresse: str) -> "Navigateur":
        _, _, page = self.va("/compte/connexion")
        code, ou, page = self.envoie(page, "/compte/connexion", email=adresse, password=MDP)
        assert code == 200 and "/connexion" not in ou, f"{adresse} : {code} {ou}"
        if ou.startswith("/compte/bienvenue"):
            self.envoie(page, "/compte/bienvenue")  # « Passer » le tour
        return self

    def dedans(self) -> bool:
        _, ou, _ = self.va("/compte/ordinateurs")
        return "/connexion" not in ou


# --- Le relais d'essai ----------------------------------------------------------------------------------------


def ssl_(*args):
    lance("openssl", *args, cwd=travail)


def installe():
    """Un relais 0.13.5 comme le README l'installe, sur `latest`, avec des comptes."""
    travail.mkdir(parents=True)
    (travail / "ca.cnf").write_text("[req]\ndistinguished_name=n\nx509_extensions=v\nprompt=no\n[n]\nCN=Autorite d essai\n[v]\nbasicConstraints=critical,CA:TRUE\nkeyUsage=keyCertSign\nsubjectKeyIdentifier=hash\n")
    (travail / "leaf.cnf").write_text(f"basicConstraints=CA:FALSE\nauthorityKeyIdentifier=keyid\nsubjectAltName=DNS:{DOMAINE},DNS:*.{DOMAINE},DNS:localhost\n")
    import_ = travail / "certificat"
    import_.mkdir()
    for cle in ("ca.key", "certificat/privkey.pem"):
        ssl_("genpkey", "-algorithm", "EC", "-pkeyopt", "ec_paramgen_curve:P-256", "-out", cle)
    ssl_("req", "-x509", "-new", "-key", "ca.key", "-days", "2", "-config", "ca.cnf", "-out", "ca.pem")
    ssl_("req", "-new", "-key", "certificat/privkey.pem", "-subj", f"/CN={DOMAINE}", "-out", "relais.csr")
    ssl_("x509", "-req", "-in", "relais.csr", "-CA", "ca.pem", "-CAkey", "ca.key", "-CAcreateserial", "-days", "2", "-extfile", "leaf.cnf", "-out", "certificat/fullchain.pem")
    R.mkdir()
    for f in ("docker-compose.yml", "update.sh", "lego.sh", "prune-backups.sh"):
        (R / f).write_text(lance("git", "show", f"v{AVANT}:server/relay/{f}", cwd=DEPOT))
    for d in ("certs", "config", "secrets/dns", "data"):
        (R / d).mkdir(parents=True)
    for f in ("config/banlist.txt", "secrets/gandi_pat", "secrets/smtp_password"):
        (R / f).touch()
    lance("sudo", "chown", "65532:65532", R / "data")
    # Un relais qui suit `latest`, comme le relais public : ici, une étiquette locale posée sur la 0.13.5.
    lance("docker", "pull", "-q", f"{OFFICIELLE}:{AVANT}")
    lance("docker", "tag", f"{OFFICIELLE}:{AVANT}", f"{LOCALE}:latest")
    lance("docker", "push", "-q", f"{LOCALE}:latest")
    lance("docker", "rmi", f"{OFFICIELLE}:{AVANT}")
    (R / ".env").write_text(
        f"RELAY_DOMAIN={DOMAINE}\nRELAY_LISTEN=0.0.0.0:{PORT}\nRELAY_PUBLIC_PORT=443\nRELAY_ACCOUNTS=on\nRELAY_IMAGE={LOCALE}:latest\nRELAY_CERT_DIR={import_}\n"
    )
    lance("docker", "compose", "up", "-d", "--no-build")
    attends(sain, "le relais 0.13.5 en marche", 120)
    for adresse, nom in (("camille@exemple.org", "Camille"), ("nadia@exemple.org", "Nadia")):
        compte(adresse, nom)


def compte(adresse: str, nom: str) -> int:
    lance("docker", "compose", "exec", "-T", "relay", "kybernow-relay", "accounts", "add", adresse, "--name", nom, entree=MDP + "\n")
    return comptes()[adresse]


def comptes() -> dict[str, int]:
    """Adresse → numéro, comme les donne `comptes liste` (la 0.13.5 ne dit pas le numéro : 0)."""
    liste = lance("docker", "compose", "exec", "-T", "relay", "kybernow-relay", "comptes", "liste")
    return {m[2]: int(m[1] or 0) for m in re.finditer(r"^\s*(\d+)?\s*(\S+@\S+)", liste, re.M)}


def sante() -> dict:
    return json.loads(Navigateur().demande("GET", "/v1/health")[2])


def sain() -> bool:
    return lance("docker", "inspect", "kybernow-relay-relay-1", "--format", "{{.State.Health.Status}}").strip() == "healthy" and sante()["ok"]


class Station:
    """server/admin/src/station_essai.rs : une vraie Station, avec l'autorité de test ou sans."""

    def __init__(self, nom: str, acme: bool):
        self.dossier = travail / nom
        self.acme = acme
        self.demarre()

    def demarre(self):
        self.dossier.mkdir(exist_ok=True)
        for f in ("fin", "etat.json"):
            (self.dossier / f).unlink(missing_ok=True)
        env = os.environ | {"KN_ESSAI_DOSSIER": str(self.dossier), "KN_ESSAI_RELAIS": DOMAINE, "KN_ESSAI_JOINDRE": f"localhost:{PORT}", "KN_ESSAI_AUTORITE": str(travail / "ca.pem"), "KYBERNOW_NO_ANNOUNCE": "1"}
        if self.acme:
            env |= {"KYBERNOW_ACME_DIRECTORY": "https://localhost:14000/dir", "KN_ESSAI_AUTORITE_ACME": str(travail / "pebble.pem")}
        journal = open(self.dossier / "journal.txt", "a")
        self.p = subprocess.Popen([ADMIN, "station_d_essai", "--ignored", "--nocapture"], cwd=self.dossier, env=env, stdout=journal, stderr=journal)

    def etat(self) -> dict:
        assert self.p.poll() is None, "la Station d'essai s'est arrêtée"
        return json.loads((self.dossier / "etat.json").read_text())

    def arrete(self):
        (self.dossier / "fin").touch()
        self.p.wait(20)

    def rattache(self, n: Navigateur):
        url = attends(lambda: self.etat()["rattacher"], "le lien pour rattacher")
        _, _, page = n.va(url.removeprefix(f"https://{DOMAINE}"))
        n.envoie(page, "/compte/rattacher", action="rattacher")
        attends(lambda: self.etat()["rattachee"], "la Station rattachée")


# Une adresse IPv4 (sauf 0.0.0.0, celle d'écoute), une adresse IPv6, un e-mail.
ADRESSE = re.compile(r"(?<![\d.])(?!0\.0\.0\.0(?!\d))\d{1,3}(?:\.\d{1,3}){3}(?![\d.])|[0-9a-f]*::[0-9a-f]*|(?:[0-9a-f]{1,4}:){4,}|\S@\S", re.I)


def journal_du_relais() -> str:
    """Le journal du relais depuis son dernier démarrage."""
    depuis = lance("docker", "inspect", "kybernow-relay-relay-1", "--format", "{{.State.StartedAt}}").strip()
    return lance("docker", "compose", "logs", "--no-color", "--no-log-prefix", "--since", depuis, "relay")


def verifie(version: str, n: Navigateur, station: Station, encore_dedans: bool = True):
    """L'étape 5, avec ce qu'un relais d'essai permet."""
    attends(sain, f"le relais {version} en bonne santé", 120)
    assert sante()["version"] == version, sante()
    for chemin in ("/", "/compte/connexion", "/confidentialite", "/conditions"):
        for langue in ("fr", "en"):
            code, _, page = Navigateur().va(f"{chemin}?lang={langue}")
            assert code == 200 and "<h1" in page, f"{chemin} en {langue} : {code}"
    assert n.dedans() == encore_dedans, "la session ouverte avant " + ("est perdue" if encore_dedans else "vaut encore")
    # Attendre l'ordinateur chez le relais, pas chez lui : c'est la page qui le montre.
    neuf = Navigateur().connecte("camille@exemple.org")
    # Dans le journal depuis ce démarrage : la Station, elle, se croit jointe encore quelques secondes après un arrêt.
    attends(lambda: "Station connectée" in journal_du_relais(), "« Station connectée » dans le journal, depuis ce démarrage", 90)
    attends(lambda: station.etat()["joint"] and "Ordinateur d" in neuf.va("/compte/ordinateurs")[2], "l'ordinateur de nouveau chez le relais", 60)
    journal = lance("docker", "compose", "logs", "--no-color", "--since", "2m", "relay")
    mauvais = [l for l in journal.splitlines() if " ERROR " in l or "plus ancien" in l or "panicked" in l]
    assert not mauvais, "\n".join(mauvais)
    if version == APRES:
        # Des Stations se sont connectées, des comptes aussi : ni leur adresse IP, ni leur e-mail.
        adresses = [l for l in journal_du_relais().splitlines() if ADRESSE.search(l)]
        assert not adresses, "une adresse dans le journal :\n" + "\n".join(adresses)
    dit(f"en {version} : santé, pages, " + ("session d'avant gardée" if encore_dedans else "session d'avant fermée") + ", connexion, ordinateur revenu, journal sans erreur")


# --- La répétition --------------------------------------------------------------------------------------------


def coupure(depuis: float) -> str:
    def revenu():
        return sante()["ok"]

    attends(revenu, "le relais qui répond", 120, 0.1)
    return f"{time.monotonic() - depuis:.0f} s"


def repete():
    installe()
    camille = Navigateur().connecte("camille@exemple.org")
    station = Station("station", acme=False)
    station.rattache(camille)
    verifie(AVANT, camille, station)

    t = time.monotonic()
    sortie = bloc("1. La veille")
    assert sortie.strip().endswith(f"RELAY_IMAGE={OFFICIELLE}:{AVANT}"), "updater n'a pas pris l'image épinglée"
    dit(f"étape 1 : épinglé sur la {AVANT}, updater aussi ; coupure {coupure(t)}")
    assert AVANT in lance("docker", "compose", "exec", "-T", "relay", "kybernow-relay", "--version")
    verifie(AVANT, camille, station)

    assert APRES in bloc("2. L'image")
    dit("étape 2 : image téléchargée, rien relancé")

    t = time.monotonic()
    bloc("3. La sauvegarde", 0)
    lue = bloc("3. La sauvegarde", 1)
    assert "('ok',) (14,)" in lue and "(2, 2) (1,)" in lue, lue
    archive = R / f"backups/data-avant-0.90-{quand()}.tar.gz"
    assert archive.stat().st_mode & 0o077 == 0 and archive.stat().st_uid == os.getuid(), "sauvegarde lisible par d'autres"
    dit("étape 3 : sauvegarde relue, base saine, 2 comptes et 1 ordinateur, lisible par son propriétaire seul")
    assert "nom sans date" not in lance("sh", "prune-backups.sh", "backups"), "la rotation ne reconnaît pas la sauvegarde"

    bloc("4. Passer en 0.90")
    dit(f"étape 4 : relais en {APRES} ; coupure des étapes 3 et 4 : {coupure(t)}")
    for f in ("docker-compose.yml", "update.sh", "lego.sh"):
        assert (R / f).read_bytes() == (RELAIS / f).read_bytes(), f"{f} : pas repris de l'image de la {APRES}"
    dit("fichiers du compose de la 0.90 en place")
    verifie(APRES, camille, station)
    # Ce qui n'existe qu'en 0.90 : « Ouvrir dans le navigateur », avec un certificat de l'autorité de test.
    certificat()

    t = time.monotonic()
    assert AVANT in bloc("Avec la base d'aujourd'hui")
    dit(f"étape 6, base d'aujourd'hui : revenu en {AVANT} ; coupure {coupure(t)}")
    verifie(AVANT, camille, station)
    bloc("4. Passer en 0.90")
    verifie(APRES, camille, station)
    dit("la 0.90 remise ensuite, sans rien de plus")

    olga = compte("olga@exemple.org", "Olga")
    assert olga > 1_000_000, f"après une base d'avant, les numéros repartent bien plus loin : {olga}"
    avec_la_sauvegarde(camille, station, olga)
    station.arrete()

    oublies = {(t, i) for t, l in BLOCS.items() for i in range(len(l))} - faits
    assert not oublies, f"des commandes de la page n'ont pas été essayées : {oublies}"
    dit("toutes les commandes de la page ont été lancées")


def avec_la_sauvegarde(camille: Navigateur, station: Station, olga: int):
    titre = "Avec la sauvegarde"
    t = time.monotonic()
    bloc(titre, 0, quand())
    bloc(titre, 1)
    droits = bloc(titre, 2)
    assert not [l for l in droits.splitlines() if re.match(r"^[-d]r", l) and " 65532 " not in l], droits
    dit(f"étape 6, sauvegarde remise : coupure {coupure(t)}")
    verifie(APRES, camille, station, encore_dedans=False)
    la = comptes()
    assert "olga@exemple.org" not in la and la["camille@exemple.org"] == 1, la
    neuf = compte("paul@exemple.org", "Paul")
    assert neuf > olga, f"un numéro déjà donné ressert : {neuf}, après {olga}"
    dit("comptes d'avant la sauvegarde retrouvés, sessions fermées ; le compte suivant ne reprend le numéro de personne, pas même du compte perdu avec la base")


def certificat():
    """Une Station neuve, avec un compte neuf : certificat, clé, ouverture, puis relance sans rien redemander."""
    (travail / "pebble").mkdir()
    (travail / "pebble/config.json").write_text(json.dumps({"pebble": {
        "listenAddress": "127.0.0.1:14000", "managementListenAddress": "127.0.0.1:15000", "certificate": "test/certs/localhost/cert.pem",
        "privateKey": "test/certs/localhost/key.pem", "httpPort": 5002, "tlsPort": PORT, "ocspResponderURL": "", "externalAccountBindingRequired": False}}))
    v = "2.10.3"
    # Tous les noms mènent ici ; l'autorité vient au port du relais, comme au 443 d'un vrai.
    lance("docker", "run", "-d", "--name", "noms", "--network", "host", f"ghcr.io/letsencrypt/pebble-challtestsrv:{v}", "-defaultIPv4", "127.0.0.1", "-defaultIPv6", "",
          "-http01", "", "-https01", "", "-tlsalpn01", "", "-doh", "")
    lance("docker", "run", "-d", "--name", "pebble", "--network", "host", "-v", f"{travail}/pebble:/essai:ro", f"ghcr.io/letsencrypt/pebble:{v}", "-config", "/essai/config.json", "-dnsserver", "127.0.0.1:8053", "-strict")
    lance("docker", "cp", "pebble:/test/certs/pebble.minica.pem", travail / "pebble.pem")
    station = Station("station-neuve", acme=True)
    r = subprocess.run(["node", ICI / "ecran.mjs", station.dossier, DOMAINE, str(PORT), "nadia@exemple.org", MDP, travail / "images"], text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    print(r.stdout, flush=True)
    if r.returncode:
        raise Souci("✗ « Ouvrir dans le navigateur » n'aboutit pas")
    etat = station.etat()["certificat"]
    racine = ssl.create_default_context()
    racine.check_hostname = False
    racine.verify_mode = ssl.CERT_NONE
    (travail / "acme.pem").write_bytes(urllib.request.urlopen("https://localhost:15000/roots/0", context=racine).read())
    # Un navigateur qui ne connaît que l'autorité de test : c'est bien son certificat, pour ce nom, servi à travers le relais.
    with socket.create_connection(("127.0.0.1", PORT), 10) as brut, ssl.create_default_context(cafile=str(travail / "acme.pem")).wrap_socket(brut, server_hostname=etat["name"]) as s:
        servi = s.getpeercert(True)
    dit("certificat demandé à l'autorité de test, obtenu à travers le relais 0.90 et servi par la Station ; clé ajoutée, ordinateur ouvert dans Chrome")
    demandes = lambda: lance("docker", "logs", "pebble").count("There are now")  # noqa: E731
    avant = demandes()
    station.arrete()
    station.demarre()
    attends(lambda: station.etat()["certificat"]["state"] == "ready", "le certificat gardé")
    with socket.create_connection(("127.0.0.1", PORT), 10) as brut, ssl.create_default_context(cafile=str(travail / "acme.pem")).wrap_socket(brut, server_hostname=etat["name"]) as s:
        assert s.getpeercert(True) == servi, "un autre certificat après la relance"
    assert avant and demandes() == avant, "la Station a redemandé quelque chose à l'autorité"
    dit("Station relancée : le même certificat, rien redemandé")
    station.arrete()
    lance("docker", "rm", "-f", "pebble", "noms")


try:
    repete()
except BaseException as e:
    bilan.append(f"- **Arrêt** : {str(e)[:1500]}")
    print(e, flush=True)
    if R.is_dir():
        print(lance("docker", "compose", "ps", "-a", code=None), lance("docker", "compose", "logs", "--no-color", "--tail", "60", code=None), flush=True)
    for j in travail.glob("station*/journal.txt"):
        print(f"── {j}\n" + "\n".join(j.read_text().splitlines()[-40:]), flush=True)
    raise
finally:
    if resume := os.environ.get("GITHUB_STEP_SUMMARY"):
        Path(resume).write_text("## Répétition du passage en 0.90\n\n" + "\n".join(bilan) + "\n")
