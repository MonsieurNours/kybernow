package fr.leslignesclaires.kybernow.core

import android.view.Surface

/**
 * Le pont JNI du cœur Rust (`libkybernow.so`, apps/android/jni). Les objets du
 * cœur passent en `Long` (0 : aucun), libérés par la fonction `…Free`
 * correspondante. Les réponses d'Admin reviennent en JSON :
 * `{"code": 0, "value": …}` ou `{"code": …, "error": "…"}`.
 */
object Native {
    init {
        System.loadLibrary("kybernow")
    }

    /**
     * Journal vers logcat (`KyberNow`) et, en copie, dans [journalDir] (`natif.log`, paniques Rust comprises : voir
     * `model/Journal.kt`), et langue des messages du cœur.
     */
    @JvmStatic external fun init(language: String, journalDir: String)

    /**
     * Ce que l'appareil a retenu de ses décodeurs (`decoder::Memory` du cœur), dans le fichier [path] ; [key] dit le
     * système et l'installation de l'app : sous une autre, tout est oublié. Au lancement, avant toute session.
     */
    @JvmStatic external fun decoderMemory(path: String, key: String)

    /** « Format vidéo » choisi à la main : ce que l'appareil avait retenu de ses décodeurs est oublié. */
    @JvmStatic external fun decoderForget()

    /**
     * PyroWave (docs/pyrowave-client-android.md) : la sonde du lancement, hors du fil principal (device Vulkan,
     * décodeur, image de test décodée et relue). `{"available": bool, "report": "GPU, chemin" ou la raison}`.
     */
    @JvmStatic external fun pyrowaveProbe(): String

    /** Un balayage de l'écran ([atNs], horloge de `System.nanoTime`) et leur période en ns ; 0 : plus mesuré. */
    @JvmStatic external fun screenVsync(atNs: Long, periodNs: Double, television: Boolean)

    // Profil Auto (docs/profil-auto.md ; apps/android/jni/src/autotest.rs).
    /**
     * Lance le test des conditions sur un fil du cœur : [console] est une poignée de `consoleNew…` que le test prend
     * ([ConsoleClient.detach] : ne pas la libérer) ; [deviceJson] `{screen: {width, height, refresh}, caps: {hevc,
     * hevc444, av1, hdr, pyrowave}, hdr, network, wired}` ; [name] le nom de l'ordinateur. [listener] reçoit
     * l'avancement puis la fin, depuis ce fil. 0 si rien n'a pu partir. À rendre par [autotestFree].
     */
    @JvmStatic external fun autotestStart(console: Long, deviceJson: String, name: String, listener: AutotestListener): Long
    /** Rend la poignée : le test s'arrête et ne dit plus rien. */
    @JvmStatic external fun autotestFree(handle: Long)
    /** Le résumé d'un résultat gardé, dans la langue de l'app : `[{key, title, value, reason}]` ; nul s'il est illisible. */
    @JvmStatic external fun autotestChoices(resultJson: String): String?
    /**
     * « Appliquer » un nouveau résultat : le plafond de l'encodeur à garder pour l'ordinateur (Mbit/s par écran, 0 : aucun ;
     * `AutoResult::next_encoder_max`), d'après celui gardé ([previous], 0 : aucun) ; un résultat illisible le laisse.
     */
    @JvmStatic external fun autotestEncoderMax(resultJson: String, previous: Int): Int
    /** Le test a-t-il été fait sur ce réseau ([network] : celui du moment, `relay` par le relais) ? */
    @JvmStatic external fun autotestSameNetwork(resultJson: String, network: String?): Boolean

    // Admin (hors session). Appels bloquants : jamais sur le fil principal.
    @JvmStatic external fun consoleNew(host: String, port: Int, user: String, password: String, pinned: String?): Long
    /** Comme [consoleNew], par le relais quand `routeJson` est donné (`{server, station, admin_fp}`) ; erreurs : 30 relais muet, 31 ordinateur éteint ou en veille, 32 accès coupé dans Admin. */
    @JvmStatic external fun consoleNewRelay(host: String, port: Int, user: String, password: String, pinned: String?, routeJson: String?): Long
    // Le relais (docs/relais.md) : la route d'un ordinateur d'après son `info` et l'empreinte connue, la présence chez le relais,
    // `KYBERNOW_RELAY` (0 normal, 1 toujours, 2 jamais), la ligne « Chemin » (0 Direct, 1 Par le relais, 2 Par le relais (TCP)).
    @JvmStatic external fun relayRouteFromInfo(infoJson: String, adminFp: String): String?
    @JvmStatic external fun relayPresence(relay: String, stationsJson: String): String
    @JvmStatic external fun relayMode(): Int
    @JvmStatic external fun relayPathLabel(transport: Int): String?
    /** Le relais sous sa forme normale (`share.kybernow.app` pour le 443, `relais.exemple.org:9443` sinon) ; `null` s'il ne se lit pas. */
    @JvmStatic external fun relayNormalize(addr: String): String?
    /** Le texte de link-ui d'une erreur du relais (30, 31, 32) avec le nom de l'ordinateur ; `null` pour un autre code. */
    @JvmStatic external fun relayErrorText(code: Int, name: String?): String?
    /** « Envoyer le journal » : `{relay, id, owner, url, expires_in}` ou `{error, detail}` (`journal::deposit`). Bloquant. */
    @JvmStatic external fun journalDeposit(relay: String, header: String, body: String): String?
    /** L'état d'un dépôt : 0 en attente, 1 ouvert, 93 plus là, 90 pas de réponse. Bloquant. */
    @JvmStatic external fun journalState(relay: String, id: String, owner: String): Int
    /** Retire un dépôt pas encore ouvert ; faux si le relais n'a pas répondu. Bloquant. */
    @JvmStatic external fun journalDiscard(relay: String, id: String, owner: String): Boolean
    /** Le relais tel qu'on le montre : `share.kybernow.app`, `relais.exemple.org:9443`, sans empreinte épinglée ni port 443. */
    @JvmStatic external fun relayLabel(addr: String): String
    @JvmStatic external fun consoleFree(handle: Long)
    @JvmStatic external fun consoleFingerprintSeen(handle: Long): String?
    @JvmStatic external fun consoleInfo(handle: Long): String?
    /** Jeux et apps à l'accueil (docs/titres.md) : un appel en JSON ; [handle] 0 s'il ne joint pas l'ordinateur. Voir [Titles]. */
    @JvmStatic external fun titles(handle: Long, callJson: String): String?
    @JvmStatic external fun consoleProbe(handle: Long): String?
    @JvmStatic external fun consolePreview(handle: Long, width: Int): ByteArray?
    /** Demande l'accès par code : `{"state": "ready", "id", "code", "fingerprint"}`, ou `{"state": "old", "fingerprint"}` (à comparer d'abord). */
    @JvmStatic external fun consolePairAsk(handle: Long, deviceJson: String, compared: Boolean): String?
    @JvmStatic external fun consolePairStatus(handle: Long, id: String): String?

