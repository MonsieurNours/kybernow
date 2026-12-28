package fr.leslignesclaires.kybernow.model

import android.os.SystemClock

/** Comment la manette est reliée à l'appareil. */
enum class PadLink {
    WIRELESS,
    USB,
    BUILT_IN,
    ;

    /**
     * Temps au moins entre deux ordres de vibration. Sans fil, un ordre peut prendre des dizaines de millisecondes, et
     * Android ne lit pas la manette pendant ce temps (tests/latence, `vibrations`) : 16 par seconde au plus.
     */
    val rumbleSpacingMs: Long get() = if (this == WIRELESS) 60 else 16
}

/** Une vibration : moteurs de 0 à 255 (grave, aigu) ; sans durée ([durationMs] ≤ 0), jusqu'à l'ordre suivant, 5 s au plus. */
data class RumbleOrder(val large: Int, val small: Int, val durationMs: Int) {
    val off get() = large == 0 && small == 0
}

/**
 * Ce qui part vraiment à chaque manette : un jeu envoie un ordre par image, souvent le même. Le dernier ordre remplace
 * celui qui attend, un ordre qui ne change rien ne part pas, et deux ordres gardent un écart ([PadLink.rumbleSpacingMs],
 * plus long quand l'appareil met du temps à écrire). L'arrêt attend son tour comme les autres, mais part toujours.
 * Le calcul seul : [RumbleWriter] le fait tourner.
 */
class RumbleQueue {
    private class Pad {
        var waiting: RumbleOrder? = null
        var playing: RumbleOrder? = null
        var at = 0L
        var readyAt = Long.MIN_VALUE
        var spacing = 0L
    }

    /** À jouer maintenant ([order]), ou rien avant [waitMs] (`null` : plus rien n'attend). */
    class Next(val pad: Int, val order: RumbleOrder?, val waitMs: Long?)

    private val pads = LinkedHashMap<Int, Pad>()

    fun put(pad: Int, order: RumbleOrder, spacingMs: Long) {
        val p = pads.getOrPut(pad) { Pad() }
        p.waiting = order
        p.spacing = spacingMs
    }

    /** Tout ce qui vibre ou allait vibrer s'arrête. */
    fun stopAll() = pads.values.forEach { it.waiting = STOP }

    fun next(now: Long): Next {
        var wait: Long? = null
        for ((id, p) in pads) {
            val o = p.waiting ?: continue
            if (!changes(p, o, now)) {
                p.waiting = null
                continue
            }
            if (now >= p.readyAt) {
                p.waiting = null
                p.playing = o
                p.at = now
                // Une vibration courte (une partie sur console en envoie sans cesse) tient jusqu'à la suivante.
                return Next(id, if (o.durationMs > 0) o.copy(durationMs = maxOf(o.durationMs, (2 * p.spacing).toInt())) else o, null)
            }
            wait = minOf(wait ?: Long.MAX_VALUE, p.readyAt - now)
        }
        return Next(0, null, wait)
    }

    /** L'ordre de [pad] est parti, en [tookMs] : le suivant attend au moins trois fois ce temps. */
    fun written(pad: Int, now: Long, tookMs: Long) {
        val p = pads[pad] ?: return
        p.readyAt = now + maxOf(p.spacing - tookMs, 3 * tookMs)
    }

    private fun changes(p: Pad, o: RumbleOrder, now: Long): Boolean {
        val before = p.playing ?: return !o.off
        if (before.large != o.large || before.small != o.small) return true
        return !o.off && (o.durationMs > 0 || before.durationMs > 0 || now - p.at >= RENEW_MS)
    }

    private companion object {
        val STOP = RumbleOrder(0, 0, 0)
        /** Un ordre sans durée joue 5 s : répété, il est renouvelé avant la fin. */
        const val RENEW_MS = 4000L
    }
}

/**
 * Le fil qui écrit aux manettes, et lui seul. Les ordres arrivent sur le fil réseau de kynput, qui tient alors le verrou
 * que chaque bouton prend pour partir : une écriture lente (Bluetooth) y retenait les commandes. [post] ne fait que
 * déposer l'ordre. [play] peut bloquer et dit s'il a écrit (une manette sans vibreur : non) ; [written] reçoit la durée
 * de chaque écriture.
 */
class RumbleWriter(
    private val now: () -> Long = SystemClock::uptimeMillis,
    private val written: (Long) -> Unit = {},
    private val play: (pad: Int, order: RumbleOrder) -> Boolean,
) {
    private val lock = Object()
    private val queue = RumbleQueue()
    private var thread: Thread? = null

    fun post(pad: Int, order: RumbleOrder, spacingMs: Long) = synchronized(lock) {
        queue.put(pad, order, spacingMs)
        wake()
    }

    fun stopAll() = synchronized(lock) {
        queue.stopAll()
        if (thread != null) wake()
    }

    private fun wake() {
        if (thread == null) thread = Thread(::run, "kybernow-vibrations").apply { isDaemon = true; start() }
        lock.notifyAll()
    }

    private fun run() {
        while (true) {
            val next = synchronized(lock) {
                val n = queue.next(now())
                if (n.order == null) lock.wait(n.waitMs ?: 0L)
                n
            }
            val order = next.order ?: continue
            val start = now()
            val wrote = runCatching { play(next.pad, order) }.getOrDefault(false)
            val took = now() - start
            synchronized(lock) { queue.written(next.pad, now(), took) }
            if (wrote) written(took)
        }
    }
}
