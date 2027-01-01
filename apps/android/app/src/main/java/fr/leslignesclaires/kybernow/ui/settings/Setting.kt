package fr.leslignesclaires.kybernow.ui.settings

import androidx.compose.runtime.Composable
import fr.leslignesclaires.kybernow.ui.cristal.Texts
import java.text.Normalizer

/*
 * Les réglages, décrits une fois (docs/refonte-0.90/REGLAGES.md). Le téléphone et la tablette ([SettingsView]), la télé
 * ([TvSettings]) et la recherche ([find]) lisent la même liste : un réglage ajouté ici est partout.
 */

/** Une valeur possible. [off] : visible, mais impossible, et pourquoi. */
class Option(val name: String, val help: String = "", val off: String? = null)

/** Ce qui se change dans une ligne. */
sealed interface Control {
    /** Une valeur parmi [options] ; [at] négatif : des actions, aucune n'est prise. [list] : une ligne par valeur, avec son explication. */
    class Choice(val options: List<Option>, val at: Int, val list: Boolean = false, val go: (Int) -> Unit) : Control
    class Switch(val on: Boolean, val go: (Boolean) -> Unit) : Control
    /** Une valeur qui se glisse, de [from] à [to]. [log] : la course suit le logarithme. [back] : revenir à celle du profil. */
    class Level(
        val value: Int, val from: Int, val to: Int, val step: Int, val unit: String, val log: Boolean = false, val who: String = "", val back: Pair<String, () -> Unit>? = null,
        val limit: Int? = null,
        /** Comment la valeur s'écrit ; « 1,0 » pour dix dixièmes. */
        val say: (Int) -> String = { "$it" }, val go: (Int) -> Unit,
    ) : Control
    class Button(val title: String, val state: String = "", val primary: Boolean = false, val more: Pair<String, () -> Unit>? = null, val go: () -> Unit) : Control
    /** À lire seulement. */
    class Fact(val value: String, val mono: Boolean = false) : Control
    /** Dessiné à part ; [value] : ce que la télé écrit à droite de la ligne. */
    class Own(val value: String = "", val view: @Composable () -> Unit) : Control
}

/**
 * Un réglage. [later] : vaut à partir de la prochaine connexion. [said] : ce que la valeur prise veut dire, sous la
 * commande ; [warn] : en ambre. [id] : celui des maquettes, qui donne aussi ses mots de recherche.
 */
class Setting(
    val id: String, val label: String, val help: String = "", val control: Control, val later: Boolean = false, val said: String = "", val warn: Boolean = false, val enabled: Boolean = true,
    /** À la télé, ce que cette ligne montre à droite plutôt que la carte de sa rubrique. */
    val card: (@Composable () -> Unit)? = null,
)

class SettingGroup(val title: String?, val settings: List<Setting>)

/** Où le changement a lieu : sur cet appareil, sur l'ordinateur, ou dans l'app. */
enum class Side { DEVICE, COMPUTER, APP, CARD }

/** Des réglages verrouillés, et pourquoi. [act] : ce qui peut les ouvrir. */
class Lock(val title: String, val text: String, val act: Pair<String, () -> Unit>? = null)

/** Une rubrique. [lead] : ce qui se tient en tête de sa page (les profils, la vitre) ; [lock] : lisible, mais verrouillée. */
class Section(
    val id: String, val icon: String, val title: String, val help: String, val side: Side, val groups: List<SettingGroup>, val lock: Lock? = null, val lead: (@Composable () -> Unit)? = null,
    /** À la télé, ce que la rubrique montre à droite ; nul : l'aperçu de l'ordinateur et de la télé. */
    val card: (@Composable () -> Unit)? = null,
    /** Lisible, mais figée (ordinateur prêté) : pourquoi. */
    val frozen: String = "",
    /** Elle a sa propre page, hors des réglages : la choisir l'ouvre. */
    val open: (() -> Unit)? = null,
) {
    val settings get() = groups.flatMap { it.settings }
}

private fun plain(s: String) = Normalizer.normalize(s.lowercase(), Normalizer.Form.NFD).replace(Regex("\\p{Mn}+"), "").replace('’', '\'')

/** Les réglages qui répondent à [query] : d'abord par leur nom, puis par les mots des habitués, puis par leur aide. */
fun find(query: String, sections: List<Section>, t: Texts, most: Int = 9): List<Pair<Section, Setting>> {
    val q = plain(query.trim())
    if (q.isEmpty()) return emptyList()
    return sections.filter { it.lock == null }.flatMap { s ->
        s.settings.mapNotNull { x ->
            val name = plain(x.label)
            val words = " " + plain((t.maybe("settings", "searchWords.${x.id.substringBefore(':')}") ?: "") + " " + ((x.control as? Control.Choice)?.options?.joinToString(" ") { it.name } ?: ""))
            val rank = when { name.startsWith(q) -> 0; q in name -> 1; " " + q.replace('+', ' ') in words -> 2; q in plain(x.help) -> 3; else -> return@mapNotNull null }
            Triple(rank, s, x)
        }
    }.sortedBy { it.first }.take(most).map { it.second to it.third }
}

/** Une phrase sans ce qui n'existe qu'au clavier d'un ordinateur (« ⌃⌥⌘M pour changer en session. »). */
internal fun String.noKeys() = if ('⌃' !in this) this else split(Regex("(?<=[.;]) ")).filter { '⌃' !in it }.joinToString(" ").removeSuffix(";").trim().replaceFirstChar { it.uppercase() }

/** Ce que l'image donne, en rangs de 1 à 5 : des repères, pas des mesures (docs/refonte-0.90/REGLAGES.md, « La vitre »). */
class Effects(val sharp: Int, val delay: Int, val delayText: Int, val rateText: Int, val tooMuch: Boolean) {
    companion object {
        fun of(codec: String, mbps: Int, width: Int, height: Int, hz: Int, fullColour: Boolean, reliable: Boolean, cable: Boolean, limit: Int?, smaller: Boolean): Effects {
            val weight = when (codec) { "h264" -> 0.65; "av1" -> 1.25; "pyrowave" -> 0.45; else -> 1.0 }
            val bpp = mbps * 1e6 / (width.toDouble() * height * hz.coerceAtLeast(1)).coerceAtLeast(1.0) * weight
            var n = if (bpp < 0.018) 1 else if (bpp < 0.06) 2 else if (bpp < 0.3) 4 else 5
            if (!fullColour) { if (n == 5) n = 4; if (n == 4 && bpp < 0.17) n = 3 } else if (n == 4) n = 5
            if (smaller) n = (n - 1).coerceAtLeast(1)
            val tooMuch = if (limit != null) mbps > limit else codec == "pyrowave" && !cable
            var d = if (codec == "pyrowave") 1 else 2
            var words = d - 1
            if (reliable) { d = 4; words = 3 } else if (hz <= 60) { d = if (hz <= 30) 4 else 3; words = if (hz <= 30) 5 else 2 }
            if (tooMuch) { d = 5; words = 4 }
            return Effects(n, d, words, if (mbps <= 40) 0 else if (mbps <= 120) 1 else if (mbps <= 300) 2 else 3, tooMuch)
        }
    }
}
