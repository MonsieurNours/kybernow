package fr.leslignesclaires.kybernow.core

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

/** Ce qu'Admin dit de l'ordinateur (`GET /api/stream/info`). */
data class HostInfo(
    val hostname: String,
    val os: String,
    val gpu: String?,
    val av1: Boolean,
    val adminVersion: String?,
    val virtualDisplay: Boolean,
    val speakers: Boolean,
    /** La Station (0.5.0 et suivantes) ; nul avec une plus ancienne : ni redémarrage ni mise à jour depuis l'app. */
    val station: StationInfo? = null,
    /** Les cartes réseau de l'ordinateur pour le réveiller, Ethernet d'abord ; vide avec une Station d'avant la 0.5.0. */
    val wake: List<WakeTarget> = emptyList(),
    /** Le compte de l'app a été créé pour cet appareil par un code (`account.own_device`, Station 0.5.0 et suivantes). */
    val ownDevice: Boolean = false,
    /** Le relais de la Station (`relay`, Station 0.8.0 et suivantes avec un relais réglé) ; nul sinon. */
    val relay: HostRelay? = null,
    /** PyroWave proposé par la Station (`pyrowave.available`) ; nul avec une Station d'avant PyroWave (docs/pyrowave.md). */
    val pyrowave: Boolean? = null,
    /** La réponse d'Admin en JSON, telle que le cœur la rend : [Share.availability] et [HostRelay.of] la relisent (`share`, `relay`). */
    val raw: String = "",
) {
    /** Ce que « Prêter l'ordinateur… » peut faire (`lend` : Station 0.9.0 et suivantes, prêt activé dans Admin). */
    val lend: LendAvailable get() = LendAvailable.of(raw)

    /**
     * La connexion directe hors de chez soi (`direct`, docs/connexion-directe.md) : nul face à une Station d'avant, faux
     * quand Admin ne l'autorise pas. Un prêt en cours ou un relais qui ne sait pas la faire n'est pas un refus d'Admin.
     */
    val directAllowed: Boolean? by lazy(LazyThreadSafetyMode.PUBLICATION) {
        runCatching { JSONObject(raw).optJSONObject("direct") }.getOrNull()?.let { it.optBoolean("allowed") || it.optString("reason") in listOf("relay", "lent") }
    }

    /** Ce que cet appareil peut faire sur l'ordinateur, par le chemin qui a donné cette réponse ; lu une fois. */
    val rights: ComputerRights by lazy(LazyThreadSafetyMode.PUBLICATION) { ComputerRights.of(this) }

    companion object {
        fun parse(o: JSONObject) = HostInfo(
            hostname = o.optString("hostname"),
            os = o.optString("os"),
            gpu = o.optString("gpu").takeIf { it.isNotEmpty() && it != "null" },
            av1 = o.optBoolean("av1"),
            adminVersion = o.optString("admin_version").takeIf { it.isNotEmpty() && it != "null" },
            virtualDisplay = o.optJSONObject("virtual_display")?.optBoolean("available") ?: false,
            speakers = o.optJSONObject("audio")?.optBoolean("speakers") ?: false,
            station = o.optJSONObject("station")?.let(StationInfo::parse),
            wake = WakeTarget.parseList(o.optJSONArray("wake")),
            ownDevice = o.optJSONObject("account")?.optBoolean("own_device") ?: false,
            relay = HostRelay.parse(o.optJSONObject("relay")),
            pyrowave = fr.leslignesclaires.kybernow.model.PyroWave.offered(o),
            raw = o.toString(),
        )
    }
}

/**
 * Le relais d'un ordinateur (`relay` de `GET /api/stream/info`, docs/relais.md) : [server] (`share.kybernow.app` ; sans
 * port, c'est le 443),
 * [station] (son identifiant chez le relais) et [remoteAccess] (« Accès hors de chez vous » actif dans Admin).
 * L'app le garde avec l'ordinateur ; la route par le relais s'en tire avec l'empreinte d'Admin épinglée ([route]),
 * jamais sans elle : par le relais, pas de premier contact.
 */
