package fr.leslignesclaires.kybernow.block

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.SurfaceTexture
import android.opengl.EGL14
import android.opengl.EGLConfig
import android.opengl.EGLContext
import android.opengl.EGLDisplay
import android.opengl.EGLExt
import android.opengl.EGLSurface
import android.os.Handler
import android.os.HandlerThread
import android.provider.Settings
import android.util.Log
import android.view.Choreographer
import android.view.TextureView
import android.view.View
import java.io.InputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder

/** Centre et côté du bloc (hauteur, pour une stèle), en dp dans la vue. */
data class BlockPlace(val x: Double, val y: Double, val side: Double)

/**
 * Le bloc de cristal et la plongée (docs/plongee.md), à poser plein cadre derrière l'accueil, et devant la vidéo
 * pendant une session. Moteur : `apps/block`, le même que sous Linux et sur LG.
 *
 *     vue.setPicture(derniereImage)   // l'image de l'ordinateur
 *     vue.beam(0.5, 150.0)            // une étape de la connexion
 *     vue.open()                      // entrer
 *     vue.videoReady()                // la vidéo est affichée, sous la vue
 *     vue.close()                     // sortir ; repart de là où il en est
 *
 * Un fil et une horloge à lui, qui dorment tant que rien ne bouge. Décoratif : caché au lecteur d'écran.
 *
 * [read] lit une image des produits par son nom, sans extension : d'office `bloc/<nom>.webp` dans les ressources de l'app.
 */
