package fr.leslignesclaires.kybernow.session

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.wifi.WifiManager
import android.util.Log
import fr.leslignesclaires.kybernow.BuildConfig

/**
 * Le Wi-Fi gardé éveillé et en faible latence pendant une session (AND-07) : sans lui, l'économie d'énergie du Wi-Fi
 * regroupe les réceptions (pics de latence, rafales de pertes, images clés redemandées, puis relances sans image et
 * session coupée). `FLAG_KEEP_SCREEN_ON` garde l'écran, pas la radio. Pris au premier plan (`onResume`), rendu en
 * arrière-plan (`onPause`) et à la fin ; Android ne l'applique qu'à l'app au premier plan, écran allumé.
 *
 * Pas quand l'image passe par le câble : il n'y servirait à rien, et le Wi-Fi resterait éveillé à côté du Bluetooth
 * d'une manette (souvent la même puce et la même antenne). Le réseau est suivi : câble débranché, il est pris.
 */
class LowLatencyWifi(private val context: Context) {
    private val lock: WifiManager.WifiLock? = runCatching {
        context.applicationContext.getSystemService(WifiManager::class.java)
            ?.createWifiLock(WifiManager.WIFI_MODE_FULL_LOW_LATENCY, "kybernow:session")
            ?.apply { setReferenceCounted(false) }
    }.getOrNull()
    private val network = context.applicationContext.getSystemService(ConnectivityManager::class.java)

    /** Le côté de l'essai en aveugle de cette session (APK d'essai seulement). */
    val trial: WifiTrial? by lazy { WifiTrial.next(context, BuildConfig.TRIAL) }
    private var watch: ConnectivityManager.NetworkCallback? = null
    private var asked = false

    /** Le verrou est tenu (journal). */
    val held: Boolean get() = runCatching { lock?.isHeld == true }.getOrDefault(false)

    @Synchronized
    fun acquire() {
        asked = true
        apply(runCatching { network?.getNetworkCapabilities(network.activeNetwork) }.getOrNull())
        if (watch != null || network == null) return
        val cb = object : ConnectivityManager.NetworkCallback() {
            override fun onCapabilitiesChanged(n: Network, caps: NetworkCapabilities) = apply(caps)
        }
        if (runCatching { network.registerDefaultNetworkCallback(cb) }.isSuccess) watch = cb
    }

    @Synchronized
    fun release() {
        asked = false
        watch?.let { runCatching { network?.unregisterNetworkCallback(it) } }
        watch = null
        runCatching { lock?.takeIf { it.isHeld }?.release() }
    }

    @Synchronized
    private fun apply(caps: NetworkCapabilities?) {
        if (!asked) return
        val want = useful(caps?.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET) == true, caps?.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) == true) &&
            trial?.lock != false
        runCatching { lock?.let { if (want && !it.isHeld) it.acquire() else if (!want && it.isHeld) it.release() } }
            .onFailure { Log.w("KyberNow", "Wi-Fi faible latence refusé : ${it.message}") }
    }

    companion object {
        /** Le verrou sert, sauf quand on sait que le réseau passe par le câble seul. */
        fun useful(ethernet: Boolean, wifi: Boolean) = wifi || !ethernet
    }
}

/**
 * Comparer sur place, en aveugle, avec et sans le Wi-Fi en faible latence (APK d'essai seulement, jamais livré) : les
 * sessions alternent entre A et B, l'appareil tire au sort lequel des deux garde le verrou, et seul le journal le dit.
 */
data class WifiTrial(val letter: String, val lock: Boolean) {
    companion object {
        fun next(context: Context, build: String): WifiTrial? {
            if (build.isEmpty()) return null
            val prefs = context.getSharedPreferences("essai-wifi", Context.MODE_PRIVATE)
            if (!prefs.contains("a")) prefs.edit().putBoolean("a", kotlin.random.Random.nextBoolean()).apply()
            val session = prefs.getInt("session", 0)
            prefs.edit().putInt("session", session + 1).apply()
            return side(session, prefs.getBoolean("a", true))
        }

        /** Session paire : A, impaire : B ; [aLocks] : A garde le verrou. */
        fun side(session: Int, aLocks: Boolean) = if (session % 2 == 0) WifiTrial("A", aLocks) else WifiTrial("B", !aLocks)
    }
}
