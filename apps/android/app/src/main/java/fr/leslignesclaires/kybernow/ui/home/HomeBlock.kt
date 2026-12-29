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
import fr.leslignesclaires.kybernow.session.Handover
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
    /** Le haut du nom, sous le bloc, en points : les étapes de la connexion y prennent sa place. */
    var nameTop = 0f
    /** À la télé, le bord gauche de sa colonne : il dépend de ce que l'accueil montre. */
    var nameStart = 0f

    /** Ce que la session reprend : le même bloc, au même endroit. */
    fun handover(): Handover? {
        val p = place ?: return null
        val i = item ?: return null
        return Handover(p.scaled(), i.tint, shownPicture, i.console, nameTop, nameStart)
    }

    /** Au retour d'une session : la dernière image est là, le trait s'éteint. */
    fun back(picture: Bitmap?) {
        if (picture != null) { shownPicture = picture; view.setPicture(picture) }
        view.pose(1.0, 0.0)
        view.close()
    }

    private fun BlockPlace.scaled() = BlockPlace(x * scale, y * scale, side * scale)

    /** Combien d'images le bloc a dessinées, tant que le démarrage les compte ; et la première est dans la fenêtre. */
    @Volatile private var frames = 0
    @Volatile private var first = false
    /** Le bloc bouge vraiment : un appareil lent met un moment entre sa première image et les suivantes. */
    val moving get() = first && frames > 2
    val shown get() = first
    init { view.onShown = { first = true }; view.onFrame = { frames++ } }

    private var startup: Startup? = null
    /** Pendant le démarrage, le bloc s'allume à son rythme ; ensuite il dit si l'ordinateur répond. */
    private var starting = false

    internal fun start(s: Startup) { startup = s; starting = true; if (moody) { view.split(0.0, 0.0); view.pose(0.0, 0.0) }; place?.let { place = null; lay(it) } }
    internal fun started() { starting = false; view.onFrame = null; if (moody) light?.invoke() else item?.let { view.setAlive(it.alive) } }

    /** Où la mise en page met le bloc. */
    fun lay(p: BlockPlace) {
        if (p == place) return
        val s = startup
        if (s != null) {
            // Du milieu de l'écran, où le système l'a montré, jusqu'à sa place.
            startup = null
            place = p
            val m = view.resources.displayMetrics
            val w = (if (view.width > 0) view.width else m.widthPixels) / m.density.toDouble()
            val h = (if (view.height > 0) view.height else m.heightPixels) / m.density.toDouble()
            val from = BlockPlace(w / 2, h / 2, Startup.SIDE)
            view.startup(s.kind, from, p.scaled())
            if (s.kind == CrystalBlockView.Startup.Title) view.setPlace(p.scaled(), 360.0)
            return
        }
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
        if (was?.alive != i.alive && !starting) view.setAlive(i.alive)
    }

    private var moody = false
    /** Ce que la page des premiers pas demande au bloc. */
    private var light: (() -> Unit)? = null

    /** Une page des premiers pas : le bloc y dit où l'on en est ([life], [beam]), jusqu'à [settled]. [away] : la page n'en a pas. */
    fun mood(life: Double, beam: Double, picture: Bitmap?, away: Boolean, reduced: Boolean, open: Double = 0.0) {
        if (!moody) { moody = true; view.setLook(CrystalBlockView.Shape.Block, CrystalBlockView.Tint.Spectre) }
        if (picture !== shownPicture) { shownPicture = picture; view.setPicture(picture) }
        val light = {
            view.setLife(life)
            // Entrouvert ([open]) : la coupe s'écarte et y reste.
            if (open > 0) { view.pose(1.0, 0.0); view.split(open, if (reduced) 0.0 else 620.0) } else { view.split(0.0, 0.0); if (reduced) view.pose(beam, 0.0) else view.beam(beam, 620.0) }
        }
        // Au démarrage, il arrive fermé et éteint ; il s'allume une fois à sa place.
        if (!starting) light()
        this.light = light
        this.away = away
        view.animate().cancel()
        view.alpha = if (away || typing) 0f else 1f
    }

    private var away = false
    private var typing = false

    /** On tape là où la page est sous le bloc : il s'efface, et revient avec la fin de la saisie. */
    fun typing(on: Boolean, reduced: Boolean) {
        if (on == typing) return
        typing = on
        view.animate().alpha(if (away || on) 0f else 1f).setDuration(if (reduced) 0 else 160)
    }

    /** La page est partie : le bloc redevient celui de l'ordinateur choisi. */
    fun settled() {
        if (!moody) return
        moody = false
        light = null
        away = false
        typing = false
        view.animate().cancel()
        view.alpha = 1f
        view.split(0.0, 0.0)
        view.pose(0.0, 0.0)
        val was = item
        view.setLook(if (was?.console == true) CrystalBlockView.Shape.Stele else CrystalBlockView.Shape.Block, if (was?.console == true) CrystalBlockView.Tint.Rubis else was?.tint?.block() ?: CrystalBlockView.Tint.Spectre)
        if (was?.picture !== shownPicture) { shownPicture = was?.picture; view.setPicture(was?.picture) }
        view.setAlive(was?.alive == true)
        place = null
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
        HomeBlock(liveBlock(context, BlockPlace(0.0, 0.0, 0.0), p.dark, KnTokens.Tint.Spectre), if (tv) m.widthPixels / m.density / 1920f else 1f)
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
