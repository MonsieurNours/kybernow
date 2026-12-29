package fr.leslignesclaires.kybernow

import android.hardware.BatteryState
import fr.leslignesclaires.kybernow.model.Gamepads
import fr.leslignesclaires.kybernow.model.LightOrders
import fr.leslignesclaires.kybernow.model.PadExtras
import fr.leslignesclaires.kybernow.model.SensorWishes
import fr.leslignesclaires.kybernow.session.PadRouter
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

    /** Arrière-plan ou focus perdu : la manette ne tourne plus dans le jeu, sans que l'ordinateur ait à le redemander. */
    @Test
    fun capteurs_eteints_hors_de_l_app() {
        val w = SensorWishes()
        w.want(4, true)
        w.want(5, true)
        assertEquals(setOf(4, 5), w.on())
        w.awake = false
        assertTrue(w.on().isEmpty())
        w.want(5, false)
        w.want(6, true)
        assertTrue("demandés pendant l'absence : pas avant le retour", w.on().isEmpty())
        w.awake = true
        assertEquals(setOf(4, 6), w.on())
    }

    @Test
    fun batterie_d_android() {
        assertEquals(55 to false, PadExtras.charge(true, 0.55f, BatteryState.STATUS_DISCHARGING))
        assertEquals(100 to true, PadExtras.charge(true, 1f, BatteryState.STATUS_FULL))
        assertEquals(20 to true, PadExtras.charge(true, 0.2f, BatteryState.STATUS_CHARGING))
        assertEquals("absente", null, PadExtras.charge(false, 0.5f, BatteryState.STATUS_UNKNOWN))
        assertEquals("inconnue", null, PadExtras.charge(true, Float.NaN, BatteryState.STATUS_UNKNOWN))
    }

    @Test
    fun une_manette_partie_est_oubliee() {
        fun pad(id: Int) = Gamepads.onScreenPad(0).copy(deviceId = id, onScreen = false)
        assertEquals(setOf(7), PadRouter.gone(setOf(4, 7), listOf(pad(4), pad(9))))
        assertTrue(PadRouter.gone(setOf(4), listOf(pad(4))).isEmpty())
        assertEquals(setOf(4), PadRouter.gone(setOf(4), emptyList()))
        // Revenue sous un autre numéro à la même place : à suivre de nouveau. La même, ou une nouvelle place : non.
        assertEquals(listOf(9), PadRouter.renumbered(mapOf(pad(9).slot to 4), listOf(pad(9))).map { it.deviceId })
        assertTrue(PadRouter.renumbered(mapOf(pad(4).slot to 4), listOf(pad(4))).isEmpty())
        assertTrue(PadRouter.renumbered(emptyMap(), listOf(pad(4))).isEmpty())
    }

    @Test
    fun une_telecommande_n_est_pas_un_clavier() {
        val full = android.view.InputDevice.KEYBOARD_TYPE_ALPHABETIC
        assertTrue(fr.leslignesclaires.kybernow.model.realKeyboard(false, full))
        assertEquals("par HDMI ou depuis un téléphone", false, fr.leslignesclaires.kybernow.model.realKeyboard(true, full))
        assertEquals(false, fr.leslignesclaires.kybernow.model.realKeyboard(false, android.view.InputDevice.KEYBOARD_TYPE_NON_ALPHABETIC))
        assertEquals(false, fr.leslignesclaires.kybernow.model.realKeyboard(null))
    }
}