    // La Station (réglages d'un ordinateur) : redémarrer, mettre à jour, adresse d'Admin.
    // Refus : codes 10 à 15, avec `kind`, `device` et `seconds` (voir [Reply.Failed]).
    @JvmStatic external fun consoleStationRestart(handle: Long, deviceId: String?, force: Boolean): String?
    @JvmStatic external fun consoleStationUpdate(handle: Long, deviceId: String?, force: Boolean): String?
    /** Adresse MAC tapée à la main, lue par le cœur : `AA:BB:CC:DD:EE:FF`, ou nul si elle ne vaut rien. */
    @JvmStatic external fun wakeParseMac(text: String): String?
    /** Adresse d'Admin sans connexion, écrite par le cœur (crochets d'une IPv6 compris). */
    @JvmStatic external fun adminUrl(host: String, port: Int): String
    /** L'empreinte d'Admin telle qu'on la montre : les quatre premiers groupes, `7C41 E09B AABB CCDD` ; vide sans chiffre. */
    @JvmStatic external fun shortFingerprint(fp: String): String
    /** Deux empreintes sont la même (préfixe, deux-points, espaces et casse ignorés ; une empreinte vide ne l'est jamais). */
    @JvmStatic external fun fingerprintSame(a: String, b: String): Boolean
    /** Une adresse tapée : `{host, port}`, le port [defaultPort] quand il manque (0 : il est exigé) ; nul si elle ne se lit pas. */
    @JvmStatic external fun parseAddress(text: String, defaultPort: Int): String?
    /**
     * Le plan d'une session (`plan::plan_json`) : les choix de l'ordinateur (`profile`, `codec`, `mbps`, `reliable`,
     * `auto`, `fixed`, `encoder_max`, `hevc_instead`), ce que décode l'appareil, l'écran de l'appareil ; `{settings, mode,
     * mbps, label}`.
     */
    @JvmStatic external fun planJson(choicesJson: String, capabilitiesJson: String, width: Int, height: Int, refresh: Int): String?
    /**
     * Les valeurs communes des apps pour les décodeurs de l'appareil (`{hevc, hevc444, av1, hdr, pyrowave}`) : profils,
     * bornes du débit à la main, débit en arrière-plan, maxima, délais, port d'Admin. Une fois au lancement ; nul si illisible.
     */
    @JvmStatic external fun valuesJson(capabilitiesJson: String): String?
    /**
     * Une Station trouvée sur le réseau (`discovery::found`) : `{fullname, port, addresses, txt}` résolus par l'app →
     * `{id, name, host, port, fingerprint}` (adresse choisie, empreinte sous sa forme normale), nul pour une annonce à ignorer.
     */
    @JvmStatic external fun discoveryFound(json: String): String?
    /** « Définition ramenée à {l} × {h} pour tenir dans {n} Mbit/s. » (`pyrowave::Lowered::text`). */
    @JvmStatic external fun pyrowaveLoweredText(width: Int, height: Int, refresh: Int, mbps: Int): String
    /** Le texte ressemble à un lien d'invitation, lisible ou non. */
    @JvmStatic external fun looksLikeInvite(text: String): Boolean

    // Mise à jour des Stations proposée par l'app (docs/link-ui.md, « Mise à jour des Stations » ; cœur : `station_offer`).
    /** `POST /api/stream/station/check` : `value`, l'objet `station` d'`info`, nul avant la Station 0.11.3. Bloquant (20 s au plus). */
    @JvmStatic external fun consoleStationCheck(handle: Long): String?
    /** `{station, may_update, online, away, in_session, now, memory, app_version}` → `{banner: {kind, version}, chip, notice_version, should_check}`. Pur. */
    @JvmStatic external fun stationOfferEvaluate(inputJson: String): String
    /** Premier lancement après une mise à jour de l'app ([last] : la dernière version lancée, nulle au tout premier lancement). */
    @JvmStatic external fun stationOfferAppUpdated(last: String?, current: String): Boolean

    // Réveil par le réseau (Wake-on-LAN) : les cartes gardées pour l'ordinateur ([WakeTarget.toJson]).
    /**
     * `{sent, by, why, no_target, text, silent}` : `text` pendant l'attente, `silent` si l'ordinateur ne revient pas. [away] : les
     * consoles des autres ordinateurs « Hors de chez vous », par le relais. De 8 à 24 secondes au plus, hors du fil principal.
     */
    @JvmStatic external fun wake(targetsJson: String, name: String, away: LongArray): String?
    /** Au lancement, pour chaque ordinateur : un « Réveillé par » choisi pendant qu'il dormait attend peut-être son retour. */
    @JvmStatic external fun wakeRemember(targetsJson: String)
    /** « Réveillé par » pendant la veille ([by] vide : Auto) : les cartes à garder à la place des anciennes ; nul sans billet. */
    @JvmStatic external fun wakeChoose(targetsJson: String, by: String): String?
    /** `{by, pending, text}` à montrer quand l'ordinateur dort ([text] : enregistré à son réveil), ou `null`. */
    @JvmStatic external fun wakeChoice(targetsJson: String, name: String): String?

    // KyberNow Share (docs/kybernow-share.md). Réponses comme les autres appels d'Admin ;
    // « Rejoindre » ajoute ses refus : 20 aucun partage avec ce code, 21 complet, 22 trop
    // d'essais (`error` : le texte à montrer ; 23, format illisible, seulement si l'appareil ne lit aucun format :
    // jamais, H.264 compte comme toujours lu). Hors du fil principal.
    /**
     * « Rejoindre » sur le réseau et hors de chez soi (docs/relais.md) : `relays` `["relais.exemple.org:9443", …]`, les relais
     * des ordinateurs connus (le relais public, `share.kybernow.app`, est toujours interrogé en plus) ; `value` : `{"joined": {target, joined}}` ou `{"pending": {route, guest, secret, expires}}` ;
     * refus en plus : 24 refusé, 25 sans réponse de l'hôte, 26 trop de demandes en attente, 30 relais muet, 31 ordinateur absent ;
     * 29 : un code de prêt de l'ordinateur, `value` `{code, target, route}` à donner à [lendBorrow] ;
     * 33 : un code d'invitation, `value` `{code, target, route, computer}` à donner à [inviteRedeem].
     */
    @JvmStatic external fun shareJoinAnywhere(targetsJson: String, relaysJson: String, requestJson: String, capabilitiesJson: String?): String
    /** Un lien de partage ([shareParseLink]) : le réseau d'abord, puis le relais (`relay`, `sid`) ; même `value`. */
    @JvmStatic external fun shareJoinLink(linkJson: String, requestJson: String, capabilitiesJson: String?): String
    /** L'hôte a-t-il répondu ? Tenu 25 s : `value` `{target, joined}` (accepté), code 27 (en attente : rappeler), ou un refus (24, 25, 28 partage arrêté). */
    @JvmStatic external fun shareWait(pendingJson: String, capabilitiesJson: String?): String
    /** « Annuler » une demande en attente. */
    @JvmStatic external fun shareCancel(pendingJson: String): Int
    /** L'invité repart avant d'ouvrir sa session ; `foundJson` : la `value` de [shareJoin]. */
    @JvmStatic external fun shareLeave(foundJson: String): Int
    /** `{host, port, fingerprint, code}`, ou `null` si ce n'est pas un lien de partage. */
    @JvmStatic external fun shareParseLink(url: String): String?
    @JvmStatic external fun shareFormatCode(code: String): String
    /** 0 Station trop ancienne, 1 partage coupé sur l'ordinateur, 2 disponible ; `infoJson` : celui de [consoleInfo]. */
    @JvmStatic external fun shareAvailability(infoJson: String): Int
    @JvmStatic external fun shareAvailabilityText(availability: Int): String?
    /** `screen` `{pixel_width, pixel_height, refresh}`, `decoder` `{hevc, hevc444, av1, max_width, max_height, max_fps}`, `host` l'écran partagé ou `null` ; rend `auto`. */
    @JvmStatic external fun shareAutoQuality(screenJson: String, decoderJson: String, hostJson: String?): String?
    /** « 1080p · 60 Hz » d'une image ([SessionListener.onShareImage], `guests[].image`) ; `null` tant que la taille n'est pas sue (Kyber ne dit rien). */
    @JvmStatic external fun shareImageLabel(imageJson: String): String?
    /** Session d'invité : la qualité choisie ; l'image reçue arrive par [SessionListener.onShareImage]. */
    @JvmStatic external fun sessionSetShareQuality(handle: Long, quality: Int): Boolean
    // Côté hôte (compte de l'appareil en session) ; `role` : un code ci-dessus.
    @JvmStatic external fun consoleShareOpen(handle: Long): String?
    @JvmStatic external fun consoleShareState(handle: Long): String?
    @JvmStatic external fun consoleShareCode(handle: Long): String?
    /** « Laisser les invités parler » (docs/micro.md) : le partage à jour (`guests_speak`). */
    @JvmStatic external fun consoleShareSpeak(handle: Long, on: Boolean): String?
    @JvmStatic external fun consoleShareGuest(handle: Long, guest: String, role: Int): String?
    /** « Accepter » la demande d'un invité venu par le relais (`guests[].pending`) ; `value` : le partage à jour. Refus 409 : quatre places prises. */
    @JvmStatic external fun consoleShareAccept(handle: Long, guest: String): String?
    /** « Refuser » la demande d'un invité venu par le relais ; `value` : le partage à jour. */
    @JvmStatic external fun consoleShareRefuse(handle: Long, guest: String): String?
    @JvmStatic external fun consoleShareKick(handle: Long, guest: String): String?
    @JvmStatic external fun consoleShareClose(handle: Long): String?

