// Les règles de textes.mjs : où va chaque texte des maquettes, ce qui n'en est
// pas un, les valeurs de démonstration, et les noms de clés.

/** Groupes des maquettes qui ne sont pas des textes d'app : décor, page d'identité, site, première version des réglages. */
export const IGNORES = ["examples", "site", "computer", "sounds", "brand", "v2", "m"];

/** domaine → [groupe des maquettes, préfixe dans le catalogue, clés écartées, clés gardées (toutes, d'office)].
 *  Écartés : commandes des scènes, menus et dialogues dessinés par le système, et lignes qui ne sont que des données
 *  d'exemple (une personne, un appareil, une mesure) : l'app y met les siennes. */
const SCENES = /^\w+\.s\./;
export const DOMAINES = {
  // Link : accueil, connexion, erreurs, titres, recherche, demandes reçues ; premiers pas, ajout, partage ; télé et téléphone.
  link: [["link", "", /^(home\.(account|name|os)|connection\.name|windowTitle)$/], ["ti", "titles", /^(quand|noms|situ)\.|^sam$|^dem\.(mac|tel)$/], ["parcours", "start", /^(o|e|n|fa)\.|^g1\.qui$|^co\.nom$/],
    ["tv", "tv", /^home\.(name|os|state|display|launch|profiles\.\d|console\.(name|state))|^account\.code$/],
    ["phone", "phone", /^home\.(name|os|state|account|profiles\.\d)|^pairing\.code$/], ["p", "", /^(listes|ordis|relais|id|site)\.|^(eteint)$/]],
  session: [["session", "", /^sc\.|^cam\.d$|^fen\.\d$|^manette\d$|^st\.(mesv|sonv)$/]],
  // Réglages, avec ceux de la télé, le prêt et « Regarder ».
  settings: [["rg", "", /^(exemple|maquette)$|^scene\.(session|libre|jours)|^test\.(mes\.|exemple$)|^vid\.liste|^rev\.exemple$|^vitre\.vue$|^app\.(camille|studio|psn|cons)\.|^app\.(puce|ecranV|sortieV)$|^inv\.(demande|demandeD|depuis\.\d)$/],
    ["su", "", /^sel\.|^tv\.faits\.l\.\d\.1$|^tv\.taille\.|^pr\.(h|a|n|os|heure|fin)$/]],
  // Consoles PlayStation, client web, manettes, HDR et test Auto à la télé.
  games: [["jeux", "", /^(ps4|ps5|c1|c2|jeu)$|^en\.(tele|port)$|^h\.o\.|^m\.[a-d]$|^a\.m\.\d$|^a\.r\.\d[vs]$/]],
  // Démarrage, KyberNow Link OS, console portable, légende des boutons, clavier à l'écran.
  linkos: [["demarrage", "", /^(o|f|s|b|fr)\.|^d\.(compte|reseau|manettes|ecran|son|langue|avance)E$|^k\.(compte|general)E$|^o2\.\w+E$/]],
  // Installateur de Link, icône près de l'horloge, notifications.
  system: [["systeme", "", /^(o|s|hb|vu|no|ca|pi|l|v)\.|^mb\.(menus|date|dateW)$|^(pc|mac|grenier|tel|tab)$|^n\.(q|qT|non|oui)$|^nt\.now$|^h\.(image|suite)$|^c\.v[14]$|^lk\.(mesures|nb)$|^pp\.e\d$/]],
  installer: [["installer", "", /^checks\.items\.\w+\.value$|^device\.code$/], ["pt", "station", SCENES, /^in\./]],
  // Admin et relais : écrans refaits, accès par le navigateur, part d'Admin des nouvelles fonctions ; suite d'Admin.
  admin: [["admin", "", /^computer$|\.items\.\w+\.(name|detail|trusted|code)$|^events\.\w+\.time$|^home\.access\.(devices|accounts)$/], ["acc", "features", /^parc\.|^cpt\.qui$/],
    ["pt", "", /^\w+\.s\.|^(o|a2)\.|^g\.(mail|pc|famille|equipe)$|^aj\.nomV$|^am\.(idV|[fd]\d\w?)$|^ck\.k\d|^cp\.p\d|^us\.u\d|^jo\.l\d|^ev\.\d/, /^(o|a2|g|ea|ck|aj|cp|us|am|av|jo|ev|bn)\./]],
  relay: [["relay", "", /^admin\.address$|\.items\.\w+\.(name|detail|code|trusted)$|^admin\.teams\.(item|detail)$/], ["p.relais", "admin", /^(appareils|comptes|equipes)\.|^(session|depuis|debit|petit|grand)$|^version\.(dep|notes|lignes)/],
    ["pt", "", /^\w+\.s\.|^r2\.|^es\.(eq\.[gj]\d\w?|ordi\.(p\d\w?|sous|l1)|pers\.\d|secu\.([an]\d\w?|pkD)|dep\.j\d|fam\.k\d?)$|^pa\.journal\.f$|^ap\.(tv|app)\.quoi$/, /^(r2|fo|ap|es|pa|ma)\./]],
  // Guide et pages du site.
  guide: [["pt", "", SCENES, /^gu\./]],
};

