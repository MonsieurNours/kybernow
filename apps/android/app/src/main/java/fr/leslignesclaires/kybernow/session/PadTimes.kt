package fr.leslignesclaires.kybernow.session

import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.net.wifi.WifiManager
import android.os.Build
import android.view.InputDevice
import android.view.MotionEvent
import android.view.View

/** Les temps de la manette sur les 30 dernières secondes, en millisecondes. */
data class PadLatency(
    /** De l'événement daté par Android à sa réception par l'app. */
    val wait: Double,
    val waitP95: Double,
    /** De la réception à la remise au cœur, qui l'envoie. */
    val send: Double,
    val sendP95: Double,
    val events: Int,
    /** Temps entre deux lectures d'un stick qui bouge, et trous de plus de [PadTimes.GAP_MS] : la radio s'y voit. */
    val every: Double?,
    val everyP95: Double?,
    val gaps: Int,
    /** Vibrations par seconde : reçues de l'ordinateur, écrites à la manette ; l'écriture la plus longue, en ms. */
    val rumbleAsked: Double,
    val rumbleWritten: Double,
    val longestWrite: Long,
) {
    /** Du geste (vu par Android) à l'envoi : ce que l'appareil ajoute, radio de la manette non comprise. */
    val total get() = wait + send
    val totalP95 get() = waitP95 + sendP95
}

/**
 * Où passe le temps d'une commande de manette dans l'appareil (docs/link-ui.md, « Statistiques », « Manette ») : l'heure
 * qu'Android donne à l'événement, sa réception par l'app, la remise au cœur. Le trajet radio, avant Android, ne se voit
 * qu'aux trous entre deux lectures d'un stick qu'on fait tourner ; celui du réseau est la moitié de l'aller-retour des Statistiques. Rien de personnel n'y est gardé.
 */
class PadTimes(
    /** Entre la copie et le calcul, pour un essai : le verrou est rendu. */
    private val copied: () -> Unit = {},
    private val now: () -> Double = { System.nanoTime() / 1e6 },
) {
    private class Sample(val at: Double, val wait: Double, val send: Double)

    private val samples = ArrayDeque<Sample>()
    private class Every(val at: Double, val ms: Double)

    private val every = ArrayDeque<Every>()
    private var lastRead = 0L
    private val asked = ArrayDeque<Double>()
    private val written = ArrayDeque<Every>()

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

    /** L'heure de chaque valeur d'un stick, regroupées comprises ; au-delà d'une seconde, il était au repos. */
    @Synchronized
    fun read(eventMs: Long) {
        val ms = eventMs - lastRead
        if (lastRead != 0L && ms in 1..PAUSE_MS) every.addLast(Every(now(), ms.toDouble()))
        if (every.size > MAX) every.removeFirst()
        lastRead = eventMs
    }

    fun read(e: MotionEvent) {
        for (i in 0 until e.historySize) read(e.getHistoricalEventTime(i))
        read(e.eventTime)
    }

    @Synchronized
    fun rumbleAsked() {
        asked.addLast(now())
        if (asked.size > MAX) asked.removeFirst()
    }

    @Synchronized
    fun rumbleWritten(ms: Long) {
        written.addLast(Every(now(), ms.toDouble()))
        if (written.size > MAX) written.removeFirst()
    }

    /** Les mesures repartent de zéro (changement de côté d'un essai). */
    @Synchronized
    fun clear() {
        samples.clear()
        every.clear()
        asked.clear()
        written.clear()
        lastRead = 0
    }

    private class Copy(val samples: List<Sample>, val every: List<Every>, val written: List<Every>, val asked: Int)

    /** Copié sous le verrou, calculé dehors : ni les commandes ni les vibrations n'attendent un tri. */
    @Synchronized
    private fun copy(): Copy {
        val from = now() - WINDOW_MS
        while (samples.isNotEmpty() && samples.first().at < from) samples.removeFirst()
        while (asked.isNotEmpty() && asked.first() < from) asked.removeFirst()
        while (written.isNotEmpty() && written.first().at < from) written.removeFirst()
        while (every.isNotEmpty() && every.first().at < from) every.removeFirst()
        return Copy(samples.toList(), every.toList(), written.toList(), asked.size)
    }

    /** `null` : la manette n'a rien envoyé depuis 30 secondes. */
    fun last(): PadLatency? {
        val c = copy()
        copied()
        if (c.samples.isEmpty()) return null
        val wait = c.samples.map { it.wait }.sorted()
        val send = c.samples.map { it.send }.sorted()
        val reads = c.every.map { it.ms }.sorted().takeIf { it.size >= 20 }
        fun List<Double>.p95() = this[(size * 95 / 100).coerceAtMost(size - 1)]
        val s = WINDOW_MS / 1000
        return PadLatency(
            wait[wait.size / 2], wait.p95(), send[send.size / 2], send.p95(), wait.size,
            reads?.let { it[it.size / 2] }, reads?.p95(), c.every.count { it.ms > GAP_MS },
            c.asked / s, c.written.size / s, c.written.maxOfOrNull { it.ms.toLong() } ?: 0,
        )
    }

    companion object {
        const val WINDOW_MS = 30_000.0
        const val GAP_MS = 40.0
        private const val PAUSE_MS = 1_000L
        /** Une manette à 250 lectures par seconde pendant 30 s. */
        private const val MAX = 7_500

        /** L'heure d'un mouvement : celle de sa plus ancienne valeur, quand Android en a regroupé plusieurs. */
        fun eventTime(e: MotionEvent): Long = if (e.historySize > 0) e.getHistoricalEventTime(0) else e.eventTime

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

        private var cpu = 0L
        private var wall = 0L

        /** La charge de l'app depuis la dernière lecture, en % d'un cœur : le Bluetooth passe aussi par le processeur. */
        fun load(): Long {
            val (c, w) = android.os.Process.getElapsedCpuTime() to android.os.SystemClock.elapsedRealtime()
            val r = if (wall == 0L || w == wall) 0 else (c - cpu) * 100 / (w - wall)
            cpu = c
            wall = w
            return r
        }

        fun band(mhz: Int) = when (mhz) {
            in 2400..2500 -> "2,4 GHz"
            in 4900..5899 -> "5 GHz"
            in 5900..7200 -> "6 GHz"
            else -> "(bande inconnue)"
        }

        /**
         * Les manettes lues dès qu'elles parlent. Sans cette demande, Android garde leurs mouvements jusqu'à l'image
         * suivante, et leurs boutons derrière eux (mesuré : tests/latence). À redemander avec la souris, que le même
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
    "attente d'Android %.1f ms (95 %% : %.1f), envoi %.2f ms (95 %% : %.2f), %d événements en 30 s, stick lu toutes les %s, %d trou(s) de plus de 40 ms, " +
        "vibrations %.1f/s reçues, %.1f/s écrites à la manette (%d ms au plus)",
    t.wait, t.waitP95, t.send, t.sendP95, t.events, if (t.every != null) String.format(java.util.Locale.FRANCE, "%.0f ms (95 %% : %.0f)", t.every, t.everyP95) else "–", t.gaps,
    t.rumbleAsked, t.rumbleWritten, t.longestWrite,
)
