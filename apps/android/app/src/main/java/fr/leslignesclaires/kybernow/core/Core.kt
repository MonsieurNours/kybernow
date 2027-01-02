package fr.leslignesclaires.kybernow.core

import android.util.Log
import org.json.JSONObject

/**
 * Les règles et les textes du cœur que l'interface montre ou applique, d'une seule source (audit du 27/11, phase 2b :
 * AND-30, TRANS-34, TRANS-40 à 42 ; guide `docs/audit-2026-11-27/migration-coeur-2b.md`) : l'app n'en garde aucune
 * copie. [source] est la bibliothèque native ; les essais JVM, qui ne l'ont pas, mettent la leur. Sans réponse du cœur,
 * une valeur neutre (texte vide, faux, nul), écrite au journal : jamais une chute de l'app.
 */
object Core {
    /** Ce que le cœur répond (les fonctions de [Native] du même nom). */
    interface Source {
        fun shortFingerprint(fp: String): String
        fun fingerprintSame(a: String, b: String): Boolean
        fun parseAddress(text: String, defaultPort: Int): String?
        fun valuesJson(capabilitiesJson: String): String?
        fun lendAvailabilityLabel(state: String): String?
        fun relayErrorText(code: Int, name: String?): String?
        fun relayPathLabel(transport: Int): String?
        fun journalDeposit(relay: String, header: String, body: String): String?
        fun journalState(relay: String, id: String, owner: String): Int
        fun journalDiscard(relay: String, id: String, owner: String): Boolean
        fun relayLabel(addr: String): String
        fun lendWarning(os: String): String
        fun looksLikeInvite(text: String): Boolean
        fun pyrowaveLoweredText(width: Int, height: Int, refresh: Int, mbps: Int): String
        fun discoveryFound(json: String): String?
        fun recordingClock(seconds: Long): String
        fun upscaleSetting(choice: Int, profile: String, battery: Boolean, hdr: Boolean): String?
        fun upscaleNothing(w: Int, h: Int, toW: Int, toH: Int): String
        fun upscaleWorth(w: Int, h: Int, toW: Int, toH: Int): Boolean
        fun accountSettingsApply(valuesJson: String, baseJson: String, capsJson: String): String
        fun accountSettingsFromStream(settingsJson: String): String
        fun plan(choicesJson: String, capabilitiesJson: String, width: Int, height: Int, refresh: Int): String?
        fun accountSync(op: String, sync: String, station: String, a: String, b: String): String?
        fun welcome(stateJson: String, op: String, hasAccount: Boolean, computer: String, now: Long): String
        fun welcomeSignUpUrl(relay: String): String
        fun welcomeStationUrl(): String
        fun penTexts(): String?
        fun computerRights(infoJson: String): String?
        fun penNotice(mode: String): String
        /** La liste des raccourcis, l'avis du début de session et leurs textes (`kybernow_core::shortcuts`), en JSON. */
        fun shortcutsSheet(context: String): String? = null
        fun shortcutsReminder(context: String): String? = null
        fun shortcutsTexts(context: String): String? = null
        /** Les adresses locales connues d'un ordinateur du compte essayées (`account::lan`) : `{host, port, url}` ou nul. */
        fun accountLanReach(computerJson: String, pinned: String?, remembered: String?): String? = null
        /** L'adresse à garder d'un ordinateur du compte joint sur le réseau (`https://hôte:port`). */
        fun accountLanUrl(host: String, port: Int): String? = null
    }