class CrystalBlockView(
    context: Context,
    place: BlockPlace,
    private var shape: Shape = Shape.Block,
    private var tint: Tint = Tint.Spectre,
    private var dark: Boolean = true,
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

    private val thread = HandlerThread("KyberNow bloc", android.os.Process.THREAD_PRIORITY_DISPLAY).apply { start() }
    private val handler = Handler(thread.looper)

    // Sur le fil du bloc seulement.
    private var h = NativeBlock.create(shape.ordinal, tint.ordinal, dark, place.x, place.y, place.side)
    private var egl: Egl? = null
    private var level = 0
    private val dressed = arrayOfNulls<String>(2)
    private var pending: Bitmap? = null
    private var hasPending = false
    private var picture: Bitmap? = null
    private var ticking = false
    private var last = 0L
    private var phase = Phase.Rest
    private var size = 0 to 0

    init {
        isOpaque = true
        importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        surfaceTextureListener = this
        // Mouvement réduit : « Supprimer les animations » d'Android met cette durée à zéro.
        setReduced(Settings.Global.getFloat(context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f)
    }

    // Appels, depuis n'importe quel fil

    private fun change(body: () -> Unit) {
        handler.post {
            if (h != 0L) {
                body()
                wake()
            }
        }
    }

    /** Redessine seulement si l'appel a changé quelque chose. */
    private fun maybe(body: () -> Boolean) {
        handler.post { if (h != 0L && body()) wake() }
    }

    fun setReduced(on: Boolean) = change { NativeBlock.reduced(h, on) }
    fun setDark(on: Boolean) = change { dark = on; NativeBlock.dark(h, on) }
    fun setLook(s: Shape, t: Tint) = change { shape = s; tint = t; NativeBlock.look(h, s.ordinal, t.ordinal) }

    /** En images plutôt que vivant. */
    fun setPictures(on: Boolean) = change { NativeBlock.pictures(h, on) }

    /** Où la session montre la vidéo, en dp : l'image de la plongée finit exactement là. Largeur nulle : elle remplit la vue. */
    fun setStage(x: Double, y: Double, width: Double, height: Double) = change { NativeBlock.stage(h, x, y, width, height) }
    fun setPlace(p: BlockPlace, ms: Double = 0.0) = change { NativeBlock.place(h, p.x, p.y, p.side, ms) }
    fun setAlive(on: Boolean) = change { NativeBlock.alive(h, on) }
    fun setPart(part: Double, ms: Double = 420.0) = change { NativeBlock.part(h, part, ms) }

    /** Penche le bloc : télécommande, doigt qui glisse ([now]). 1 vaut neuf degrés. */
    fun lean(x: Double, y: Double, now: Boolean = false) = maybe { NativeBlock.lean(h, x, y, now) }

    /** Une souris au-dessus de la vue, en dp ; `null` : sortie. Jamais au toucher. */
    fun pointer(at: Pair<Double, Double>?) = maybe { NativeBlock.pointer(h, at?.first ?: Double.NaN, at?.second ?: Double.NaN) }
    fun beam(share: Double, ms: Double) = change { NativeBlock.beam(h, share, ms) }
    fun open() = change { NativeBlock.open(h) }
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
        pending = b
        hasPending = true
        NativeBlock.setPicture(h, (b?.width ?: 0).toDouble(), (b?.height ?: 0).toDouble())
    }

    // Surface

    override fun onSurfaceTextureAvailable(s: SurfaceTexture, width: Int, height: Int) {
        // Une densité plus basse que celle de l'écran : la surface a la taille du rendu, Android l'étire.
        val scale = resources.displayMetrics.density.toDouble()
        handler.post {
            if (h == 0L) return@post
            size = width to height
            val e = egl ?: Egl.create()?.also { egl = it }
            if (e == null || !e.attach(s)) {
                Log.w("KyberNow", "bloc : pas d'OpenGL ES")
                return@post
            }
            if (level == 0) {
                level = NativeBlock.start(h)
                hasPending = true
                pending = picture
            }
            NativeBlock.surface(h, width / scale, height / scale, scale)
            wake()
        }
    }

    override fun onSurfaceTextureSizeChanged(s: SurfaceTexture, width: Int, height: Int) {
        val scale = resources.displayMetrics.density.toDouble()
        change {
            size = width to height
            NativeBlock.surface(h, width / scale, height / scale, scale)
        }
    }

    override fun onSurfaceTextureDestroyed(s: SurfaceTexture): Boolean {
        // La surface est rendue une fois le fil du bloc sorti d'elle.
        handler.post {
            stop()
            egl?.detach()
            s.release()
        }
        return false
    }

    override fun onSurfaceTextureUpdated(s: SurfaceTexture) {}

    /** La vue ne servira plus. */
    fun release() {
        handler.post {
            stop()
            egl?.destroy()
            egl = null
            if (h != 0L) NativeBlock.destroy(h)
            h = 0L
            thread.quitSafely()
        }
    }

    // Horloge

    private val tick = Choreographer.FrameCallback { draw(it) }

    private fun wake() {
        if (ticking || level == 0 || egl?.attached != true) return
        ticking = true
        last = 0L
        Choreographer.getInstance().postFrameCallback(tick)
    }

    private fun stop() {
        ticking = false
        Choreographer.getInstance().removeFrameCallback(tick)
    }

    private fun draw(nanos: Long) {
        val e = egl
        if (!ticking || h == 0L || e == null) return
        if (last != 0L) {
            // Pas de durée de rendu sûre partout : une image qui dépasse nettement la cadence est trop longue.
            val ms = (nanos - last) / 1e6
            NativeBlock.rendered(h, if (ms > 25) ms else 0.0)
        }
        last = nanos
        val bits = NativeBlock.tick(h, nanos / 1e6)
        val moving = bits and 1 != 0
        val now = Phase.entries[bits shr 4 and 15]
        dress(bits shr 1 and 1)
        // Retour de session : l'image rendue pendant la vidéo reprend sa place avant le premier dessin.
        if (phase == Phase.Gone && now != Phase.Gone && !hasPending) {
            pending = picture
            hasPending = true
        }
        if (hasPending && now != Phase.Gone) {
            val b = pending
            NativeBlock.picture(h, b?.width ?: 0, b?.height ?: 0, b?.let(::pixels))
            pending = null
            hasPending = false
        }
        if (now != Phase.Gone) {
            val s = NativeBlock.size(h)
            e.resize(s and 0xFFFF, s ushr 16)
            NativeBlock.draw(h, s and 0xFFFF, s ushr 16)
            e.swap(nanos)
        } else if (phase != Phase.Gone) {
            // La vidéo a pris la place : l'image est rendue, les textures du bloc restent pour revenir sans attendre.
            NativeBlock.picture(h, 0, 0, null)
        }
        val cover = (bits shr 8 and 255) / 255f
        val turned = now != phase
        phase = now
        if (turned || cover < 1f) {
            post {
                if (alpha != cover) alpha = cover
                if (turned) onPhase?.invoke(now)
            }
        }
        onFrame?.invoke()
        if (moving) Choreographer.getInstance().postFrameCallback(tick) else ticking = false
    }

    /** Les textures que demande l'image, si elles ont changé. Ordre : im, cx, cy, gc, dc, lu, fa, de, so. */
    private fun dress(program: Int) {
        val theme = if (dark) "nuit" else "jour"
        val color = if (tint == Tint.Glacier) "glacier" else "spectre"
        val names = if (program == 0) {
            mapOf(1 to "carte-x", 2 to "carte-y", 3 to "g-cle", 4 to "d-cle", 5 to "lumiere", 6 to "facettes")
        } else {
            mapOf(3 to "g-$theme", 4 to if (shape == Shape.Stele) "d-rubis-$theme" else "d-$color-$theme", 7 to "d-eteint-$theme", 8 to "sol-$color")
        }
        val key = names.toString()
        if (dressed[program] == key) return
        dressed[program] = key
        // Les octets du fichier, tels quels : ni alpha multiplié, ni changement de taille.
        val o = BitmapFactory.Options().apply { inPremultiplied = false; inScaled = false }
        for ((slot, name) in names) {
            val b = read(name).use { BitmapFactory.decodeStream(it, null, o) } ?: error("bloc : $name illisible")
            NativeBlock.texture(h, program, slot, b.width, b.height, pixels(b))
            b.recycle()
        }
    }

    private fun pixels(b: Bitmap): ByteBuffer {
        check(b.rowBytes == b.width * 4) { "image du bloc : lignes de ${b.rowBytes} octets" }
        return ByteBuffer.allocateDirect(b.byteCount).order(ByteOrder.nativeOrder()).also { b.copyPixelsToBuffer(it) }
    }
}

