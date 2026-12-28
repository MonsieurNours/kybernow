package fr.leslignesclaires.kybernow.ui.home

import android.graphics.Bitmap
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.viewinterop.AndroidView
import fr.leslignesclaires.kybernow.block.BlockPlace
import fr.leslignesclaires.kybernow.block.CrystalBlockView
import fr.leslignesclaires.kybernow.ui.KnTokens
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalReduced
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.block
import fr.leslignesclaires.kybernow.ui.cristal.liveBlock

/**
 * Le bloc de l'accueil : un seul pour toute la vie de l'écran, créé avec l'app et jamais près d'une session
 * (docs/plongee.md). Il suit l'ordinateur choisi, sa place dans la mise en page et le doigt. Ses cotes sont en points
 * de l'écran ; à la télé, la maquette compte en 1920e de largeur.
 */
@Stable
class HomeBlock internal constructor(val view: CrystalBlockView, private val scale: Float) {
    private var place: BlockPlace? = null
    private var item: StageItem? = null
    private var shownPicture: Bitmap? = null
    private fun BlockPlace.scaled() = BlockPlace(x * scale, y * scale, side * scale)

    /** Où la mise en page met le bloc. */
    fun lay(p: BlockPlace) {
        if (p == place) return
        val first = place == null
        place = p
        view.setPlace(p.scaled(), if (first) 0.0 else 320.0)
    }

    fun show(i: StageItem?) {
        val was = item
        item = i
        if (i == null) { view.setAlive(false); if (shownPicture != null) { shownPicture = null; view.setPicture(null) }; return }
        if (was?.tint != i.tint || was.console != i.console) view.setLook(if (i.console) CrystalBlockView.Shape.Stele else CrystalBlockView.Shape.Block, if (i.console) CrystalBlockView.Tint.Rubis else i.tint.block())
        if (i.picture !== shownPicture) { shownPicture = i.picture; view.setPicture(i.picture) }
        if (was?.alive != i.alive) view.setAlive(i.alive)
    }

    /** Le doigt déplace le bloc de [dx] points. */
    fun drag(dx: Float) {
        val p = place ?: return
        view.setPlace(p.copy(x = p.x + dx).scaled())
        view.lean((-dx / 14.0 / 9.0).coerceIn(-1.3, 1.3), 0.0, now = true)
    }

    /** Le doigt est parti : le bloc revient, ou le suivant arrive du côté [from] (−1, 1). */
    fun settle(from: Int = 0, reduced: Boolean = false) {
        val p = place ?: return
        view.lean(0.0, 0.0)
        if (from != 0 && !reduced) view.setPlace(BlockPlace(p.x + from * 230, p.y + 30, p.side * 0.62).scaled())
        view.setPlace(p.scaled(), if (from != 0) 360.0 else 300.0)
    }
}

@Composable
fun rememberHomeBlock(): HomeBlock {
    val context = LocalContext.current
    val p = LocalCristal.current
    val tv = LocalTv.current
    val block = remember {
        val m = context.resources.displayMetrics
        HomeBlock(liveBlock(context, BlockPlace(0.0, 0.0, 0.0), p.dark, KnTokens.Tint.Spectre, tv), if (tv) m.widthPixels / m.density / 1920f else 1f)
    }
    val reduced = LocalReduced.current
    LaunchedEffect(p.dark) { block.view.setDark(p.dark) }
    LaunchedEffect(reduced) { block.view.setReduced(reduced) }
    DisposableEffect(block) { onDispose { block.view.release() } }
    return block
}

/** La surface du bloc, plein cadre, derrière l'accueil. */
@Composable
fun HomeBlockSurface(block: HomeBlock, modifier: Modifier = Modifier) = AndroidView({ block.view }, modifier.fillMaxSize())
