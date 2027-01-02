package fr.leslignesclaires.kybernow.core

import org.json.JSONArray
import org.json.JSONObject

/** Le pont des appareils proches (jni/src/near.rs) : un seul appel en JSON, et l'attente des demandes. */
object NearNative {
    // La bibliothèque est chargée par `Native`.
    init { Native.hashCode() }

    /** `kybernow_core::near::call_json` ; [console] 0 s'il ne joint pas l'ordinateur. */
    @JvmStatic external fun call(console: Long, callJson: String): String?
    /** Se présente à ces ordinateurs ([ids], tableau JSON, dans l'ordre de [consoles]) et attend, jusqu'à [free]. */
    @JvmStatic external fun watch(ids: String, consoles: LongArray, hello: String, listener: NearListener): Long
    @JvmStatic external fun present(watch: Long, hello: String)
    @JvmStatic external fun look(watch: Long, on: Boolean)
    @JvmStatic external fun computers(watch: Long, ids: String, consoles: LongArray)
    @JvmStatic external fun free(watch: Long)
    /** L'écran en plus de l'ordinateur de cette session, ou 0 : le pointeur qui y passe est caché ici, puis revient. */
    @JvmStatic external fun sessionExtra(session: Long, display: Int)
}

/** Du nouveau d'un ordinateur, sur un fil du cœur ; [news] nul : il ne répond plus. */
fun interface NearListener {
    fun onNear(computer: String, news: String?)
}

private fun JSONObject.word(k: String) = if (isNull(k)) null else optString(k).ifEmpty { null }
private fun <T> JSONArray?.each(f: (JSONObject) -> T?): List<T> = (0 until (this?.length() ?: 0)).mapNotNull { this!!.optJSONObject(it)?.let(f) }
private fun JSONArray?.words(): List<String> = (0 until (this?.length() ?: 0)).map { this!!.optString(it) }

/** Ce qu'un appareil sait recevoir (docs/ecran-en-plus.md) ; un mot inconnu est laissé de côté. */
enum class NearWhat(val id: String) {
    SCREEN("screen"), SESSION("session"), BRING("bring"), LIVE("live"), WINDOW("window");

    companion object {
        fun of(id: String?) = entries.firstOrNull { it.id == id }
        fun list(a: JSONArray?) = a.words().mapNotNull(::of)
        /** Ce que l'app sait vraiment recevoir aujourd'hui : rien de plus ne s'annonce, d'autres appareils l'enverraient. */
        val offered = listOf(SCREEN, SESSION)
    }

    /** La session passe d'un appareil à l'autre, dans un sens ou dans l'autre. */
    val moves get() = this == SESSION || this == BRING
}

enum class NearPlace(val id: String) {
    LEFT("left"), RIGHT("right");

    companion object { fun of(id: String?) = if (id == "left") LEFT else RIGHT }
}

/** Celui qui demande ; son code et la personne quand son nom ne suffit pas à le reconnaître. */
data class NearWho(val id: String, val name: String, val code: String?, val person: String?) {
    /** « iPad », « iPad (Max, KQ7M-4XPA) ». */
    val label get() = listOfNotNull(person, code).joinToString(", ").let { if (it.isEmpty()) name else "$name ($it)" }

    fun json(): JSONObject = JSONObject().put("id", id).put("name", name).putOpt("code", code).putOpt("person", person)

    companion object { fun of(o: JSONObject?) = o?.word("id")?.let { NearWho(it, o.optString("name"), o.word("code"), o.word("person")) } }
}