    /** La bibliothèque native. */
    object NativeSource : Source {
        override fun shortFingerprint(fp: String) = Native.shortFingerprint(fp)
        override fun computerRights(infoJson: String) = ComputerNative.rights(infoJson)
        override fun fingerprintSame(a: String, b: String) = Native.fingerprintSame(a, b)
        override fun parseAddress(text: String, defaultPort: Int) = Native.parseAddress(text, defaultPort)
        override fun valuesJson(capabilitiesJson: String) = Native.valuesJson(capabilitiesJson)
        override fun lendAvailabilityLabel(state: String) = Native.lendAvailabilityLabel(state)
        override fun relayErrorText(code: Int, name: String?) = Native.relayErrorText(code, name)
        override fun relayPathLabel(transport: Int) = Native.relayPathLabel(transport)
        override fun journalDeposit(relay: String, header: String, body: String) = Native.journalDeposit(relay, header, body)
        override fun journalState(relay: String, id: String, owner: String) = Native.journalState(relay, id, owner)
        override fun journalDiscard(relay: String, id: String, owner: String) = Native.journalDiscard(relay, id, owner)
        override fun relayLabel(addr: String) = Native.relayLabel(addr)
        override fun lendWarning(os: String) = Native.lendWarning(os)
        override fun looksLikeInvite(text: String) = Native.looksLikeInvite(text)
        override fun pyrowaveLoweredText(width: Int, height: Int, refresh: Int, mbps: Int) = Native.pyrowaveLoweredText(width, height, refresh, mbps)
        override fun discoveryFound(json: String) = Native.discoveryFound(json)
        override fun recordingClock(seconds: Long) = Native.recordingClock(seconds)
        override fun upscaleSetting(choice: Int, profile: String, battery: Boolean, hdr: Boolean) = Native.upscaleSetting(choice, profile, battery, hdr)
        override fun upscaleNothing(w: Int, h: Int, toW: Int, toH: Int) = Native.upscaleNothing(w, h, toW, toH)
        override fun upscaleWorth(w: Int, h: Int, toW: Int, toH: Int) = Native.upscaleWorth(w, h, toW, toH)
        override fun accountSettingsApply(valuesJson: String, baseJson: String, capsJson: String) = Native.accountSettingsApply(valuesJson, baseJson, capsJson)
        // Android n'a pas de mode immersif : rien à joindre.
        override fun accountSettingsFromStream(settingsJson: String) = Native.accountSettingsFromStream(settingsJson, null)
        override fun plan(choicesJson: String, capabilitiesJson: String, width: Int, height: Int, refresh: Int) =
            Native.planJson(choicesJson, capabilitiesJson, width, height, refresh)
        override fun accountSync(op: String, sync: String, station: String, a: String, b: String) = Native.accountSync(op, sync, station, a, b)
        override fun welcome(stateJson: String, op: String, hasAccount: Boolean, computer: String, now: Long) = Native.welcome(stateJson, op, hasAccount, computer, now)
        override fun welcomeSignUpUrl(relay: String) = Native.welcomeSignUpUrl(relay)
        override fun welcomeStationUrl() = Native.welcomeStationUrl()
        override fun penTexts() = Native.penTexts()
        override fun penNotice(mode: String) = Native.penNotice(mode)
        override fun shortcutsSheet(context: String) = Native.shortcutsSheet(context)
        override fun shortcutsReminder(context: String) = Native.shortcutsReminder(context)
        override fun shortcutsTexts(context: String) = Native.shortcutsTexts(context)
        override fun accountLanReach(computerJson: String, pinned: String?, remembered: String?) = Native.accountLanReach(computerJson, pinned, remembered)
        override fun accountLanUrl(host: String, port: Int) = Native.accountLanUrl(host, port)
    }

    @Volatile
    var source: Source = NativeSource
        set(value) {
            field = value
            values = null
        }

    /** Ses adresses locales connues d'un ordinateur du compte essayées (bloquant, 1,5 s au plus) : `{host, port, url}` ou nul. */
    fun accountLanReach(computerJson: String, pinned: String?, remembered: String?): String? =
        ask("adresse locale", null) { accountLanReach(computerJson, pinned, remembered) }

    /** L'adresse à garder d'un ordinateur du compte joint sur le réseau ; nulle sans réponse. */
    fun accountLanUrl(host: String, port: Int): String? = ask("adresse locale", null) { accountLanUrl(host, port) }

    /** Une règle de l'accueil (`welcome.rs`) : `{state, value}` en JSON ; nul sans réponse. */
    fun welcome(state: String, op: String, hasAccount: Boolean, computer: String, now: Long): String? =
        ask("accueil", null) { welcome(state, op, hasAccount, computer, now) }

    /** « Créer un compte » : la page d'inscription du relais (vide : le relais public) ; vide sans réponse. */
    fun welcomeSignUpUrl(relay: String): String = ask("accueil", "") { welcomeSignUpUrl(relay) }

    /** La page de téléchargement de KyberNow Station ; vide sans réponse. */
    fun welcomeStationUrl(): String = ask("accueil", "") { welcomeStationUrl() }

