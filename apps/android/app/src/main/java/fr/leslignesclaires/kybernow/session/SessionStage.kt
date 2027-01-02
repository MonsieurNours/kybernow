package fr.leslignesclaires.kybernow.session

import android.app.Activity
import android.graphics.Bitmap
import android.graphics.Color
import android.os.Build
import android.widget.FrameLayout
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.ComposeView
import androidx.compose.ui.unit.dp
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import fr.leslignesclaires.kybernow.model.UiSound
import fr.leslignesclaires.kybernow.KyberNowApp
import fr.leslignesclaires.kybernow.block.BlockPlace
import fr.leslignesclaires.kybernow.block.CrystalBlockView
import fr.leslignesclaires.kybernow.block.CrystalSteps
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.core.NearPlace
import fr.leslignesclaires.kybernow.ui.AppFrame
import fr.leslignesclaires.kybernow.ui.KnTokens
import fr.leslignesclaires.kybernow.ui.connection.Connecting
import fr.leslignesclaires.kybernow.ui.connection.ConnectionScreen
import fr.leslignesclaires.kybernow.ui.connection.Problem
import fr.leslignesclaires.kybernow.ui.connection.ProblemPage
import fr.leslignesclaires.kybernow.ui.cristal.Appearance
import fr.leslignesclaires.kybernow.ui.cristal.Cristal
import fr.leslignesclaires.kybernow.ui.cristal.Form
import fr.leslignesclaires.kybernow.ui.cristal.JourneyBlock
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.Tinted
import fr.leslignesclaires.kybernow.ui.cristal.block
import fr.leslignesclaires.kybernow.ui.cristal.blockPlace
import fr.leslignesclaires.kybernow.ui.cristal.liveBlock

/**
 * Ce que l'accueil laisse à la session, en mémoire : la place de son bloc (en dp de l'écran), sa teinte, sa dernière
 * image, et le haut du nom. La session reprend au même endroit : on ne voit pas l'une céder à l'autre.
 */
class Handover(val place: BlockPlace, val tint: KnTokens.Tint, val picture: Bitmap?, val console: Boolean, val nameTop: Float, val nameStart: Float = 0f)

/** D'une activité à l'autre sans l'animation du système : c'est le bloc qui fait le passage. */
fun Activity.noTransition() {
    if (Build.VERSION.SDK_INT >= 34) {
        overrideActivityTransition(Activity.OVERRIDE_TRANSITION_CLOSE, 0, 0)
        overrideActivityTransition(Activity.OVERRIDE_TRANSITION_OPEN, 0, 0)
    } else @Suppress("DEPRECATION") overridePendingTransition(0, 0)
}

/** Plus d'image : l'appareil peut s'endormir sur la page qui reste. */
internal fun Activity.letsSleep() = window.clearFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)

/**
 * La fin d'une session quittée d'ici : [copy] sa dernière image, puis [stop], puis [leave]. [atOnce] : elle n'est pas encore à
 * cet appareil, et le deviendrait pendant la copie ; l'arrêter alors la finirait sur l'ordinateur.
 */
internal fun endSession(atOnce: Boolean, stop: () -> Unit, copy: ((Bitmap?) -> Unit) -> Unit, leave: (Bitmap?) -> Unit) =
    if (atOnce) { stop(); leave(null) } else copy { b -> stop(); leave(b) }

object Handovers {
    var toSession: Handover? = null
        private set
    /** Au retour : l'ordinateur, sa nouvelle image, et si le trait doit encore s'éteindre. */
    var toHome: Return? = null
        private set

    /** Ce que l'accueil doit faire en plus : le mot de passe à redonner, l'empreinte à comparer, l'ordinateur à réveiller, un code à taper, recommencer, ou le journal à envoyer (à la télé, son QR code). */
    /** BRING : reprendre ici la session partie ailleurs ; NEAR : ce qu'un ordinateur vient d'ouvrir pour cet appareil (`takeDisplay`). */
    enum class Then { NOTHING, ACCOUNT, PASSWORD, REINSTALLED, WAKE, JOIN, AGAIN, JOURNAL, OPEN, BRING, NEAR }
    /** [title] : le titre choisi, quand l'image n'est jamais venue : « Réessayer » le veut encore. */
    /** [display] : l'appareil était un écran de cet ordinateur ; l'accueil dit que ses fenêtres y sont revenues. */
    class Return(val host: String, val picture: Bitmap?, val then: Then = Then.NOTHING, val title: String? = null, val display: Boolean = false, /** L'ordinateur à ouvrir ensuite ([Then.OPEN]). */ val next: String? = null)

