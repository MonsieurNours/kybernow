package fr.leslignesclaires.kybernow.model

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.hardware.display.DeviceProductInfo
import android.media.tv.TvInputInfo
import android.media.tv.TvInputManager
import android.os.BatteryManager
import android.os.Build
import android.view.Display
import fr.leslignesclaires.kybernow.core.Core
import kotlin.math.roundToInt
import kotlinx.coroutines.flow.StateFlow
import org.json.JSONObject

/**
 * Agrandir l'image à la taille de l'écran (docs/agrandissement.md). La règle est dans le cœur ; ici, ce que seul Android
 * sait : la batterie, les vrais pixels de l'écran, et les téléviseurs, qui agrandissent déjà eux-mêmes.
 */
object Upscaling {
    /** Ce que montrent le panneau Image et les réglages : allumé ou non, pourquoi, coupé tout seul ; [worth] : il y a de quoi agrandir ; [hdr] : impossible, grisé. */
    data class View(val on: Boolean, val help: String, val cut: Boolean, val worth: Boolean, val hdr: Boolean = false) {
        companion object {
            fun parse(json: String?): View? = json?.let { runCatching { JSONObject(it) }.getOrNull() }?.let { o ->
                View(o.optBoolean("on"), o.optString("help"), o.optBoolean("cut"), o.optBoolean("worth"), o.optBoolean("hdr"))
            }
        }
    }

    /** La session ouverte sur l'ordinateur [host] : ce qu'elle montre, et rallumer après une coupure. */
    class Live(val host: String, val view: StateFlow<View?>, val again: () -> Unit)

    /** Pour la page des réglages ouverte en session : elle seule sait qu'un choix « allumé » s'est coupé. Fil principal. */
    var live: Live? = null

    /** Le choix de la personne, pour le cœur : −1, rien. */
    fun choice(c: Boolean?) = when (c) { null -> -1; true -> 1; false -> 0 }

    /** Hors session, pour cet ordinateur ou cette console. */
    fun setting(chosen: Boolean?, profile: String, battery: Boolean, hdr: Boolean): View? =
        View.parse(Core.upscaleSetting(choice(chosen), profile, battery, hdr))

    /** Le « profil » d'une console pour la règle. */
    const val CONSOLE = "console"

    fun onBattery(context: Context): Boolean =
        onBattery(context.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED)))

    /** Branché ou débranché pendant une session, jusqu'à [close]. */
    class Power(private val context: Context, private val changed: () -> Unit) : BroadcastReceiver() {
        var onBattery: Boolean = Upscaling.onBattery(context)
            private set

        init {
            context.registerReceiver(this, IntentFilter(Intent.ACTION_POWER_CONNECTED).apply { addAction(Intent.ACTION_POWER_DISCONNECTED) })
        }

        // L'avis lui-même le dit : relue à cet instant, la batterie peut encore se croire branchée.
        override fun onReceive(context: Context, intent: Intent) {
            onBattery = unplugged(intent)
            changed()
        }

        fun close() { runCatching { context.unregisterReceiver(this) } }
    }

    /** L'avis de branchement ou de débranchement, pris au mot. */
    internal fun unplugged(i: Intent): Boolean = i.action == Intent.ACTION_POWER_DISCONNECTED

    /** Un boîtier sans batterie n'est jamais « sur batterie », quoi qu'il en dise. */
    internal fun onBattery(i: Intent?): Boolean =
        i != null && i.getBooleanExtra(BatteryManager.EXTRA_PRESENT, true) && i.getIntExtra(BatteryManager.EXTRA_PLUGGED, 1) == 0

    /**
     * L'appareil est le téléviseur lui-même : sa puce d'image agrandit déjà, mieux et sans retard, et ne traiterait plus
     * une image passée par la puce graphique. Un boîtier, lui, n'a pas d'entrée HDMI, et son écran est au bout d'un câble.
     */
    fun television(context: Context, display: Display?): Boolean {
        if (!context.packageManager.hasSystemFeature(PackageManager.FEATURE_LEANBACK)) return false
        val sink = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) display?.deviceProductInfo?.connectionToSinkType else null
        if (sink == DeviceProductInfo.CONNECTION_TO_SINK_BUILT_IN) return true
        val inputs = runCatching { context.getSystemService(TvInputManager::class.java)?.tvInputList }.getOrNull().orEmpty()
        return inputs.any { it.type == TvInputInfo.TYPE_HDMI }
    }

    /**
     * Les pixels de l'écran que couvre une image de [w] × [h] pixels de l'interface, [screen] étant la taille de l'écran
     * selon elle : l'interface d'un boîtier compte souvent en 1080p quand il sort en 4K.
     */
    fun pixels(w: Int, h: Int, screen: Pair<Int, Int>, mode: Pair<Int, Int>): Pair<Int, Int> {
        // L'appareil tourné : le mode, lui, ne tourne pas.
        val (mw, mh) = if ((screen.first > screen.second) == (mode.first > mode.second)) mode else mode.second to mode.first
        if (screen.first <= 0 || screen.second <= 0 || mw <= 0 || mh <= 0) return w to h
        val k = minOf(mw.toDouble() / screen.first, mh.toDouble() / screen.second).coerceAtLeast(1.0)
        return (w * k).roundToInt() to (h * k).roundToInt()
    }

    /** [pixels] pour l'écran [display]. */
    fun pixels(w: Int, h: Int, display: Display?): Pair<Int, Int> {
        display ?: return w to h
        val real = android.graphics.Point()
        @Suppress("DEPRECATION") display.getRealSize(real)
        return pixels(w, h, real.x to real.y, display.mode.physicalWidth to display.mode.physicalHeight)
    }

    /** La règle du cœur (`kybernow_rules::upscale::worth`) : assez pour que l'agrandir vaille mieux que l'étirer. */
    fun worth(from: Pair<Int, Int>, to: Pair<Int, Int>): Boolean = Core.upscaleWorth(from, to)
}
