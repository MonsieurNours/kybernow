package fr.leslignesclaires.kybernow

import android.view.InputDevice
import fr.leslignesclaires.kybernow.session.LowLatencyWifi
import fr.leslignesclaires.kybernow.session.PadTimes
import fr.leslignesclaires.kybernow.session.PadTrial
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

    /** Les quatre côtés sont tous là, quel que soit le tirage. */
    @Test fun essaiEnAveugle() {
        for (order in listOf("0123", "3102")) {
            val sides = PadTrial.sides(order)
            assertEquals("ABCD", sides.joinToString("") { it.letter })
            assertEquals(4, sides.map { it.wifiLock to it.rumble }.toSet().size)
        }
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
