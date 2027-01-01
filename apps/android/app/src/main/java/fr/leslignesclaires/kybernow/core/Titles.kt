package fr.leslignesclaires.kybernow.core

import java.io.File
import java.util.TimeZone
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

/**
 * Jeux et apps à l'accueil (docs/titres.md) : la liste de chaque ordinateur, gardée sur l'appareil, et ce que devient le
 * titre choisi. Tout vient du cœur ([Native.titles], `kybernow_core::titles::call_json`) ; ici, sa forme en Kotlin.
 *
 * [Titles.open] une fois au lancement ; [ConsoleClient.syncTitles] après chaque réponse de l'ordinateur ; [Titles.view]
 * pour l'accueil ; `title` dans les paramètres de la session pour ouvrir un titre, [Native.sessionOpenTitle] si elle est déjà ouverte ; [SessionListener.onTitle] ensuite.
 */
data class HomeTitle(
    val id: String,
    val name: String,
    /** Un jeu : une jaquette en portrait. Sinon une app : une icône au centre. */
    val game: Boolean,
    /** `steam`, `epic`, `gog`, `ubisoft`, `app` ; et son nom à l'écran. */
    val source: String,
    val sourceText: String,
    /** Son image sur l'appareil ; nulle : la jaquette dessinée ([initials], [from], [to]). */
    val image: File?,
    /** L'image elle-même en base64 : titres d'un partage ou d'un prêt. */
    val data: String?,
    val initials: String,
    /** Son dégradé, le même dans toutes les apps : le cœur en a la liste. */
    val from: Int,
    val to: Int,
    val favourite: Boolean,
    /** Montré à l'accueil (réglages). */
    val shown: Boolean,
    /** « Hier, 1 h 20 », « Pas encore ouvert d'ici ». */
    val opened: String,
) {
    companion object {
        private fun JSONObject?.color(k: String, or: Long) = runCatching { android.graphics.Color.parseColor(this!!.getString(k)) }.getOrDefault(or.toInt())

        fun list(a: JSONArray?): List<HomeTitle> = (0 until (a?.length() ?: 0)).mapNotNull { i ->
            val o = a!!.optJSONObject(i) ?: return@mapNotNull null
            val name = o.text("name") ?: return@mapNotNull null
            val drawn = o.optJSONObject("drawn")
            HomeTitle(
                id = o.text("id") ?: return@mapNotNull null,
                name = name,
                game = o.optBoolean("game"),
                source = o.text("source") ?: "app",
                sourceText = o.text("source_text").orEmpty(),
                image = o.text("path")?.let(::File),
                data = o.text("data"),
                initials = drawn?.text("initials") ?: name.take(1),
                from = drawn.color("from", 0xFF4A3FA8), to = drawn.color("to", 0xFF231C5E),
                favourite = o.optBoolean("favourite"),
                shown = o.optBoolean("shown", true),
                opened = o.text("when").orEmpty(),
            )
        }
    }
}

/** Ce que montre l'accueil sous un ordinateur. */
data class HomeTitles(
    val shelf: Shelf,
    /** « Jeux et apps », ou « Apps ». */
    val heading: String,
    /** Choisir un titre l'ouvre ; faux pour un invité. */
    val canLaunch: Boolean,
    /** « Reprendre » : le dernier ouvert. */
    val resume: String?,
    /** Le filtre de « Tout voir » (clé, nom) ; vide : pas de filtre. */
    val sources: List<Pair<String, String>>,
    /** Dans l'ordre de l'accueil. */
    val titles: List<HomeTitle>,
    /** À dire sous « Tout voir » : des titres sont laissés de côté. */
    val note: String?,
) {
    /** La rangée : absente (le bloc prend la place), en lecture, vide, ou prête. */
    enum class Shelf { Hidden, Reading, Empty, Ready }

    companion object {
        fun of(o: JSONObject?): HomeTitles {
            val titles = HomeTitle.list(o?.optJSONArray("titles"))
            val sources = o?.optJSONArray("sources")
            return HomeTitles(
                shelf = when (o?.text("shelf")) {
                    "reading" -> Shelf.Reading
                    "empty" -> Shelf.Empty
                    "ready" -> Shelf.Ready
                    null -> if (titles.isEmpty()) Shelf.Hidden else Shelf.Ready
                    else -> Shelf.Hidden
                },
                heading = o?.text("heading").orEmpty(),
                canLaunch = o?.optBoolean("can_launch") ?: false,
                resume = o?.text("resume"),
                sources = (0 until (sources?.length() ?: 0)).mapNotNull { sources!!.optJSONObject(it) }.map { it.optString("key") to it.optString("text") },
                titles = titles,
                note = o?.text("note"),
            )
        }
    }
}

/** Ce que l'app dit du titre choisi ; [text] vide : rien. [problem] : il ne s'ouvrira pas tout seul. [waiting] : à garder jusqu'au suivant. */
data class TitleProgress(val text: String, val problem: Boolean, val waiting: Boolean)

