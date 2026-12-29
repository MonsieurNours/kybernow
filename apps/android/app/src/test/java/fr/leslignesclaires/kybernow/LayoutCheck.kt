package fr.leslignesclaires.kybernow

import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsNodeInteractionsProvider
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.text.TextLayoutResult

/**
 * Les défauts de mise en page d'un écran rendu (docs/link-ui.md, « Principes ») : un mot coupé en deux, un texte rogné ou
 * abrégé, le libellé d'un bouton sur plus d'une ligne, un bouton écrasé ou hors de l'écran qu'aucun défilement ne rend
 * atteignable, deux boutons l'un sur l'autre. Une phrase par défaut ; rien : l'écran est bon.
 */
internal object LayoutCheck {
    private fun SemanticsNode.rect() = Rect(positionInRoot.x, positionInRoot.y, positionInRoot.x + size.width, positionInRoot.y + size.height)

    private fun SemanticsNode.above() = generateSequence(parent) { it.parent }

    private val SemanticsNode.clickable get() = config.contains(SemanticsActions.OnClick)
    private val SemanticsNode.scrollsX get() = config.contains(SemanticsProperties.HorizontalScrollAxisRange)
    private val SemanticsNode.scrollsY get() = config.contains(SemanticsProperties.VerticalScrollAxisRange)

    private fun all(n: SemanticsNode): List<SemanticsNode> = listOf(n) + n.children.flatMap { all(it) }

    private fun SemanticsNode.name(): String =
        all(this).mapNotNull { n ->
            n.config.getOrNull(SemanticsProperties.Text)?.joinToString("") { it.text } ?: n.config.getOrNull(SemanticsProperties.ContentDescription)?.joinToString("")
        }.distinct().joinToString(" / ").ifEmpty { "?" }.take(60)

    /** [beyond] : les boutons voulus au bord de l'écran (l'ordinateur d'à côté, la rangée du bas d'une télé qui monte au focus).
     * [lines] : les boutons dont le libellé peut tenir sur plusieurs lignes (tuiles du téléviseur, cartes). */
    fun problems(rule: SemanticsNodeInteractionsProvider, lines: (String) -> Boolean = { false }, beyond: (String) -> Boolean = { false }): List<String> {
        val out = mutableListOf<String>()
        for (root in rule.onAllNodes(isRoot(), useUnmergedTree = true).fetchSemanticsNodes()) {
            val screen = root.rect()
            val nodes = all(root)
            // Les textes de la 0.90 se dessinent eux-mêmes : ils disent leurs lignes et leur largeur.
            for (n in nodes) {
                val d = n.config.getOrNull(fr.leslignesclaires.kybernow.ui.cristal.DrawnText)?.invoke() ?: continue
                val text = n.name()
                if (d.broken) out += "mot coupé : « $text » dans ${n.size.width}"
                if (d.cut) out += "texte abrégé : « $text » dans ${n.size.width} × ${n.size.height}"
                if (d.width > n.size.width + 1f) out += "texte plus large que sa place : « $text »"
                if (d.height > n.size.height + 1f) out += "texte rogné en hauteur : « $text »"
                val button = (listOf(n) + n.above()).firstOrNull { it.clickable } ?: continue
                if (d.lines > 1 && !lines(text)) out += "bouton sur ${d.lines} lignes : « $text »"
                val box = button.rect()
                val r = n.rect()
                if (n.above().takeWhile { it.id != button.id }.any { it.scrollsX || it.scrollsY }) continue
                if (r.left < box.left - 1 || r.right > box.right + 1 || r.top < box.top - 1 || r.bottom > box.bottom + 1) out += "texte hors de son bouton : « $text »"
            }
            for (n in nodes) {
                val action = n.config.getOrNull(SemanticsActions.GetTextLayoutResult)?.action ?: continue
                val layouts = mutableListOf<TextLayoutResult>()
                action(layouts)
                val l = layouts.singleOrNull() ?: continue
                val text = l.layoutInput.text.text
                if (text.isBlank()) continue
                (0 until l.lineCount - 1).map { l.getLineEnd(it) }.firstOrNull { it in 1 until text.length && text[it - 1].isLetterOrDigit() && text[it].isLetterOrDigit() }
                    ?.let { out += "mot coupé : « ${text.substring(0, it)} / ${text.substring(it)} »" }
                val last = l.lineCount - 1
                if (l.isLineEllipsized(last) || l.getLineEnd(last) < text.trimEnd().length) out += "texte abrégé : « $text » dans ${n.size.width} × ${n.size.height}"
                if (l.getLineBottom(last) > n.size.height + 1f) out += "texte rogné en hauteur : « $text »"
                val width = (0 until l.lineCount).maxOf { l.getLineRight(it) - l.getLineLeft(it) }
                if (width > n.size.width + 1f) out += "texte plus large que sa place : « $text »"
                val button = (listOf(n) + n.above()).firstOrNull { it.clickable } ?: continue
                if (l.lineCount > 1 && !lines(text)) out += "bouton sur ${l.lineCount} lignes : « $text »"
                val box = button.rect()
                val r = n.rect()
                // Dans un défilement, ce qui dépasse s'atteint.
                if (n.above().takeWhile { it.id != button.id }.any { it.scrollsX || it.scrollsY }) continue
                if (r.left < box.left - 1 || r.right > box.right + 1 || r.top < box.top - 1 || r.bottom > box.bottom + 1) out += "texte hors de son bouton : « $text »"
            }
            val buttons = nodes.filter { it.clickable && !it.config.contains(SemanticsActions.SetText) && it.config.getOrNull(SemanticsProperties.IsDialog) == null }
            for (b in buttons) {
                val r = b.rect()
                if (b.size.width < 8 || b.size.height < 8) { out += "bouton écrasé : « ${b.name()} »"; continue }
                // Hors de ce qui le contient : atteignable seulement par un défilement.
                val scrollX = b.above().any { it.scrollsX }
                val scrollY = b.above().any { it.scrollsY }
                if (beyond(b.name())) continue
                if (!scrollX && (r.left < screen.left - 1 || r.right > screen.right + 1)) out += "bouton hors de l'écran : « ${b.name()} » (${r.left.toInt()} à ${r.right.toInt()}, écran ${screen.right.toInt()})"
                if (!scrollY && (r.top < screen.top - 1 || r.bottom > screen.bottom + 1)) out += "bouton hors de l'écran en hauteur : « ${b.name()} »"
                // Un défilement écrasé ne montre rien.
                b.above().filter { it.scrollsX || it.scrollsY }.forEach {
                    if (it.size.width < 120 * root.layoutInfo.density.density && it.scrollsX && it.size.width < b.size.width) out += "« ${b.name()} » défile dans ${it.size.width} px seulement"
                }
            }
            // Chevauchements, sur ce qui se voit vraiment (bornes rognées par les défilements).
            // Le voile d'une fenêtre couvre tout l'écran, sans nom : il est dessous, pas à côté.
            val seen = buttons.filter { b -> b.boundsInRoot.width > 1 && b.boundsInRoot.height > 1 && !(b.name() == "?" && b.boundsInRoot.width >= root.size.width - 1) }
            for (i in seen.indices) for (j in i + 1 until seen.size) {
                val a = seen[i]
                val b = seen[j]
                if (a.above().any { it.id == b.id } || b.above().any { it.id == a.id }) continue
                val x = a.boundsInRoot.intersect(b.boundsInRoot)
                if (x.width > 2 && x.height > 2) out += "l'un sur l'autre : « ${a.name()} » et « ${b.name()} »"
            }
        }
        return out.distinct()
    }
}