    private inline fun <T> ask(what: String, neutral: T, f: Source.() -> T): T =
        runCatching { source.f() }.getOrElse {
            Log.w("KyberNow", "cœur : $what sans réponse ($it)")
            neutral
        }

    /** L'empreinte d'Admin telle qu'on la montre : les quatre premiers groupes, « 7C41 E09B AABB CCDD » ; vide sans chiffre. */
    fun shortFingerprint(fp: String?): String = if (fp.isNullOrBlank()) "" else ask("empreinte", "") { shortFingerprint(fp) }

    /** Deux empreintes sont la même (préfixe, deux-points, espaces et casse ignorés) ; une empreinte absente ne l'est jamais. */
    fun sameFingerprint(a: String?, b: String?): Boolean =
        !a.isNullOrBlank() && !b.isNullOrBlank() && ask("empreinte", false) { fingerprintSame(a, b) }

    /** Une adresse tapée lue par le cœur. */
    data class Address(val host: String, val port: Int)

    /** Une adresse tapée : le port [defaultPort] quand il manque (nul : il est exigé) ; une IPv6 nue est l'hôte entier. */
    fun parseAddress(text: String, defaultPort: Int?): Address? =
        ask("adresse", null) { parseAddress(text, defaultPort ?: 0) }?.let { json ->
            runCatching { JSONObject(json).let { Address(it.getString("host"), it.getInt("port")) } }.getOrNull()
        }

    /**
     * Les valeurs communes des apps (`plan::values_json`), lues une fois : celles qui ne dépendent pas des décodeurs de
     * l'appareil (bornes du débit à la main, délais de la mise à jour des Stations, port d'Admin, relais public).
     */
    data class Values(
        /** Débit réglé à la main, en Mbit/s : au plus, et au plus en PyroWave (0 : inconnu). */
        val manualMbpsMax: Int,
        val manualMbpsMaxPyroWave: Int,
        /** Délai d'attente de la vérification d'une Station avant l'avis de mise à jour (ms). */
        val stationNoticeWaitMs: Long,
        /** La dernière version lancée supposée quand l'app n'en a pas gardé mais connaît des ordinateurs. */
        val stationNoticeBefore: String?,
        /** Le port d'Admin, et l'exemple d'adresse à taper. */
        val adminPort: Int,
        val addressExample: String,
        /** Le relais public. */
        val defaultRelay: String,
        /** La caméra allumée attend au plus la réponse de l'ordinateur (ms). */
        val cameraAnswerWaitMs: Long,
        /** PyroWave quitté pour un autre format : le débit réglé à la main au plus (Mbit/s). */
        val hevcAfterPyroWaveMbps: Int,
    ) {
        companion object {
            fun parse(json: String?): Values {
                val o = runCatching { JSONObject(json ?: "{}") }.getOrNull() ?: JSONObject()
                val manual = o.optJSONObject("manual_mbps") ?: JSONObject()
                return Values(
                    manualMbpsMax = manual.optInt("max"),
                    manualMbpsMaxPyroWave = manual.optInt("max_pyrowave"),
                    stationNoticeWaitMs = o.optLong("station_notice_wait_secs") * 1000,
                    stationNoticeBefore = o.optString("station_notice_before").takeIf { it.isNotEmpty() },
                    adminPort = o.optInt("admin_port"),
                    addressExample = o.optString("address_example"),
                    defaultRelay = o.optString("default_relay"),
                    cameraAnswerWaitMs = o.optLong("camera_answer_wait_secs", 10) * 1000,
                    hevcAfterPyroWaveMbps = o.optInt("hevc_after_pyrowave_mbps", 80),
                )
            }
        }
    }

    @Volatile private var values: Values? = null

    /**
     * Le plan d'une session (`plan::plan_json`) : [choices] (`plan::Choices`), [caps] (ce que décode l'appareil), l'écran
     * de l'appareil ; `{settings, mode, mbps, label}`, nul sans réponse.
     */
    fun plan(choices: JSONObject, caps: JSONObject, width: Int, height: Int, refresh: Int): JSONObject? =
        ask("plan de la session", null) { plan(choices.toString(), caps.toString(), width, height, refresh) }
            ?.let { runCatching { JSONObject(it) }.getOrNull() }

