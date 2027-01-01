package fr.leslignesclaires.kybernow

import android.view.InputDevice
import fr.leslignesclaires.kybernow.session.LowLatencyWifi
import fr.leslignesclaires.kybernow.session.PadTimes
import fr.leslignesclaires.kybernow.session.PadTrial
import fr.leslignesclaires.kybernow.session.VsyncClock
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Le retard des manettes (docs/latence-manettes.md) : lecture immédiate, verrou Wi-Fi, mesures, essai. */
class PadLatencyTest {
    /** Le même appel règle manettes et souris capturée : demander la souris ne doit pas rendre les manettes à l'attente. */
    @Test fun lectureImmediateDesManettesMemeAvecLaSouris() {
        for (mouse in listOf(false, true)) assertTrue(PadTimes.sources(mouse) and InputDevice.SOURCE_JOYSTICK and InputDevice.SOURCE_CLASS_MASK != 0)
        assertTrue(PadTimes.sources(true) and InputDevice.SOURCE_MOUSE_RELATIVE and InputDevice.SOURCE_CLASS_MASK != 0)
    }

    /** Par câble seul, le verrou ne sert à rien ; dans le doute (VPN, réseau inconnu), il est gardé comme avant. */
    @Test fun verrouWifiSeulementSansCable() {
        assertFalse(LowLatencyWifi.useful(ethernet = true, wifi = false))
        assertTrue(LowLatencyWifi.useful(ethernet = false, wifi = true))
        assertTrue(LowLatencyWifi.useful(ethernet = true, wifi = true))
        assertTrue(LowLatencyWifi.useful(ethernet = false, wifi = false))
    }

    /** Rien n'est coupé sans avoir été choisi, dans aucun APK d'essai ; hors d'un essai, rien à choisir. */
    @Test fun essaiToujoursNormalAuDepart() {
        assertNull(PadTrial.start(""))
        for (name in listOf("3 image et manettes", "manettes", "autre")) {
            val t = PadTrial.start(name)!!
            assertTrue(t.wifiLock && t.rumble)
        }
        val round = generateSequence(PadTrial.NORMAL) { it.next() }.take(5).toList()
        assertEquals(listOf(PadTrial.NORMAL, PadTrial.A, PadTrial.B, PadTrial.C, PadTrial.NORMAL), round)
        assertEquals(4, round.take(4).map { it.wifiLock to it.rumble }.toSet().size)
    }

    /** Le calcul ne retient ni une commande ni une vibration : le verrou est rendu avant qu'il ne commence. */
    @Test fun leCalculSeFaitHorsDuVerrou() {
        lateinit var p: PadTimes
        val held = mutableListOf<Boolean>()
        p = PadTimes(copied = { held += Thread.holdsLock(p) })
        repeat(50) { p.add(0, 1.0 + it, 2.0 + it) }
        p.last()
        assertEquals(listOf(false), held)
    }

    /** Ce que coûte un appui et sa vibration, 7 500 mesures en mémoire et un calcul en cours : toutes gardées, aucune série écartée. */
    @Test fun mesurerCoutePeu() {
        val p = PadTimes()
        repeat(7_500) { val now = p.clock(); p.add(now.toLong() - it % 97, now, now + 1); p.read(8L * it + 1); p.rumbleWritten(3) }
        assertEquals("de quoi calculer", 7_500, p.last()!!.events)
        val stop = java.util.concurrent.atomic.AtomicBoolean()
        val reader = Thread { while (!stop.get()) p.last() }.apply { start() }
        val costs = (1..1_200).map {
            val t = System.nanoTime()
            val now = p.clock(); p.add(now.toLong(), now, now); p.read(60_000L + 8 * it); p.rumbleAsked(); p.rumbleWritten(3)
            (System.nanoTime() - t) / 1e6
        }.sorted()
        stop.set(true)
        reader.join()
        assertTrue("${costs[900]} ms au 75e centile", costs[900] < 0.5)
    }

    /** 59,94 annoncé 60 : la période vraie ; une mesure sans rapport avec l'écran : rien. */
    @Test fun periodeDeLEcran() {
        val period = 1e9 / 59.94
        assertEquals(period, VsyncClock.period((period * 60).toLong(), 60f)!!, 1.0)
        assertNull(VsyncClock.period((1e9 / 50 * 7).toLong(), 60f))
        assertNull(VsyncClock.period(0, 60f))
        assertNull(VsyncClock.period(1_000_000_000, 0f))
    }

    /** Un stick qui tourne, lu toutes les 8 ms, avec deux trous ; une pause n'en est pas un. */
    @Test fun trousEntreDeuxLectures() {
        val t = 10_000.0
        val p = PadTimes { t }
        var at = 1L
        repeat(100) { i ->
            at += when (i) { 40 -> 60; 70 -> 200; 90 -> 5_000; else -> 8 }
            p.read(at)
        }
        p.add(1, 9_999.0, 9_999.0)
        val m = p.last()!!
        assertEquals(8.0, m.every!!, 1e-6)
        assertEquals(2, m.gaps)
        p.clear()
        assertNull(p.last())
    }

    @Test fun mesuresDesTrenteDernieresSecondes() {
        var t = 1_000.0
        val p = PadTimes { t }
        assertNull(p.last())
        // 100 événements attendus 1 à 100 ms ; l'envoi prend 0,5 ms.
        for (k in 1..100) p.add(1_000, 1_000.0 + k, 1_000.5 + k)
        repeat(60) { p.rumbleAsked() }
        repeat(10) { p.rumbleWritten(it.toLong()) }
        t = 1_200.0
        val m = p.last()!!
        assertEquals(51.0, m.wait, 1e-6)
        assertEquals(96.0, m.waitP95, 1e-6)
        assertEquals(0.5, m.send, 1e-6)
        assertEquals(100, m.events)
        assertEquals(2.0, m.rumbleAsked, 1e-6)
        assertEquals(1 / 3.0, m.rumbleWritten, 1e-6)
        assertEquals(9, m.longestWrite)
        assertNull(m.every)
        t = 40_000.0
        assertNull(p.last())
    }

    @Test fun bandeDuWifi() {
        assertEquals(listOf("2,4 GHz", "5 GHz", "6 GHz", "(bande inconnue)"), listOf(2437, 5500, 6115, -1).map(PadTimes::band))
    }
}
