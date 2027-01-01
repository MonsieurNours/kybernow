package fr.leslignesclaires.kybernow.model

import android.graphics.BitmapFactory
import android.util.Base64
import android.util.LruCache
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import fr.leslignesclaires.kybernow.core.ConsoleClient
import fr.leslignesclaires.kybernow.core.HomeTitles
import fr.leslignesclaires.kybernow.core.Reply
import fr.leslignesclaires.kybernow.core.Titles
import fr.leslignesclaires.kybernow.core.setFavourite
import fr.leslignesclaires.kybernow.core.syncTitles
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Les jeux et les apps de chaque ordinateur, à l'accueil (docs/titres.md). Le cœur garde les listes et les images sur
 * l'appareil ([Titles]) ; ici, ce que l'accueil en montre, quand les relire, et le titre qui attend son ordinateur.
 */
class TitleStore(private val scope: CoroutineScope, private val core: Core = Core.Real) {
    /** Les appels du cœur, remplacés dans les essais. */
    interface Core {
        fun open(directory: File, computers: List<String>)
        fun view(computer: String): HomeTitles
        fun forget(computer: String)

        object Real : Core {
            override fun open(directory: File, computers: List<String>) { Titles.open(directory); Titles.keepOnly(computers) }
            override fun view(computer: String) = Titles.view(computer)
            override fun forget(computer: String) = Titles.forget(computer)
        }
    }

    /** Un titre choisi pendant que son ordinateur dormait. */
    data class Planned(val computer: String, val id: String, val name: String, val since: Long)

    /** Le cœur lit et écrit ses fichiers ici, un appel à la fois et dans l'ordre, jamais sur le fil de l'interface. */
    @OptIn(ExperimentalCoroutinesApi::class) private val files = Dispatchers.IO.limitedParallelism(1)
    private val _shelves = MutableStateFlow<Map<String, HomeTitles>>(emptyMap())
    /** Une rangée par ordinateur ; absente : rien à montrer. */
    val shelves: StateFlow<Map<String, HomeTitles>> = _shelves.asStateFlow()
    private val _planned = MutableStateFlow<Planned?>(null)
    val planned: StateFlow<Planned?> = _planned.asStateFlow()
    private val syncing = mutableSetOf<String>()
    private var known = emptySet<String>()

    /** Au lancement : la copie de l'appareil, à l'écran avant toute réponse. */
    fun open(directory: File, computers: List<String>) {
        known = computers.toSet()
        scope.launch {
            withContext(files) { core.open(directory, computers) }
            computers.forEach { show(it) }
        }
    }

    /** Les ordinateurs de l'app ont changé : ceux qui sont partis emportent leurs titres et leurs images. */
    fun keep(computers: List<String>) {
        val gone = known - computers.toSet()
        known = computers.toSet()
        for (id in gone) {
            _shelves.value = _shelves.value - id
            if (_planned.value?.computer == id) _planned.value = null
            scope.launch(files) { core.forget(id) }
        }
    }

    /** L'ordinateur vient de répondre : sa liste si elle a changé, puis les images qui manquent. */
    suspend fun answered(id: String, console: ConsoleClient) {
        if (id !in known || !syncing.add(id)) return
        try { console.syncTitles(id) } finally { syncing.remove(id) }
        show(id)
    }

    /** Relit la copie de l'appareil : « Hier » devient « Avant-hier » sans que la liste change. */
    suspend fun show(id: String) = put(id, withContext(files) { core.view(id) })

    private fun put(id: String, v: HomeTitles) {
        if (id !in known) return
        _shelves.value = if (v.shelf == HomeTitles.Shelf.Hidden) _shelves.value - id else _shelves.value + (id to v)
    }

    /** Les apps qu'un ami prête : jamais gardées sur l'appareil. Nul : plus rien à montrer. */
    fun showLent(id: String, v: HomeTitles?) {
        _shelves.value = if (v == null || v.shelf != HomeTitles.Shelf.Ready) _shelves.value - id else _shelves.value + (id to v)
    }

    /** Se voit tout de suite ; la réponse remet la liste dans son ordre. Rend la raison d'un refus. */
    suspend fun favourite(id: String, title: String, console: ConsoleClient?): String? {
        val before = _shelves.value[id]?.takeIf { it.canLaunch } ?: return null
        val on = before.titles.firstOrNull { it.id == title }?.favourite?.not() ?: return null
        put(id, before.copy(titles = before.titles.map { if (it.id == title) it.copy(favourite = on) else it }))
        return when (val r = console?.setFavourite(id, title, on)) {
            is Reply.Ok -> { put(id, r.value); null }
            is Reply.Failed -> { show(id); r.message.ifBlank { null } }
            null -> { show(id); null }
        }
    }

    fun plan(computer: String, id: String, name: String, now: Long = System.currentTimeMillis()) { _planned.value = Planned(computer, id, name, now) }
    fun dropPlan(computer: String? = null) { if (computer == null || _planned.value?.computer == computer) _planned.value = null }

    /**
     * Le titre qui attendait [computer], une fois. Nul après deux minutes, ou si l'ordinateur a été prêté entre-temps :
     * l'ouvrir le reprendrait à la personne.
     */
    fun takePlan(computer: String, lent: Boolean, now: Long = System.currentTimeMillis()): Planned? {
        val p = _planned.value?.takeIf { it.computer == computer } ?: return null
        _planned.value = null
        return p.takeIf { !lent && now - it.since < PATIENCE }
    }

    companion object {
        /** Combien de temps un titre attend son ordinateur : celui d'un réveil. */
        const val PATIENCE = 120_000L
    }
}

/** Les jaquettes lues, gardées en mémoire dans une limite : une bibliothèque de mille titres n'y reste pas entière. */
object TitlePictures {
    private val cache = object : LruCache<String, ImageBitmap>((Runtime.getRuntime().maxMemory() / 1024 / 8).toInt().coerceAtMost(64 * 1024)) {
        override fun sizeOf(key: String, value: ImageBitmap) = value.width * value.height * 4 / 1024
    }

    fun key(file: File?, data: String?): String? = file?.path ?: data?.let { "prêt ${it.length} ${it.hashCode()}" }
    fun kept(key: String): ImageBitmap? = cache.get(key)

    /** Lue et décodée hors du fil de l'interface ; nulle : illisible. La Station n'en envoie pas de plus grande que 400 × 600. */
    suspend fun read(file: File?, data: String?): ImageBitmap? = withContext(Dispatchers.IO) {
        val key = key(file, data) ?: return@withContext null
        val bitmap = runCatching {
            if (file != null) BitmapFactory.decodeFile(file.path) else Base64.decode(data, Base64.DEFAULT).let { BitmapFactory.decodeByteArray(it, 0, it.size) }
        }.getOrNull() ?: return@withContext null
        bitmap.asImageBitmap().also { cache.put(key, it) }
    }
}
