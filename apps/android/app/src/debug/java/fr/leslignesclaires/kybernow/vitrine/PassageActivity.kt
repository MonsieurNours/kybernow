package fr.leslignesclaires.kybernow.vitrine

import android.content.pm.ActivityInfo
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Shader
import android.os.Bundle
import android.util.Log
import android.view.Choreographer
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.View
import android.widget.FrameLayout
import androidx.activity.ComponentActivity
import androidx.core.view.WindowCompat
import fr.leslignesclaires.kybernow.block.BlockPlace
import fr.leslignesclaires.kybernow.block.CrystalSteps
import fr.leslignesclaires.kybernow.session.Handover
import fr.leslignesclaires.kybernow.session.Handovers
import fr.leslignesclaires.kybernow.session.SessionStage
import fr.leslignesclaires.kybernow.ui.KnTokens

/**
 * Le vrai passage d'une session (étapes, entrée dans l'image, retour) devant une fausse vidéo : ce qui se voit et ce que
 * cela coûte, sans Station. `am start -n …/.vitrine.PassageActivity [--ez couche true]`. Écrit au journal les images qui
 * ont manqué leur tour, et ce qui reste au-dessus de la vidéo.
 */
class PassageActivity : ComponentActivity() {
    private lateinit var stage: SessionStage
    private var late = 0
    private var frames = 0
    private var before = 0L
    private val count = object : Choreographer.FrameCallback {
        override fun doFrame(nanos: Long) {
            if (before != 0L) { frames++; if (nanos - before > 25_000_000) late++ }
            before = nanos
            Choreographer.getInstance().postFrameCallback(this)
        }
    }

    override fun onCreate(saved: Bundle?) {
        super.onCreate(saved)
        WindowCompat.setDecorFitsSystemWindows(window, false)
        if (intent.getBooleanExtra("couche", false)) requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_LANDSCAPE
        val m = resources.displayMetrics
        Handovers.leave(Handover(BlockPlace(m.widthPixels / m.density / 2.0, 232.0, 248.0), KnTokens.Tint.Spectre, if (intent.getBooleanExtra("sans", false)) null else fake(m.widthPixels / 2, m.heightPixels / 2), false, 417f))
        val root = FrameLayout(this)
        val video = SurfaceView(this)
        video.visibility = View.INVISIBLE
        root.addView(video)
        setContentView(root)
        stage = SessionStage(this, root, "PC du bureau", "", "", CrystalSteps.Route.Computer, cancel = ::finish, journal = {})
        stage.onShown { video.visibility = View.VISIBLE }
        var picture: Bitmap? = null
        video.holder.addCallback(object : SurfaceHolder.Callback {
            override fun surfaceCreated(h: SurfaceHolder) {}
            override fun surfaceDestroyed(h: SurfaceHolder) {}
            override fun surfaceChanged(h: SurfaceHolder, f: Int, w: Int, ht: Int) {
                val b = fake(w / 2, ht / 2)
                picture = b
                h.lockCanvas()?.let { c -> c.drawBitmap(b, null, android.graphics.Rect(0, 0, w, ht), null); h.unlockCanvasAndPost(c) }
                stage.video(0, 0, w, ht)
            }
        })
        fun after(ms: Long, body: () -> Unit) = root.postDelayed(body, ms)
        after(500) { stage.at(CrystalSteps.Stage.Connecting) }
        after(1200) { stage.at(CrystalSteps.Stage.FirstImages) }
        after(1900) {
            Choreographer.getInstance().postFrameCallback(count)
            stage.enter {
                Choreographer.getInstance().removeFrameCallback(count)
                Log.i("KyberNow", "passage : $frames images, $late en retard ; vues au-dessus de la vidéo : ${root.childCount - 1}")
                after(1200) { stage.leave(picture) { finish() } }
            }
        }
    }

    /** Une image d'ordinateur inventée : un dégradé et une grille, pour voir où elle se pose. */
    private fun fake(w: Int, h: Int): Bitmap = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888).also { b ->
        Canvas(b).apply {
            drawPaint(Paint().apply { shader = LinearGradient(0f, 0f, w.toFloat(), h.toFloat(), 0xFF0E5A8A.toInt(), 0xFFE08A3C.toInt(), Shader.TileMode.CLAMP) })
            val p = Paint().apply { color = 0x66FFFFFF }
            for (i in 0..8) { drawRect(i * w / 8f, 0f, i * w / 8f + 2, h.toFloat(), p); drawRect(0f, i * h / 8f, w.toFloat(), i * h / 8f + 2, p) }
        }
    }

    override fun onDestroy() { super.onDestroy(); stage.release() }
}