    // « Regarder » (droit `view` d'un compte KyberNow, docs/comptes.md ; docs/kybernow-share.md, « Regarder avec un compte »).
    // Réponses comme « Rejoindre » ; refus en plus : 34 Station qui ne sait pas encore regarder, 35 ordinateur prêté,
    // 36 partage coupé sur l'ordinateur (`error` : le texte à montrer). Bloquants (12 s au plus), hors du fil principal.
    /**
     * `access` `{account, station}` ([Accounts.access]), `lan` `{host, port, fingerprint}` (Admin vu sur le réseau) ou
     * `null`, `route` ([accountRoute]) ou `null`, `request` `{app, display?, quality, auto?}`, `capabilities` ou `null` ;
     * `value` : `{target, joined}`, `joined.watch` `{screens, switch, display}`.
     */
    @JvmStatic external fun shareWatch(accessJson: String, lanJson: String?, routeJson: String?, requestJson: String, capabilitiesJson: String?): String?
    /** « Regarder {nom} » : le titre des étapes de la connexion. */
    @JvmStatic external fun shareWatchTitle(computer: String): String
    /** `action` « Regarder », `stop` « Arrêter de regarder », `screen` « Écran ». */
    @JvmStatic external fun shareWatchWord(word: String): String
    /** Une ligne du menu « Écran » (« Écran 1 — 3840 × 2160 ») d'un `joined.watch.screens[]` ; `null` si illisible. */
    @JvmStatic external fun shareWatchScreenLabel(screenJson: String): String?
    /** Session de qui regarde : l'écran choisi (un `id` de `joined.watch.screens`). */
    @JvmStatic external fun sessionWatchScreen(handle: Long, display: Long)
    /** Session de qui regarde : l'écran regardé (0 hors d'une telle session). */
    @JvmStatic external fun sessionWatchDisplay(handle: Long): Long
    /** L'ordinateur du compte (JSON de [accountComputers]) a le droit « Regarder ». */
    @JvmStatic external fun accountCanWatch(computerJson: String): Boolean
    /** « Regarder » sans « Ouvrir le bureau » : la carte propose « Regarder » à la place de « Se connecter ». */
    @JvmStatic external fun accountWatchOnly(computerJson: String): Boolean

    // Prêt de l'ordinateur (docs/pret.md). L'ami : `target` `{host, port, fingerprint}`, `route` sa route par le relais
    // ou `null` ; refus 40 identifiant ou mot de passe, 41 code qui ne sert plus, 42 déjà prêté, 43 verrouillé, 44 prêt
    // coupé, 45 trop d'essais, 46 refusé, 47 sans réponse, 48 Station sans prêt. Bloquants.
    /** La carte « Ordinateur de {hôte} » : `value` `{state, host, computer, slot}`. */
    @JvmStatic external fun lendStatus(targetJson: String, routeJson: String?, login: String, password: String): String
    /**
     * « Emprunter » : `request` `{"code"}` ou `{"login","password"}`, `name`, `device`, `app`, `screen` `{width, height,
     * refresh}`, `codecs` ; `value` `{"ready": {target, borrowed}}` (session : `borrower.borrowed`) ou `{"pending": {…}}`.
     */
    @JvmStatic external fun lendBorrow(targetJson: String, routeJson: String?, requestJson: String): String
    /** L'hôte a-t-il répondu ? Tenu 30 s : `value` `{target, borrowed}`, code 49 (rappeler), 46, 47. */
    @JvmStatic external fun lendWait(pendingJson: String): String
    /** « Annuler » une demande en attente. */
    @JvmStatic external fun lendCancel(pendingJson: String): Int
    /** « Rendre l'ordinateur » hors d'une session (`loan` : `{target, borrowed}`) ; en session : [sessionGiveBack]. */
    @JvmStatic external fun lendLeave(loanJson: String): String
    /** Un lien d'invitation : `{host, port, fingerprint, login, relay, sid, name, route}` (`name` : le prénom de l'hôte ou `null`) (sert de `target`), ou `null`. */
    @JvmStatic external fun lendParseInvite(url: String): String?
    /** L'état de la carte (`free`, `busy`, `lent`, `locked`, `off`) : « Disponible », « Occupé »… */
    @JvmStatic external fun lendAvailabilityLabel(state: String): String?
    /** Le texte d'un préavis `{reason, at}` ; `name` : l'hôte chez l'ami, l'ami pour `slot_start` chez l'hôte. */
    @JvmStatic external fun lendNoticeText(noticeJson: String, name: String): String?
    // L'hôte, sur la console de l'ordinateur : `value` = la vue du prêt (`enabled`, `state`, `borrower`, `notice`,
    // `requests`, `code`), comme [SessionListener.onLend].
    @JvmStatic external fun consoleLendState(handle: Long): String?
    /** « Créer un code » : `duration` en secondes (0 : « Jusqu'à ce que je reprenne »), `steam` 0 son compte, 1 le vôtre. */
    @JvmStatic external fun consoleLendCode(handle: Long, duration: Long, steam: Int): String?
    @JvmStatic external fun consoleLendCancelCode(handle: Long): String?
    /** « Accepter » (`accept`, avec `steam`) ou « Refuser » une demande (`requests[].id`). */
    @JvmStatic external fun consoleLendAnswer(handle: Long, request: String, accept: Boolean, steam: Int): String?
    /** « Reprendre l'ordinateur » (préavis de 2 min) ou, `now`, « Reprendre tout de suite ». */
    @JvmStatic external fun consoleLendTakeBack(handle: Long, now: Boolean): String?

    // Enregistrement de la session (docs/enregistrement.md), côté hôte : bloquant (15 s au plus), hors du fil principal.
    /**
     * Lance ([record]) ou arrête l'enregistrement de la session de l'appareil [deviceId] ; `value` : l'état, comme
     * [SessionListener.onRecording]. Refus (`error` : l'avis bref à montrer) : 90 coupé dans Admin, 91 PyroWave ou AV1,
     * 92 moins de 2 Go libres, 93 dossier inaccessible, 94 ordinateur prêté, 95 autre refus ; 1 l'appel n'a pas abouti.
     */
    @JvmStatic external fun consoleRecording(handle: Long, deviceId: String, record: Boolean): String?
    /** Le temps d'un enregistrement : « 02:14 », « 1:02:14 ». */
    @JvmStatic external fun recordingClock(seconds: Long): String

    // Invitations (docs/invitations.md) : ajouter un ordinateur de loin, sans accord sur place. Bloquant (15 s au plus).
    /**
     * « Ajouter l'ordinateur » : `codeJson` la `value` du code 33 de « Rejoindre », `password` celui de l'invitation,
     * `deviceJson` `{id, name, kind, os, app}` ; `value` `{hostname, address, port, fingerprint, username, password, relay,
     * invite_name, expires, via_relay}` ; refus 60 mot de passe refusé, 61 code qui ne sert plus, 62 invitation complète,
     * 63 trop d'essais, 64 accès hors de chez vous coupé, 65 le reste (`error` : le texte à montrer).
     */
    @JvmStatic external fun inviteRedeem(codeJson: String, password: String, deviceJson: String): String

    // Accueil et compte KyberNow (docs/link-ui.md, « Accueil et compte KyberNow » ; apps/android/jni/src/welcome.rs).
    /**
     * Une règle de l'accueil (`welcome::WelcomeState` du cœur) appliquée à l'état gardé par l'app : `op` `should_show`,
     * `done`, `card_visible`, `card_close_is_final`, `close_card`, `take_paired_hint`, `take_away_hint` ; `now` en
     * secondes. Rend `{"state": {…}, "value": bool}`, le nouvel état à garder.
     */
    @JvmStatic external fun welcome(stateJson: String, op: String, hasAccount: Boolean, computer: String, now: Long): String
    /** « Créer un compte » : la page d'inscription du relais (vide : le relais public), dans la langue de l'app. */
    @JvmStatic external fun welcomeSignUpUrl(relay: String): String
    /** La page de téléchargement de KyberNow Station (écran 3 de l'accueil). */
    @JvmStatic external fun welcomeStationUrl(): String