    /** Les valeurs communes (vides sans réponse du cœur, sans être gardées : redemandées à l'appel suivant). */
    fun values(): Values = values ?: ask("valeurs communes", null) { valuesJson("{}") }?.let { Values.parse(it).also { v -> values = v } }
        ?: Values.parse(null)

    /**
     * L'avertissement du panneau « Prêter », selon le système de la Station (`os` de son info) : « Votre ami joue dans
     * votre session Windows. », « … du Mac. », sinon « … dans votre session. », puis la même suite (`lend::warning`).
     */
    fun lendWarning(os: String?): String = ask("avertissement du prêt", "") { lendWarning(os.orEmpty()) }

    /** « Disponible », « Occupé », « Prêté à quelqu'un d'autre », « Verrouillé », « Prêt coupé » (`LendAvailability::label`). */
    fun lendAvailabilityLabel(state: String): String = ask("état du prêt", null) { lendAvailabilityLabel(state) }.orEmpty()

    /**
     * Le texte de link-ui d'une erreur du relais avec le nom de l'ordinateur : 30 « Le relais ne répond pas. », 31 « {nom}
     * n'est pas joignable : l'ordinateur est éteint ou en veille. », 32 « {nom} n'est pas joignable hors de chez vous
     * (accès coupé dans Admin). » ; nul pour un autre code.
     */
    fun relayErrorText(code: Int, name: String?): String? = ask("erreur du relais", null) { relayErrorText(code, name) }

    /** « Direct », « Par le relais », « Par le relais (TCP) » : la ligne « Chemin », et la puce « Par le relais ». */
    fun routeLabel(transport: RouteTransport): String = ask("chemin", null) { relayPathLabel(
        when (transport) { RouteTransport.DIRECT -> 0; RouteTransport.RELAY -> 1; RouteTransport.RELAY_TCP -> 2; RouteTransport.DIRECT_AWAY -> 3 },
    ) }.orEmpty()

    /** Le relais tel qu'on le montre (`rules::relay::label`) : `share.kybernow.app`, `relais.exemple.org:9443`, sans empreinte. */
    fun relayLabel(addr: String): String = ask("relais", "") { relayLabel(addr) }

    /**
     * « Envoyer le journal » (`journal::deposit`) : [header] et [body] compressés, chiffrés et déposés sur [relay] (celui
     * du compte de l'appareil ; vide : le relais public) ; `{relay, id, owner, url, expires_in}` ou `{error, detail}`.
     * Bloquant (30 s au plus).
     */
    fun journalDeposit(relay: String, header: String, body: String): JSONObject? =
        ask("dépôt du journal", null) { journalDeposit(relay, header, body) }?.let { runCatching { JSONObject(it) }.getOrNull() }

    /** L'état d'un dépôt (`journal::state`) : 0 en attente, 1 ouvert, 93 plus là, 90 pas de réponse. Bloquant. */
    fun journalState(relay: String, id: String, owner: String): Int = ask("état du journal", 90) { journalState(relay, id, owner) }

    /** « Terminé » : retire un dépôt pas encore ouvert (`journal::discard`). Bloquant. */
    fun journalDiscard(relay: String, id: String, owner: String): Boolean = ask("retrait du journal", false) { journalDiscard(relay, id, owner) }

    /**
     * Une Station trouvée sur le réseau, lue par le cœur (`discovery::found`) : l'annonce résolue par l'app ([fullname],
     * [port], ses [addresses], son TXT) ; rend `{id, name, host, port, fingerprint}`, ou nul pour une annonce à ignorer.
     */
    fun discoveryFound(fullname: String, port: Int, addresses: List<String>, txt: Map<String, String?>): JSONObject? {
        val o = JSONObject().put("fullname", fullname).put("port", port).put("addresses", org.json.JSONArray(addresses))
            .put("txt", JSONObject().apply { txt.forEach { (k, v) -> if (v != null) put(k, v) } })
        return ask("découverte", null) { discoveryFound(o.toString()) }?.let { runCatching { JSONObject(it) }.getOrNull() }
    }

    /** PyroWave : « Définition ramenée à {l} × {h} pour tenir dans {n} Mbit/s. » (le bandeau, et les Statistiques). */
    fun pyrowaveLowered(width: Int, height: Int, refresh: Int, mbps: Int): String =
        ask("définition ramenée", "") { pyrowaveLoweredText(width, height, refresh, mbps) }

