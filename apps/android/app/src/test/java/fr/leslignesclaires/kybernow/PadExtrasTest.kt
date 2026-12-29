package fr.leslignesclaires.kybernow

import fr.leslignesclaires.kybernow.model.LightOrders
import fr.leslignesclaires.kybernow.model.PadExtras
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Une manette au-delà de ses touches (docs/dualsense.md) : ce qui se calcule sans manette. */
class PadExtrasTest {
    @Test
    fun ce_que_la_manette_a() {
        assertEquals("une manette Xbox n'a que des touches", 0, PadExtras.features(motion = false, light = false))
        assertEquals(1 or 64, PadExtras.features(motion = true, light = false))
        assertEquals(1 or 8 or 64, PadExtras.features(motion = true, light = true))
    }

    @Test
    fun seule_la_derniere_couleur_part() {
        val orders = LightOrders()
        assertTrue("le fil est à réveiller", orders.put(4, 0xFF0000))
        assertFalse(orders.put(4, 0x00FF00))
        assertFalse(orders.put(5, PadExtras.RELEASE))
        assertEquals(mapOf(4 to 0x00FF00, 5 to PadExtras.RELEASE), orders.take())
        assertTrue(orders.take().isEmpty())
        assertTrue(orders.put(4, 0))
    }
}
