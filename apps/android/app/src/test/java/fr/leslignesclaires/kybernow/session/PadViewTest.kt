package fr.leslignesclaires.kybernow.session

import android.app.Application
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.test.core.app.ApplicationProvider
import fr.leslignesclaires.kybernow.FakeCore
import fr.leslignesclaires.kybernow.FullSession
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.model.Gamepad
import fr.leslignesclaires.kybernow.model.HostSettings
import fr.leslignesclaires.kybernow.model.PadChoice
import fr.leslignesclaires.kybernow.model.PadView
import fr.leslignesclaires.kybernow.session.bar.Panel
import fr.leslignesclaires.kybernow.ui.KnTheme
import kotlinx.coroutines.flow.MutableStateFlow
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** « Manette vue par les jeux » (docs/dualsense.md) : le choix gardé, donné en session, et ce que l'app en dit. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = Application::class, qualifiers = "fr-w914dp-h411dp-land-xxhdpi")
class PadViewTest {
    @get:Rule val rule = createComposeRule()

    @Before fun fakeCore() = FakeCore.install()
    @After fun realCore() = FakeCore.reset()

    private fun view(json: String) = HostSettings.parse(JSONObject(json)).padView

    @Test
    fun les_deux_anciens_choix_sont_repris() {
        assertEquals("d'office", PadView.AUTO, view("{}"))
        assertEquals("Xbox 360", PadView.AUTO, view("""{"xbox360":true}"""))
        assertEquals("Fidèle", PadView.ASIS, view("""{"xbox360":false}"""))
        assertEquals("la nouvelle clé l'emporte", PadView.XBOX, view("""{"xbox360":false,"padView":"xbox"}"""))
        assertEquals("clé inconnue", PadView.ASIS, view("""{"xbox360":false,"padView":"autre"}"""))
        assertEquals("Fidèle se coche comme DualSense", PadView.DUALSENSE, PadView.shown(PadView.ASIS))
    }

    @Test
    fun une_app_d_avant_relit_l_ancienne_cle() {
        for ((v, xbox) in listOf(PadView.AUTO to true, PadView.XBOX to true, PadView.DUALSENSE to false, PadView.ASIS to false)) {
            val o = HostSettings(padView = v).json()
            assertEquals(v, xbox, o.getBoolean("xbox360"))
            assertEquals(v, HostSettings.parse(o).padView)
        }
    }

    private val pads = listOf(Gamepad(1, "a", "Manette de Léa", 0x054C, 0x0CE6, 2, 47, 0, false))
    private fun said(seen: String, features: String) = """{"view":"auto","dualsense":true,"pads":[{"id":0,"seen":$seen,"features":[$features]}]}"""

    /** Le panneau « Commandes », la manette dépliée ; [core] : ce que rend le cœur ; ce que la personne a choisi. */
    private fun open(core: () -> String?, start: String = PadView.AUTO): List<String> {
        val chosen = mutableListOf<String>()
        lateinit var ui: SessionUi
        val inner = FullSession(ApplicationProvider.getApplicationContext<Application>(), true, false).plainHost()
        val actions = object : SessionActions by inner.actions {
            override fun padChoice() = core()
            override fun change(f: (HostSettings) -> HostSettings) { ui.settings = f(ui.settings!!); chosen += ui.settings!!.padView }
        }
        ui = SessionUi("Atelier", false, inner.state, actions, computerName = "Atelier").apply {
            passageDone = true
            settings = HostSettings(padView = start)
            state.shownPads = MutableStateFlow(pads)
            barOpen = true
            panel = Panel.CONTROLS
        }
        rule.setContent { KnTheme(FormFactor.PHONE, motion = false) { SessionOverlay(ui) } }
        rule.waitForIdle()
        rule.onNodeWithText("Manette de Léa").performScrollTo().performClick()
        rule.mainClock.advanceTimeBy(1500)
        rule.waitForIdle()
        return chosen
    }

    @Test
    fun trois_choix_donnes_tout_de_suite_en_session() {
        val chosen = open({ said("\"dualsense\"", "") })
        for (n in listOf("Xbox", "DualSense")) rule.onNode(hasText(n) and hasClickAction()).performScrollTo().performClick()
        assertEquals(listOf(PadView.XBOX, PadView.DUALSENSE), chosen)
        rule.onAllNodesWithText("prochaine connexion", substring = true).assertCountEquals(0)
    }

    /** Un « Fidèle » d'avant se coche « DualSense » : l'appuyer le choisit pour de bon. */
    @Test
    fun un_ancien_fidele_choisit_dualsense() {
        val chosen = open({ said("\"dualshock4\"", "") }, start = PadView.ASIS)
        rule.onNode(hasText("DualSense") and hasClickAction()).performScrollTo().performClick()
        assertEquals(listOf(PadView.DUALSENSE), chosen)
        rule.onNode(hasText("DualSense") and hasClickAction()).performClick()
        assertEquals("déjà choisie : rien ne repart", 1, chosen.size)
    }

    @Test
    fun la_liste_est_celle_du_coeur_avec_ses_refus() {
        open({ said("\"xbox\"", """{"key":"gyroscope","works":false,"why":"xbox"},{"key":"lightbar","works":false,"why":"computer"},{"key":"touchpad","works":true,"why":null}""") })
        rule.onNodeWithText("Vue par les jeux\u00A0: Xbox", substring = true).assertExists()
        rule.onNodeWithText("Gyroscope (pas en Xbox) · Lumière (pas sur cet ordinateur) · Pavé tactile").assertExists()
        // Rien de ce que le cœur ne dit pas.
        rule.onAllNodesWithText("Gâchettes adaptatives", substring = true).assertCountEquals(0)
    }

    @Test
    fun une_station_muette_ne_promet_rien() {
        open({ said("null", """{"key":"gyroscope","works":false,"why":"computer"}""") })
        rule.onAllNodesWithText("Vue par les jeux", substring = true).assertCountEquals(0)
        rule.onAllNodesWithText("Gyroscope", substring = true).assertCountEquals(0)
    }

    @Test
    fun reponse_du_coeur_illisible() {
        for (j in listOf(null, "", "{}", """{"pads":[{}]}""")) assertNull(PadChoice.parse(j))
        assertNull(PadChoice.parse(said("null", ""))!!.pads.getValue(0).model)
    }
}
