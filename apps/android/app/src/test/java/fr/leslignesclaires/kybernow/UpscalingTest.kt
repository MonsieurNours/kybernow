package fr.leslignesclaires.kybernow

import android.app.Application
import android.content.Context
import android.content.Intent
import android.os.BatteryManager
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.requestFocus
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.model.DecoderInfo
import fr.leslignesclaires.kybernow.model.Decoders
import fr.leslignesclaires.kybernow.model.Host
import fr.leslignesclaires.kybernow.model.HostSettings
import fr.leslignesclaires.kybernow.model.Profile
import fr.leslignesclaires.kybernow.model.Screen
import fr.leslignesclaires.kybernow.model.ScreenMode
import fr.leslignesclaires.kybernow.model.HdrState
import fr.leslignesclaires.kybernow.model.SyncedKeys
import fr.leslignesclaires.kybernow.model.Upscaling
import fr.leslignesclaires.kybernow.session.SessionUi
import fr.leslignesclaires.kybernow.session.bar.PicturePanel
import fr.leslignesclaires.kybernow.ui.AppFrame
import fr.leslignesclaires.kybernow.ui.HostStatus
import fr.leslignesclaires.kybernow.ui.cristal.Appearance
import fr.leslignesclaires.kybernow.ui.settings.HostSettingsActions
import fr.leslignesclaires.kybernow.ui.settings.HostSettingsContent
import fr.leslignesclaires.kybernow.ui.settings.HostSettingsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** « Agrandir l'image à la taille de l'écran » (docs/agrandissement.md) : ce qu'Android ajoute à la règle du cœur. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = Application::class, qualifiers = "fr-w411dp-h891dp-port-xxhdpi")
class UpscalingTest {
    @get:Rule val rule = createAndroidComposeRule<androidx.activity.ComponentActivity>()

    @Before fun fakeCore() = FakeCore.install()
    @After fun realCore() = FakeCore.reset()

    private val agrandir = "Agrandir l’image à la taille de l’écran"
    private var set by mutableStateOf(HostSettings())

    private fun settings(form: FormFactor, width: Int, height: Int, hdr: HdrState = HdrState.HIDDEN) {
        val mode = ScreenMode(1, width, height, 60)
        val hevc = DecoderInfo("hevc", 4096, 2160, true)
        rule.setContent {
            if (form == FormFactor.TV) androidx.compose.ui.platform.LocalInputModeManager.current.requestInputMode(androidx.compose.ui.input.InputMode.Keyboard)
            AppFrame(form, Appearance.DARK) {
                HostSettingsContent(
                    HostSettingsState(Host("a", "Atelier", "192.168.1.20", 41234, "sha256:ab", "m", settings = set), HostStatus(true), Screen(mode, listOf(mode), false, false), Decoders(hevc, null, null, false), "https://192.168.1.20:41234/", hdr = hdr),
                    HostSettingsActions({ f -> set = f(set) }, { _, _ -> }, {}, {}, { _, _ -> }, {}, {}, {}, {}), "image",
                )
            }
        }
        rule.waitForIdle()
    }

    private fun power(plugged: Int, present: Boolean = true) = Intent(Intent.ACTION_BATTERY_CHANGED).putExtra(BatteryManager.EXTRA_PLUGGED, plugged).putExtra(BatteryManager.EXTRA_PRESENT, present)

    @Test
    fun le_choix_se_garde_a_trois_etats_sur_cet_appareil() {
        for (s in listOf(HostSettings(), HostSettings(upscale = true, sharpness = 75), HostSettings(upscale = false))) assertEquals(s, HostSettings.parse(JSONObject(s.json().toString())))
        assertNull(HostSettings.parse(JSONObject()).upscale)
        // Jamais envoyé aux autres appareils.
        assertNull(SyncedKeys.changed(HostSettings(), HostSettings(upscale = true, sharpness = 10), JSONObject()))
        // Le profil change, le choix reste.
        assertEquals(true, HostSettings(upscale = true).apply(Profile.MAX).upscale)
    }

    @Test
    fun sur_batterie() {
        assertTrue(Upscaling.onBattery(power(0)))
        assertFalse(Upscaling.onBattery(power(BatteryManager.BATTERY_PLUGGED_USB)))
        assertFalse("un boîtier", Upscaling.onBattery(power(0, present = false)))
        assertFalse(Upscaling.onBattery(null as Intent?))
        assertTrue(Upscaling.unplugged(Intent(Intent.ACTION_POWER_DISCONNECTED)))
        assertFalse(Upscaling.unplugged(Intent(Intent.ACTION_POWER_CONNECTED)))
    }