    fun leave(h: Handover?) { toSession = h }
    fun take() = toSession.also { toSession = null }
    fun back(r: Return?) { toHome = r }
    fun takeBack() = toHome.also { toHome = null }
}

/**
 * L'avant et l'après d'une session, par-dessus la vidéo : les étapes de la connexion, l'entrée dans l'image, un échec, le
 * retour. Pendant la session, il n'en reste rien : ni vue, ni surface (docs/plongee.md, « Mode d'emploi »).
 *
 * L'activité naît transparente au-dessus de l'accueil et y dessine le même bloc au même endroit ; elle ne se montre
 * qu'une fois ce bloc dessiné, puis devient opaque, et l'accueil s'arrête.
 */
class SessionStage(private val activity: Activity, private val root: FrameLayout, private val name: String, private val detail: String, private val first: String, route: CrystalSteps.Route, private val cancel: () -> Unit, private val journal: () -> Unit, private val edge: NearPlace? = null) {
    private sealed interface Page {
        data object Steps : Page
        class Failed(val problem: @Composable () -> Problem) : Page
        /** Le retour : le bloc seul. */
        data object Empty : Page
    }

    private val app = KyberNowApp.instance
    private val tv = app.form == FormFactor.TV
    private val from = Handovers.take()
    private val metrics get() = activity.resources.displayMetrics
    private val appearance = app.appearance.current.value
    private val dark = tv || when (appearance) {
        Appearance.DARK -> true
        Appearance.LIGHT -> false
        Appearance.SYSTEM -> activity.resources.configuration.uiMode and android.content.res.Configuration.UI_MODE_NIGHT_MASK == android.content.res.Configuration.UI_MODE_NIGHT_YES
    }
    /** Le fond de l'app, sous le bloc et les pages ; noir autour de l'image. */
    private val ground = Cristal(dark).background.toArgb()
    private var page by mutableStateOf<Page>(Page.Steps)
    private var shown by mutableStateOf(from == null)
    private val reduced = android.provider.Settings.Global.getFloat(activity.contentResolver, android.provider.Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f

    private fun size() = root.width.takeIf { it > 0 }?.let { it to root.height } ?: (metrics.widthPixels to metrics.heightPixels)
    private fun form(): Form { val (w, h) = size(); return Form.of((w / metrics.density).dp, (h / metrics.density).dp, tv) }

    /** La place du bloc à côté d'une page, en dp de l'écran. */
    private fun journeyPlace(): BlockPlace {
        val (w, h) = size()
        val k = if (tv) w / 1920.0 / metrics.density else 1.0
        return form().blockPlace(JourneyBlock.Large, w / metrics.density / k, h / metrics.density / k).let { BlockPlace(it.x * k, it.y * k, it.side * k) }
    }

    /** Écran en plus (docs/ecran-en-plus.md) : le bloc se tient au bord qui touche l'ordinateur, et l'image entre par là. */
    private fun edgePlace(): BlockPlace? = edge?.let { val (w, h) = size(); BlockPlace.edge(it == NearPlace.LEFT, (w / metrics.density).toDouble(), (h / metrics.density).toDouble()) }

    private val inPlace = edge == null && from != null && form().let { it == Form.Phone || it == Form.Tv }
    private val block: CrystalBlockView = liveBlock(activity, from?.place ?: journeyPlace(), dark, from?.tint ?: KnTokens.Tint.Spectre).apply {
        if (from?.console == true) setLook(CrystalBlockView.Shape.Stele, CrystalBlockView.Tint.Rubis) else from?.let { setLook(CrystalBlockView.Shape.Block, it.tint.block()) }
        setPicture(from?.picture)
        if (edge != null) setPlace(edgePlace()!!, if (from == null || reduced) 0.0 else BlockPlace.edgeMove)
        else if (!inPlace) setPlace(journeyPlace(), if (from == null) 0.0 else 320.0)
        onPhase = ::phase
        // Dessiné mais pas montré : la surface n'existe que si la vue se dessine.
        if (from != null) alpha = 0.01f
        onShown = { if (from != null) root.postOnAnimation(::reveal) }
    }
    private val steps = CrystalSteps(route, block, reduced)
    /** La fenêtre a changé de forme pendant les étapes : l'accueil d'où elles viennent n'est plus une référence. */
    private var moved by mutableStateOf(false)
    private val view = ComposeView(activity).apply { setContent { Pages() } }
    private var gone: (() -> Unit)? = null
    /** Par-dessus la page d'une fin : la demande d'un ordinateur s'y voit aussi. */
    var over by mutableStateOf<(@Composable () -> Unit)?>(null)
    private var inside = false
    private var left: (() -> Unit)? = null
    private var placed = false
    /** Rotation, pliage, fenêtre redimensionnée : le bloc suit la page. */
    private val follows = android.view.View.OnLayoutChangeListener { _, l, t, r, b, ol, ot, or, ob ->
        if (placed && page !is Page.Empty && !(inside && page is Page.Steps) && (or - ol to ob - ot) != (0 to 0) && (r - l to b - t) != (or - ol to ob - ot)) { moved = true; block.setPlace(if (page is Page.Steps) edgePlace() ?: journeyPlace() else journeyPlace()) }
    }

    /** L'image est à l'écran et le bloc parti : la session commence vraiment. */
    val done get() = !placed && inside

    init {
        activity.noTransition()
        put()
        root.addOnLayoutChangeListener(follows)
        bars()
        if (from == null) opaque()
        steps.at(CrystalSteps.Stage.Preparing)
    }

    private fun put() {
        if (placed) return
        placed = true
        val all = FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT)
        root.addView(block, all)
        root.addView(view, all)
    }

