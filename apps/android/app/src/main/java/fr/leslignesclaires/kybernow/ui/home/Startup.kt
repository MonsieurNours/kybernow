package fr.leslignesclaires.kybernow.ui.home

import android.content.res.Configuration
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.core.content.res.ResourcesCompat
import androidx.core.graphics.drawable.toBitmap
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.block.CrystalBlockView
import fr.leslignesclaires.kybernow.ui.KnTokens
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalReduced
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withTimeoutOrNull

/**
 * Le démarrage (docs/mouvement.md, « Démarrage ») : l'app commence par l'image fixe du système, le bloc éteint au milieu ;
 * puis il s'allume et rejoint sa place, et l'accueil paraît. 640 ms en tout, 560 à la première ouverture. L'accueil répond
 * dès qu'il se voit. [Title] : lancée pour ouvrir un ordinateur, l'accueil ne se montre pas.
 */
@Stable
class Startup(val kind: CrystalBlockView.Startup) {
    /** L'image fixe est encore là : le bloc n'a pas dessiné. */
    var covered by mutableStateOf(true)
        internal set
    /** Tout est en place. */
    var over by mutableStateOf(false)
        internal set
    /** Un appui pendant l'animation du titre : elle s'arrête là. */
    var skipped by mutableStateOf(false)
        internal set
    /** L'accueil ne répond pas encore : il ne se voit pas, ou un ordinateur s'ouvre par-dessus. */
    internal val deaf get() = !over && (kind == CrystalBlockView.Startup.Title || seen.value == 0f)
    /** Ce que l'accueil montre de lui, de 0 à 1 ; lu au dessin seulement. */
    internal val seen = Animatable(0f)

    companion object {
        /** Le côté du bloc sur l'image fixe, dans le cercle que montre Android. */
        const val SIDE = 132.0
    }
}

/** Suit le démarrage une fois : dès que le bloc a dessiné, ou après une demi-seconde si l'appareil ne sait pas le dessiner. */
@Composable
fun StartupClock(s: Startup, block: HomeBlock) {
    val reduced = LocalReduced.current
    LaunchedEffect(s) {
        block.start(s)
        for (i in 0 until 60) if (block.shown) break else delay(16)
        s.covered = false
        for (i in 0 until 40) if (block.moving) break else delay(16)
        val first = s.kind == CrystalBlockView.Startup.First
        val (from, to) = if (reduced) 0 to 200 else if (first) 200 to 560 else 330 to 640
        // Un ordinateur à ouvrir : l'accueil attend, et revient s'il y a quelque chose à y lire.
        if (s.kind == CrystalBlockView.Startup.Title) withTimeoutOrNull(2500) { snapshotFlow { s.skipped }.first { it } }
        // Moins les trois images déjà attendues.
        if (!s.skipped) delay((from - 50).coerceAtLeast(0).toLong())
        if (s.skipped) s.seen.snapTo(1f) else s.seen.animateTo(1f, tween(to - from, easing = if (reduced) LinearEasing else KnTokens.Curves.out))
        s.over = true
        block.started()
    }
}

/** L'accueil paraît et monte de dix points ; fini, plus rien ne s'interpose. */
@Composable
fun Modifier.startupReveal(s: Startup?): Modifier = if (s == null || s.over) this else {
    val reduced = LocalReduced.current
    // Rien n'agit sur un accueil qu'on ne voit pas : l'appui, relâché, passe l'animation du titre.
    pointerInput(s) {
        awaitPointerEventScope {
            while (true) { val e = awaitPointerEvent(PointerEventPass.Initial); if (s.deaf) { e.changes.forEach { it.consume() }; if (e.type == PointerEventType.Release) s.skipped = true } }
        }
    }.onPreviewKeyEvent { e -> if (!s.deaf) false else { if (e.type == KeyEventType.KeyUp) s.skipped = true; true } }.graphicsLayer { alpha = s.seen.value; translationY = if (reduced) 0f else (1 - s.seen.value) * 10.dp.toPx() }
}

/** L'image fixe du système, à l'identique, jusqu'à la première image du bloc : rien ne clignote entre les deux. */
@Composable
fun StartupCover(s: Startup) {
    if (!s.covered) return
    val context = LocalContext.current
    val p = LocalCristal.current
    // Au thème de l'app, même si celui du système est l'autre.
    val image = remember(p.dark) {
        val c = Configuration(context.resources.configuration).apply { uiMode = uiMode and Configuration.UI_MODE_NIGHT_MASK.inv() or if (p.dark) Configuration.UI_MODE_NIGHT_YES else Configuration.UI_MODE_NIGHT_NO }
        ResourcesCompat.getDrawable(context.createConfigurationContext(c).resources, R.drawable.kn_splash_block, null)?.toBitmap()?.asImageBitmap()
    }
    Box(Modifier.fillMaxSize().drawBehind { drawRect(p.background) }, Alignment.Center) {
        // En points d'Android, même à la télé, où l'app compte en 1 920es.
        val u = context.resources.displayMetrics.density
        if (image != null) androidx.compose.runtime.CompositionLocalProvider(LocalDensity provides Density(u)) { Image(image, null, Modifier.requiredSize(288.dp)) }
    }
}