/** Valeurs de démonstration → variables : [[motif français, motif anglais] ou [motif commun], variable]. Dans l'ordre. */
export const REGLES = [
  [[/(?:[Ll]’)?iPhone de Camille/g, /Camille’s iPhone/g], "{appareil}"],
  [[/Tablette de la cuisine|Télé du salon/g, /(?:[Tt]he )?(?:Kitchen tablet|[Ll]iving[- ]room TV)/g], "{appareil}"],
  [[/d’\{appareil\}/g, /$^/], "de {appareil}"],
  [[/PC de Sam|PC du bureau|Station 3D/g, /Sam’s PC|Study PC|3D workstation/g], "{ordinateur}"],
  [[/Studio M[ée]ridien/g], "{equipe}"],
  [[/(?:camille|relais|relay)@ex[ea]mple\.org/g], "{adresse}"],
  [[/\b(?:Camille|Sam|Nadia|Léo|Hugo)\b/g], "{personne}"],
  [[/share\.kybernow\.app/g], "{relais}"],
  [[/\b0\.(?:9[01]|13\.5)\b/g], "{version}"],
  [[/\b(?:482|730)[\s\u202f](?:913|264)\b/g], "{code}"],
  [[/\d{1,2}[\s\u00a0](?:janvier|décembre)(?:[\s\u00a0]\d{4})?/g, /\d{1,2} (?:January|December)(?: \d{4})?/g], "{date}"],
  [[/\b18[\s\u00a0]h\b|\b\d\d:\d\d\b/g, /\b\d\d:\d\d\b/g], "{heure}"],
];

