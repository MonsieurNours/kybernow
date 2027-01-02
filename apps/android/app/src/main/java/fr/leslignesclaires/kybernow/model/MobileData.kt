package fr.leslignesclaires.kybernow.model

import androidx.compose.ui.platform.LocalContext
import androidx.compose.runtime.produceState
import androidx.compose.runtime.Composable
import android.net.Network
import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import fr.leslignesclaires.kybernow.R
import java.util.Locale
import kotlin.math.roundToInt
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * Les sessions en données mobiles, comme sur iPhone : coupées d'office, l'app demande avant d'ouvrir une session. Le choix
 * reste sur l'appareil. Une télé ne demande rien.
 */
class MobileData(private val context: Context) {
    private val prefs = context.getSharedPreferences("reseau", Context.MODE_PRIVATE)
    private val state = MutableStateFlow(prefs.getBoolean("mobile", false))
    /** « Sessions en données mobiles ». */
    val allowed: StateFlow<Boolean> = state.asStateFlow()

    fun set(on: Boolean) {
        prefs.edit().putBoolean("mobile", on).apply()
        state.value = on
    }

    /** Il faut demander : c'est le forfait qui paierait, et la personne n'a pas dit « Toujours autoriser ». */
    fun asks(): Boolean = !state.value && paid(now(context))

    companion object {
        private fun now(context: Context): NetworkCapabilities? =
            context.getSystemService(ConnectivityManager::class.java)?.let { c -> runCatching { c.getNetworkCapabilities(c.activeNetwork) }.getOrNull() }

        /**
         * Le réseau mobile, ou un Wi-Fi qu'Android sait compté (le partage de connexion d'un téléphone). Jamais le câble. Un VPN
         * est « compté » dès que son app n'en dit rien, même sur un Wi-Fi ordinaire : seul le réseau mobile dessous, qu'il laisse
         * voir, fait demander.
         */
        fun paid(c: NetworkCapabilities?): Boolean = when {
            c == null || c.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET) -> false
            c.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) -> true
            c.hasTransport(NetworkCapabilities.TRANSPORT_VPN) -> false
            else -> !c.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED)
        }

        /** Le réseau mobile lui-même : ce que coûte un débit se dit dans les réglages. Suit le réseau tant que la page est là. */
        @Composable
        fun cellular(): Boolean {
            val context = LocalContext.current
            fun mobile(c: NetworkCapabilities?) = c?.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) == true
            return produceState(mobile(now(context))) {
                val cm = context.getSystemService(ConnectivityManager::class.java) ?: return@produceState
                val watch = object : ConnectivityManager.NetworkCallback() {
                    override fun onCapabilitiesChanged(network: Network, caps: NetworkCapabilities) { value = mobile(caps) }
                    override fun onLost(network: Network) { value = false }
                }
                if (runCatching { cm.registerDefaultNetworkCallback(watch) }.isSuccess) awaitDispose { runCatching { cm.unregisterNetworkCallback(watch) } }
            }.value
        }

        /** « En données mobiles : environ 9 Go par heure à ce débit. » */
        fun cost(context: Context, mbps: Int): String {
            val gb = mbps * 3600 / 8.0 / 1000
            val said = if (gb >= 10) "${gb.roundToInt()}" else String.format(context.resources.configuration.locales[0] ?: Locale.ROOT, "%.1f", gb)
            return context.getString(if (mbps > 30) R.string.mobile_rate_high else R.string.mobile_rate, said)
        }
    }
}