/** Une demande reçue, à montrer. [from] nul : la personne devant l'ordinateur ; [adds] : un autre appareil veut devenir un écran pendant la session de celui-ci. */
data class NearRequest(
    val id: String, val what: NearWhat, val place: NearPlace, val from: NearWho?, val adds: Boolean, val computerId: String, val computer: String,
    /** Sans réponse à cette heure (`elapsedRealtime`), elle expire. */
    val until: Long,
    /** La question, ce qui va se passer, qui demande : les mots du cœur. */
    val title: String, val text: String, val origin: String,
    /** La Station garde déjà cet accord : avec celui de l'app, la demande s'accepte sans se montrer. */
    val known: Boolean = false,
    /** Ce qui s'arrêtera si la session passe ; une phrase par chose. */
    val stops: List<String> = emptyList(),
    /** Une session qui arrive en données mobiles, que la personne n'a pas autorisées : la question le dit, et se pose toujours. */
    val costs: Boolean = false,
) {
    fun json(): JSONObject = json(id, what, place, from, adds).put("known", known)

    /** Pour qui vaut « Toujours » : cet ordinateur, et l'appareil qui demande s'il y en a un. */
    val who get() = if (from == null) computer else "${from.label} · $computer"

    companion object {
        private fun json(id: String, what: NearWhat, place: NearPlace, from: NearWho?, adds: Boolean): JSONObject =
            JSONObject().put("id", id).put("what", what.id).put("place", place.id).put("from", from?.json() ?: JSONObject.NULL).put("adds", adds)

        fun of(o: JSONObject?, computerId: String, computer: String, now: Long, call: NearCall): NearRequest? {
            val id = o?.word("id") ?: return null
            val what = NearWhat.of(o.word("what")) ?: return null
            val place = NearPlace.of(o.word("place"))
            val from = NearWho.of(o.optJSONObject("from"))
            val adds = o.optBoolean("adds")
            val words = (call(0, "words", mapOf("ask" to json(id, what, place, from, adds), "computer" to computer)).getOrNull() as? JSONArray).words()
            return NearRequest(
                id, what, place, from, adds, computerId, computer, now + o.optLong("expires_in", 60) * 1000,
                words.getOrNull(0) ?: computer, words.getOrNull(1).orEmpty(), words.getOrNull(2).orEmpty(), o.optBoolean("known"),
                if (o.optJSONArray("stops").words().isEmpty()) emptyList() else (call(0, "stops", mapOf("ask" to json(id, what, place, from, adds).put("stops", o.optJSONArray("stops")))).getOrNull() as? JSONArray).words(),
            )
        }
    }
}

/** Une demande faite par cet appareil. [to] et [name] vides : « Reprendre ici », tant que l'autre n'a pas dit oui. */
data class NearAsk(
    val id: String, val what: NearWhat, val to: String, val name: String, val place: NearPlace, val stage: Stage, val end: String?, val ticket: String?,
    /** À côté du billet d'une session : le format de son image, en JSON. */
    val image: String? = null,
    /** Finie : la demande entière, telle que le cœur la lit pour dire pourquoi. */
    val whole: String? = null,
) {
    enum class Stage { WAITING, ACCEPTED, OPEN, PASSED, ENDED }

    /** On attend encore l'autre appareil. */
    val waits get() = stage == Stage.WAITING || stage == Stage.ACCEPTED

    // Le billet ouvre l'image : jamais dans un journal.
    override fun toString() = "NearAsk($id, $stage)"

    companion object {
        fun of(o: JSONObject?): NearAsk? {
            val stage = when (o?.word("state")) { "waiting" -> Stage.WAITING; "accepted" -> Stage.ACCEPTED; "open" -> Stage.OPEN; "passed" -> Stage.PASSED; else -> Stage.ENDED }
            return NearAsk(o?.word("id") ?: return null, NearWhat.of(o.word("what")) ?: return null, o.optString("to"), o.optString("to_name"), NearPlace.of(o.word("place")), stage, o.word("end"), o.word("ticket"), o.optJSONObject("image")?.toString(), o.takeIf { o.word("end") != null }?.toString())
        }
    }
}

/** Un appareil prêt à recevoir. */
data class NearDevice(val id: String, val name: String, val code: String?, val kind: String, val can: List<NearWhat>, val busy: Boolean) {
    /** « iPad », ou « iPad (KQ7M-4XPA) ». */
    val label get() = if (code == null) name else "$name ($code)"

    companion object { fun of(o: JSONObject) = o.word("id")?.let { NearDevice(it, o.optString("name"), o.word("code"), o.optString("kind"), NearWhat.list(o.optJSONArray("can")), o.optBoolean("busy")) } }
}

/** L'écran en plus d'un ordinateur : son numéro chez Kyber, et sa place. */
data class NearExtra(val display: Int, val place: NearPlace)

/** L'appareil en session sur un ordinateur, vu d'un autre. [device] nul : on ne peut pas savoir lequel, seulement demander. */
data class NearSession(val device: String?) {
    companion object {
        fun of(o: JSONObject?): NearSession? {
            val name = o?.word("name")?.takeIf { o.word("id") != null }
            if (name == null) return if (o?.optBoolean("can_ask") == true) NearSession(null) else null
            return NearSession(o.word("code")?.let { "$name ($it)" } ?: name)
        }
    }
}

