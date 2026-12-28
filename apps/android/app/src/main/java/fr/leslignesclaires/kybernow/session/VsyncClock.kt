package fr.leslignesclaires.kybernow.session

import android.os.Build
import android.os.Handler
import android.os.Looper
import android.view.Choreographer
import android.view.Display
import fr.leslignesclaires.kybernow.core.Native
import kotlin.math.abs
import kotlin.math.roundToLong

/**
 * Les vrais balayages de l'écran, donnés chaque seconde au pont (`jni/src/pacing.rs`), qui y
 * compte les images d'avance.
 * Jusqu'à Android 11 ; après, le système écarte lui-même les images en retard.
 */
class VsyncClock(private val television: Boolean, private val screen: () -> Display?) : Choreographer.FrameCallback {
    private val main = Handler(Looper.getMainLooper())
    private var running = false
    private var last = 0L
    private val ask = Runnable { if (running) Choreographer.getInstance().postFrameCallback(this) }

    fun start() {
        if (running || Build.VERSION.SDK_INT > Build.VERSION_CODES.R) return
        running = true
        last = 0
        ask.run()
    }

    fun stop() {
        if (!running) return
        running = false
        main.removeCallbacks(ask)
        Choreographer.getInstance().removeFrameCallback(this)
        Native.screenVsync(0, 0.0, television)
    }

    override fun doFrame(frameTimeNanos: Long) {
        if (!running) return
        val d = screen()
        // L'heure donnée à l'app est décalée du balayage d'autant que l'écran l'annonce.
        if (last != 0L && d != null) period(frameTimeNanos - last, d.refreshRate)?.let { Native.screenVsync(frameTimeNanos - d.appVsyncOffsetNanos, it, television) }
        last = frameTimeNanos
        main.postDelayed(ask, 1000)
    }

    companion object {
        /** La période mesurée entre deux balayages, près de celle qu'annonce l'écran ; `null` : mesure douteuse. */
        fun period(elapsedNs: Long, hz: Float): Double? {
            if (hz < 20f || elapsedNs <= 0) return null
            val nominal = 1e9 / hz
            val scans = (elapsedNs / nominal).roundToLong()
            if (scans == 0L) return null
            val measured = elapsedNs.toDouble() / scans
            return measured.takeIf { abs(it - nominal) < nominal * 0.005 }
        }
    }
}
