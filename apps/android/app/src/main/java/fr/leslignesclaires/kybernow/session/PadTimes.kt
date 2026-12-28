package fr.leslignesclaires.kybernow.session

import android.content.Context
import android.hardware.usb.UsbManager
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.net.wifi.WifiManager
import android.os.Build
import android.view.InputDevice
import android.view.MotionEvent
import android.view.View
import fr.leslignesclaires.kybernow.model.Gamepad

/** Comment la manette est reliée à l'appareil. */
enum class PadLink { WIRELESS, USB, BUILT_IN }

/** Les temps de la manette sur les 30 dernières secondes, en millisecondes. */
data class PadLatency(
    /** De l'événement daté par Android à sa réception par l'app. */
    val wait: Double,
    val waitP95: Double,
    /** De la réception à la remise au cœur, qui l'envoie. */
    val send: Double,
    val sendP95: Double,
    val events: Int,
    /** Vibrations par seconde : reçues de l'ordinateur, vraiment jouées. */
    val rumbleAsked: Double,
    val rumblePlayed: Double,
) {
    /** Du geste (vu par Android) à l'envoi : ce que l'appareil ajoute, radio de la manette non comprise. */
    val total get() = wait + send
    val totalP95 get() = waitP95 + sendP95
}

/**
 * Où passe le temps d'une commande de manette dans l'appareil (docs/link-ui.md, « Statistiques », « Manette ») : l'heure
 * qu'Android donne à l'événement, sa réception par l'app, la remise au cœur. Le trajet radio, avant Android, ne se voit
 * pas d'ici ; celui du réseau est la moitié de l'aller-retour des Statistiques. Rien de personnel n'y est gardé.
 */
class PadTimes(private val now: () -> Double = { System.nanoTime() / 1e6 }) {
    private class Sample(val at: Double, val wait: Double, val send: Double)

    private val samples = ArrayDeque<Sample>()
    private val asked = ArrayDeque<Double>()
    private val played = ArrayDeque<Double>()

    /** Mesure [handle] : un événement daté [eventMs] (`SystemClock.uptimeMillis`, la même horloge que `nanoTime`). */
    inline fun <T> measure(eventMs: Long, handle: () -> T): T {
        val received = clock()
        val r = handle()
        add(eventMs, received, clock())
        return r
    }

    fun clock() = now()

    @Synchronized
    fun add(eventMs: Long, received: Double, sent: Double) {
        samples.addLast(Sample(sent, (received - eventMs).coerceAtLeast(0.0), (sent - received).coerceAtLeast(0.0)))
        if (samples.size > MAX) samples.removeFirst()
    }

    @Synchronized
    fun rumble(wasPlayed: Boolean) {
        val t = now()
        asked.addLast(t)
        if (wasPlayed) played.addLast(t)
        if (asked.size > MAX) asked.removeFirst()
        if (played.size > MAX) played.removeFirst()
    }

    /** `null` : la manette n'a rien envoyé depuis 30 secondes. */
    @Synchronized
    fun last(): PadLatency? {
        val from = now() - WINDOW_MS
        while (samples.isNotEmpty() && samples.first().at < from) samples.removeFirst()
        while (asked.isNotEmpty() && asked.first() < from) asked.removeFirst()
        while (played.isNotEmpty() && played.first() < from) played.removeFirst()
        if (samples.isEmpty()) return null
        val wait = samples.map { it.wait }.sorted()
        val send = samples.map { it.send }.sorted()
        fun List<Double>.p95() = this[(size * 95 / 100).coerceAtMost(size - 1)]
        val s = WINDOW_MS / 1000
        return PadLatency(wait[wait.size / 2], wait.p95(), send[send.size / 2], send.p95(), samples.size, asked.size / s, played.size / s)
    }

    companion object {
        const val WINDOW_MS = 30_000.0
        /** Une manette à 250 lectures par seconde pendant 30 s. */
        private const val MAX = 7_500

        /** L'heure d'un mouvement : celle de sa plus ancienne valeur, quand Android en a regroupé plusieurs. */
        fun eventTime(e: MotionEvent): Long = if (e.historySize > 0) e.getHistoricalEventTime(0) else e.eventTime

        /** USB quand un appareil USB porte la même marque et le même modèle (récepteur compris) ; Android ne dit pas le reste. */
        fun link(context: Context, pad: Gamepad): PadLink = when {
            pad.builtIn -> PadLink.BUILT_IN
            runCatching {
                context.getSystemService(UsbManager::class.java).deviceList.values.any { it.vendorId == pad.vendorId && it.productId == pad.productId }
            }.getOrDefault(false) -> PadLink.USB
            else -> PadLink.WIRELESS
        }

        /** « câble », « Wi-Fi 5 GHz »… pour le journal : la bande, sans le nom du réseau. */
        @Suppress("DEPRECATION")
        fun network(context: Context): String = runCatching {
            val cm = context.getSystemService(ConnectivityManager::class.java)
            val caps = cm.getNetworkCapabilities(cm.activeNetwork)
            when {
                caps?.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) == true ->
                    "Wi-Fi ${band(context.applicationContext.getSystemService(WifiManager::class.java).connectionInfo.frequency)}"
                caps?.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET) == true -> "câble"
                else -> "autre réseau"
            }
        }.getOrDefault("réseau inconnu")

        fun band(mhz: Int) = when (mhz) {
            in 2400..2500 -> "2,4 GHz"
            in 4900..5899 -> "5 GHz"
            in 5900..7200 -> "6 GHz"
            else -> "(bande inconnue)"
        }

        /**
         * Les manettes lues dès qu'elles parlent. Sans cette demande, Android garde leurs mouvements jusqu'à l'image
         * suivante, et leurs boutons derrière eux (mesuré : tests/manette). À redemander avec la souris, que le même
         * appel remplace. Android 11 et après ; avant, le système ne le permet qu'au toucher.
         */
        fun readAtOnce(view: View, mouse: Boolean = false) {
            if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return
            view.requestUnbufferedDispatch(sources(mouse))
        }

        fun sources(mouse: Boolean) = InputDevice.SOURCE_CLASS_JOYSTICK or (if (mouse) InputDevice.SOURCE_CLASS_TRACKBALL else 0)
    }
}

/** Les temps de la manette pour le journal. */
fun padLine(t: PadLatency): String = String.format(
    java.util.Locale.FRANCE,
    "attente d'Android %.1f ms (95 %% : %.1f), envoi %.2f ms (95 %% : %.2f), %d lectures en 30 s, vibrations %.1f/s reçues, %.1f/s jouées",
    t.wait, t.waitP95, t.send, t.sendP95, t.events, t.rumbleAsked, t.rumblePlayed,
)