data class HostRelay(val server: String, val station: String, val remoteAccess: Boolean = false) {
    fun json(): JSONObject = JSONObject().put("server", server).put("station", station).put("remote_access", remoteAccess)

    /**
     * La route par le relais, `{server, station, admin_fp}`, pour `consoleNewRelay` et `sessionStart` ; nulle sans
     * empreinte d'Admin. C'est la forme que donne le cœur (`relayRouteFromInfo`).
     */
    fun route(adminFingerprint: String?): String? {
        val fp = adminFingerprint?.trim()?.takeIf { it.isNotEmpty() } ?: return null
        return JSONObject().put("server", server).put("station", station).put("admin_fp", fp).toString()
    }

    companion object {
        fun parse(o: JSONObject?): HostRelay? {
            if (o == null) return null
            val server = o.optString("server").takeIf { it.isNotEmpty() }
            val station = (if (o.has("station")) o.optString("station") else o.optString("id")).takeIf { it.isNotEmpty() }
            if (server == null || station == null) return null
            return HostRelay(server, station, o.optBoolean("remote_access"))
        }

        /**
         * Le relais d'un ordinateur d'après son `info` ([HostInfo.raw]) et l'empreinte d'Admin que l'app connaît : ce
         * que le cœur juge une route valable (identifiant de Station lisible, adresse du relais lisible, empreinte
         * donnée) ; nul sinon.
         */
        fun of(info: HostInfo, adminFingerprint: String?): HostRelay? {
            val relay = info.relay ?: return null
            val fp = adminFingerprint?.trim()?.takeIf { it.isNotEmpty() } ?: return null
            Native.relayRouteFromInfo(info.raw, fp) ?: return null
            return relay
        }
    }
}

/**
 * Une carte réseau de l'ordinateur pour le réveiller par le réseau (`wake` de `GET /api/stream/info`) :
 * [mac] (`AA:BB:CC:DD:EE:FF`), sa dernière adresse IPv4 [ipv4], la diffusion de son sous-réseau
 * [broadcast], [kind] (`ethernet` ou `wifi`), [armed] (Windows la laisse réveiller l'ordinateur ; nul :
 * inconnu) et son nom [name]. L'app garde la liste de chaque ordinateur quand un `info` en donne une
 * ([toJson]) et la rend à [Native.wake] ; une adresse saisie à la main tient dans
 * `WakeTarget(mac, ipv4)`.
 */
data class WakeTarget(
    val mac: String,
    val ipv4: String? = null,
    val broadcast: String? = null,
    val kind: String = "",
    val armed: Boolean? = null,
    val name: String = "",
    /** Le billet pour qu'un autre ordinateur le réveille (docs/reveil.md), gardé tel quel : un secret, lu par le cœur seul. */
    val pass: String? = null,
) {
    // Jamais dans un journal.
    override fun toString() = "WakeTarget($mac)"

    fun json(): JSONObject = JSONObject()
        .put("mac", mac)
        .put("ipv4", ipv4 ?: JSONObject.NULL)
        .put("broadcast", broadcast ?: JSONObject.NULL)
        .put("kind", kind)
        .put("armed", armed ?: JSONObject.NULL)
        .put("name", name)
        .apply { pass?.let { put("pass", JSONObject(it)) } }

    companion object {
        private fun JSONObject.text(key: String): String? = if (isNull(key)) null else optString(key).takeIf { it.isNotEmpty() }

        /** Une carte ; nulle sans adresse MAC. */
        fun parse(o: JSONObject): WakeTarget? = o.text("mac")?.let { mac ->
            WakeTarget(
                mac = mac,
                ipv4 = o.text("ipv4"),
                broadcast = o.text("broadcast"),
                kind = o.text("kind") ?: "",
                armed = if (o.isNull("armed")) null else o.optBoolean("armed"),
                name = o.text("name") ?: "",
                pass = o.optJSONObject("pass")?.toString(),
            )
        }

        /** La liste `wake` d'Admin ; les cartes illisibles sont ignorées. */
        fun parseList(a: JSONArray?): List<WakeTarget> =
            if (a == null) emptyList() else (0 until a.length()).mapNotNull { i -> a.optJSONObject(i)?.let(::parse) }

        /** La liste en JSON, pour la garder avec l'ordinateur et pour [Native.wake]. */
        fun toJson(list: List<WakeTarget>): String = JSONArray().apply { list.forEach { put(it.json()) } }.toString()
    }
}