    @Test
    fun les_vrais_pixels() {
        val uhd = 3840 to 2160
        // Un boîtier dont l'interface est en 1080p sur une sortie en 4K ; une image en 4:3 y garde ses bandes.
        assertEquals(uhd, Upscaling.pixels(1920, 1080, 1920 to 1080, uhd))
        assertEquals(2880 to 2160, Upscaling.pixels(1440, 1080, 1920 to 1080, uhd))
        // Un téléphone tourné : le mode reste debout. Une fenêtre : ses pixels.
        assertEquals(1920 to 1080, Upscaling.pixels(1920, 1080, 2400 to 1080, 1080 to 2400))
        assertEquals(800 to 450, Upscaling.pixels(800, 450, 2560 to 1600, 2560 to 1600))
    }

    @Test
    fun un_telephone_n_est_pas_un_televiseur() {
        val c: Context = rule.activity
        assertFalse(Upscaling.television(c, null))
        // Un boîtier : Android TV, sans entrée HDMI.
        shadowOf(c.packageManager).setSystemFeature(android.content.pm.PackageManager.FEATURE_LEANBACK, true)
        assertFalse(Upscaling.television(c, null))
    }

    @Test
    fun les_reglages_disent_ce_que_l_ecran_y_gagne() {
        set = HostSettings(profile = Profile.DESKTOP, resolution = 720)
        rule.activity.sendStickyBroadcast(power(BatteryManager.BATTERY_PLUGGED_AC))
        settings(FormFactor.PHONE, 2400, 1080)
        rule.onNode(hasContentDescription(agrandir)).performScrollTo()
        rule.onNode(hasText("1600 × 720", substring = true)).assertExists()
        rule.onNode(hasContentDescription(agrandir)).performClick()
        rule.waitForIdle()
        assertEquals(false, set.upscale)
        rule.onNode(hasContentDescription(agrandir)).performClick()
        rule.waitForIdle()
        assertEquals(true, set.upscale)
    }

    @Test @Config(qualifiers = "fr-w960dp-h540dp-land-television-hdpi")
    fun un_boitier_qui_n_a_rien_a_agrandir_n_en_parle_pas() {
        settings(FormFactor.TV, 3840, 2160)
        rule.onNode(hasContentDescription(agrandir, substring = true)).assertDoesNotExist()
    }

    /** Une puce qui ne sait pas : pas d'interrupteur sans effet. */
    @Test
    fun une_puce_qui_ne_sait_pas_n_en_parle_pas() {
        FakeCore.upscales = false
        try {
            settings(FormFactor.PHONE, 2400, 1080)
            rule.onNode(hasContentDescription(agrandir)).assertDoesNotExist()
        } finally { FakeCore.upscales = true }
    }

    @Test
    fun rien_a_agrandir_se_dit_sans_exemple() {
        set = HostSettings(profile = Profile.DESKTOP, resolution = 1080)
        rule.activity.sendStickyBroadcast(power(BatteryManager.BATTERY_PLUGGED_AC))
        settings(FormFactor.PHONE, 1920, 1080)
        rule.onNode(hasText("Déjà la taille.")).assertExists()
    }

    private fun console(screen: Pair<Int, Int> = 2400 to 1080, hdr: Boolean = false) {
        rule.setContent {
            AppFrame(FormFactor.PHONE, Appearance.DARK) {
                fr.leslignesclaires.kybernow.ui.settings.ConsoleSettingsContent(
                    ps, fr.leslignesclaires.kybernow.playstation.PsStatus.ON, emptyList(), { f -> ps = f(ps) }, {}, {}, {}, null, start = "console.image", screen = screen, hdr = hdr,
                )
            }
        }
        rule.waitForIdle()
    }
    private var ps by mutableStateOf(fr.leslignesclaires.kybernow.playstation.PsConsole("c", "c", "PS5 du salon", "PS5", "", "", settings = """{"resolution":"p720","fps":60,"upscale":true,"sharpness":40}""", layout = "{}"))

    /** Allumé d'office pour une console, sans que ce soit un choix ; l'éteindre en est un. */
    @Test
    fun une_console_a_son_reglage() {
        rule.activity.sendStickyBroadcast(power(BatteryManager.BATTERY_PLUGGED_AC))
        assertNull(ps.upscale)
        console()
        rule.onNode(hasContentDescription(agrandir)).performScrollTo()
        rule.onNode(hasText("1280 × 720", substring = true)).assertExists()
        rule.onNode(hasContentDescription(agrandir)).performClick()
        rule.waitForIdle()
        assertEquals(false, ps.upscale)
        rule.onNode(hasContentDescription(agrandir)).performClick()
        rule.waitForIdle()
        assertEquals(true, ps.upscale)
        assertEquals(40, ps.sharpness)
    }

    private val enHdr = "En HDR, l’image reste étirée."

    private fun grisee() {
        rule.onNode(hasContentDescription(agrandir)).performScrollTo().assertIsNotEnabled()
        rule.onNode(hasText(enHdr)).assertExists()
        rule.onNode(hasContentDescription("Netteté")).assertDoesNotExist()
    }

