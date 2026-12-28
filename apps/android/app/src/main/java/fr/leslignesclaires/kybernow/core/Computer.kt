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
        fun of(info: HostInfo): ComputerRights = parse(ComputerNative.rights(info.raw))

        fun parse(json: String?): ComputerRights {
            val o = json?.let { runCatching { JSONObject(it) }.getOrNull() } ?: return ComputerRights()
            return ComputerRights(o.optString("settings"), o.optString("text"), o.optBoolean("restart"), o.optBoolean("update"), o.optBoolean("lend"), o.optString("startup_off"))
        }
    }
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
