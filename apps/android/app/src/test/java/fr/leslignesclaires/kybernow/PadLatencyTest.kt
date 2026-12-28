package fr.leslignesclaires.kybernow

import android.view.InputDevice
import fr.leslignesclaires.kybernow.model.RumbleFilter
import fr.leslignesclaires.kybernow.session.LowLatencyWifi
import fr.leslignesclaires.kybernow.session.PadTimes
import fr.leslignesclaires.kybernow.session.WifiTrial
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Le retard des manettes (docs/latence-manettes.md) : lecture immédiate, vibrations, verrou Wi-Fi, mesures. */
class PadLatencyTest {
    /** Le même appel règle manettes et souris capturée : demander la souris ne doit pas rendre les manettes à l'attente. */
    @Test fun lectureImmediateDesManettesMemeAvecLaSouris() {
        for (mouse in listOf(false, true)) assertTrue(PadTimes.sources(mouse) and InputDevice.SOURCE_JOYSTICK and InputDevice.SOURCE_CLASS_MASK != 0)
        assertTrue(PadTimes.sources(true) and InputDevice.SOURCE_MOUSE_RELATIVE and InputDevice.SOURCE_CLASS_MASK != 0)
    }

    /** Un jeu qui répète le même ordre 60 fois par seconde : un seul départ, renouvelé avant la fin des 5 secondes. */
    @Test fun vibrationsRepeteesNonRenvoyees() {
        val f = RumbleFilter()
        val sent = (0 until 600).count { f.changes(1, 100, 0, -1, it * 1000L / 60) }
        assertEquals(3, sent)
        assertTrue(f.changes(1, 0, 0, -1, 10_100))
        assertEquals(0, (0 until 600).count { f.changes(1, 0, 0, -1, 10_100L + it * 16) })
        // Une autre intensité, une autre manette, un ordre avec sa durée : toujours envoyés.
        assertTrue(f.changes(1, 100, 1, -1, 20_000))
        assertTrue(f.changes(2, 100, 1, -1, 20_000))
        assertTrue(f.changes(2, 100, 1, 600, 20_001))
        assertTrue(f.changes(2, 100, 1, 600, 20_002))
        // Sans durée après une courte : elle doit durer.
        assertTrue(f.changes(2, 100, 1, -1, 20_003))
    }

    /** Par câble seul, le verrou ne sert à rien ; dans le doute (VPN, réseau inconnu), il est gardé comme avant. */
    @Test fun verrouWifiSeulementSansCable() {
        assertFalse(LowLatencyWifi.useful(ethernet = true, wifi = false))
        assertTrue(LowLatencyWifi.useful(ethernet = false, wifi = true))
        assertTrue(LowLatencyWifi.useful(ethernet = true, wifi = true))
        assertTrue(LowLatencyWifi.useful(ethernet = false, wifi = false))
    }

    @Test fun essaiEnAveugleAlterne() {
        for (a in listOf(true, false)) {
            assertEquals(WifiTrial("A", a), WifiTrial.side(0, a))
            assertEquals(WifiTrial("B", !a), WifiTrial.side(1, a))
            assertEquals(WifiTrial("A", a), WifiTrial.side(2, a))
        }
    }

    @Test fun mesuresDesTrenteDernieresSecondes() {
        var t = 1_000.0
        val p = PadTimes { t }
        assertNull(p.last())
        // 100 événements attendus 1 à 100 ms ; l'envoi prend 0,5 ms.
        for (k in 1..100) p.add(1_000, 1_000.0 + k, 1_000.5 + k)
        repeat(60) { p.rumble(it % 6 == 0) }
        t = 1_200.0
        val m = p.last()!!
        assertEquals(51.0, m.wait, 1e-6)
        assertEquals(96.0, m.waitP95, 1e-6)
        assertEquals(0.5, m.send, 1e-6)
        assertEquals(100, m.events)
        assertEquals(2.0, m.rumbleAsked, 1e-6)
        assertEquals(1 / 3.0, m.rumblePlayed, 1e-6)
        t = 40_000.0
        assertNull(p.last())
    }

    @Test fun bandeDuWifi() {
        assertEquals(listOf("2,4 GHz", "5 GHz", "6 GHz", "(bande inconnue)"), listOf(2437, 5500, 6115, -1).map(PadTimes::band))
    }
}