    @Test
    fun une_console_en_hdr_dit_pourquoi() {
        console(hdr = true)
        grisee()
    }

    /** Le HDR est allumé d'office : la ligne se montre, grisée, avec sa raison. */
    @Test
    fun en_hdr_les_reglages_disent_pourquoi() {
        set = HostSettings(profile = Profile.DESKTOP, resolution = 720, hdr = true, upscale = true)
        settings(FormFactor.PHONE, 2400, 1080, HdrState(shown = true, available = true))
        grisee()
        set = set.copy(hdr = false)
        rule.waitForIdle()
        rule.onNode(hasContentDescription(agrandir)).assertIsEnabled()
        rule.onNode(hasText(enHdr)).assertDoesNotExist()
    }

    /** Une image déjà à la taille de l'écran n'est pas étirée. */
    @Test
    fun en_hdr_une_image_a_la_bonne_taille() {
        set = HostSettings(profile = Profile.DESKTOP, resolution = 1080, hdr = true)
        settings(FormFactor.PHONE, 1920, 1080, HdrState(shown = true, available = true))
        rule.onNode(hasText("Déjà la taille.")).assertExists()
        rule.onNode(hasText(enHdr)).assertDoesNotExist()
    }

    @Test @Config(qualifiers = "fr-w960dp-h540dp-land-television-hdpi")
    fun en_hdr_un_boitier_dit_pourquoi() {
        set = HostSettings(profile = Profile.DESKTOP, resolution = 1080, hdr = true)
        settings(FormFactor.TV, 3840, 2160, HdrState(shown = true, available = true))
        rule.onNode(hasContentDescription(agrandir, substring = true)).requestFocus().assertIsFocused().assertIsNotEnabled()
        rule.waitForIdle()
        rule.onNode(hasText(enHdr, substring = true)).assertExists()
    }

    @Test
    fun le_panneau_suit_la_session() {
        val state = fr.leslignesclaires.kybernow.session.SessionState(rule.activity, fr.leslignesclaires.kybernow.model.Gamepads(rule.activity))
        val asked = ArrayList<Boolean>()
        val ui = SessionUi("Atelier", false, state, object : fr.leslignesclaires.kybernow.session.SessionActions by SeenActions() {
            override fun setUpscale(on: Boolean) { asked += on }
        }).apply { settings = HostSettings(upscale = true) }
        rule.setContent { AppFrame(FormFactor.PHONE, Appearance.DARK) { PicturePanel(ui) } }
        // La puce ne sait pas, ou un invité : rien.
        rule.onNode(hasContentDescription(agrandir)).assertDoesNotExist()
        state.upscale.value = Upscaling.View(on = true, help = "De 1280 × 720 aux 2400 × 1080 de cet écran.", cut = false, worth = true)
        rule.onNode(hasText("De 1280 × 720", substring = true)).assertExists()
        rule.onNode(hasContentDescription(agrandir)).performClick()
        assertEquals(listOf(false), asked)
        // En HDR : grisé, avec sa raison, sans « Netteté ».
        state.upscale.value = Upscaling.View(on = false, help = enHdr, cut = false, worth = true, hdr = true)
        rule.onNode(hasText(enHdr)).assertExists()
        rule.onNode(hasContentDescription(agrandir)).assertIsNotEnabled()
        rule.onNode(hasContentDescription("Netteté")).assertDoesNotExist()
        // Coupé tout seul : l'interrupteur le montre, et le rallumer se demande, même si « allumé » était déjà choisi.
        state.upscale.value = Upscaling.View(on = false, help = "Coupé tout seul.", cut = true, worth = true)
        rule.onNode(hasText("Coupé tout seul.")).assertExists()
        rule.onNode(hasContentDescription(agrandir)).performClick()
        assertEquals(listOf(false, true), asked)
    }

    @Test
    fun la_page_ouverte_en_session_dit_la_coupure_et_rallume() {
        set = HostSettings(profile = Profile.DESKTOP, resolution = 720, upscale = true)
        val view = kotlinx.coroutines.flow.MutableStateFlow<Upscaling.View?>(Upscaling.View(on = false, help = "Coupé tout seul.", cut = true, worth = true))
        var again = 0
        Upscaling.live = Upscaling.Live("a", view) { again++; view.value = Upscaling.View(on = true, help = "", cut = false, worth = true) }
        try {
            settings(FormFactor.PHONE, 2400, 1080)
            rule.onNode(hasContentDescription(agrandir)).performScrollTo()
            rule.onNode(hasText("Coupé tout seul.")).assertExists()
            rule.onNode(hasContentDescription(agrandir)).performClick()
            rule.waitForIdle()
            assertEquals(1, again)
            assertEquals(true, set.upscale)
            rule.onNode(hasText("Coupé tout seul.")).assertDoesNotExist()
        } finally { Upscaling.live = null }
    }
}
