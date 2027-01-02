package fr.leslignesclaires.kybernow.model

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

        /** Le réseau mobile, ou un Wi-Fi qu'Android sait compté (le partage de connexion d'un téléphone). Jamais le câble. */
        fun paid(c: NetworkCapabilities?): Boolean = c != null && !c.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET) &&
            (c.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) || !c.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED))

        /** Le réseau mobile lui-même : ce que coûte un débit se dit dans les réglages. */
        fun cellular(context: Context): Boolean = now(context)?.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) == true

        /** « En données mobiles : environ 9 Go par heure à ce débit. » */
        fun cost(context: Context, mbps: Int): String {
            val gb = mbps * 3600 / 8.0 / 1000
            val said = if (gb >= 10) "${gb.roundToInt()}" else String.format(context.resources.configuration.locales[0] ?: Locale.ROOT, "%.1f", gb)
            return context.getString(if (mbps > 30) R.string.mobile_rate_high else R.string.mobile_rate, said)
        }
    }
}