/** La Station (`station` de `GET /api/stream/info`) : sa version, sa mise à jour, un redémarrage en cours. */
data class StationInfo(val version: String, val update: StationUpdate, val restarting: Boolean) {
    /** Le même objet que `station` d'`info`, pour le calcul du cœur ([StationOffer]). */
    fun json(): JSONObject = JSONObject().put("version", version).put("update", update.json()).put("restarting", restarting)

    companion object {
        fun parse(o: JSONObject) = StationInfo(
            version = o.optString("version"),
            update = StationUpdate.parse(o.optJSONObject("update")),
            restarting = o.optBoolean("restarting"),
        )
    }
}

/**
 * La mise à jour de la Station, telle qu'Admin la connaît : une version plus récente et signée
 * ([available], [version]), qui s'installe depuis l'app ([installable]) ou avec l'installateur, sur
 * l'ordinateur ([requiresSetup]), et une installation en cours ([installing]).
 */
data class StationUpdate(
    val available: Boolean = false,
    val version: String? = null,
    val installable: Boolean = false,
    val requiresSetup: Boolean = false,
    val installing: Boolean = false,
) {
    fun json(): JSONObject = JSONObject()
        .put("available", available).put("version", version ?: JSONObject.NULL).put("installable", installable)
        .put("requires_setup", requiresSetup).put("installing", installing)

    companion object {
        fun parse(o: JSONObject?) = if (o == null) StationUpdate() else StationUpdate(
            available = o.optBoolean("available"),
            version = o.optString("version").takeIf { it.isNotEmpty() && it != "null" },
            installable = o.optBoolean("installable"),
            requiresSetup = o.optBoolean("requires_setup"),
            installing = o.optBoolean("installing"),
        )
    }
}

/**
 * Réponse d'Admin : valeur, ou code d'erreur (1 injoignable, 3 certificat changé, −401 compte refusé,
 * −404 appel inconnu ; refus de la Station : 10 à 15, avec [Failed.device] et [Failed.seconds] ; par le relais
 * ([RelayFailure]) : 30 le relais ne répond pas, 31 l'ordinateur n'est pas au relais, 32 l'accès hors de chez soi est
 * coupé dans Admin).
 */
sealed class Reply<out T> {
    data class Ok<T>(val value: T) : Reply<T>()
    data class Failed(val code: Int, val message: String, val device: String? = null, val seconds: Long? = null) : Reply<Nothing>() {
        val unauthorized get() = code == -401
        val unknownCall get() = code == -404
        val certificateChanged get() = code == 3

        /** Un appareil est en session ([device]) : refaire l'appel avec `force` coupe sa session. */
        val inSession get() = code == 10
        /** Trop tôt (un redémarrage par minute, ou trop d'essais ratés) : attendre [seconds]. */
        val tooSoon get() = code == 11
        /** La version s'installe avec l'installateur, sur l'ordinateur. */
        val requiresSetup get() = code == 13
        /** Une installation ou un redémarrage est déjà en cours. */
        val busy get() = code == 14
        /** Station 0.4.9 ou plus ancienne : elle ne connaît pas l'appel. */
        val stationTooOld get() = code == 15

        /** Par le relais : pourquoi il n'a pas mené à l'ordinateur ; nul pour toute autre réponse. */
        val relayFailure get() = RelayFailure.of(code)
        /** Par le relais : « Le relais ne répond pas. » ([message], le texte du cœur). */
        val relayUnreachable get() = relayFailure == RelayFailure.UNREACHABLE
        /** Par le relais : l'ordinateur n'est pas connecté au relais (éteint, en veille). */
        val stationOffline get() = relayFailure == RelayFailure.STATION_OFFLINE
        /** Par le relais : « Accès hors de chez vous » est coupé dans Admin (le cœur a lu le 403 `remote_access_off`). */
        val remoteAccessOff get() = relayFailure == RelayFailure.ACCESS_OFF