    /** Le texte ressemble à un lien d'invitation, lisible ou non. */
    fun looksLikeInvite(text: String): Boolean = ask("lien d'invitation", false) { looksLikeInvite(text) }

    /** Des réglages reçus appliqués aux réglages de session (`SyncedValues::apply_to`, bornes du débit comprises) ; nul sans réponse. */
    fun settingsApply(values: JSONObject, base: JSONObject, caps: JSONObject): JSONObject? =
        ask("réglages synchronisés", null) { accountSettingsApply(values.toString(), base.toString(), caps.toString()) }?.let(::accountValue)

    /** Toutes les clés à envoyer d'après des réglages de session (`SyncedValues::from_stream`) ; nul sans réponse. */
    fun settingsFromStream(stream: JSONObject): JSONObject? =
        ask("réglages synchronisés", null) { accountSettingsFromStream(stream.toString()) }?.let(::accountValue)

    /**
     * Une opération sur la mémoire des réglages synchronisés d'un compte (`account::AccountSync`, voir
     * [Native.accountSync]) : `{sync, value}`, ou nul sans réponse.
     */
    fun accountSync(op: String, sync: String, station: String = "", a: String = "", b: String = ""): JSONObject? =
        ask("réglages synchronisés", null) { accountSync(op, sync, station, a, b) }
            ?.let { runCatching { JSONObject(it) }.getOrNull() }?.takeIf { !it.has("error") }

    private fun accountValue(text: String): JSONObject? = (Accounts.read(text) { it as? JSONObject } as? AccountReply.Ok)?.value

    /**
     * La ligne « Stylet » des réglages de l'ordinateur (docs/link-ui.md, « Stylet ») : « Stylet », « Pression » /
     * « Souris » et l'aide, sans session (`PenChoice::ui_json`, `shown` faux) ; sans réponse du cœur, vide.
     */
    fun penTexts(): fr.leslignesclaires.kybernow.model.PenChoice =
        fr.leslignesclaires.kybernow.model.PenChoice.parse(ask("stylet", null) { penTexts() })

    /** L'avis bref du raccourci Ctrl+Alt+Maj+P : « Stylet : souris » / « Stylet : pression » ; vide sans réponse. */
    fun penNotice(mode: String): String = ask("stylet", "") { penNotice(mode) }

    /** Le temps d'un enregistrement : « 02:14 », « 59:59 », « 1:02:14 ». */
    fun recordingClock(seconds: Long): String = ask("temps de l'enregistrement", "") { recordingClock(seconds.coerceAtLeast(0)) }

    /** « Agrandir l'image » hors session ([fr.leslignesclaires.kybernow.model.Upscaling]) ; nul sans réponse du cœur, ou si la puce ne sait pas. */
    fun upscaleSetting(choice: Int, profile: String, battery: Boolean, hdr: Boolean): String? = ask("agrandissement", null) { upscaleSetting(choice, profile, battery, hdr) }
    fun upscaleNothing(from: Pair<Int, Int>, to: Pair<Int, Int>): String = ask("agrandissement", "") { upscaleNothing(from.first, from.second, to.first, to.second) }
    fun upscaleWorth(from: Pair<Int, Int>, to: Pair<Int, Int>): Boolean = ask("agrandissement", false) { upscaleWorth(from.first, from.second, to.first, to.second) }

    /** La liste des raccourcis (docs/link-ui.md, « Raccourcis ») pour ce contexte ; nulle sans réponse du cœur. */
    fun shortcutsSheet(context: ShortcutContext): ShortcutSheet? = ShortcutSheet.parse(ask("raccourcis", null) { shortcutsSheet(context.json()) })

    /** L'avis bref de l'arrivée de la première image ; nul quand il n'y a rien à dire (ou sans réponse du cœur). */
    fun shortcutsReminder(context: ShortcutContext): ShortcutReminder? = ShortcutReminder.parse(ask("raccourcis", null) { shortcutsReminder(context.json()) })

    /** Les textes autour de la liste (entrée, rubrique des réglages) ; nuls sans réponse du cœur. */
    fun shortcutsTexts(context: ShortcutContext): ShortcutTexts? = ShortcutTexts.parse(ask("raccourcis", null) { shortcutsTexts(context.json()) })
}