/** Les phrases que ces règles ne suffisent pas à ouvrir : groupe:clé → [français, anglais]. */
export const REMPLACE = {
  "link:home.display": ["Écran de {definition} à {hz} Hz, à la taille de cet écran", "{definition} display at {hz} Hz, sized for this screen"],
  "session:sh.via2": ["Navigateur · depuis {duree}", "Browser · for {duree}"],
  "session:ami.reste": ["Encore {duree}", "{duree} left"],
  "session:fa.texte": ["Le débit est passé de {n} à {m} Mbit/s pour que l’image reste fluide.", "The bitrate went from {n} to {m} Mbit/s to keep the picture smooth."],
  "session:ab.hote": ["Rien n’a bougé depuis {duree}. Sans réponse, la session se ferme ; vos fenêtres restent ouvertes.", "Nothing has moved for {duree}. With no answer, the session closes; your windows stay open."],
  "session:ab.inv": ["Rien n’a bougé depuis {duree}. Sans réponse, vous quittez le partage.", "Nothing has moved for {duree}. With no answer, you leave the share."],
  "session:ab.ami": ["Rien n’a bougé depuis {duree}. Sans réponse, l’ordinateur est rendu à {n}.", "Nothing has moved for {duree}. With no answer, the computer goes back to {n}."],
  "session:ab.rec": ["Rien n’a bougé depuis {duree}. La session reste ouverte tant que l’enregistrement tourne, et se fermera ensuite.", "Nothing has moved for {duree}. The session stays open while recording, and closes afterwards."],
  "rg:r.dossier.1": ["Vidéos › KyberNow. {place} libres sur ce disque.", "Videos › KyberNow. {place} free on this disk."],
  "rg:r.testpad.1": ["{manette}. Chaque bouton s’allume quand vous appuyez.", "{manette}. Each button lights up when you press it."],
  "rg:debit.limiteD": ["Mesuré le {date}", "Measured on {date}"],
  "rg:scene.sous": ["95 % des images sous {latence} ms", "95% of frames under {latence} ms"],
  "su:pr.annuleH": ["{a} est prévenu. Le créneau suivant reste : {creneau}.", "{a} has been told. The next slot stays: {creneau}."],
  "su:pr.annuleT": ["Votre créneau d’aujourd’hui est annulé. Le prochain reste prévu : {creneau}.", "Today’s time slot is cancelled. Your next one still stands: {creneau}."],
  "su:pr.dispoT": ["Votre créneau : {creneau}.", "Your time slot: {creneau}."],
  "su:pr.lienT": ["Il s’ajoute à votre accueil. Vous l’emprunterez avec votre identifiant, « {identifiant} ».", "It’s added to your home screen. You’ll borrow it with your username, “{identifiant}”."],
  "su:pr.reste": ["Encore {duree}", "{duree} left"],
  "su:pr.m.preavis": ["Reprise dans {duree}", "Taking back in {duree}"],
  "jeux:en.quoi": ["Comptes : {comptes}. Consoles : {consoles}.", "Accounts: {comptes}. Consoles: {consoles}."],
  "jeux:re.recu": ["Reçu. Comptes : {comptes}. Consoles : {consoles}.", "Received. Accounts: {comptes}. Consoles: {consoles}."],
  "jeux:w.ecran": ["Écran de {definition} à {hz} Hz, à la taille de cette page", "{definition} display at {hz} Hz, sized for this page"],
  "jeux:a.r.2t": ["{n} accepte {debit} Mbit/s, avec une marge", "{n} accepts {debit} Mbit/s, with a margin"],
  "demarrage:q.dock": ["Écran de {definition} à {hz} Hz : interface de la télé", "{definition} display at {hz} Hz: TV interface"],
  "systeme:h.reposT": ["Dernière session : {appareil}, {quand}", "Last session: {appareil}, {quand}"],
  "systeme:h.sessionT": ["Depuis {duree} · {definition} à {hz} Hz", "For {duree} · {definition} at {hz} Hz"],
  "systeme:h.pretT": ["Encore {duree} · avec son compte Steam", "{duree} left · with their Steam account"],
  "systeme:lk.vu": ["Vu {quand}", "Last seen {quand}"],
  "systeme:lk.vua": ["Vu il y a {duree}", "Last seen {duree} ago"],
  "systeme:lk.inviteT": ["Spectateur · {latence} ms · {ips} i/s", "Viewer · {latence} ms · {ips} fps"],
  "systeme:lk.amiT": ["Encore {duree} · {latence} ms · {ips} i/s", "{duree} left · {latence} ms · {ips} fps"],
  "systeme:nt.inviteT": ["Partage de l’écran {ecran} · hors de chez vous", "Sharing display {ecran} · away from home"],
  "systeme:nt.recT": ["{duree}, dans Vidéos › KyberNow.", "{duree}, in Videos › KyberNow."],
  "installer:stepLabel": ["Étape {n} sur {m}", "Step {n} of {m}"],
  "pt:in.b1d": ["Il vous faut la version {requise} ou plus récente. Vous avez la {actuelle}. Mettez-le à jour sur le site de NVIDIA, puis revenez ici.", "You need version {requise} or later. You have {actuelle}. Update it on the NVIDIA website, then come back here."],
  "admin:home.status.good.checked": ["Vérifié il y a {duree}", "Checked {duree} ago"],
  "admin:home.status.problem.text": ["L’horloge de cet ordinateur retarde de {duree}. Hors de chez vous, vos appareils sont refusés.", "This computer’s clock is {duree} slow. Away from home, your devices are being refused."],
  "admin:home.session.active": ["{appareil} · depuis {duree}", "{appareil} · for {duree}"],
  "admin:events.recording.text": ["Enregistrement terminé, {duree}", "Recording saved, {duree}"],
  "acc:reveil.hier": ["{quand}, depuis {appareil}. {n} était en ligne {duree} après.", "{quand}, from {appareil}. {n} was online {duree} later."],
  "acc:cpt.dernier": ["Ouvert {quand}, pendant {duree}", "Opened {quand}, for {duree}"],
  "acc:etat.pris": ["{p} s’en sert depuis {duree}", "{p} has been using it for {duree}"],
  "pt:aj.demD": ["{modele} · sur votre réseau · il y a {duree}", "{modele} · on your network · {duree} ago"],
  "pt:am.lienA": ["{personne} scanne ce QR code avec KyberNow Link, ou ouvre le lien dans un navigateur. Son identifiant est *{identifiant}*, avec son mot de passe.", "{personne} scans this QR code with KyberNow Link, or opens the link in a browser. The user name is *{identifiant}*, with their own password."],
  "relay:admin.status.good.text": ["Ordinateurs reliés : {ordinateurs}. Sessions en cours : {sessions}.", "Computers connected: {ordinateurs}. Sessions in progress: {sessions}."],
  "p.relais:sso.dernierV": ["{quand}, sans erreur", "{quand}, no error"],
  "pt:ap.memeR": ["Le même réseau que vous, il y a {duree}", "The same network as you, {duree} ago"],
  "pt:ap.autreR": ["Un autre réseau que le vôtre ({adresseIp}), il y a {duree}", "A different network from yours ({adresseIp}), {duree} ago"],
  "pt:es.secu.apD": ["Allumée · codes de secours restants : {n}", "On · recovery codes left: {n}"],
  "pt:es.ac.pas": ["Étape {n} sur {m}", "Step {n} of {m}"],
  "pt:es.sup.1": ["{ordinateurs} : détachés. Les appareils ajoutés par code gardent leur accès.", "{ordinateurs}: unlinked. Devices added with a code keep their access."],
  "pt:es.sup.2": ["{personnes} ne pourront plus les ouvrir.", "{personnes} will no longer be able to open them."],
  "pt:fo.inscription.e2": ["Encore {n} caractères.", "{n} more characters needed."],
  "pt:ma.appareil.d.1": ["{appareil}", "{appareil}"],
  "pt:ma.secu.d.2": ["Depuis {navigateur}", "From {navigateur}"],
};