/** Un contexte OpenGL ES sur la surface de la vue ; il survit à la surface. */
private class Egl(private val display: EGLDisplay, private val config: EGLConfig, private val context: EGLContext) {
    private var surface: EGLSurface = EGL14.EGL_NO_SURFACE
    private var texture: SurfaceTexture? = null
    private var size = 0 to 0
    val attached get() = surface != EGL14.EGL_NO_SURFACE

    fun attach(s: SurfaceTexture): Boolean {
        texture = s
        size = 0 to 0
        surface = EGL14.eglCreateWindowSurface(display, config, s, intArrayOf(EGL14.EGL_NONE), 0)
        return attached && EGL14.eglMakeCurrent(display, surface, surface, context)
    }

    /** La surface prend la taille du rendu dès l'image suivante. */
    fun resize(w: Int, h: Int) {
        if (size == w to h) return
        size = w to h
        val s = texture ?: return
        s.setDefaultBufferSize(w, h)
        detach()
        surface = EGL14.eglCreateWindowSurface(display, config, s, intArrayOf(EGL14.EGL_NONE), 0)
        texture = s
        EGL14.eglMakeCurrent(display, surface, surface, context)
    }

    fun swap(nanos: Long) {
        EGLExt.eglPresentationTimeANDROID(display, surface, nanos)
        EGL14.eglSwapBuffers(display, surface)
    }

    fun detach() {
        if (!attached) return
        EGL14.eglMakeCurrent(display, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_CONTEXT)
        EGL14.eglDestroySurface(display, surface)
        surface = EGL14.EGL_NO_SURFACE
        texture = null
    }

    fun destroy() {
        detach()
        EGL14.eglDestroyContext(display, context)
        EGL14.eglReleaseThread()
    }

    companion object {
        /** OpenGL ES 3, sinon 2. */
        fun create(): Egl? {
            val d = EGL14.eglGetDisplay(EGL14.EGL_DEFAULT_DISPLAY)
            val v = IntArray(2)
            if (!EGL14.eglInitialize(d, v, 0, v, 1)) return null
            for (version in 3 downTo 2) {
                val kind = if (version == 3) EGLExt.EGL_OPENGL_ES3_BIT_KHR else EGL14.EGL_OPENGL_ES2_BIT
                val want = intArrayOf(EGL14.EGL_RED_SIZE, 8, EGL14.EGL_GREEN_SIZE, 8, EGL14.EGL_BLUE_SIZE, 8, EGL14.EGL_RENDERABLE_TYPE, kind, EGL14.EGL_NONE)
                val found = arrayOfNulls<EGLConfig>(1)
                val n = IntArray(1)
                if (!EGL14.eglChooseConfig(d, want, 0, found, 0, 1, n, 0) || n[0] == 0) continue
                val c = EGL14.eglCreateContext(d, found[0], EGL14.EGL_NO_CONTEXT, intArrayOf(EGL14.EGL_CONTEXT_CLIENT_VERSION, version, EGL14.EGL_NONE), 0)
                if (c != EGL14.EGL_NO_CONTEXT) return Egl(d, found[0]!!, c)
            }
            return null
        }
    }
}