    // Comptes KyberNow (docs/comptes.md, lot 3 ; textes : docs/link-ui.md, « Comptes KyberNow »). Réponses
    // `{"code": 0, "value": …}` ou `{"code": 70…81, "error", "kind"}` (voir [AccountCode]) ; 1 : JSON illisible.
    // Les appels marqués bloquants : jamais sur le fil principal (8 s au plus chacun).
    /** La forme normale d'un relais tapé (« Un autre relais… ») ; vide : `share.kybernow.app` ; refus 78. */
    @JvmStatic external fun accountNormalizeRelay(relay: String): String
    /** « Connecter un compte » : `value` `{relay, url, state, callback_scheme}`, à garder jusqu'au retour. */
    @JvmStatic external fun accountSignIn(relay: String, deviceName: String): String
    /**
     * « Changer de compte » : comme [accountSignIn], mais l'adresse porte `changer=1` : le relais ne reprend pas en silence
     * la personne encore connectée dans le navigateur (docs/relais-prive-et-sso.md, 4).
     */
    @JvmStatic external fun accountSignInSwitching(relay: String, deviceName: String): String
    /**
     * « Un autre relais… » vérifié (docs/relais-prive-et-sso.md, 1) : `value` `{relay, version, accounts, approval, sso,
     * status, help}` (`status`, `help` : les textes à montrer sous le champ) ; refus 78 adresse illisible, 79 relais muet,
     * 81 pas un relais KyberNow. Bloquant (8 s au plus).
     */
    @JvmStatic external fun accountProbe(relay: String): String
    /** « Vérification… », pendant [accountProbe]. */
    @JvmStatic external fun accountProbeCheckingText(): String
    // Relais à appareils approuvés (docs/relais-prive-et-sso.md, 3) : la clé Ed25519 de cet appareil, sa graine gardée
    // par l'app (chiffrée par l'Android Keystore, jamais dans un journal).
    /** Une graine de clé d'appareil nouvelle : 64 signes hexadécimaux, à garder. */
    @JvmStatic external fun deviceNewSeed(): String
    /** Règle la clé de cet appareil ([seed], 64 signes hexadécimaux) et son nom, au lancement ; faux si la graine ne se lit pas. */
    @JvmStatic external fun deviceSetKey(seed: String, name: String): Boolean
    /** Le code de cet appareil (« KQ7M-4XPA ») ; vide sans clé. */
    @JvmStatic external fun deviceCode(): String
    /** « Demander l'accès » : `value` `{relay, code, status, text}` (`status` `pending`, `accepted`, `denied`). Bloquant. */
    @JvmStatic external fun accountRequestAccess(relay: String): String
    /** Relit une demande d'accès ([request] : la `value` de [accountRequestAccess]) : même `value`. Bloquant. */
    @JvmStatic external fun accountAccessStatus(request: String): String
    /** Le retour `kybernow://compte?…` : `value`, le compte à garder entier (jeton compris). 75 : annulé. Bloquant. */
    @JvmStatic external fun accountFinishSignIn(signInJson: String, callback: String): String
    /** Vrai pour un retour de la connexion (`kybernow://compte…`). */
    @JvmStatic external fun accountIsCallback(url: String): Boolean
    /** Android TV : un code, `value` `{relay, code, poll, expires, interval, url, url_complete, url_label, issued_at}`. Bloquant. */
    @JvmStatic external fun accountTvCode(relay: String, deviceName: String): String
    /** Une demande : `value` `{"status":"pending"}` ou `{"status":"approved","account":{…}}` ; 73 échu, 72 refusé. Bloquant. */
    @JvmStatic external fun accountTvPoll(codeJson: String): String
    /** Minutes avant l'échéance du code (« Le code change dans {n} min. »). */
    @JvmStatic external fun accountTvMinutesLeft(codeJson: String): Int
    /** « Se déconnecter » chez le relais (l'app oublie le compte de toute façon). Bloquant. */
    @JvmStatic external fun accountSignOut(accountJson: String): String
    /** Les réglages « Comptes » : `value` `{key, relay, relay_label, account, device, console}`, sans le jeton. */
    @JvmStatic external fun accountSummary(accountJson: String): String
    /** Les ordinateurs du compte : `value` `[{account, relay, station, name, rights, owner, mine, online, admin_fp, admin_lan, attached_at}]` ; 70. Bloquant. */
    @JvmStatic external fun accountComputers(accountJson: String): String
    /** La liste qui arrive (`fresh`) avec les empreintes d'Admin déjà vues (`known`) : `value`, la liste. */
    @JvmStatic external fun accountRememberFingerprints(freshJson: String, knownJson: String): String
    /** Un ordinateur une fois : `paired` `[{id, fingerprint, station}]`, `computers` ceux des comptes ; `value` `{linked: [[id, ordinateur]], added: [ordinateur]}`. */
    @JvmStatic external fun accountMerge(pairedJson: String, computersJson: String): String
    /** La pastille d'origine (« Compte », « Compte · {relais} », l'organisation, « Ouvert par {prénom} ») ; `paired` : « Appairé ». */
    @JvmStatic external fun accountOrigin(computerJson: String, severalRelays: Boolean, paired: Boolean): String
    /** La route par le relais d'un ordinateur du compte (`{server, station, admin_fp}`), nulle sans empreinte d'Admin connue. */
    @JvmStatic external fun accountRoute(computerJson: String): String?
    /**
     * Un ordinateur du compte que la découverte ne trouve pas : ses adresses locales connues (`remembered`, gardée sur
     * l'appareil, puis `admin_lan`) essayées en même temps avec l'empreinte d'Admin `pinned`, 1,5 s au plus ;
     * `{host, port, url}` de la première qui répond, nul sinon. Bloquant.
     */
    @JvmStatic external fun accountLanReach(computerJson: String, pinned: String?, remembered: String?): String?
    /** L'adresse à garder d'un ordinateur du compte joint sur le réseau (`https://hôte:port`). */
    @JvmStatic external fun accountLanUrl(host: String, port: Int): String?
    /**
     * La console d'un ordinateur du compte (comme [consoleNewRelay]) : `access` `{account, station}`, `host` et `port`
     * d'Admin sur le réseau (vides sinon), `pinned` l'empreinte d'Admin, `route` par le relais ([accountRoute]), nul sur
     * le réseau. 0 pour un JSON illisible. Ses refus : 70 et suivants en plus de ceux d'Admin et du relais.
     */
    @JvmStatic external fun consoleNewAccount(host: String, port: Int, pinned: String?, accessJson: String, routeJson: String?): Long

    // Réglages synchronisés (docs/comptes.md, « Réglages synchronisés » ; apps/core/README.md). Réponses comme les
    // autres appels des comptes (`{"code", "value"}`) ; 70 oublier le compte, 71 l'ordinateur n'est plus au compte,
    // 77 relais d'avant les réglages synchronisés (garder les réglages locaux sans rien dire).
    /** Les réglages de tous les ordinateurs du compte : `value` `[{station, updated_at, values}]`. Bloquant. */
    @JvmStatic external fun accountSettingsFetch(accountJson: String): String
    /**
     * Envoie les clés changées (`values`, `{profile, codec, yuv444, mbps, hdr, immersive}` facultatives) posées sur
     * `last` (le dernier `{station, updated_at, values}` connu, nul sinon) : `value`, le nouveau à garder. Bloquant.
     */
    @JvmStatic external fun accountSettingsPut(accountJson: String, station: String, lastJson: String?, valuesJson: String): String
    /** Les clés à envoyer d'après des réglages de session (`settings` de [sessionStart]) et le mode immersif (nul ici). */
    @JvmStatic external fun accountSettingsFromStream(settingsJson: String, immersive: String?): String
    /** Les réglages de session `base` avec les clés reçues, ramenés à ce que l'appareil décode (`caps`) : `value`, le JSON de `base`. */
    @JvmStatic external fun accountSettingsApply(valuesJson: String, baseJson: String, capsJson: String): String
    /**
     * La mémoire des réglages synchronisés d'un compte (`account::AccountSync`, JSON gardé par l'app ; vide : neuve) :
     * l'opération [op] (`to_send`, `sent`, `unsent`, `refused`, `forget`, `fetched`, `last`, `pending`) pour [station],
     * avec [a] et [b] selon l'opération ; rend `{sync, value}` (la mémoire après l'opération, et sa réponse).
     */
    @JvmStatic external fun accountSync(op: String, sync: String, station: String, a: String, b: String): String?
    /** « Synchroniser les réglages des ordinateurs » et son aide : `[titre, aide]` en JSON. */
    @JvmStatic external fun accountSyncSettingsTexts(): String