/** Les réglages des titres, pour un appareil de confiance : tous, cachés compris. [guests] : `none`, `favourites`, `home`. */
data class TitlesSettings(
    val show: Boolean,
    val guests: String,
    val shown: Int,
    val titles: List<HomeTitle>,
    /** Ce que la liste ne montre pas, et pourquoi (trop de titres, disque externe). */
    val notes: List<String>,
)

object Titles {
    /** [directory] : un dossier privé de l'app, hors des sauvegardes (`noBackupFilesDir`). */
    fun open(directory: File) {
        directory.mkdirs()
        call(0, "open") { put("root", directory.path) }
    }

    /** Ce que montre l'accueil, d'après la copie de l'appareil : même éteint, l'ordinateur garde ses titres. */
    fun view(computer: String): HomeTitles = HomeTitles.of(value(call(0, "view") { put("computer", computer).clock() }) as? JSONObject)

    /** « Tout voir » : les identifiants trouvés. [source] nulle : toutes. */
    fun search(computer: String, query: String, source: String? = null): List<String> {
        val a = value(call(0, "search") { put("computer", computer).put("query", query).put("source", source.orEmpty()) }) as? JSONArray
        return (0 until (a?.length() ?: 0)).map { a!!.optString(it) }
    }

    /** L'ordinateur est retiré de l'app : ses titres et leurs images partent. */
    fun forget(computer: String) {
        call(0, "forget") { put("computer", computer) }
    }

    /** Au lancement : efface ce qui reste d'ordinateurs que l'app n'a plus. */
    fun keepOnly(computers: List<String>) {
        call(0, "keep_only") { put("computers", JSONArray(computers)) }
    }

    /**
     * Aucune liste ni image n'est demandée tant que [on] est vrai. Une session d'un ordinateur le fait seule ; à l'app de
     * le dire pour le reste (une partie sur une console).
     */
    fun pause(on: Boolean) {
        call(0, "pause") { put("on", on) }
    }

    /** [json] : celui de [SessionListener.onTitle]. */
    fun progress(json: String, title: String, computer: String): TitleProgress {
        val o = value(call(0, "text") { put("progress", JSONObject(json)).put("title", title).put("computer", computer) }) as? JSONObject
        return TitleProgress(o?.optString("text").orEmpty(), o?.optBoolean("problem") ?: false, o?.optBoolean("waiting") ?: false)
    }

    internal fun call(console: Long, name: String, fields: JSONObject.() -> Unit = {}): String? =
        Native.titles(console, JSONObject().put("call", name).apply(fields).toString())

    internal fun JSONObject.clock(): JSONObject =
        put("now", System.currentTimeMillis() / 1000).put("utc_offset", TimeZone.getDefault().getOffset(System.currentTimeMillis()) / 1000)

    private fun value(json: String?): Any? = runCatching { JSONObject(json ?: "{}").opt("value") }.getOrNull()
}

private fun JSONObject.text(key: String): String? = if (isNull(key)) null else optString(key).takeIf { it.isNotEmpty() }

/** Relit la liste si elle a changé, puis les images qui manquent. Vrai : à redessiner ([Titles.view]). */
suspend fun ConsoleClient.syncTitles(computer: String): Reply<Boolean> = titles("sync", { put("computer", computer) }) { it != "same" }

/** Met un titre dans les favoris, ou l'en retire. */
suspend fun ConsoleClient.setFavourite(computer: String, title: String, on: Boolean): Reply<HomeTitles> =
    titles("favourite", { with(Titles) { put("computer", computer).put("id", title).put("on", on).clock() } }) { HomeTitles.of(it as? JSONObject) }

/** Les réglages ; [show], [guests] ou [title] (avec [shown]) : un seul changement à la fois. */
suspend fun ConsoleClient.titlesSettings(show: Boolean? = null, guests: String? = null, title: String? = null, shown: Boolean? = null): Reply<TitlesSettings> =
    titles("settings", { putOpt("show", show).putOpt("guests", guests).putOpt("id", title).putOpt("shown", shown) }) {
        val o = it as? JSONObject
        val list = o?.optJSONObject("list")
        TitlesSettings(list?.optBoolean("show") ?: true, o?.optString("guests") ?: "none", o?.optInt("shown") ?: 0, HomeTitle.list(list?.optJSONArray("titles")), (0 until (o?.optJSONArray("notes")?.length() ?: 0)).map { o!!.getJSONArray("notes").optString(it) })
    }

/** Les titres que l'hôte d'un partage laisse voir ([HomeTitles.canLaunch] faux). */
suspend fun ConsoleClient.guestTitles(guest: String, secret: String): Reply<HomeTitles> =
    titles("guest", { put("guest", guest).put("secret", secret) }) { HomeTitles.of(it as? JSONObject) }

/** Les apps que l'hôte prête à cet ami ; l'une d'elles peut accompagner la demande (`title` de l'emprunt). */
suspend fun ConsoleClient.lentTitles(login: String, password: String): Reply<HomeTitles> =
    titles("lend", { put("login", login).put("password", password) }) { HomeTitles.of(it as? JSONObject) }

private suspend fun <T> ConsoleClient.titles(name: String, fields: JSONObject.() -> Unit, value: (Any?) -> T): Reply<T> =
    withContext(Dispatchers.IO) { read({ Titles.call(it, name, fields) }, value) }