/** Ce qui trahit une valeur de démonstration. */
export const DEMO = new RegExp(["Camille|Nadia|\\bSam\\b|\\bL[ée]o\\b|Inès|Hugo|Martin\\b|M[ée]ridien", "PC (du|de) |Study PC|[Ll]iving[- ]room TV|Télé du salon|Tablette de la|Kitchen tablet|Station 3D|3D workstation|PS[45] (du|de)",
  "ex[ea]mple\\.org|share\\.kybernow\\.app|\\b0\\.(9[01]|13\\.5)\\b|192\\.168|198\\.51|203\\.0\\.113", "Logitech|8BitDo controller|Apple M\\d|GeForce RTX \\d{4}|412", "· ex[ea]mple", "\\d[,.]\\d+[\\s\\u00a0]ms|\\d{3,4}[\\s\\u00a0]×[\\s\\u00a0]\\d{3,4}",
  "\\b18[\\s\\u00a0]h\\b|\\b\\d\\d:\\d\\d\\b", "\\d[\\s\\u00a0](décembre|janvier)|\\d (December|January)|(samedi|mercredi) (\\d|prochain)", "[Dd]epuis \\d+[\\s\\u00a0]min|\\bmoved for \\d+|\\bfor (3|12|25|34) min\\b|\\bfor 1 h 12|[Ee]ncore 1[\\s\\u00a0]h|\\d{3}[\\s\\u00a0\\u202f]\\d{3}\\b"].join("|"));
/** Les mêmes mots, là où ils sont vrais : le relais d'office, une adresse d'exemple dans un champ, une taille fixe, une mesure publiée. */
export const PERMIS = /^(parcours:r\.(retour|x)|rg:app\.relais[TEF]|pt:es\.add\.ph|session:fa\.fait|pt:gu\..*|jeux:rg\..*)$/;

// ── Noms de clés ────────────────────────────────────────────────────────────

