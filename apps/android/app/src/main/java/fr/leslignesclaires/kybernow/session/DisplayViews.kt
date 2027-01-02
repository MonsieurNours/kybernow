package fr.leslignesclaires.kybernow.session

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.Spacer
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.core.Near
import fr.leslignesclaires.kybernow.core.NearPlace
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.Dialog
import fr.leslignesclaires.kybernow.ui.cristal.Dot
import fr.leslignesclaires.kybernow.ui.cristal.Form
import fr.leslignesclaires.kybernow.ui.cristal.Held
import fr.leslignesclaires.kybernow.ui.cristal.JourneyAct
import fr.leslignesclaires.kybernow.ui.cristal.KButton
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalReduced
import fr.leslignesclaires.kybernow.ui.cristal.StateDot
import fr.leslignesclaires.kybernow.ui.cristal.TvButton
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.cristal.take
import fr.leslignesclaires.kybernow.ui.cristal.texts
import kotlinx.coroutines.delay

/**
 * Pendant que l'appareil est un écran : l'image seule. Un mot et « Arrêter » viennent au début et au moindre geste, puis
 * s'effacent, et la vue entière part avec eux ([hidden]) : rien ne reste au-dessus de l'image.
 */
@Composable
fun AsDisplay(board: DisplayBoard, name: String, place: NearPlace, tv: Boolean, hidden: () -> Unit, stop: () -> Unit) {
    val t = texts()
    val still = LocalReduced.current
    LaunchedEffect(board.stirred, board.leaving, board.lost) {
        board.shown = true
        if (board.leaving || board.lost) return@LaunchedEffect
        delay(STAYS_MS)
        board.shown = false
    }
    LaunchedEffect(board.shown) { if (!board.shown) { delay(if (still) 0L else 200L); hidden() } }
    val a by animateFloatAsState(if (board.shown) 1f else 0f, if (still) snap() else tween(180), label = "arrêter")
    BoxWithConstraints(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.displayCutout)) {
        val form = Form.of(maxWidth, maxHeight, tv)
        val stopWord = t.link("titles.useAsDisplay.stop")
        // La liaison est perdue : l'image reste, et la question au milieu.
        if (board.lost) {
            Dialog(true, t.session("state.reconnecting"), {}, form, lead = Near.word("lost_text", "computer" to name), acts = listOf(JourneyAct(stopWord, Kind.Primary, go = stop)), dismissible = false)
            return@BoxWithConstraints
        }
        val first = remember { FocusRequester() }
        // À chaque venue : caché, le bouton a rendu le focus à l'image.
        if (tv && !board.leaving) LaunchedEffect(board.came) { take(first) { false } }
        val text = if (board.leaving) Near.word("leaving") else t.link("titles.useAsDisplay.shown.${if (place == NearPlace.LEFT) 0 else 1}", "n" to name)
        val k = if (tv) 1.75f else 1f
        Row(
            Modifier.align(Alignment.TopCenter).padding(top = if (tv) 44.dp else 14.dp, start = 12.dp, end = 12.dp).graphicsLayer { alpha = a; translationY = (a - 1) * 8.dp.toPx() }
                .onGloballyPositioned { board.frame = it.boundsInWindow() }
                .ground(Color(0xFF0E141A), CutShape(14.dp), Color(0xFF2B3742)).heightIn(min = (54 * k).dp)
                .padding(start = (20 * k).dp, end = ((if (board.leaving) 20 else 7) * k).dp, top = (7 * k).dp, bottom = (7 * k).dp),
            Arrangement.Start, Alignment.CenterVertically,
        ) {
            StateDot(Dot.On, 16f * k)
            KText(text, KnStyle.body(16f * k, 550, 1.25f), Modifier.weight(1f, fill = false).padding(start = (11 * k).dp).semantics { liveRegion = LiveRegionMode.Polite }, Color(0xFFE3EDF0), maxLines = 2, shaded = false)
            if (!board.leaving) {
                Spacer(Modifier.width((20 * k).dp))
                Held(board.came) { if (tv) TvButton(stopWord, stop, Modifier.focusRequester(first)) else KButton(stopWord, stop) }
            }
        }
    }
}

private const val STAYS_MS = 4200L
