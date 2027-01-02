package fr.leslignesclaires.kybernow.core

import org.json.JSONObject

/** Le pont de « l'ordinateur » (`apps/android/jni/src/computer.rs`), par [ConsoleClient]. Bloquant, sauf [rights]. */
object ComputerNative {
    // La bibliothèque est chargée par `Native`.
    init { Native.hashCode() }

    @JvmStatic external fun rights(infoJson: String): String?
    @JvmStatic external fun call(handle: Long, method: String, path: String, body: String): String?
    @JvmStatic external fun appIcon(handle: Long, name: String): ByteArray
    @JvmStatic external fun downloadRecording(handle: Long, name: String, to: String, progress: DownloadProgress): String?
    @JvmStatic external fun stationAway(handle: Long, memoryJson: String, appVersion: String): String?
    @JvmStatic external fun wakeFrom(targetsJson: String, name: String, by: Long): String?
}

/** Avancement d'un téléchargement ; faux : arrêter, rien n'est gardé. */
fun interface DownloadProgress {
    fun onProgress(received: Long, total: Long): Boolean
}

/**
 * Ce que cet appareil peut faire sur l'ordinateur (docs/droits.md), d'après [HostInfo.raw] : montrer les rubriques
 * d'après ceci, jamais d'après le rôle. [settings] : `open`, `lent`, `not_trusted`, `invited`, `station_too_old` ; [text] :
 * pourquoi elles sont verrouillées ; [startupOff] : à lire avant de couper « Démarrer la Station avec l'ordinateur ».
 */
data class ComputerRights(
    val settings: String = "station_too_old",
    val text: String = "",
    val restart: Boolean = false,
    val update: Boolean = false,
    val lend: Boolean = false,
    val startupOff: String = "",
) {
    /** Les réglages se changent ; `lent` : à lire seulement. */
    val open: Boolean get() = settings == "open"
    val readable: Boolean get() = open || settings == "lent"

    companion object {
        fun of(info: HostInfo): ComputerRights = parse(Core.source.computerRights(info.raw))

        fun parse(json: String?): ComputerRights {
            val o = json?.let { runCatching { JSONObject(it) }.getOrNull() } ?: return ComputerRights()
            return ComputerRights(o.optString("settings"), o.optString("text"), o.optBoolean("restart"), o.optBoolean("update"), o.optBoolean("lend"), o.optString("startup_off"))
        }
    }
}

/** Les réglages d'un ordinateur, par une console ouverte ([ConsoleClient]) ; un essai en donne une autre. */
interface ComputerLink : java.io.Closeable {
    /** Un appel de `/api/computer/` : [path] vide et `GET`, tous les réglages d'un coup ; seuls les champs de [body] changent. */
    suspend fun computer(method: String = "GET", path: String = "", body: JSONObject? = null): ComputerReply

    /** Télécharge la vidéo [name] (`recordings`, `files`) vers [to], qui n'apparaît qu'entier ; `value` : `done` ou `stopped`. */
    suspend fun downloadRecording(name: String, to: java.io.File, progress: DownloadProgress): ComputerReply

    /** « Essayer le réveil » : cet ordinateur-ci, allumé, envoie la demande pour [targets] ; la réponse de [wake]. */
    suspend fun wakeFromHere(targets: List<WakeTarget>, name: String): JSONObject?

    /** Les titres trouvés, cachés compris ; [title] avec [shown] : le montrer à l'accueil, ou non. */
    suspend fun foundTitles(title: String? = null, shown: Boolean? = null): Reply<TitlesSettings>

    /** Met un titre de l'ordinateur [computer] dans les favoris, ou l'en retire ; la liste ensuite. */
    suspend fun starTitle(computer: String, title: String, on: Boolean): Reply<TitlesSettings>
}

/** La réponse d'un réglage de l'ordinateur. */
sealed interface ComputerReply {
    /** Ce que rend la route (docs/droits.md, « Routes »). */
    data class Ok(val value: Any?) : ComputerReply

    /**
     * [text], à montrer tel quel. [kind] `confirm` : refaire l'appel avec `"confirm": true` une fois l'accord donné.
     * [locked] : le droit manque, relire `info`.
     */
    data class Refused(val kind: String, val text: String, val locked: Boolean, val device: String?, val seconds: Long?) : ComputerReply

    companion object {
        fun parse(json: String?): ComputerReply {
            val o = json?.let { runCatching { JSONObject(it) }.getOrNull() } ?: return Refused("other", "", false, null, null)
            if (o.optBoolean("ok")) return Ok(o.opt("value"))
            return Refused(
                kind = o.optString("kind"),
                text = o.optString("text"),
                locked = o.optBoolean("locked"),
                device = if (o.isNull("device")) null else o.optString("device"),
                seconds = if (o.isNull("seconds")) null else o.optLong("seconds"),
            )
        }
    }
}

/**
 * Les mises à jour de la Station « Hors de chez vous » : [station], l'annonce à garder (nulle : rien de neuf, garder
 * l'ancienne) ; [canUpdate], cet appareil peut l'installer d'ici ; [memory], à garder pour cet ordinateur.
 */
data class StationAway(val station: StationInfo?, val canUpdate: Boolean, val memory: String) {
    companion object {
        fun parse(json: String?, memory: String): StationAway {
            val o = json?.let { runCatching { JSONObject(it) }.getOrNull() } ?: return StationAway(null, false, memory)
            return StationAway(o.optJSONObject("station")?.let(StationInfo::parse), o.optBoolean("can_update"), o.optJSONObject("memory")?.toString() ?: memory)
        }
    }
}

/** L'annonce d'une Station gardée pour « Hors de chez vous », où l'accueil ne demande au relais que la présence. */
data class StationKept(val station: StationInfo, val canUpdate: Boolean) {
    fun json(): JSONObject = JSONObject().put("station", station.json()).put("can_update", canUpdate)

    companion object {
        fun parse(o: JSONObject) = o.optJSONObject("station")?.let { StationKept(StationInfo.parse(it), o.optBoolean("can_update")) }
    }
}

/**
 * Ce que cet appareil peut demander à la Station par le chemin du moment ([rights], lus par ce chemin ; nuls : pas encore).
 * De loin, l'annonce gardée dit aussi si la mise à jour passe d'ici.
 */
class StationMay(val restart: Boolean, val update: Boolean) {
    companion object {
        fun of(rights: ComputerRights?, station: StationInfo?, away: Boolean, kept: StationKept?) = StationMay(
            restart = rights?.restart ?: (!away && station != null),
            update = rights?.update ?: if (away) kept?.canUpdate == true else station != null,
        )
    }
}