    // Mises à jour de l'app (réseau : jamais sur le fil principal).
    /** `{"available": {version, channel, notes, page, size}}`, `{"none": true}` ou `{"error": "…"}`. */
    @JvmStatic external fun updateCheck(current: String, beta: Boolean): String
    /** Télécharge et vérifie la version trouvée par [updateCheck] ; `null`, ou le message d'erreur. */
    @JvmStatic external fun updateDownload(dest: String, progress: UpdateProgress?): String?

    /** Octets reçus pendant [updateDownload]. */
    interface UpdateProgress {
        fun onProgress(received: Long)
    }

    // Face à une Station Mac (docs/link-ui.md, « Face à une Station Mac » ; règles du cœur, `keymap`).
    /** La Station est un Mac : son système (`os` de l'info, « macOS 26.1 ») commence par « macOS ». */
    @JvmStatic external fun stationIsMac(os: String): Boolean
    /** L'avertissement du prêt selon le système de la Station (`lend::warning`). */
    @JvmStatic external fun lendWarning(os: String): String
    /** « Ctrl agit comme ⌘ » pour cet ordinateur : face à un Mac seulement, allumé par défaut ; `setting` −1 jamais changé, 0, 1. */
    @JvmStatic external fun controlAsCommand(setting: Int, os: String): Boolean
    /** L'ordinateur crée les manettes de l'appareil (`gamepads` de l'info, JSON de [consoleInfo]) ; vrai sans le champ. */
    @JvmStatic external fun gamepadsAvailable(infoJson: String): Boolean

    // Agrandir l'image (docs/agrandissement.md). `choice` : −1, rien de choisi ; 0, éteint ; 1, allumé.
    /** Où retenir les profils où cet appareil n'a pas suivi. Au lancement, avant toute session. */
    @JvmStatic external fun upscaleMemory(path: String)
    /** Hors session : `{on, help, cut}`, [help] disant pourquoi il est éteint sans que la personne l'ait choisi ; [hdr] : la session sera en HDR, où l'image reste étirée ; nul : cette puce ne sait pas agrandir. */
    @JvmStatic external fun upscaleSetting(choice: Int, profile: String, battery: Boolean, hdr: Boolean): String?
    /** La personne l'allume : la coupure retenue pour ce profil s'efface. */
    @JvmStatic external fun upscaleForgive(profile: String)
    /** Pourquoi il n'y a rien à agrandir de [w] × [h] à [toW] × [toH] pixels. */
    @JvmStatic external fun upscaleNothing(w: Int, h: Int, toW: Int, toH: Int): String
    /** Une image de [w] × [h] montrée dans [toW] × [toH] pixels vaut-elle d'être agrandie ? */
    @JvmStatic external fun upscaleWorth(w: Int, h: Int, toW: Int, toH: Int): Boolean
    /** Les réglages de l'ordinateur, au départ puis à chaque changement, batterie comprise ; [again] : la personne vient de l'allumer. */
    @JvmStatic external fun sessionSetUpscale(handle: Long, choice: Int, profile: String, sharpness: Int, battery: Boolean, again: Boolean)
    /** L'image occupe tant de pixels de l'écran, sans les bandes noires. */
    @JvmStatic external fun sessionSetPicture(handle: Long, width: Int, height: Int)
    /** Pour le panneau Image : `{on, help, cut, worth}` ; nul : ne pas proposer le réglage. */
    @JvmStatic external fun sessionUpscale(handle: Long): String?

    // Session.
    @JvmStatic external fun sessionStart(params: String, surface: Surface?, listener: SessionListener, refresh: Int): Long
    @JvmStatic external fun sessionStop(handle: Long)
    /** Session d'emprunt : « Rendre l'ordinateur » ([sessionStop] ne le rend pas : retour possible pendant 15 min). */
    @JvmStatic external fun sessionGiveBack(handle: Long)
    /** Attend la fin du fil de session puis libère : hors du fil principal. */
    @JvmStatic external fun sessionFree(handle: Long)
    @JvmStatic external fun sessionSetSurface(handle: Long, surface: Surface?, refresh: Int)
    @JvmStatic external fun sessionSetSettings(handle: Long, json: String): Boolean
    /** L'image n'est plus regardée (app en arrière-plan), puis l'est de nouveau : débit plafonné par le cœur, image figée. */
    @JvmStatic external fun sessionSetBackground(handle: Long, background: Boolean)
    /** PyroWave : débit du lien vers l'ordinateur en Mbit/s, 0 inconnu (docs/pyrowave.md, « Définition ramenée »). */
    @JvmStatic external fun sessionSetLinkMbps(handle: Long, mbps: Int)

    /** Allume la caméra, ou change de caméra ou de définition sans l'éteindre ; faux si l'ordinateur ne la propose pas. */
    @JvmStatic external fun cameraStart(handle: Long, hevc: Boolean, width: Int, height: Int, resolution1080: Boolean, device: String): Boolean
    /** Une image encodée (Annex B) d'un `ByteBuffer` direct : 0 partie, 1 lâchée (image clé ensuite), 2 éteinte. */
    @JvmStatic external fun cameraFrame(handle: Long, buffer: java.nio.ByteBuffer, offset: Int, size: Int, ptsUs: Long, key: Boolean, quarterTurns: Int): Int
    @JvmStatic external fun cameraPause(handle: Long)
    @JvmStatic external fun cameraStop(handle: Long)
    @JvmStatic external fun cameraTargetBitrate(handle: Long): Int
    /** Les réponses de l'ordinateur en JSON : `[{event, offered, notice}]` (`started`, `busy`, `failed`, `stopped`, `keyframe`, `offer`). */
    @JvmStatic external fun cameraPoll(handle: Long, computer: String): String
    /** La ligne « Caméra » des statistiques ; nulle caméra éteinte. */
    @JvmStatic external fun cameraStatsLine(handle: Long): String?
    /** L'avis d'un problème de l'appareil (0 refusé, 1 prise, 2 débranchée, 3 pas d'encodeur). */
    @JvmStatic external fun cameraDeviceNotice(which: Int, camera: String): String
    @JvmStatic external fun sessionPickDisplay(handle: Long, id: Int)
    /** Un titre de l'accueil, la session déjà ouverte ; la suite : [SessionListener.onTitle]. */
    @JvmStatic external fun sessionOpenTitle(handle: Long, id: String)
    @JvmStatic external fun sessionRestoreMode(handle: Long)
    /** [médiane, p95] en ms, ou nul sans mesure. */
    @JvmStatic external fun sessionLatency(handle: Long): DoubleArray?
    /**
     * La ligne « Débit visé » des Statistiques (valeurs 22 à 24 de [SessionListener.onSecond] : débit demandé et du
     * profil en bit/s, raison) : « 42 / 60 Mbit/s · baissé, réseau saturé » ; nul pour une raison inconnue.
     */
    @JvmStatic external fun targetBitrateText(bitrate: Long, profile: Long, reason: Int): String?
    /** Le libellé de la ligne : « Débit visé » / “Target bitrate”. */
    @JvmStatic external fun targetBitrateLabel(): String

    // Micro de l'appareil (docs/micro.md).
    /** L'appareil a un micro (téléphone, tablette ; jamais un téléviseur) : proposé à chaque session. Une fois au lancement. */
    @JvmStatic external fun setDeviceHasMicrophone(has: Boolean)
    /** « Micro » allumé ou coupé : juste après [sessionStart], puis à chaque changement ; [SessionListener.onMicrophone] suit. */
    @JvmStatic external fun sessionSetMicrophone(handle: Long, on: Boolean)
    /** Les [n] premiers échantillons de [samples] (flottants mono, [rate] Hz), depuis le fil de capture ; ne bloque pas. */
    @JvmStatic external fun sessionPushMicrophone(handle: Long, samples: FloatArray, n: Int, rate: Int)

