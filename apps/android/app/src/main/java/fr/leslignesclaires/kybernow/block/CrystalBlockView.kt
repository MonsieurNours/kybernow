package fr.leslignesclaires.kybernow.block

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.SurfaceTexture
import android.opengl.EGL14
import android.opengl.EGLConfig
import android.opengl.EGLContext
import android.opengl.EGLDisplay
import android.opengl.EGLExt
import android.opengl.EGLSurface
import android.os.Handler
import android.os.HandlerThread
import android.os.Looper
import android.provider.Settings
import android.util.Log
import android.view.Choreographer
import android.view.Surface
import android.view.TextureView
import android.view.View
import java.io.InputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder

/** Centre et côté du bloc (hauteur, pour une stèle), en dp dans la vue. */
data class BlockPlace(val x: Double, val y: Double, val side: Double) {
    companion object {
        /** À cheval sur un bord de l'écran, celui qui touche l'ordinateur : l'image d'un écran en plus entre par là. */
        fun edge(right: Boolean, width: Double, height: Double): BlockPlace {
            val (x, y, side) = List(3) { NativeBlock.edge(right, width, height, it) }
            return BlockPlace(x, y, side)
        }
        val edgeMove: Double get() = NativeBlock.edge(false, 0.0, 0.0, 3)
    }
}

/**
 * Le bloc de cristal et la plongée (docs/plongee.md), à poser plein cadre derrière l'accueil, et devant la vidéo
 * pendant une session. Moteur : `apps/block`, le même que sous Linux et sur LG.
 *
 *     vue.setPicture(derniereImage)   // l'image de l'ordinateur
 *     vue.step(2, 3)                  // l'étape 2 d'une connexion est en cours (voir [CrystalSteps])
 *     vue.open()                      // entrer
 *     vue.videoReady()                // la vidéo est affichée, sous la vue
 *     vue.close()                     // sortir ; repart de là où il en est
 *
 * Un fil, un contexte et des textures pour tous les blocs de l'app ; rien ne tourne tant que rien ne bouge. Les appels
 * y prennent leur tour dans l'ordre. Quoi qu'il arrive au dessin (pas d'OpenGL ES, image illisible, vue cachée), les
 * phases avancent et [onPhase] est appelé : une connexion ne l'attend jamais. Décoratif : caché au lecteur d'écran.
 *
 * [read] lit une image des produits par son nom, sans extension : d'office `bloc/<nom>.webp` dans les ressources de
 * l'app. [large] : textures de 960 pixels ; 480 sur un téléviseur.
 */
