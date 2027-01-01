package fr.leslignesclaires.kybernow.session

import android.graphics.Bitmap
import android.os.Handler
import android.os.HandlerThread
import android.os.Looper
import android.view.PixelCopy
import android.view.SurfaceView
import java.io.File
import java.io.FileOutputStream
import java.util.concurrent.atomic.AtomicBoolean

/** La dernière image d'une session : le fond de l'ordinateur ou de la console à l'accueil. */
object LastPicture {
    /**
     * Copie ce que [view] montre, puis [next], une seule fois : à la copie ou, si elle traîne, au bout de 800 ms. [file] : où
     * la garder ; nul : nulle part (un invité, un emprunt, « Garder la dernière image » coupé).
     */
    fun take(view: SurfaceView, file: File?, next: (Bitmap?) -> Unit) {
        val main = Handler(Looper.getMainLooper())
        val done = AtomicBoolean(false)
        val then = { b: Bitmap? -> if (!done.getAndSet(true)) next(b) }
        if (view.width < 2 || view.height < 2) return then(null)
        main.postDelayed({ then(null) }, 800)
        val bmp = Bitmap.createBitmap(view.width / 2, view.height / 2, Bitmap.Config.ARGB_8888)
        val thread = HandlerThread("kybernow-image").apply { start() }
        runCatching {
            PixelCopy.request(view, bmp, { result ->
                val copied = result == PixelCopy.SUCCESS
                // Le retour n'attend pas l'écriture du fichier.
                main.post { then(bmp.takeIf { copied }) }
                if (copied && file != null) runCatching { FileOutputStream(file).use { bmp.compress(Bitmap.CompressFormat.JPEG, 85, it) } }
                thread.quitSafely()
            }, Handler(thread.looper))
        }.onFailure { thread.quitSafely(); then(null) }
    }
}