        /** Un ordinateur d'un compte KyberNow : la session de l'appareil est fermée (70) : oublier le compte. */
        val accountSignedOut get() = code == AccountCode.SIGNED_OUT
        /** Un ordinateur d'un compte KyberNow : il n'est plus sur le compte (71) : il quitte l'accueil. */
        val accountComputerGone get() = code == AccountCode.UNKNOWN_COMPUTER
    }
}

enum class PairState { PENDING, ACCEPTED, REFUSED, EXPIRED }

/** Une demande d'ajout par code. */
sealed class PairAsk {
    /** Le code à montrer ; la suite se fait épinglée sur [fingerprint]. */
    data class Ready(val id: String, val code: String, val fingerprint: String) : PairAsk()
    /** Une Station d'avant la 0.90 : cette empreinte se compare d'abord, puis l'on demande de nouveau. */
    data class Old(val fingerprint: String) : PairAsk()

    companion object {
        fun of(o: JSONObject) = if (o.optString("state") == "ready") Ready(o.getString("id"), o.getString("code"), o.getString("fingerprint")) else Old(o.getString("fingerprint"))
    }
}

data class PairStatus(val state: PairState, val username: String? = null, val password: String? = null)

/**
 * Client d'Admin hors session (le cœur : certificat épinglé, `Accept-Language`).
 * `pinned` vide : le premier certificat vu est accepté et lisible par
 * [fingerprintSeen] (premier contact par adresse). Appels sur `Dispatchers.IO`.
 *
 * [route] (`{server, station, admin_fp}`, [HostRelay.route]) : tous les appels passent alors par le relais, hors de
 * chez soi, Admin épinglé sur `admin_fp` (docs/relais.md) ; un tunnel qui ne s'ouvre pas rend les erreurs 30 et 31, un accès coupé dans Admin la 32.
 */
class ConsoleClient private constructor(private var handle: Long) : ComputerLink {
    constructor(host: String, port: Int, user: String = "", password: String = "", pinned: String? = null, route: String? = null) :
        this(if (route == null) Native.consoleNew(host, port, user, password, pinned) else Native.consoleNewRelay(host, port, user, password, pinned, route))

    companion object {
        /**
         * Un ordinateur d'un compte KyberNow (docs/comptes.md) : ni identifiant ni mot de passe, un jeton d'accès du relais
         * à chaque appel ([access] `{account, station}`, [Accounts.access]). Sur le réseau : [host] et [port] d'Admin,
         * [route] nulle ; sinon [host] vide et la route par le relais. Refus en plus : 70 et suivants ([AccountCode]).
         */
        fun account(host: String, port: Int, pinned: String?, access: String, route: String?) = ConsoleClient(Native.consoleNewAccount(host, port, pinned, access, route))

        /** Réveille un ordinateur ([Native.wake]) ; [away] : ses autres ordinateurs joints par le relais, fermés au retour. */
        suspend fun wake(targets: List<WakeTarget>, name: String, away: List<ConsoleClient>): JSONObject? = withContext(Dispatchers.IO) {
            try {
                Native.wake(WakeTarget.toJson(targets), name, away.map { it.handle }.toLongArray())?.let { runCatching { JSONObject(it) }.getOrNull() }
            } finally {
                away.forEach { it.close() }
            }
        }
    }

    val fingerprintSeen: String? get() = if (handle != 0L) Native.consoleFingerprintSeen(handle) else null

    private fun <T> parse(json: String?, value: (Any?) -> T): Reply<T> {
        if (json == null) return Reply.Failed(1, "")
        val o = JSONObject(json)
        val code = o.optInt("code", 1)
        if (code == 0) return Reply.Ok(value(o.opt("value")))
        val device = o.optString("device").takeIf { it.isNotEmpty() && it != "null" }
        val seconds = if (o.has("seconds") && !o.isNull("seconds")) o.optLong("seconds") else null
        return Reply.Failed(code, o.optString("error"), device, seconds)
    }

    /** La console du cœur, pour un appel défini dans un autre fichier ([NearLink]). */
    internal fun <T> lent(call: (Long) -> T): T = call(handle)