class CrystalBlockView(
    context: Context,
    place: BlockPlace,
    private var shape: Shape = Shape.Block,
    private var tint: Tint = Tint.Spectre,
    private var dark: Boolean = true,
    private val large: Boolean = true,
    private val read: (String) -> InputStream = { context.assets.open("bloc/$it.webp") },
) : TextureView(context), TextureView.SurfaceTextureListener {
    enum class Shape { Block, Stele }
    enum class Tint { Spectre, Glacier, Rubis }
    enum class Phase { Rest, Lighting, Waiting, Opening, Inside, Handing, Gone, Closing, Dimming }
    enum class Startup { Normal, First, Title }

    /** Prévenu sur le fil de l'interface à chaque changement de phase. */
    var onPhase: ((Phase) -> Unit)? = null

    /** Chaque image dessinée, sur le fil du bloc : mesures seulement. */
    var onFrame: (() -> Unit)? = null

    /** La première image est dans la fenêtre, sur le fil de l'interface ; une fois. */
    var onShown: (() -> Unit)? = null

    private val thread get() = Shared.handler

    // Sur le fil du bloc seulement.
    private var h = NativeBlock.create(shape.ordinal, tint.ordinal, dark, large, place.x, place.y, place.side)
    private var where = place
    private var stage: RectF? = null
    private var window: Egl.Window? = null
    private var still: Still? = null

    /** La surface d'Android et sa taille en pixels ; le dessin est en panne, l'image fixe est là pour de bon. */
    private var texture: SurfaceTexture? = null
    private var pixels = 0 to 0
    private var failed = false
    private var laid = false
    private var picture: Bitmap? = null
    private var ticking = false
    private var last = 0L
    private var phase = Phase.Rest

    // Appels, depuis n'importe quel fil

    private fun change(body: () -> Unit) {
        thread.post {
            if (h != 0L) {
                body()
                rise()
                wake()
            }
        }
    }

    /** Redessine seulement si l'appel a changé quelque chose. */
    private fun maybe(body: () -> Boolean) {
        thread.post { if (h != 0L && body()) wake() }
    }

    fun setReduced(on: Boolean) = change { NativeBlock.reduced(h, on) }
    fun setDark(on: Boolean) = change { dark = on; NativeBlock.dark(h, on) }
    fun setLook(s: Shape, t: Tint) = change { shape = s; tint = t; NativeBlock.look(h, s.ordinal, t.ordinal) }

    /** En images plutôt que vivant. */
    fun setPictures(on: Boolean) = change { NativeBlock.pictures(h, on) }

    /** Où la session montre la vidéo, en dp : l'image de la plongée finit exactement là. Largeur nulle : elle remplit la vue. */
    fun setStage(x: Double, y: Double, width: Double, height: Double) = change {
        stage = if (width > 0) RectF(x.toFloat(), y.toFloat(), (x + width).toFloat(), (y + height).toFloat()) else null
        NativeBlock.stage(h, x, y, width, height)
    }
    fun setPlace(p: BlockPlace, ms: Double = 0.0) = change { where = p; NativeBlock.place(h, p.x, p.y, p.side, ms) }
    fun setAlive(on: Boolean) = change { NativeBlock.alive(h, on) }
    /** À demi éteint, pour les pages d'attente et d'échec : de 0, éteint, à 1, en ligne ; même courbe que [setAlive]. */
    fun setLife(life: Double, ms: Double = 700.0) = change { NativeBlock.life(h, life, ms) }
    fun setPart(part: Double, ms: Double = 420.0) = change { NativeBlock.part(h, part, ms) }

    /** Penche le bloc : télécommande, doigt qui glisse ([now]). 1 vaut neuf degrés. */
    fun lean(x: Double, y: Double, now: Boolean = false) = maybe { NativeBlock.lean(h, x, y, now) }

    /** Une souris au-dessus de la vue, en dp ; `null` : sortie. Jamais au toucher. */
    fun pointer(at: Pair<Double, Double>?) = maybe { NativeBlock.pointer(h, at?.first ?: Double.NaN, at?.second ?: Double.NaN) }
    /**
     * L'étape [n] sur [of] d'une connexion est en cours, à partir de 1 : le trait s'allume par parts et une lueur parcourt
     * la coupe, jusqu'à [open] (fin du trait en 120 ms) ou [close].
     */
    fun step(n: Int, of: Int) = change { NativeBlock.step(h, n, of) }

    /** Le trait seul, jusqu'à une part de la coupe, à vitesse égale. */
    fun beam(share: Double, ms: Double) = change { NativeBlock.beam(h, share, ms) }
    /** La coupe s'écarte d'une part sur l'image, et y reste (test du profil Auto). */
    fun split(share: Double, ms: Double) = change { NativeBlock.split(h, share, ms) }
    /** Un bloc d'illustration, dans une fenêtre : ses images, sans reflet de ce qui l'entoure. */
    fun setFixed(on: Boolean) = change { NativeBlock.fixed(h, on) }
    /** La dernière image derrière le bloc, ou rien. */
    fun setBackdrop(on: Boolean) = change { NativeBlock.backdrop(h, on) }
    fun open() = change { NativeBlock.open(h) }
    /** Avant, pendant ou après l'ouverture : retenu jusqu'à [close]. */
    fun videoReady() = change { NativeBlock.videoReady(h) }
    fun close(to: BlockPlace? = null) = change { NativeBlock.close(h, to?.x ?: 0.0, to?.y ?: 0.0, to?.side ?: 0.0) }

    /** Fige le trait et l'ouverture : vitrine des captures. */
    fun pose(beam: Double, opening: Double) = change { NativeBlock.pose(h, beam, opening) }

    /** Le démarrage de l'app, depuis la place du bloc sur l'image fixe du système. À appeler avant d'ajouter la vue. */
    fun startup(kind: Startup, from: BlockPlace, to: BlockPlace) = change { NativeBlock.startup(h, kind.ordinal, from.x, from.y, from.side, to.x, to.y, to.side) }

    /** La dernière image de l'ordinateur ; `null` : aucune. Ramenée à 1920 pixels de large au plus. */
    fun setPicture(image: Bitmap?) = change {
        var b = image
        if (b != null && b.width > 1920) b = Bitmap.createScaledBitmap(b, 1920, b.height * 1920 / b.width, true)
        if (b != null && b.config != Bitmap.Config.ARGB_8888) b = b.copy(Bitmap.Config.ARGB_8888, false)
        picture = b
        laid = false
        NativeBlock.setPicture(h, (b?.width ?: 0).toDouble(), (b?.height ?: 0).toDouble())
    }

    // Surface

    override fun onSurfaceTextureAvailable(s: SurfaceTexture, width: Int, height: Int) {
        val scale = resources.displayMetrics.density
        thread.post {
            if (h == 0L) return@post s.release()
            NativeBlock.surface(h, (width / scale).toDouble(), (height / scale).toDouble(), scale.toDouble())
            texture = s
            pixels = width to height
            // Une vignette, ou un appareil sans OpenGL ES : l'image fixe, dessinée par Android.
            if (failed || NativeBlock.wants(h) == 0) fix() else enter(s)
            wake()
        }
    }

    override fun onSurfaceTextureSizeChanged(s: SurfaceTexture, width: Int, height: Int) {
        val scale = resources.displayMetrics.density
        change {
            pixels = width to height
            NativeBlock.surface(h, (width / scale).toDouble(), (height / scale).toDouble(), scale.toDouble())
            still?.attach(s, width, height, scale)
        }
    }

    /** Le moteur dessine dans la vue. Tout ce qui servira sous peu est lu avant la première image : rien ne tombe pendant le démarrage. */
    private fun enter(s: SurfaceTexture) {
        window = Shared.window(s) ?: return fall()
        NativeBlock.attach(h)
        laid = false
        if (dress()) NativeBlock.warm(h) else fall()
    }

    /** Créé en vignette, ou à zéro avant la mise en page, et agrandi depuis : le moteur prend la place de l'image fixe. */
    private fun rise() {
        val s = texture ?: return
        if (still == null || failed || NativeBlock.wants(h) == 0) return
        still?.detach()
        still = null
        enter(s)
    }

    override fun onSurfaceTextureDestroyed(s: SurfaceTexture): Boolean {
        // La surface est rendue une fois le fil du bloc sorti d'elle.
        thread.post {
            texture = null
            still?.detach()
            window?.destroy()
            window = null
            s.release()
        }
        return false
    }

    override fun onSurfaceTextureUpdated(s: SurfaceTexture) { onShown?.also { onShown = null }?.invoke() }

    /** La vue ne servira plus. */
    fun release() {
        thread.post {
            sleep()
            still?.detach()
            window?.destroy()
            window = null
            Shared.idle()
            if (h != 0L) NativeBlock.destroy(h)
            h = 0L
        }
    }

    /** Rien ne peut être dessiné : les images fixes, et des fondus à la place des gestes. */
    private fun fall() {
        failed = true
        NativeBlock.still(h, true)
        fix()
    }

    /** Les images fixes prennent la place du dessin : une panne, ou une vignette. */
    private fun fix() {
        window?.destroy()
        window = null
        if (still == null) still = Still(read)
        texture?.let { still?.attach(it, pixels.first, pixels.second, resources.displayMetrics.density) }
    }

    // Horloge

    /** La vue se voit : ni app en arrière-plan, ni écran caché. Sans cela, la lueur d'une connexion ne tourne pas pour rien. */
    private var seen = true

    override fun onVisibilityAggregated(isVisible: Boolean) {
        super.onVisibilityAggregated(isVisible)
        afterDrawing { seen = isVisible; if (isVisible && h != 0L) wake() }
    }

    /**
     * Sur le fil du bloc, une fois passé le dessin de la vue en cours (voir [stale]). Montrer et cacher prennent ce même
     * chemin : un aller-retour rapide garde son ordre. Pas `View.post`, qui retient l'appel d'une vue détachée.
     */
    private fun afterDrawing(body: () -> Unit) { main.post { thread.post(body) } }
    private val main = Handler(Looper.getMainLooper())

    /** L'app revient au premier plan : Android a refait la couche de la vue, et rendu à la surface la taille de la vue. La nôtre est à redonner. */
    private var stale = false

    override fun onWindowVisibilityChanged(visibility: Int) {
        super.onWindowVisibilityChanged(visibility)
        if (visibility == View.VISIBLE) afterDrawing { stale = true }
    }

    private val tick = Choreographer.FrameCallback { step(it, true) }

    /** Une seconde horloge, lente : si celle de l'écran s'arrête (écran éteint, vue pas encore posée), l'état avance quand même. */
    private val spare = object : Runnable {
        override fun run() {
            if (!ticking || h == 0L) return
            // Au repos, rien ne presse : un démarrage attend d'être vu.
            if (System.nanoTime() - last > 100_000_000L && NativeBlock.busy(h)) step(System.nanoTime(), false)
            if (ticking) thread.postDelayed(this, 50)
        }
    }

    // Après tout ce que le fil du bloc lit : le premier appel part d'ici, et ce fil n'attend pas la fin de la construction.
    init {
        isOpaque = true
        importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        surfaceTextureListener = this
        // Mouvement réduit : « Supprimer les animations » d'Android met cette durée à zéro.
        setReduced(Settings.Global.getFloat(context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f)
    }

    private fun wake() {
        if (ticking) return
        ticking = true
        last = System.nanoTime()
        Choreographer.getInstance().postFrameCallback(tick)
        thread.postDelayed(spare, 100)
    }

    private fun sleep() {
        ticking = false
        Choreographer.getInstance().removeFrameCallback(tick)
        thread.removeCallbacks(spare)
    }

    private fun step(nanos: Long, draws: Boolean) {
        if (!ticking || h == 0L) return
        if ((!seen || window == null && still == null) && !NativeBlock.busy(h)) return sleep()
        last = System.nanoTime()
        val e = window
        val ready = e != null && e.current()
        if (!ready) Shared.idle()
        val bits = NativeBlock.tick(h, nanos / 1e6)
        val moving = bits and 1 != 0
        val program = bits shr 1 and 3
        val now = Phase.entries[bits shr 4 and 15]
        val fixed = still
        when {
            fixed != null -> if (now != Phase.Gone) fixed.draw(picture, where, dark, shape, tint, stage, (bits shr 16 and 255) / 255f)
            !ready || !draws -> {}
            now == Phase.Gone -> if (phase != Phase.Gone) {
                // La vidéo a pris la place : l'image est rendue, les textures du bloc restent pour revenir sans attendre.
                NativeBlock.rest(h)
                laid = false
            }
            !dress() -> fall()
            else -> {
                if (!laid) {
                    val b = picture
                    NativeBlock.picture(h, b?.width ?: 0, b?.height ?: 0, b?.let(::pixels))
                    laid = true
                }
                if (stale) {
                    stale = false
                    e.forget()
                }
                val s = NativeBlock.size(h)
                e.resize(s and 0xFFFF, s ushr 16)
                NativeBlock.draw(h, s and 0xFFFF, s ushr 16)
                if (!e.swap(nanos) || lost) {
                    lost = false
                    Shared.lose()
                    fall()
                }
            }
        }
        val cover = (bits shr 8 and 255) / 255f
        val turned = now != phase
        phase = now
        if (turned || cover < 1f) {
            post {
                // Partie : invisible, elle n'ajoute rien au chemin de la vidéo.
                visibility = if (now == Phase.Gone) INVISIBLE else VISIBLE
                if (alpha != cover) alpha = cover
                if (turned) onPhase?.invoke(now)
            }
        }
        onFrame?.invoke()
        if (!moving) sleep() else if (draws) Choreographer.getInstance().postFrameCallback(tick)
    }

    /** Lit ce que demandera l'image et ce qui servira sous peu. Faux : une image est illisible. */
    private fun dress(): Boolean {
        val names = NativeBlock.missing(h)
        if (names.isEmpty()) return true
        // Les octets du fichier, tels quels : ni alpha multiplié, ni changement de taille.
        val o = BitmapFactory.Options().apply { inPremultiplied = false; inScaled = false }
        return names.split('\n').withIndex().all { (at, name) ->
            runCatching {
                val b = read(name.substringAfterLast('/')).use { BitmapFactory.decodeStream(it, null, o) } ?: return@runCatching false
                NativeBlock.load(h, at, b.width, b.height, pixels(b)).also { b.recycle() }
            }.onFailure { Log.w("KyberNow", "bloc : $name illisible", it) }.getOrDefault(false)
        }
    }

    private fun pixels(b: Bitmap): ByteBuffer {
        check(b.rowBytes == b.width * 4) { "image du bloc : lignes de ${b.rowBytes} octets" }
        return ByteBuffer.allocateDirect(b.byteCount).order(ByteOrder.nativeOrder()).also { b.copyPixelsToBuffer(it) }
    }

    companion object {
        /** Pour l'écran d'essai (tools/bloc/android) : le prochain envoi trouve le contexte perdu. */
        internal var lost = false

        /** Pour l'écran d'essai : un appareil sans OpenGL ES. */
        internal fun breakEngine() { Shared.handler.post { Shared.broken = true } }

        /** L'app manque de mémoire (`onTrimMemory`) : les textures se relisent en une trentaine de millisecondes. */
        fun trim() {
            Shared.handler.post { if (Shared.level > 0) { Shared.idle(); NativeBlock.trim() } }
        }
    }
}

/** Le niveau fixe : le bloc fermé et l'image de l'ordinateur, dessinés par Android dans la même vue. */
private class Still(private val read: (String) -> InputStream) {
    private var surface: Surface? = null
    private var scale = 1f
    private val images = HashMap<String, Bitmap?>()
    private val paint = Paint(Paint.FILTER_BITMAP_FLAG)

    fun attach(s: SurfaceTexture, width: Int, height: Int, density: Float) {
        detach()
        s.setDefaultBufferSize(width, height)
        surface = Surface(s)
        scale = density
    }

    fun detach() {
        surface?.release()
        surface = null
    }

    private fun image(name: String) = images.getOrPut(name) { runCatching { read(name).use(BitmapFactory::decodeStream) }.getOrNull() }

    fun draw(picture: Bitmap?, p: BlockPlace, dark: Boolean, shape: CrystalBlockView.Shape, tint: CrystalBlockView.Tint, stage: RectF?, share: Float) {
        val s = surface?.takeIf { it.isValid } ?: return
        val c = runCatching { s.lockCanvas(null) }.getOrNull() ?: return
        c.drawColor(if (dark) 0xFF05070A.toInt() else 0xFFF2F5F6.toInt())
        val whole = RectF(0f, 0f, c.width.toFloat(), c.height.toFloat())
        fun lay(b: Bitmap, area: RectF, fill: Boolean, alpha: Float) {
            val k = if (fill) maxOf(area.width() / b.width, area.height() / b.height) else minOf(area.width() / b.width, area.height() / b.height)
            val (w, h) = b.width * k to b.height * k
            paint.alpha = (alpha * 255).toInt()
            c.drawBitmap(b, null, RectF(area.centerX() - w / 2, area.centerY() - h / 2, area.centerX() + w / 2, area.centerY() + h / 2), paint)
        }
        picture?.let { lay(it, whole, true, 0.3f) }
        val stele = shape == CrystalBlockView.Shape.Stele
        val theme = if (dark) "nuit" else "jour"
        val side = (p.side * scale * if (stele) 0.8 else 1.0).toFloat()
        val (x, y) = (p.x * scale).toFloat() to (p.y * scale).toFloat()
        for (name in listOf("g-$theme", if (stele) "d-rubis-$theme" else "d-${if (tint == CrystalBlockView.Tint.Glacier) "glacier" else "spectre"}-$theme"))
            image(name)?.let { lay(it, RectF(x - side / 2, y - side / 2, x + side / 2, y + side / 2), true, 1f) }
        if (share > 0) picture?.let { b ->
            val area = stage?.let { RectF(it.left * scale, it.top * scale, it.right * scale, it.bottom * scale) }
            if (area != null) { paint.color = 0xFF000000.toInt(); paint.alpha = (share * 255).toInt(); c.drawRect(whole, paint) }
            lay(b, area ?: whole, area == null, share)
        }
        s.unlockCanvasAndPost(c)
    }
}

/** Ce que partagent tous les blocs de l'app : un fil, un contexte, un moteur. */
private object Shared {
    val handler: Handler by lazy { Handler(HandlerThread("KyberNow bloc", android.os.Process.THREAD_PRIORITY_DISPLAY).apply { start() }.looper) }

    // Sur le fil du bloc seulement.
    private var egl: Egl? = null

    /** Ce que rend [NativeBlock.start] : 0 tant que le moteur n'a pas démarré, ou s'il ne le peut pas. */
    var level = 0
        private set

    /** Pour l'écran d'essai : un appareil sans OpenGL ES. */
    var broken = false

    fun engine(): Int {
        if (broken) return 0
        if (level > 0) return level
        val e = egl ?: Egl.create()?.also { egl = it } ?: return 0
        e.idle()
        level = NativeBlock.start()
        return level
    }

    fun window(s: SurfaceTexture): Egl.Window? = if (engine() == 0) null else egl?.window(s)

    /** Le contexte est perdu : le prochain bloc posé en aura un neuf. */
    fun lose() {
        NativeBlock.lose()
        egl = null
        level = 0
    }

    /** Le contexte courant sans surface de vue, pour rendre des textures. */
    fun idle() { egl?.idle() }
}

/** Le contexte OpenGL ES de l'app et une petite surface à lui, pour qu'il soit toujours possible de le rendre courant. */
private class Egl(private val display: EGLDisplay, private val config: EGLConfig, private val context: EGLContext, private val none: EGLSurface) {
    fun idle() { EGL14.eglMakeCurrent(display, none, none, context) }

    fun window(s: SurfaceTexture): Window? = Window(s).takeIf { it.current() }

    /** La surface d'une vue ; elle prend la taille du rendu, Android l'étire. */
    inner class Window(private val texture: SurfaceTexture) {
        private var size = 0 to 0
        private var surface = make()

        private fun make() = EGL14.eglCreateWindowSurface(display, config, texture, intArrayOf(EGL14.EGL_NONE), 0) ?: EGL14.EGL_NO_SURFACE

        fun current() = surface != EGL14.EGL_NO_SURFACE && EGL14.eglMakeCurrent(display, surface, surface, context)

        // L'envoi n'attend jamais : celui d'une vue cachée retiendrait le fil, et les autres blocs avec. Choreographer donne la cadence.
        private fun unbound() { EGL14.eglSwapInterval(display, 0) }

        init { if (current()) unbound() }

        /** La prochaine image redonne sa taille à la surface. */
        fun forget() { size = 0 to 0 }

        fun resize(w: Int, h: Int) {
            if (size == w to h) return
            size = w to h
            texture.setDefaultBufferSize(w, h)
            destroy()
            surface = make()
            if (current()) unbound()
        }

        /** Faux : le contexte est perdu. */
        fun swap(nanos: Long): Boolean {
            EGLExt.eglPresentationTimeANDROID(display, surface, nanos)
            return EGL14.eglSwapBuffers(display, surface) || EGL14.eglGetError() != EGL14.EGL_CONTEXT_LOST
        }

        fun destroy() {
            idle()
            if (surface != EGL14.EGL_NO_SURFACE) EGL14.eglDestroySurface(display, surface)
            surface = EGL14.EGL_NO_SURFACE
        }
    }

    companion object {
        /** OpenGL ES 3, sinon 2. */
        fun create(): Egl? {
            val d = EGL14.eglGetDisplay(EGL14.EGL_DEFAULT_DISPLAY)
            val v = IntArray(2)
            if (!EGL14.eglInitialize(d, v, 0, v, 1)) return null
            for (version in 3 downTo 2) {
                val kind = if (version == 3) EGLExt.EGL_OPENGL_ES3_BIT_KHR else EGL14.EGL_OPENGL_ES2_BIT
                val want = intArrayOf(
                    EGL14.EGL_RED_SIZE, 8, EGL14.EGL_GREEN_SIZE, 8, EGL14.EGL_BLUE_SIZE, 8, EGL14.EGL_RENDERABLE_TYPE, kind,
                    EGL14.EGL_SURFACE_TYPE, EGL14.EGL_WINDOW_BIT or EGL14.EGL_PBUFFER_BIT, EGL14.EGL_NONE,
                )
                val found = arrayOfNulls<EGLConfig>(1)
                val n = IntArray(1)
                if (!EGL14.eglChooseConfig(d, want, 0, found, 0, 1, n, 0) || n[0] == 0) continue
                val c = EGL14.eglCreateContext(d, found[0], EGL14.EGL_NO_CONTEXT, intArrayOf(EGL14.EGL_CONTEXT_CLIENT_VERSION, version, EGL14.EGL_NONE), 0)
                if (c == EGL14.EGL_NO_CONTEXT) continue
                val p = EGL14.eglCreatePbufferSurface(d, found[0], intArrayOf(EGL14.EGL_WIDTH, 1, EGL14.EGL_HEIGHT, 1, EGL14.EGL_NONE), 0)
                if (EGL14.eglMakeCurrent(d, p, p, c)) return Egl(d, found[0]!!, c, p)
                EGL14.eglDestroyContext(d, c)
            }
            return null
        }
    }
}
