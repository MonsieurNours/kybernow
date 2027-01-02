package fr.leslignesclaires.kybernow

import android.app.Application
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.core.app.ApplicationProvider
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.model.MobileData
import fr.leslignesclaires.kybernow.ui.AppFrame
import fr.leslignesclaires.kybernow.ui.KnTheme
import fr.leslignesclaires.kybernow.ui.MobileQuestion
import fr.leslignesclaires.kybernow.ui.cristal.Appearance
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowNetworkCapabilities

/** Sessions en données mobiles : la même règle et les mêmes mots que l'iPhone. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = Application::class, qualifiers = "fr-w411dp-h891dp-xxhdpi")
class MobileDataTest {
    @get:Rule val rule = createComposeRule()
    private val context get() = ApplicationProvider.getApplicationContext<Application>()

    private fun net(vararg transports: Int, free: Boolean): NetworkCapabilities = ShadowNetworkCapabilities.newInstance().also { c ->
        transports.forEach { shadowOf(c).addTransportType(it) }
        if (free) shadowOf(c).addCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED) else shadowOf(c).removeCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED)
    }

    @Test fun le_forfait_paie_le_mobile_et_le_partage_de_connexion() {
        assertTrue(MobileData.paid(net(NetworkCapabilities.TRANSPORT_CELLULAR, free = false)))
        assertTrue("forfait illimité, mais mobile", MobileData.paid(net(NetworkCapabilities.TRANSPORT_CELLULAR, free = true)))
        assertTrue("partage de connexion", MobileData.paid(net(NetworkCapabilities.TRANSPORT_WIFI, free = false)))
        assertFalse(MobileData.paid(net(NetworkCapabilities.TRANSPORT_WIFI, free = true)))
        assertFalse(MobileData.paid(net(NetworkCapabilities.TRANSPORT_ETHERNET, free = false)))
        assertFalse("sans réseau", MobileData.paid(null))
        // Un VPN dont l'app ne dit rien est « compté », quel que soit le réseau dessous.
        assertFalse("VPN sur un Wi-Fi ordinaire", MobileData.paid(net(NetworkCapabilities.TRANSPORT_VPN, NetworkCapabilities.TRANSPORT_WIFI, free = false)))
        assertFalse("VPN qui ne montre rien dessous", MobileData.paid(net(NetworkCapabilities.TRANSPORT_VPN, free = false)))
        assertTrue("VPN sur le réseau mobile", MobileData.paid(net(NetworkCapabilities.TRANSPORT_VPN, NetworkCapabilities.TRANSPORT_CELLULAR, free = true)))
    }

    @Test fun toujours_autoriser_ne_demande_plus() {
        val cm = context.getSystemService(ConnectivityManager::class.java)
        shadowOf(cm).setNetworkCapabilities(cm.activeNetwork, net(NetworkCapabilities.TRANSPORT_CELLULAR, free = false))
        val d = MobileData(context)
        assertTrue("coupé d'office", d.asks())
        d.set(true)
        assertFalse(d.asks()); assertFalse("gardé", MobileData(context).asks())
        d.set(false)
    }

    @Test fun le_debit_dit_ce_qu_il_coute() {
        fun plain(mbps: Int) = MobileData.cost(context, mbps).replace('\u00a0', ' ').replace('\u202f', ' ')
        assertEquals("En données mobiles : environ 9,0 Go par heure à ce débit.", plain(20))
        assertTrue(plain(90).contains("environ 41 Go par heure, et des images perdues"))
    }

    /** La page des réglages reste ouverte quand on quitte le Wi-Fi : le coût suit. */
    @Test fun le_cout_suit_le_reseau() {
        val cm = context.getSystemService(ConnectivityManager::class.java)
        val seen = mutableListOf<Boolean>()
        shadowOf(cm).setNetworkCapabilities(cm.activeNetwork, net(NetworkCapabilities.TRANSPORT_WIFI, free = true))
        rule.setContent { val on = MobileData.cellular(); androidx.compose.runtime.SideEffect { seen += on } }
        rule.waitForIdle()
        for (t in listOf(NetworkCapabilities.TRANSPORT_CELLULAR, NetworkCapabilities.TRANSPORT_WIFI)) {
            rule.runOnUiThread { shadowOf(cm).networkCallbacks.forEach { it.onCapabilitiesChanged(cm.activeNetwork!!, net(t, free = false)) } }
            rule.waitForIdle()
        }
        assertEquals(listOf(false, true, false), seen)
    }

    @Test fun la_question_ouvre_ou_non() {
        val said = mutableListOf<String>()
        rule.setContent { KnTheme(FormFactor.PHONE, motion = false) { AppFrame(FormFactor.PHONE, Appearance.DARK) { MobileQuestion(true, { said += "annuler" }) { said += if (it) "toujours" else "une fois" } } } }
        rule.onNodeWithText("Une session peut consommer plusieurs gigaoctets par heure sur votre forfait.").assertExists()
        for (b in listOf("Se connecter", "Toujours autoriser", "Annuler")) rule.onNodeWithText(b).performClick()
        assertEquals(listOf("une fois", "toujours", "annuler"), said)
    }
}