    // Clavier de l'appareil, ouvert tout seul (docs/clavier-automatique.md).
    /** L'ouverture automatique en cours de session : faux quand un clavier physique est branché. */
    @JvmStatic external fun sessionSetAutoKeyboard(handle: Long, on: Boolean)
    /** La personne a ouvert ou replié le clavier ; faux aussi pour un clavier demandé que l'app n'ouvre pas. */
    @JvmStatic external fun sessionKeyboardByHand(handle: Long, open: Boolean)
    /** Clavier ouvert, un toucher sur l'image va à l'ordinateur (vrai) ou replie le clavier (faux). */
    @JvmStatic external fun sessionKeyboardTapGoesThrough(handle: Long): Boolean
    /** « ABC » sur le pavé du code PIN : vrai, passer aux touches [KeyboardKeys.PASSWORD]. */
    @JvmStatic external fun sessionKeyboardLetters(handle: Long): Boolean

    // Sessions inactives (docs/sessions-inactives.md).
    /** « Rester », et toute action que l'ordinateur ne reçoit pas : barre et menus ; touches et touchers de qui regarde sans jouer. */
    @JvmStatic external fun sessionStay(handle: Long)
    /** La personne est prévenue de l'avis [IdleNotice.id] : affiché, ou notification si la session n'est pas à l'écran. À chaque `onIdle`. */
    @JvmStatic external fun sessionIdleWarned(handle: Long, id: Long)

    // Stylet (docs/link-ui.md, « Stylet » ; docs/stylet.md).
    /**
     * « Stylet : Pression / Souris » de l'ordinateur (`pressure`, `mouse` ; une autre clé : « Pression ») : juste après
     * [sessionStart], puis à chaque changement (tuile, raccourci Ctrl+Alt+Maj+P, réglage). En « Souris », [inputPen]
     * rend `false` : le stylet part en souris.
     */
    @JvmStatic external fun sessionSetPenMode(handle: Long, mode: String)
    /**
     * La tuile « Stylet » de la session (`PenChoice::ui_json`) : `{shown, mode, title, label, choices: [{key, label}],
     * help}` ; `shown` quand un stylet a servi ou que l'appareil en a un ([deviceHasPen]) et que l'ordinateur le reçoit.
     * Nul sans session.
     */
    @JvmStatic external fun sessionPenChoice(handle: Long, deviceHasPen: Boolean): String?
    /** La ligne « Stylet » des réglages de l'ordinateur : le même JSON, sans session (`shown` faux, « Pression »). */
    @JvmStatic external fun penTexts(): String?
    /** L'avis bref du raccourci : « Stylet : souris » / « Stylet : pression » (`PenMode::notice`). */
    @JvmStatic external fun penNotice(mode: String): String

    /** La liste des raccourcis (JSON du cœur, `kybernow_core::shortcuts`) d'après le contexte en JSON. */
    @JvmStatic external fun shortcutsSheet(context: String): String?

    /** L'avis de l'arrivée de la première image (`{"text", "icon"}`), « null » s'il n'y en a pas. */
    @JvmStatic external fun shortcutsReminder(context: String): String?

    /** Les textes autour de la liste (entrée, infobulle, rubrique des réglages). */
    @JvmStatic external fun shortcutsTexts(context: String): String?

    // HDR (docs/hdr.md).
    /** Le choix « HDR » changé en session (barre, menu) : l'image est relancée, [SessionListener.onHdr] suit. */
    @JvmStatic external fun sessionSetHdr(handle: Long, hdr: Boolean)
    /** « Couper le son ici » : l'appareil se tait, l'ordinateur continue de jouer. */
    @JvmStatic external fun sessionSetSilent(handle: Long, on: Boolean)
    /** « Alléger l'image » : l'écran de la session refait à ce mode, pour cette session. */
    @JvmStatic external fun sessionSetMode(handle: Long, width: Int, height: Int, refresh: Int)
    /** « Connexion directe » allumée ou éteinte pendant la session, sans arrêter l'image ; [SessionListener.onDirect] suit. */
    @JvmStatic external fun sessionSetDirect(handle: Long, on: Boolean)
    /** L'écran de l'appareil gagne ou perd le HDR, ou ses valeurs changent (`luminanceJson` : `{max, full_frame, min, sdr_white}`, nul : par défaut). */
    @JvmStatic external fun sessionScreenHdrChanged(handle: Long, hdr: Boolean, luminanceJson: String?)
    /** Un écran au moins a été en HDR pendant la session (« HDR » de la dernière session). */
    @JvmStatic external fun sessionHdrUsed(handle: Long): Boolean
    /**
     * La puce « HDR » (`profile::hdr_state` du cœur) : `{shown, available, reason, kind}`. `infoJson` : [HostInfo.raw]
     * (vide : pas encore joint) ; `settingsJson` : `codec` et `profile` ; `capabilitiesJson` : `{hevc, hevc444, av1, hdr}`.
     */
    @JvmStatic external fun hdrState(infoJson: String, settingsJson: String, capabilitiesJson: String, screenHdr: Boolean): String?

    // Entrées.
    /** Scancode Windows d'un code de touche Linux (`KeyEvent.getScanCode()`) ; −1 : inconnu. */
    @JvmStatic external fun scancode(evdev: Int): Int
    /** Touche envoyée telle quelle (combinaisons des menus, rangée du clavier de l'écran). */
    @JvmStatic external fun inputKey(handle: Long, scancode: Int, pressed: Boolean)
    /** Touche d'un clavier physique : face à un Mac, Ctrl et ⊞ échangés avec « Ctrl agit comme ⌘ » (le cœur décide). */
    @JvmStatic external fun inputKeyTyped(handle: Long, scancode: Int, pressed: Boolean)
    /** « Ctrl agit comme ⌘ » changé pendant la session : tout de suite. */
    @JvmStatic external fun inputSetControlAsCommand(handle: Long, on: Boolean)
    @JvmStatic external fun inputText(handle: Long, text: String)
    @JvmStatic external fun pointerMoveBy(handle: Long, dx: Double, dy: Double)
    @JvmStatic external fun pointerMoveTo(handle: Long, x: Double, y: Double)
    /**
     * Stylet (docs/link-ui.md, « Stylet »), état complet, en pixels de l'écran de l'ordinateur. `tilt` et `orientation` :
     * `AXIS_TILT` et `AXIS_ORIENTATION` en radians, lus si `hasTilt`. `false` : le stylet part en souris (Station
     * d'avant, « Stylet : Souris », souris des jeux), l'app envoie la position et le clic (droit avec le bouton du stylet).
     */
    @JvmStatic external fun inputPen(
        handle: Long, x: Double, y: Double, inRange: Boolean, contact: Boolean, pressure: Float,
        hasTilt: Boolean, tilt: Float, orientation: Float, eraser: Boolean, barrel: Boolean,
    ): Boolean
    @JvmStatic external fun inputMouseMove(handle: Long, dx: Int, dy: Int)
    /** 0 gauche, 1 droit, 2 milieu, 3 précédent, 4 suivant. */
    @JvmStatic external fun inputModifiers(handle: Long, meta: Int)
    @JvmStatic external fun inputMouseButton(handle: Long, button: Int, pressed: Boolean)
    /** En crans ; positif : vers le bas, vers la droite. */
    @JvmStatic external fun inputWheel(handle: Long, dx: Float, dy: Float)
    @JvmStatic external fun inputSetRelative(handle: Long, on: Boolean)
    @JvmStatic external fun inputReleaseAll(handle: Long)
    /** Règles Auto / Bureau / Jeu ; `mode` : 0 Auto, 1 Bureau, 2 Jeu. */
    @JvmStatic external fun mouseWantsRelative(mode: Int, gameFullscreen: Boolean, remoteHidden: Boolean, visibleForMs: Double, relativeActive: Boolean): Boolean

    // Manettes (boutons et axes : voir [Pad]).
    @JvmStatic external fun padPlug(handle: Long, pad: Int, vendor: Int, product: Int)
    /** La manette dessinée à l'écran : une Xbox pour les jeux, quel que soit « Manette vue par les jeux ». */
    @JvmStatic external fun padPlugOnScreen(handle: Long, pad: Int)
    @JvmStatic external fun padUnplug(handle: Long, pad: Int)