    private fun take() {
        if (!placed) return
        placed = false
        root.removeView(view)
        root.removeView(block)
    }

    /** Le premier dessin du bloc : l'activité se montre, et couvre l'accueil. */
    private fun reveal() {
        if (shown) return
        shown = true
        block.alpha = 1f
        // Une image plus tard : le bloc est déjà là quand la fenêtre se ferme sur l'accueil.
        root.postDelayed(::opaque, 60)
        onShown?.also { onShown = null }?.invoke()
    }

    private var onShown: (() -> Unit)? = null
    /** [then] : l'activité est à l'écran (tout de suite si elle l'est déjà). */
    fun onShown(then: () -> Unit) { if (shown) then() else onShown = then }

    /** Les barres du système : là autour d'une page, dans le ton du thème ; l'image les cache. */
    private fun bars() = WindowInsetsControllerCompat(activity.window, activity.window.decorView).run {
        show(WindowInsetsCompat.Type.systemBars())
        isAppearanceLightStatusBars = !dark
        isAppearanceLightNavigationBars = !dark
    }

    private fun opaque() {
        if (page is Page.Empty) return
        root.setBackgroundColor(if (inside) Color.BLACK else ground)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) activity.setTranslucent(false)
    }

    fun at(stage: CrystalSteps.Stage) = steps.at(stage)

    /** Où la vidéo se montre, en pixels : l'image de la plongée finit exactement là. */
    fun video(x: Int, y: Int, width: Int, height: Int) {
        val d = metrics.density.toDouble()
        block.setStage(x / d, y / d, width / d, height / d)
    }

    /** La première image est à l'écran, sous le bloc. [then] : on est entré, il ne reste que la vidéo. */
    fun enter(then: () -> Unit) {
        if (page !is Page.Steps || inside) return
        inside = true
        gone = then
        opening = true
        steps.picture()
        block.open()
        block.videoReady()
    }

    private val sounds get() = KyberNowApp.soundsOrNull
    /** Le bloc va s'ouvrir : Passage part avec lui, pas au clic. */
    private var opening = false

    private fun phase(p: CrystalBlockView.Phase) {
        if (opening && (p == CrystalBlockView.Phase.Opening || p == CrystalBlockView.Phase.Inside || p == CrystalBlockView.Phase.Handing || p == CrystalBlockView.Phase.Gone)) { opening = false; sounds?.play(UiSound.PASS) }
        if (p == CrystalBlockView.Phase.Gone) sounds?.picture(this, true)
        when (p) {
            CrystalBlockView.Phase.Gone -> { take(); root.setBackgroundColor(Color.BLACK); steps.release(); gone?.also { gone = null }?.invoke() }
            // Le bloc est refermé : l'accueil reprend la main et éteint le trait.
            CrystalBlockView.Phase.Dimming, CrystalBlockView.Phase.Rest -> if (left != null) goHome()
            else -> {}
        }
    }

    /** L'échec remplace les étapes, ou l'image qui s'est arrêtée ([picture] : la dernière connue). [problem] suit ce que l'on apprend ; [calm] : une fin voulue par quelqu'un, pas une panne. */
    fun fail(picture: Bitmap? = null, calm: Boolean = false, problem: @Composable () -> Problem) {
        val was = page
        if (was is Page.Empty) return
        page = Page.Failed(problem)
        if (was is Page.Failed) return
        reveal()
        opening = false
        sounds?.picture(this, false)
        sounds?.play(if (calm) UiSound.BACK else UiSound.SNAG)
        if (inside) {
            inside = false
            if (picture != null) block.setPicture(picture)
            put()
        } else steps.stop()
        bars()
        block.setLife(0.42)
        block.close(journeyPlace())
        opaque()
    }

    /** Fin de session ou annulation : la dernière image se referme dans le bloc, puis [then]. */
    fun leave(picture: Bitmap?, then: () -> Unit) {
        page = Page.Empty
        reveal()
        left = then
        if (picture != null) block.setPicture(picture)
        bars()
        block.setLife(1.0, 0.0)
        val was = inside
        opening = false
        sounds?.picture(this, false)
        if (was) sounds?.play(UiSound.BACK) else steps.stop()
        inside = false
        put()
        // L'accueil se redessine derrière, pour être là quand l'activité s'en va.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) activity.setTranslucent(true)
        block.close(edgePlace() ?: from?.place)
        // Jamais entré dans l'image : le bloc reprend sa place, rien ne se referme. Sinon, le dessin ne retient jamais personne.
        root.postDelayed({ left?.also { left = null }?.invoke() }, (if (was) 1500L else 330L) + if (edge != null && !reduced) 400L else 0L)
    }

    /** Refermé au bord, le bloc rejoint sa place de l'accueil avant de lui laisser la main. */
    private var homing = false
    private fun goHome() {
        if (homing) return
        val home = from?.place
        if (edge == null || home == null || reduced) { left?.also { left = null }?.invoke(); return }
        homing = true
        block.setPlace(home, BlockPlace.edgeMove)
        root.postDelayed({ left?.also { left = null }?.invoke() }, BlockPlace.edgeMove.toLong())
    }

    fun release() {
        root.removeOnLayoutChangeListener(follows)
        sounds?.picture(this, false)
        block.onPhase = null
        block.onShown = null
        steps.release()
        block.release()
    }

    @Composable
    private fun Pages() {
        val moment by steps.watch()
        AppFrame(app.form, appearance) {
            Tinted(LocalCristal.current.copy(tint = from?.tint ?: KnTokens.Tint.Spectre, overPicture = true)) {
                BoxWithConstraints(Modifier.fillMaxSize().graphicsLayer { alpha = if (shown) 1f else 0f }) {
                    val form = Form.of(maxWidth, maxHeight, tv)
                    // Les barres du système et l'encoche : la page passe dessous, ses commandes non.
                    val safe = WindowInsets.safeDrawing.asPaddingValues()
                    val top = safe.calculateTopPadding()
                    val bottom = safe.calculateBottomPadding()
                    val start = safe.calculateStartPadding(LayoutDirection.Ltr)
                    when (val p = page) {
                        Page.Steps -> if (!inside) ConnectionScreen(Connecting(name, moment, detail, first), form, cancel, inPlace = inPlace && !moved, y = (from?.nameTop?.takeIf { it > 0 } ?: if (tv) 300f else 424f).dp, x = (from?.nameStart?.takeIf { it > 0 } ?: 706f).dp, top = top, bottom = bottom, start = start, width = maxWidth)
                        is Page.Failed -> ProblemPage(p.problem(), form, journal = journal, top = top, bottom = bottom, start = start, width = maxWidth)
                        Page.Empty -> {}
                    }
                    if (page is Page.Failed) over?.invoke()
                }
            }
        }
    }
}