/** Première partie d'une clé des maquettes → rubrique lisible. Une abréviation absente d'ici arrête le script. */
const RUBRIQUES = {
  session: { bo: "position", g: "group", t: "panel", etat: "state", p: "profile", pa: "profileHelp", fp: "formatRefused", hdr: "hdr", agr: "upscaling", q: "guestQuality", v: "channels", muet: "muted", cam: "camera", k: "keys", s: "mouse", sm: "mouseChoice", st: "statistics", im: "immersive", me: "sessionMenu", mv: "gamepadView", mva: "gamepadViewHelp", mf: "gamepadFeatures",
    to: "touch", def: "resolution", pin: "pinPad", pad: "onScreenPad", tele: "tvMouse", pg: "sharePages", sh: "share", n: "count", r: "role", pr: "lend", en: "recording", or: "displays", cote: "side", ec: "addDisplay", su: "continueOn", quoi: "continueWhat", e: "step", ea: "stepHelp", ch: "path", fin: "leave", inv: "guest", ami: "borrower", fa: "weakNetwork", co: "connectionLost", au: "openElsewhere", re: "relayNotice",
    ps: "playstation", web: "web", pads: "controllers", ecr: "display", rc: "shortcuts", ab: "stillThere", ar: "arrival", tv: "tv" },
  systeme: { h: "status", p: "installSteps", b: "installWelcome", c: "installChecks", op: "installOptions", i: "installProgress", a: "account", d: "found", k: "pairing", r: "notFound", m: "upgrade", e: "alreadyInstalled", u: "uninstall", f: "appOpen", g: "diskSpace", n: "macNetwork", x: "macCopy", q: "linuxDownload", et: "iconState", ed: "iconStateSign", st: "stationMenu", da: "request",
    pg: "page", pp: "share", pl: "lend", pw: "browser", ps: "stationPage", lk: "linkMenu", nt: "notification", mb: "systemMenu", av: "stationNotice" },
  parcours: { g: "common", b: "welcome", b1: "welcomeScreen1", b2: "welcomeScreen2", b3: "welcomeScreen3", co: "account", v: "emptyHome", s: "accountHint", m: "update", a: "add", ac: "compareCode", al: "scan", ad: "address", ae: "checkComputer", af: "wrongComputer", ai: "credentials", ok: "added", p1: "passwordChanged", p2: "reinstalled", c: "connecting", x: "failed", x1: "noAnswer", x2: "asleep", x3: "noPicture",
    sess: "session", j: "join", ja: "joinWaiting", jr: "joinRefused", jm: "joinNoAnswer", f1: "shareStopped", f2: "removedFromShare", f3: "takenOver", f4: "sessionStopped", k: "tvAccount", r: "relay", d: "deviceAccess", g1: "manageAccount" },
  demarrage: { l: "slowStart", w: "welcome", kb: "keyboard", g: "legend", x: "buttonName", lo: "setupStep", c: "card", bo: "boot", m: "controller", la: "language", r: "network", u: "place", p: "computer", z: "emptyHome", d: "boxSettings", v: "systemUpdate", k: "handheldSettings", o2: "computerSettings", v2: "afterSleep", q: "docking", i: "library" },
  jeux: { as: "pairing", cp: "accounts", en: "send", re: "receive", rg: "settings", g: "keyGroup", b: "consoleButton", t: "keyName", w: "web", m: "controllers", h: "hdr", a: "autoTest", z: "stickFix" },
  su: { tv: "tv", pr: "lend" },
  pt: { g: "common", ea: "signIn", ck: "remoteKeys", aj: "addDevice", cp: "account", us: "users", am: "friends", av: "advanced", jo: "log", ev: "eventList", bn: "banner", in: "installer", fo: "forms", ap: "approve", es: "space", ma: "mail", pa: "pages", gu: "guide" },
};
/** Parties du milieu et noms de listes. */
const PARTIES = { eq: "team", dep: "deploy", pers: "people", ordi: "computer", secu: "security", sup: "deleteAccount", ac: "tour", add: "addPerson", fam: "family", conf: "privacy", gest: "manager", tv: "tv", app: "app", ratt: "link", non: "refused", pris: "alreadyExists", mdp: "password", 404: "notFound",
  j: "endDates", st: "steamChoices", jours: "dayInitials", joursL: "days", ecL: "encoders", caL: "captureMethods", nivL: "levels", src: "sources", o: "tabs", qs: "qualities", d: "durations", s: "steamChoices", souris3: "mouseChoices", ch: "consoleSteps",
  f: "filters", l: "rows", l2: "rows2", l3: "rows3", l4: "rows4", p: "profiles", pt: "profileHelp", bouge: "drifting", bougeT: "driftingHelp", fait: "fixed" };
