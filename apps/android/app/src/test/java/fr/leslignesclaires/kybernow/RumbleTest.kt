package fr.leslignesclaires.kybernow

import fr.leslignesclaires.kybernow.model.PadLink
import fr.leslignesclaires.kybernow.model.RumbleGate
import fr.leslignesclaires.kybernow.model.RumbleOrder
import fr.leslignesclaires.kybernow.model.RumbleQueue
import fr.leslignesclaires.kybernow.model.RumbleWriter
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** Les vibrations vers une manette sans fil (docs/latence-manettes.md) : elles ne retiennent plus les commandes. */
class RumbleTest {
    private val q = RumbleQueue()
    private val played = mutableListOf<Pair<Long, RumbleOrder>>()

    /** Un ordre à chaque milliseconde de [ms] où [order] en donne un ; l'écriture prend [took]. */
    private fun run(ms: LongRange, spacing: Long = 60, took: Long = 0, order: (Long) -> RumbleOrder?) {
        for (t in ms) {
            order(t)?.let { q.put(1, it, spacing) }
            q.next(t).order?.let { played += t to it; q.written(1, t, took) }
        }
    }

    /** Le même ordre à chaque image : un départ, renouvelé avant la fin des 5 secondes ; puis un seul arrêt. */
    @Test fun ordresRepetes() {
        run(0..10_000L) { if (it % 16 == 0L) RumbleOrder(100, 0, -1) else null }
        assertEquals(3, played.size)
        run(10_001..20_000L) { if (it % 16 == 0L) RumbleOrder(0, 0, -1) else null }
        assertEquals(4, played.size)
        assertTrue(played.last().second.off)
    }

    /** Un arrêt alors que rien ne vibre : rien à écrire. */
    @Test fun arretInutile() {
        run(0..1_000L) { RumbleOrder(0, 0, -1) }
        assertEquals(0, played.size)
    }

    /** Une intensité qui change à chaque image : 16 ordres par seconde sans fil, le premier tout de suite, le dernier toujours. */
    @Test fun cadenceSansFil() {
        run(0..1_000L, PadLink.WIRELESS.rumbleSpacingMs) { if (it % 16 == 0L) RumbleOrder(50 + (it / 16 % 100).toInt(), 0, -1) else null }
        assertTrue("${played.size}", played.size in 15..18)
        assertEquals(0L, played.first().first)
        run(1_001..1_200L) { if (it == 1_001L) RumbleOrder(0, 0, -1) else null }
        assertTrue(played.last().second.off)
        assertTrue(played.last().first <= 1_061)
    }

    /** Une écriture de 30 ms : la manette garde les trois quarts du temps pour ses commandes. */
    @Test fun ecritureLenteEspacee() {
        run(0..2_000L, took = 30) { if (it % 16 == 0L) RumbleOrder((it / 16 % 100).toInt() + 1, 0, -1) else null }
        assertTrue("${played.size}", played.size * 30 * 4 <= 2_800)
    }

    /** Les vibrations d'une console, 60 ms toutes les 10 ms : jamais coupées entre deux ordres. */
    @Test fun vibrationsDeConsoleContinues() {
        run(0..1_000L) { if (it % 10 == 0L) RumbleOrder(80, 80, 60) else null }
        played.zipWithNext { (a, o), (b, _) -> assertTrue("$a → $b", b - a <= o.durationMs) }
    }

    /** L'arrêt passe devant l'écart entre deux ordres, et rien ne le remplace. */
    @Test fun arretPrioritaire() {
        run(0..10L) { if (it == 0L) RumbleOrder(200, 0, -1) else null }
        q.stopAll()
        q.put(1, RumbleOrder(90, 0, -1), 60)
        run(11..11L) { null }
        assertEquals(11L to true, played.last().let { it.first to it.second.off })
        assertNull(q.next(200).waitMs)
        // Rien ne vibrait : rien à écrire.
        q.stopAll()
        assertNull(q.next(300).order)
    }

    /** L'arrêt demandé pendant une écriture : juste après elle, sans attendre l'écart. */
    @Test fun arretPendantUneEcriture() {
        q.put(1, RumbleOrder(200, 0, -1), 60)
        assertEquals(200, q.next(0).order!!.large)
        q.stopAll()
        q.written(1, 30, 30)
        assertTrue(q.next(30).order!!.off)
    }

    /** Un coup plus court que l'écart, pendant une autre vibration : son départ, puis son arrêt. */
    @Test fun effetCourtJoue() {
        run(0..200L) { when (it) { 0L -> RumbleOrder(40, 0, -1); 10L -> RumbleOrder(255, 0, -1); 26L -> RumbleOrder(0, 0, -1); else -> null } }
        assertEquals(listOf(40, 255, 0), played.map { it.second.large })
    }

    /** Session fermée : même un ordre arrivé au même instant ne passe plus, jusqu'au retour. */
    @Test fun sessionFermee() {
        val seen = mutableListOf<String>()
        val g = RumbleGate { seen += "arrêt" }
        g.pass { seen += "1" }
        g.close()
        g.pass { seen += "2" }
        g.open()
        g.pass { seen += "3" }
        assertEquals(listOf("1", "arrêt", "3"), seen)
    }

    /** Une écriture bloquée ne retient jamais celui qui dépose l'ordre (le fil de kynput, qui tient le verrou des boutons). */
    @Test fun deposerNAttendJamaisLaManette() {
        val blocked = CountDownLatch(1)
        val started = CountDownLatch(1)
        val done = CountDownLatch(2)
        val orders = CopyOnWriteArrayList<RumbleOrder>()
        val w = RumbleWriter(now = { System.nanoTime() / 1_000_000 }) { _, o ->
            orders += o
            started.countDown()
            if (orders.size == 1) blocked.await(5, TimeUnit.SECONDS)
            done.countDown()
            true
        }
        w.post(1, RumbleOrder(10, 0, -1), 1)
        assertTrue(started.await(2, TimeUnit.SECONDS))
        val t = System.nanoTime()
        for (k in 11..200) w.post(1, RumbleOrder(k, 0, -1), 1)
        assertTrue((System.nanoTime() - t) / 1_000_000 < 200)
        blocked.countDown()
        assertTrue(done.await(5, TimeUnit.SECONDS))
        assertEquals(listOf(10, 200), orders.map { it.large })
    }
}
