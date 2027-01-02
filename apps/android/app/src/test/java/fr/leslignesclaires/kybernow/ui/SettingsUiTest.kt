package fr.leslignesclaires.kybernow.ui

import android.app.Application
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.test.isFocused
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.test.core.app.ApplicationProvider
import fr.leslignesclaires.kybernow.FakeCore
import fr.leslignesclaires.kybernow.core.ComputerRights
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.model.AutoStep
import fr.leslignesclaires.kybernow.model.DecoderInfo
import fr.leslignesclaires.kybernow.model.Decoders
import fr.leslignesclaires.kybernow.model.Host
import fr.leslignesclaires.kybernow.model.HostSettings
import fr.leslignesclaires.kybernow.model.Screen
import fr.leslignesclaires.kybernow.model.ScreenMode
import fr.leslignesclaires.kybernow.ui.cristal.Appearance
import fr.leslignesclaires.kybernow.ui.settings.ComputerModel
import fr.leslignesclaires.kybernow.ui.settings.HostSettingsActions
import fr.leslignesclaires.kybernow.ui.settings.HostSettingsContent
import fr.leslignesclaires.kybernow.ui.settings.HostSettingsState
import kotlinx.coroutines.MainScope
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** Les réglages de la 0.90 : la liste, la recherche, les droits, et la télécommande (rubrique, réglage, décision). */
@OptIn(androidx.compose.ui.test.ExperimentalTestApi::class)
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = Application::class, qualifiers = "fr-w411dp-h891dp-port-xxhdpi")
class SettingsUiTest {
    @get:Rule val rule = createAndroidComposeRule<androidx.activity.ComponentActivity>()

    @Before fun fakeCore() = FakeCore.install()

    @After fun realCore() = FakeCore.reset()

    private var set = HostSettings()
    private var back = 0

    private var test by androidx.compose.runtime.mutableStateOf<AutoTestState?>(null)
    private var applied = 0
    private var stopped = 0

    private fun show(form: FormFactor, online: Boolean = true, rights: ComputerRights? = ComputerRights("open"), json: String? = "{\"screen\":{\"trigger\":\"apps\",\"on_mode_change\":\"follow\",\"hdr\":\"auto\"},\"awake\":{\"session\":true}}") {
        ApplicationProvider.getApplicationContext<Application>()
        val mode = ScreenMode(1, 1920, 1080, 60)
        val hevc = DecoderInfo("hevc", 4096, 2160, true)
        val computer = ComputerModel(MainScope()) { null }.apply { all = json?.let(::JSONObject) }
        rule.setContent {
            // Une télécommande : rien ne se touche.
            if (form == FormFactor.TV) LocalInputModeManager.current.requestInputMode(InputMode.Keyboard)
            AppFrame(form, Appearance.DARK) {
                HostSettingsContent(
                    HostSettingsState(Host("a", "Atelier", "192.168.1.20", 41234, "sha256:ab", "m", settings = set), HostStatus(online), Screen(mode, listOf(mode), false, false), Decoders(hevc, hevc, null, true), "https://192.168.1.20:41234/", test = test),
                    HostSettingsActions({ f -> set = f(set) }, { _, _ -> }, {}, {}, { _, _ -> }, {}, {}, {}, { back++ }, applyTest = { applied++; test = null }, cancelTest = { stopped++; test = null }), computer = computer, rights = rights,
                )
            }
        }
    }

    @Test
    fun au_telephone_la_liste_ouvre_une_page_et_retour_y_revient() {
        show(FormFactor.PHONE)
        rule.onNodeWithText("Ce téléphone").assertExists()
        rule.onNodeWithContentDescription("Connexion").performClick()
        rule.onNodeWithText("Se reconnecter après une coupure").performScrollTo().performClick()
        assertEquals(false, set.reconnect)
        rule.onNodeWithText("Atelier").performClick()
        rule.onNodeWithText("Ce téléphone").assertExists()
    }

    @Test
    fun image_montre_d_abord_les_profils_et_ce_qu_ils_changent() {
        show(FormFactor.PHONE)
        rule.onNodeWithContentDescription("Image").performClick()
        rule.onNodeWithText("Ce que ça change").assertExists()
        rule.onNodeWithText("Pour jouer avec le moins de délai possible.").assertExists()
    }

    /** Le texte net se choisit ; ce que le profil donne déjà n'est pas une retouche. */
    @Test
    fun le_texte_net_se_choisit_quel_que_soit_le_profil() {
        set = HostSettings()
        show(FormFactor.PHONE)
        rule.onNodeWithContentDescription("Image").performClick()
        rule.onNodeWithText("Texte net").performScrollTo().performClick()
        assertEquals(true, set.sharp)
        assertTrue(set.custom)
        assertEquals(null, set.apply(fr.leslignesclaires.kybernow.model.Profile.DESKTOP).sharp)
        assertEquals(null, set.withSharp(false, byProfile = false).sharp)
        assertEquals(false, HostSettings(profile = fr.leslignesclaires.kybernow.model.Profile.DESKTOP).withSharp(false, byProfile = true).sharp)
        assertEquals(set, HostSettings.parse(set.json()))
    }