    // Un stick qui bouge tout seul (docs/manettes.md, `model/StickZones.kt`) : pour toute l'app, session ou non.
    @JvmStatic external fun zonesLoad(json: String)
    @JvmStatic external fun zonesJson(): String?
    @JvmStatic external fun zonesPlug(pad: Int, vendor: Int, product: Int, serial: String)
    @JvmStatic external fun zonesUnplug(pad: Int)
    /** En pour cent : gauche, et droite × 256. */
    @JvmStatic external fun zonesOf(pad: Int): Int
    /** Les deux sticks corrigés, seize bits chacun, gauche X en bas. */
    @JvmStatic external fun zonesCorrect(pad: Int, lx: Int, ly: Int, rx: Int, ry: Int): Long
    @JvmStatic external fun zonesSet(pad: Int, right: Boolean, zone: Int)
    @JvmStatic external fun stickPageOpen(pad: Int)
    @JvmStatic external fun stickPageClose()
    @JvmStatic external fun stickPageMeasure(right: Boolean)
    /** Le stick que l'on règle : 0 la liste, 1 le gauche, 2 le droit. */
    @JvmStatic external fun stickPageAdjust(side: Int)
    @JvmStatic external fun stickPageCancel()
    /** Une image de la page, avec la position brute : [fr.leslignesclaires.kybernow.model.StickShown]. */
    @JvmStatic external fun stickPageTick(lx: Int, ly: Int, rx: Int, ry: Int): Int
    @JvmStatic external fun padButton(handle: Long, pad: Int, button: Int, pressed: Boolean)
    @JvmStatic external fun padAxis(handle: Long, pad: Int, axis: Int, value: Int)
    @JvmStatic external fun padAxesRest(handle: Long, pad: Int)
    /** Ce que la manette a au-delà de ses touches ([fr.leslignesclaires.kybernow.model.PadExtras]), après son branchement. */
    @JvmStatic external fun padFeatures(handle: Long, pad: Int, features: Int)
    /** Gyroscope (rad/s) ou accéléromètre (m/s²), à l'heure de la mesure. */
    @JvmStatic external fun padSensor(handle: Long, pad: Int, gyro: Boolean, x: Float, y: Float, z: Float, us: Long)
    @JvmStatic external fun padBattery(handle: Long, pad: Int, percent: Int, charging: Boolean)
    /** Le menu prend les manettes : plus de rotation pour le jeu. */
    @JvmStatic external fun padExtrasRest(handle: Long)
    /** « Manette vue par les jeux » : `auto`, `dualsense` ou `xbox` ; au départ et à chaque changement, session en cours comprise. */
    @JvmStatic external fun setPadView(handle: Long, view: String)
    /** Ce que les jeux voient de chaque manette et ce qui marche ainsi (`PadChoice::ui_json` du cœur). */
    @JvmStatic external fun padChoice(handle: Long): String
}

/** Boutons et axes des manettes, dans l'ordre du cœur (`PadButton::ALL`, `PadAxis::ALL`). */
object Pad {
    const val A = 0
    const val B = 1
    const val X = 2
    const val Y = 3
    const val BACK = 4
    const val GUIDE = 5
    const val START = 6
    const val LEFT_STICK = 7
    const val RIGHT_STICK = 8
    const val L1 = 9
    const val R1 = 10
    const val UP = 11
    const val DOWN = 12
    const val LEFT = 13
    const val RIGHT = 14

    const val LEFT_X = 0
    const val LEFT_Y = 1
    const val RIGHT_X = 2
    const val RIGHT_Y = 3
    const val L2 = 4
    const val R2 = 5
}

/**
 * Rappels du cœur pendant une session, depuis ses propres fils (session,
 * réseau de Kyber, décodeur, entrées) : rester bref, remonter sur le fil
 * principal ce qui touche l'interface.
 */
interface SessionListener {
    companion object {
        /**
         * Avis `onNotice` : dernier recours de la connexion, la Station redémarre (l'image
         * n'arrivait pas, ou Kyber ne répondait pas). L'écran de connexion affiche « La Station
         * redémarre… » jusqu'au prochain `onStatus` (0 si elle revient, 5 puis 6 sinon). Il suit
         * toujours un `onStatus` à 1 (connexion), l'étape montrée tant que l'avis est ignoré.
         */
        const val NOTICE_STATION_RESTARTING = 7
        /** Avis `onNotice` : l'ordinateur n'a pas pu passer en HDR, l'image est en SDR (`error` : le texte du cœur ; une fois par session). */
        const val NOTICE_HDR_REFUSED = 8
        /**
         * Avis `onNotice` : PyroWave, définition ramenée à `width` × `height` pour tenir dans `mbps`
         * (`hasMode` ; `error` : le texte du bandeau), ou revenue à celle de l'appareil (`hasMode` faux).
         * Aussi dans `onSecond`, valeurs 18 à 21 (largeur, hauteur, fréquence, plafond ; 0 sans).
         */
        const val NOTICE_RESOLUTION_LOWERED = 9
        /**
         * Avis `onNotice` : PyroWave, le réseau sature depuis 5 s (docs/debit-automatique.md) ; bandeau « Le réseau
         * sature » avec « Passer en HEVC ». Une fois par session, hôte seulement.
         */
        const val NOTICE_PYROWAVE_STRAINED = 10
        /**
         * Avis `onNotice` : l'encodeur de l'ordinateur a refusé l'image, la session a dû redescendre à `mbps` (Mbit/s par
         * écran) : le plafond à garder pour cet ordinateur ([fr.leslignesclaires.kybernow.model.HostSettings.encoderMax]) et
         * à redonner aux sessions suivantes (`encoder_max`). Rien à l'écran.
         */
        const val NOTICE_ENCODER_CEILING = 11
        /**
         * Avis `onNotice` : le décodeur de l'appareil n'affichait rien, l'image est revenue dans un format ou une
         * définition qu'il suit (`error` : le texte du cœur), pour cette session.
         */
        const val NOTICE_DECODER_FALLBACK = 12
    }

    /** 0 préparation, 1 connexion, 2 premières images, 3 image, 4 reconnexion, 5 fin, 6 terminée. */
    fun onStatus(kind: Int, attempt: Int, max: Int, error: String?, hasReport: Boolean, displayRestored: Boolean, audioRestored: Boolean, reportError: String?)
    fun onDisplay(id: Int, width: Int, height: Int)
    fun onDisplays(json: String)
    fun onMode(width: Int, height: Int, refresh: Int, virtualDisplay: Boolean)
    /**
     * Mesures de la seconde : latence (ms, −1 sans), aller-retour (ms, −1),
     * montrées, mesurées, rejetées, images perdues, trous, demandes d'image
     * clé, paquets perdus, octets, chaîne présente (1/0), puis capture,
     * encodage, envoi, réseau, décodage, affichage (ms), puis l'image en HDR (1/0) ; 18 à 21 la définition
     * ramenée de PyroWave ; 22 à 24 le débit visé (demandé et du profil en bit/s, raison `TargetReason::code` :
     * 0 Auto, 1 baissé, 2 à la main, 3 PyroWave en pause, 4 plafond de l'app, 5 repli, 6 plafond de l'encodeur ; −1 sans).
     */
    fun onSecond(values: DoubleArray)
    /**
     * 0 relancée, 1 mode changé, 2 repli, 3 adaptation, 4 adaptée, 5 adaptation refusée, 6 « Remettre »,
     * 7 la Station redémarre ([NOTICE_STATION_RESTARTING]), 8 l'ordinateur n'a pas pu passer en HDR
     * ([NOTICE_HDR_REFUSED]), 9 définition ramenée ([NOTICE_RESOLUTION_LOWERED]), 10 le réseau sature en PyroWave
     * ([NOTICE_PYROWAVE_STRAINED]), 11 plafond de l'encodeur ([NOTICE_ENCODER_CEILING]).
     */
    fun onNotice(kind: Int, width: Int, height: Int, back: Boolean, level: Int, mbps: Int, hasMode: Boolean, error: String?)
    fun onGameFullscreen(game: Boolean)
    /** HDR : à chaque démarrage de l'image, l'image est en HDR (HDR10) ou non (docs/hdr.md). */
    fun onHdr(hdr: Boolean) {}
    fun onInputConnected()
    fun onVideoSize(width: Int, height: Int)
    fun onDecoder(name: String)
    fun onAudioOutput(channels: Int, bufferMs: Double)
    /** Intensités 0 à 65535 (gros moteur grave, petit aigu) ; durée en ms (0 : sans durée, 5 s au plus côté app, voir `Gamepads.rumble`). */
    fun onRumble(pad: Int, large: Int, small: Int, durationMs: Int)
    /** La couleur qu'un jeu donne à la manette (`0xRRGGBB`), −1 : elle reprend la sienne. Ne pas bloquer. */
    fun onPadLight(pad: Int, color: Int) {}
    /** Les mouvements de cette manette servent à l'ordinateur, ou ne servent plus. */
    fun onPadMotion(pad: Int, wanted: Boolean) {}
    fun onCombo(pad: Int)
    /** Pointeur de l'ordinateur ; `pixels` (ARGB prémultiplié) seulement quand la forme change. */
    fun onPointer(hasPosition: Boolean, x: Double, y: Double, remoteHidden: Boolean, width: Int, height: Int, hotX: Int, hotY: Int, pixels: IntArray?)
    fun clipChangeCount(): Long
    fun clipHasText(): Boolean
    fun clipText(): String?
    fun clipSetText(text: String)