const PARTIES_GUIDE = { a: "home", c: "contents", r: "remoteAccess", f: "faq", d: "download", t: "technology", s: "sharePage", g: "groups", e: "steps", ed: "stepHelp", ev: "stepValues" };
const CONFIRME = { fin: "endSession", stop: "stopStation", redem: "restartStation", repr: "takeBack", mdp: "resetPassword", quit: "closeIcon", lredem: "restartRemoteStation" };
const ROLE = { t: "title", x: "text", xs: "textDuringSession", o: "confirm", n: "alternative" };
const REGLAGES = { r: "setting", v: "value", b: "button", k: "searchWords", rub: "section", inv: "guests", vid: "videos", maj: "stationUpdate", fic: "computerCard", fen: "windowSize", fenN: "windowSizeNote", agr: "upscaling", clv: "autoKeyboard", che: "path", man: "gamepadView", rev: "wake", tit: "titles", tel: "phone", sur: "customResolution", dernier: "lastSession", vitre: "comparison", droit: "trust", app: "app", moi: "thisDevice", moiTel: "thisPhone", lemoi: "thisDeviceInline", lemoiTel: "thisPhoneInline", oui: "yes", non: "no" };

const TITRES = { ecr: "useAsDisplay", pal: "search", dem: "request", un: "countOne", nombre: "count", nb: "count", nb1: "countOne", ok: "done", go: "add", la: "shown", reveil: "wake" };

/** Un nom tiré des premiers mots du texte anglais : « Request from {p} » → requestFrom. */
function mots(en, n) {
  const m = en.replace(/\{\w+\}/g, " ").normalize("NFD").replace(/[\u0300-\u036f’']/g, "").replace(/[^A-Za-z0-9]+/g, " ").trim().split(" ").filter(Boolean).slice(0, n);
  const nom = m.map((x, i) => (i ? x[0].toUpperCase() + x.slice(1).toLowerCase() : x.toLowerCase())).join("");
  return /^\d/.test(nom) ? "n" + nom : nom;
}

export function nomDeCle(groupe, cle, en, n) {
  const s = cle.split(".");
  if (groupe === "rg") {
    const tete = REGLAGES[s[0]] ?? s[0], libelles = { r: ["label", "help"], rub: ["title", "help"], b: ["label", "done"] }[s[0]];
    if (libelles && s.length === 3 && libelles[+s[2]]) return [tete, s[1], libelles[+s[2]]].join(".");
    return [tete, ...s.slice(1).map((x) => ({ l: s[0] === "sur" ? "width" : "rows", h: "height" })[x] ?? x)].join(".");
  }
  const table = RUBRIQUES[groupe];
  if (groupe === "ti") return [TITRES[s[0]] ?? s[0], ...s.slice(1).map((x) => TITRES[x] ?? x)].join(".");
  if (!table) return cle;
  if (groupe === "systeme" && s[0] === "q" && s.length === 3 && CONFIRME[s[1]]) return `confirm.${CONFIRME[s[1]]}.${ROLE[s[2]]}`;
  if (groupe === "su" && s[0] === "tv" && s.length > 3 && ["r", "rub"].includes(s[1])) return `tv.${s[1] === "r" ? "setting" : "section"}.${s[2]}.${["label", "help"][+s[3]] ?? s[3]}`;
  if (groupe === "su" && s[0] === "tv" && ["v", "b"].includes(s[1])) return ["tv", s[1] === "v" ? "value" : "button", ...s.slice(2)].join(".");
  let fin = s.length;
  while (/^\d+$/.test(s[fin - 1])) fin--;
  const nombres = s.slice(fin), corps = s.slice(0, fin);
  if (corps.length === 1 && !table[s[0]] || corps.length === 1 && !nombres.length) return nombres.length ? ["common", corps[0], ...nombres].join(".") : `common.${mots(en, n) || cle}`;
  const tete = table[s[0]] ?? (s[0].length > 3 ? s[0] : null);
  if (!tete) throw new Error(`${groupe}:${cle} : rubrique abrégée inconnue, à nommer dans textes-regles.mjs`);
  const lisible = (x) => (groupe === "pt" && s[0] === "gu" && /^[ls]\d$/.test(x) ? `${x[0] === "l" ? "app" : "station"}${x[1]}` : undefined) ?? (groupe === "pt" && s[0] === "gu" ? PARTIES_GUIDE[x] : undefined) ?? PARTIES[x] ?? (x.length > 3 ? x : null);
  const milieu = corps.slice(1, nombres.length ? undefined : -1).map((x) => lisible(x) ?? (nombres.length ? x : null)).filter((x) => x && x !== "_");
  return [tete, ...milieu, ...(nombres.length ? nombres : [mots(en, n) || s.at(-1)])].join(".");
}