    /** Un appel du cœur qui répond comme les autres (`{code, value}` ou `{code, error}`), défini dans un autre fichier ([syncTitles]…). */
    internal fun <T> read(call: (Long) -> String?, value: (Any?) -> T): Reply<T> = parse(call(handle), value)

    suspend fun info(): Reply<HostInfo> = withContext(Dispatchers.IO) {
        parse(Native.consoleInfo(handle)) { HostInfo.parse(it as JSONObject) }
    }

    /** Premier contact : l'info si le compte est accepté, nul sinon (le certificat est vu). */
    suspend fun probe(): Reply<HostInfo?> = withContext(Dispatchers.IO) {
        parse(Native.consoleProbe(handle)) { (it as? JSONObject)?.let(HostInfo::parse) }
    }

    /** Aperçu JPEG de l'écran de l'ordinateur ; vide si Admin ne peut pas capturer. */
    suspend fun preview(width: Int): ByteArray? = withContext(Dispatchers.IO) { Native.consolePreview(handle, width) }

    /** Demande l'accès par code. [compared] : la personne a comparé l'empreinte attendue, ou elle vient de l'écran de l'ordinateur. */
    suspend fun pairAsk(device: DeviceIdentity, compared: Boolean): Reply<PairAsk> = withContext(Dispatchers.IO) {
        parse(Native.consolePairAsk(handle, device.json(), compared)) { PairAsk.of(it as JSONObject) }
    }

    suspend fun pairStatus(id: String): Reply<PairStatus> = withContext(Dispatchers.IO) {
        parse(Native.consolePairStatus(handle, id)) {
            val o = it as JSONObject
            when (o.optString("status")) {
                "accepted" -> PairStatus(PairState.ACCEPTED, o.optString("username"), o.optString("password"))
                "refused" -> PairStatus(PairState.REFUSED)
                "expired" -> PairStatus(PairState.EXPIRED)
                else -> PairStatus(PairState.PENDING)
            }
        }
    }

    // Consoles PlayStation (docs/relais.md, « Consoles PlayStation »).

    /** `GET /api/consoles` : les consoles que voit la Station (`[{host_id, name, model, state, seen}]`) ; −404 : Station d'avant les consoles. */
    suspend fun playStations(): Reply<org.json.JSONArray> = withContext(Dispatchers.IO) {
        parse(PsNative.stationConsoles(handle)) { it as? org.json.JSONArray ?: org.json.JSONArray() }
    }

    /**
     * Joint la console [hostId] par la Station (console d'Admin par le relais) : la poignée du cœur, à libérer par
     * `PsNative.remoteFree` ; codes 30, 31, 32 (relais), −401, −404, 40 (`PsNative.NOT_SEEN`).
     */
    suspend fun playStationRemote(hostId: String): Reply<Long> = withContext(Dispatchers.IO) {
        val o = JSONObject(PsNative.remoteOpen(handle, hostId))
        val code = o.optInt("code", 1)
        if (code == 0) Reply.Ok(o.optLong("handle")) else Reply.Failed(code, o.optString("error"))
    }

    /**
     * Redémarre la Station entière (le serveur et Admin, environ une minute). [deviceId] : cet
     * appareil, nommé dans le fil d'Admin ; [force] : même si un appareil est en session (coupée).
     */
    suspend fun stationRestart(deviceId: String?, force: Boolean = false): Reply<Unit> = withContext(Dispatchers.IO) {
        parse(Native.consoleStationRestart(handle, deviceId, force)) { }
    }

    /**
     * Lance la mise à jour de la Station vers [StationUpdate.version] ; rend cette version. Bloque le
     * temps qu'Admin télécharge et vérifie le paquet (quelques minutes au plus).
     */
    suspend fun stationUpdate(deviceId: String?, force: Boolean = false): Reply<String> = withContext(Dispatchers.IO) {
        parse(Native.consoleStationUpdate(handle, deviceId, force)) { (it as JSONObject).optString("version") }
    }

