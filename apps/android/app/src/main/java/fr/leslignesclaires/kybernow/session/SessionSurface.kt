package fr.leslignesclaires.kybernow.session

import android.os.Build
import android.view.Gravity
import android.graphics.Rect
import android.view.Surface
import android.view.SurfaceView
import android.view.View
import android.widget.FrameLayout
import kotlin.math.min
import kotlin.math.roundToInt

/**
 * Ce que les deux activités de session (ordinateur, console) font de la même façon avec leur image (AND-31) : la
 * surface calée au plus grand dans son cadre, aux proportions de l'image, et la fréquence de l'écran demandée.
 */
object SessionSurface {
    /** L'image de [vw] × [vh], centrée et aussi grande que le cadre le permet. */
    fun fit(view: SurfaceView, vw: Int, vh: Int): Rect? {
        val root = view.parent as? View ?: return null
        val (w, h) = root.width to root.height
        if (w == 0 || h == 0 || vw == 0 || vh == 0) return null
        val k = min(w.toDouble() / vw, h.toDouble() / vh)
        val lp = view.layoutParams as FrameLayout.LayoutParams
        lp.width = (vw * k).roundToInt()
        lp.height = (vh * k).roundToInt()
        lp.gravity = Gravity.CENTER
        view.layoutParams = lp
        return Rect((w - lp.width) / 2, (h - lp.height) / 2, (w + lp.width) / 2, (h + lp.height) / 2)
    }

    /**
     * La fréquence de la session pour cette surface (l'écran s'y cale quand il le peut). Rien en Android 10 : le mode
     * de l'écran demandé par la fenêtre (`preferredDisplayModeId`) suffit.
     */
    fun frameRate(s: Surface, refresh: Int) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            s.setFrameRate(refresh.toFloat(), Surface.FRAME_RATE_COMPATIBILITY_FIXED_SOURCE, Surface.CHANGE_FRAME_RATE_ALWAYS)
        } else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            s.setFrameRate(refresh.toFloat(), Surface.FRAME_RATE_COMPATIBILITY_FIXED_SOURCE)
        }
    }
}