    // KyberNow Share : rien à faire tant que l'app ne partage pas.
    /** Hôte : le partage et ses invités en JSON (`open`, `code`, `link`, `web`, `display`, `guests`), `null` sans partage ; quand cela change. */
    fun onGuests(json: String?) {}
    /** Invité : son rôle (0 spectateur, 1 manettes, 2 manettes avec clavier et souris, 3 clavier et souris seuls) ; `previous` −1 au départ. */
    fun onShareRole(role: Int, previous: Int) {}
    /** Invité : le partage finit la session (0 arrêté, 1 retiré, 2 format illisible : jamais en pratique), juste avant la fin ; `text` : la raison à montrer. */
    fun onShareEnd(end: Int, text: String) {}
    /**
     * Invité : l'image reçue en JSON (`quality` : celle qu'il a demandée ; `width`, `height`, `fps`, `codec`,
     * `follows_host`, `reason` valent `null` tant que Kyber ne sait rien), celle d'avant (`null` au départ), l'avis
     * bref à montrer ou `null` (« Image allégée pour suivre. », « L'ordinateur ne peut pas faire une image de plus… »).
     */
    fun onShareImage(imageJson: String, previousJson: String?, notice: String?) {}
    /** Par où passe la session (`transport` : `direct`, `relay`, `relay_tcp`, `direct_away` ; `relay`, `rtt_client`, `rtt_station`, `rtt_direct` en ms) : au début, puis quand il change. */
    fun onRoute(json: String) {}
    /**
     * Connexion directe hors de chez soi (docs/connexion-directe.md), à chaque changement : 0 éteinte, 1 pas autorisée,
     * 2 recherche, 3 en direct, 4 impossible ici, 5 pas mieux que le relais, 6 tombée, 7 PyroWave ; [text] sous l'interrupteur
     * (`{n}` : le nom de l'ordinateur). Jamais sur le réseau, ni face à une Station d'avant.
     */
    fun onDirect(state: Int, text: String) {}
    /** L'avis bref du changement de chemin, une fois par session chacun. */
    fun onDirectNotice(text: String) {}
    /** Caméra de l'appareil : l'ordinateur la propose pour cette image, ou plus (docs/webcam.md). */
    fun onCameraOffer(offered: Boolean) {}
    /** Clavier de l'appareil à ouvrir avec ces touches ([KeyboardKeys]), ou à refermer ([keys] vide) ; docs/clavier-automatique.md. */
    fun onKeyboard(keys: String) {}
    /**
     * « Vous êtes toujours là ? » à montrer sur l'image ([IdleNotice]), redit à chaque signe de vie, ou `null` : l'enlever.
     * Répondre à chaque fois par [Native.sessionIdleWarned] une fois la personne prévenue : sans cela, le décompte n'avance pas.
     * Seulement avec `warns_idle` dans les paramètres ; sans lui, l'ordinateur ne ferme jamais la session (docs/sessions-inactives.md).
     */
    fun onIdle(json: String?) {}
    /** La session se ferme faute d'activité, juste avant [onShareEnd] ou [onLendEnd] et la fin ([IdleEnd]). */
    fun onIdleEnd(json: String) {}
    /** Écran en plus : l'ordinateur y a mis fin (`session`, `stopped`…), juste avant le dernier état. L'image se referme, sans échec. */
    fun onNearEnd(end: String) {}
    /** La session d'un autre appareil vient ici (docs/envoyer.md) : 0 son image se prépare, 1 elle est à cet appareil, 2 rien n'a changé là-bas et la session finit, [text] dit pourquoi. */
    fun onPassage(step: Int, text: String?) {}
    /** La session continue sur un autre appareil (`{near, to: {id, name}}`), avant que l'image s'arrête ; la fin qui suit n'a pas d'erreur. */
    fun onMoved(json: String) {}
    /**
     * Par le relais, la session finit faute de joindre l'ordinateur, juste avant la fin : `code` 32 accès coupé dans
     * Admin, 31 éteint ou en veille, 30 relais muet ; `text` : la raison de la fin (link-ui). Choisir l'état de
     * l'accueil par `code`, jamais par le texte.
     */
    fun onRelayError(code: Int, text: String) {}
    /** Emprunt : le préavis de 2 min (`{reason, at}`, `reason` `taken_back`, `time_up`, `slot_end`) et son avis de link-ui. */
    fun onLendNotice(json: String, text: String) {}
    /**
     * Emprunt : le prêt finit la session, juste avant la fin : `end` 0 repris par l'hôte, 1 durée passée, 2 fin du
     * créneau, 3 rendu depuis le lanceur (fin voulue, « Vous avez rendu l'ordinateur. »), 4 arrêté (« Le prêt s'est
     * arrêté. ») ; `text` : la raison. Rendu par [Native.sessionGiveBack] : pas d'appel. Sans cet appel, une fin laisse revenir 15 min.
     */
    fun onLendEnd(end: Int, text: String) {}
    /** Hôte : la vue du prêt quand elle change (`null` : rien à dire). */
    fun onLend(json: String?) {}
    /**
     * L'enregistrement de la session, hôte comme invité, quand il change (jamais pour le temps qui passe) : `json`
     * `{available, allowed, active, elapsed, texts}` ([RecordingState]) ; `notice` : l'avis bref à montrer tel quel, ou
     * `null`. Une Station qui n'enregistre pas ne l'appelle jamais.
     */
    fun onRecording(json: String, notice: String?) {}

    /** Le titre choisi à l'accueil (docs/titres.md), à chaque changement : `{state, launcher}` ; son texte : [Titles.text]. */
    fun onTitle(json: String) {}

    /**
     * Micro de l'appareil (docs/micro.md) : ce que l'interface en montre (`MicUi::ui_json` du cœur : `on`, `state`
     * `off` | `waiting` | `on` | `refused`, `lit`, `sent`, `reason`, `label`, `tooltip`, `tile`) quand il change, et
     * l'avis bref à montrer tel quel (« Micro envoyé à {nom}. ») ou `null`. L'app capte tant qu'il est `waiting` ou `on`.
     */
    fun onMicrophone(json: String, notice: String?) {}

    /**
     * PyroWave n'a pas pu démarrer sur l'appareil : l'image repart en [format] (« HEVC »…) pour cette session ; [text] :
     * l'avis de link-ui à montrer une fois (« Image en HEVC : PyroWave n'a pas pu démarrer sur cet appareil. »).
     */
    fun onPyroWaveFallback(format: String, text: String) {}
    /** L'agrandissement de l'image vient de se couper tout seul ; une fois par session, [text] du cœur. */
    fun onUpscaleCut(text: String) {}
}

/**
 * Le test du profil Auto ([Native.autotestStart]), depuis le fil du cœur : remonter sur le fil principal.
 * [onProgress] : `{"steps": [{step, title, state: waiting|running|done|skipped, text}]}` ; [onDone] : `{"result": …,
 * "choices": […]}`, `{"cancelled": true}` ou `{"error": "Le test n'a pas pu joindre {nom}."}`.
 */
interface AutotestListener {
    fun onProgress(json: String)
    fun onDone(json: String)
}