    /**
     * `POST /api/stream/station/check` : la Station demande tout de suite la dernière version (au plus une fois par
     * 10 min chez elle) ; rend sa nouvelle annonce, nulle avec une Station d'avant la 0.11.3 (on se fie à son `info`).
     */
    suspend fun stationCheck(): Reply<StationInfo?> = withContext(Dispatchers.IO) {
        parse(Native.consoleStationCheck(handle)) { (it as? JSONObject)?.let(StationInfo::parse) }
    }

    // L'ordinateur (docs/droits.md) : ses réglages, pour un appareil de confiance ([ComputerRights]).

    /** Un appel de `/api/computer/` : [path] vide et `GET`, tous les réglages d'un coup ; seuls les champs de [body] changent. */
    override suspend fun computer(method: String, path: String, body: JSONObject?): ComputerReply = withContext(Dispatchers.IO) {
        ComputerReply.parse(ComputerNative.call(handle, method, path, body?.toString() ?: ""))
    }

    /** L'icône (PNG) d'une app du catalogue ([name] : son champ `icon`) ; nulle s'il n'y en a pas. */
    suspend fun appIcon(name: String): ByteArray? = withContext(Dispatchers.IO) { ComputerNative.appIcon(handle, name).takeIf { it.isNotEmpty() } }

    /** Télécharge la vidéo [name] (`recordings`, `files`) vers [to], qui n'apparaît qu'entier ; `value` : `done` ou `stopped`. */
    override suspend fun downloadRecording(name: String, to: java.io.File, progress: DownloadProgress): ComputerReply = withContext(Dispatchers.IO) {
        ComputerReply.parse(ComputerNative.downloadRecording(handle, name, to.path, progress))
    }

    /** Les mises à jour de la Station, par une console du relais : une lecture par jour au plus, jamais en session. */
    suspend fun stationAway(memory: String, appVersion: String): StationAway = withContext(Dispatchers.IO) {
        StationAway.parse(ComputerNative.stationAway(handle, memory, appVersion), memory)
    }

    /** « Essayer le réveil » : cet ordinateur-ci, allumé, envoie la demande pour [targets] ; la réponse de [wake]. */
    override suspend fun wakeFromHere(targets: List<WakeTarget>, name: String): JSONObject? = withContext(Dispatchers.IO) {
        ComputerNative.wakeFrom(WakeTarget.toJson(targets), name, handle)?.let { runCatching { JSONObject(it) }.getOrNull() }
    }

    override suspend fun foundTitles(title: String?, shown: Boolean?): Reply<TitlesSettings> = titlesSettings(title = title, shown = shown)

    override suspend fun starTitle(computer: String, title: String, on: Boolean): Reply<TitlesSettings> =
        when (val r = setFavourite(computer, title, on)) { is Reply.Ok -> titlesSettings(); is Reply.Failed -> r }

    // KyberNow Share, côté hôte (compte de l'appareil en session). Refus : le texte d'Admin ou du cœur
    // (409 sans session de cet appareil ou partage coupé, 404 Station antérieure à la 0.8.0).

    /** « Partager » : ouvre le partage de l'écran principal de la session ; le code, le lien. */
    suspend fun shareOpen(): Reply<ShareState?> = withContext(Dispatchers.IO) {
        parse(Native.consoleShareOpen(handle)) { ShareState.parse(it as? JSONObject) }
    }

    /** Le partage en cours, ses invités ; `null` sans partage. */
    suspend fun shareState(): Reply<ShareState?> = withContext(Dispatchers.IO) {
        parse(Native.consoleShareState(handle)) { ShareState.parse(it as? JSONObject) }
    }

    /** « Nouveau code » : les invités déjà là restent. */
    suspend fun shareCode(): Reply<ShareState?> = withContext(Dispatchers.IO) {
        parse(Native.consoleShareCode(handle)) { ShareState.parse(it as? JSONObject) }
    }

    /** « Laisser les invités parler » (docs/micro.md) : tout de suite pour les invités déjà là ; le partage à jour. */
    suspend fun shareSpeak(on: Boolean): Reply<ShareState?> = withContext(Dispatchers.IO) {
        parse(Native.consoleShareSpeak(handle, on)) { ShareState.parse(it as? JSONObject) }
    }