    @Test
    fun la_recherche_comprend_les_mots_des_habitues() {
        show(FormFactor.PHONE)
        rule.onNode(hasContentDescription("Rechercher un réglage")).performTextInput("bitrate")
        rule.onNodeWithText("Débit").assertExists()
        rule.onNodeWithText("Débit").performClick()
        rule.onNodeWithText("Choisi par le profil").assertExists()
    }

    @Test
    fun sans_le_droit_les_rubriques_de_l_ordinateur_restent_et_disent_pourquoi() {
        show(FormFactor.PHONE, rights = ComputerRights("not_trusted", "Demandez ce droit dans Admin."))
        rule.onNode(hasContentDescription("Écrans et son", substring = true)).performScrollTo().performClick()
        rule.onNodeWithText("Demandez ce droit dans Admin.").assertExists()
        rule.onAllNodesWithText("Permettre le HDR").fetchSemanticsNodes().let { assertTrue(it.isEmpty()) }
    }

    @Test
    fun une_rubrique_que_la_station_ne_connait_pas_n_est_pas_montree() {
        show(FormFactor.PHONE)
        rule.onNode(hasContentDescription("Écrans et son")).assertExists()
        assertTrue(rule.onAllNodes(hasContentDescription("Prêt")).fetchSemanticsNodes().isEmpty())
    }

    private fun key(k: Key) { rule.onNode(isFocused()).performKeyInput { pressKey(k) }; rule.waitForIdle() }

    @Test @Config(qualifiers = "fr-w960dp-h540dp-land-television-hdpi")
    fun a_la_tele_rubrique_reglage_decision() {
        show(FormFactor.TV)
        rule.onNodeWithContentDescription("Image").assertIsFocused()
        key(Key.DirectionCenter)
        rule.onNodeWithContentDescription("Profil, Jeu").assertIsFocused()
        key(Key.DirectionDown)
        key(Key.DirectionDown)
        key(Key.DirectionCenter)
        // Le débit : droite l'augmente, OK le garde et revient à la liste.
        rule.onNode(hasContentDescription("Mbit/s", substring = true) and !hasContentDescription("Débit", substring = true)).assertIsFocused()
        val before = set.mbps
        key(Key.DirectionRight)
        assertEquals("rien avant de valider", before, set.mbps)
        key(Key.DirectionCenter)
        assertTrue("${set.mbps}", set.mbps > 0)
        rule.onNode(isFocused() and hasContentDescription("Débit", substring = true)).assertExists()
    }

    @Test @Config(qualifiers = "fr-w960dp-h540dp-land-television-hdpi")
    fun a_la_tele_le_test_se_suit_dans_la_page_puis_ses_reglages_sont_pris() {
        show(FormFactor.TV)
        val steps = listOf(AutoStep("link", "Liaison", AutoStep.State.DONE, "Câble"), AutoStep("rtt", "Latence au repos", AutoStep.State.RUNNING, null), AutoStep("rate", "Débit", AutoStep.State.WAITING, null))
        test = AutoTestState("a", "Atelier", steps)
        rule.waitForIdle()
        rule.onNodeWithText("Test en cours…").assertExists()
        rule.onNodeWithText("2 / 3").assertExists()
        rule.onNodeWithText("Latence au repos").assertExists()
        rule.runOnUiThread { rule.activity.onBackPressedDispatcher.onBackPressed() }
        rule.waitForIdle()
        assertEquals("Retour arrête le test", 1, stopped)
        rule.onNodeWithText("Test en cours…").assertDoesNotExist()
        test = AutoTestState("a", "Atelier", steps, result = "{}")
        rule.waitForIdle()
        assertEquals(1, applied)
        rule.onNodeWithText("Choisi par le test, à l’instant.").assertExists()
    }

    /** L'ordinateur ne répond pas : la page qui s'ouvre avec le focus n'efface pas le message ; bouger, si. */
    @Test @Config(qualifiers = "fr-w960dp-h540dp-land-television-hdpi")
    fun a_la_tele_l_echec_du_test_reste_a_l_ecran() {
        show(FormFactor.TV)
        test = AutoTestState("a", "Atelier", emptyList(), error = "Le test n’a pas pu joindre Atelier.")
        rule.waitForIdle()
        rule.onNodeWithText("Le test n’a pas pu joindre Atelier.").assertExists()
        assertEquals(0, stopped)
        key(Key.DirectionDown)
        assertEquals(1, stopped)
    }
}