/** L'appareil qui prend la suite de la session d'ici : sa demande [id], son nom. */
data class NearLeaving(val id: String, val name: String)

/** Ce qu'un ordinateur dit des appareils proches (`News` du cœur). */
class NearNews(o: JSONObject) {
    val ask: JSONObject? = o.optJSONObject("ask")
    val asked: List<NearAsk> = o.optJSONArray("asked").each(NearAsk::of)
    val receiving: Set<String> = o.optJSONArray("receiving").words().toSet()
    val leaving: Set<String> = o.optJSONArray("leaving").words().toSet()
    val extra: NearExtra? = o.optJSONObject("extra")?.let { NearExtra(it.optInt("display"), NearPlace.of(it.word("place"))) }
    val session: NearSession? = NearSession.of(o.optJSONObject("session"))
    val next: NearLeaving? = o.optJSONArray("watched").each { w -> if (NearWhat.of(w.word("what"))?.moves == true) w.word("id")?.let { NearLeaving(it, w.optString("name")) } else null }.firstOrNull()
    /** Nul : la liste n'était pas demandée. */
    val devices: List<NearDevice>? = o.optJSONArray("devices")?.let { a -> a.each(NearDevice::of) }
}

/** L'écran fait pour cet appareil, ou la session qui vient ici, à donner à la session (`near` de `sessionStart`). Porte un secret : jamais dans un journal. */
class NearOpened(val json: JSONObject, val computerId: String, val computer: String) {
    val id: String = json.optString("near")
    val what = NearWhat.of(json.word("what")) ?: NearWhat.SCREEN
    val place = NearPlace.of(json.word("place"))
    private val display = json.optJSONObject("display")
    val width = display?.optInt("width") ?: 0
    val height = display?.optInt("height") ?: 0
    val refresh = display?.optInt("refresh") ?: 0

    override fun toString() = "NearOpened($id, $width × $height)"
}

/** Un accord gardé, pour les réglages. [agreement] : son numéro chez la Station ; nul quand seule l'app le connaît. */
data class NearConsent(val computer: String, val computerName: String, val from: NearWho?, val use: String, val never: Boolean = false, val agreement: String? = null) {
    val id get() = "$computer|${from?.id.orEmpty()}|$use"
}

class NearFailure(message: String, val kind: String) : Exception(message)

/** Un appel du cœur : la console (0 : aucune), son nom, ses champs. */
typealias NearCall = (Long, String, Map<String, Any?>) -> Result<Any?>

object Near {
    /** Le cœur ; un essai sans sa bibliothèque en pose un autre. */
    @Volatile var call: NearCall = { console, name, fields -> read(NearNative.call(console, body(name, fields))) }
        internal set

    internal fun body(name: String, fields: Map<String, Any?>): String =
        JSONObject().put("call", name).apply { fields.forEach { (k, v) -> if (v != null) put(k, v) } }.toString()

    internal fun read(answer: String?): Result<Any?> {
        val o = runCatching { JSONObject(answer.orEmpty()) }.getOrNull() ?: return Result.failure(NearFailure("", "failed"))
        if (o.optInt("code", 1) != 0) return Result.failure(NearFailure(o.optString("error"), o.optString("kind", "failed")))
        return Result.success(o.opt("value")?.takeIf { it != JSONObject.NULL })
    }

    /** Un texte du cœur (`near.…` de ses catalogues) ; « un écran de {computer} » devient « un écran d'Atelier ». */
    fun word(key: String, vararg values: Pair<String, String>, call: NearCall = this.call): String {
        var s = call(0, "word", mapOf("key" to key)).getOrNull() as? String ?: key
        for ((k, v) in values) {
            if (s.contains("de {$k}") && fr.leslignesclaires.kybernow.ui.cristal.Texts.elides(v)) s = s.replace("de {$k}", "d’{$k}")
            s = s.replace("{$k}", v)
        }
        return s
    }

    /** Ce que dit `near` d'`info` : ce que la Station sait faire, ou ce qui marche aussi pendant une session ([during]). */
    fun can(info: HostInfo?, what: NearWhat, during: Boolean = false): Boolean =
        runCatching { JSONObject(info!!.raw).optJSONObject("near") }.getOrNull()?.let { NearWhat.list(it.optJSONArray(if (during) "during" else "can")) }?.contains(what) == true
}