    /** Le rôle d'un invité, ses deux droits (manettes, clavier et souris) : donner ou reprendre l'un, l'autre, ou les deux. */
    suspend fun shareGuest(guest: String, role: ShareRole): Reply<Unit> = withContext(Dispatchers.IO) {
        parse(Native.consoleShareGuest(handle, guest, role.code)) { }
    }

    /**
     * « Accepter » la demande d'un invité venu par le relais (`pending`) : il entre dans le partage ; le partage à jour.
     * Admin refuse (409) quand les quatre places sont prises.
     */
    suspend fun shareAccept(guest: String): Reply<ShareState?> = withContext(Dispatchers.IO) {
        parse(Native.consoleShareAccept(handle, guest)) { ShareState.parse(it as? JSONObject) }
    }

    /** « Refuser » la demande d'un invité venu par le relais ; le partage à jour. */
    suspend fun shareRefuse(guest: String): Reply<ShareState?> = withContext(Dispatchers.IO) {
        parse(Native.consoleShareRefuse(handle, guest)) { ShareState.parse(it as? JSONObject) }
    }

    /** « Retirer » un invité. */
    suspend fun shareKick(guest: String): Reply<Unit> = withContext(Dispatchers.IO) {
        parse(Native.consoleShareKick(handle, guest)) { }
    }

    /** « Arrêter le partage » : tout le monde sort. */
    suspend fun shareClose(): Reply<Unit> = withContext(Dispatchers.IO) {
        parse(Native.consoleShareClose(handle)) { }
    }

    // Prêt de l'ordinateur, côté hôte (docs/pret.md) : chaque appel rend la vue du prêt. Refus : le texte d'Admin ou du
    // cœur (404 : Station antérieure à la 0.9.0).

    /** La vue du prêt : activé dans Admin, l'ami qui a l'ordinateur, le préavis, les demandes, le code de séance. */
    suspend fun lendState(): Reply<LendView?> = withContext(Dispatchers.IO) {
        parse(Native.consoleLendState(handle)) { LendView.parse(it as? JSONObject) }
    }

    /** « Créer un code » pour une séance : [duration] (« Jusqu'à ce que je reprenne » : sans fin) et le compte Steam. */
    suspend fun lendCode(duration: LendDuration, steam: LendSteam): Reply<LendView?> = withContext(Dispatchers.IO) {
        parse(Native.consoleLendCode(handle, duration.seconds, steam.code)) { LendView.parse(it as? JSONObject) }
    }

    /** « Annuler le code ». */
    suspend fun lendCancelCode(): Reply<LendView?> = withContext(Dispatchers.IO) {
        parse(Native.consoleLendCancelCode(handle)) { LendView.parse(it as? JSONObject) }
    }

    /** « Accepter » (avec le compte Steam) ou « Refuser » une demande d'emprunt. */
    suspend fun lendAnswer(request: String, accept: Boolean, steam: LendSteam): Reply<LendView?> = withContext(Dispatchers.IO) {
        parse(Native.consoleLendAnswer(handle, request, accept, steam.code)) { LendView.parse(it as? JSONObject) }
    }

    /** « Reprendre l'ordinateur » (préavis de 2 min) ou, [now], « Reprendre tout de suite ». */
    suspend fun lendTakeBack(now: Boolean): Reply<LendView?> = withContext(Dispatchers.IO) {
        parse(Native.consoleLendTakeBack(handle, now)) { LendView.parse(it as? JSONObject) }
    }

    /**
     * Lance ([record]) ou arrête l'enregistrement de la session de cet appareil ([deviceId], docs/enregistrement.md) ;
     * rend l'état, ou le refus avec son avis bref (`message`).
     */
    suspend fun recording(deviceId: String, record: Boolean): Reply<RecordingState?> = withContext(Dispatchers.IO) {
        parse(Native.consoleRecording(handle, deviceId, record)) { RecordingState.of(it as? JSONObject, android.os.SystemClock.elapsedRealtime()) }
    }

    /** Rend la poignée du cœur à qui la prend ([Native.autotestStart]) : ce client ne la libère plus. */
    fun detach(): Long = handle.also { handle = 0L }

    override fun close() {
        if (handle != 0L) {
            Native.consoleFree(handle)
            handle = 0L
        }
    }
}
