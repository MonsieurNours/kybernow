package fr.leslignesclaires.kybernow.ui

import android.app.Application
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.isFocused
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.pressKey
import fr.leslignesclaires.kybernow.FakeCore
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.core.HomeTitles
import fr.leslignesclaires.kybernow.model.DecoderInfo
import fr.leslignesclaires.kybernow.model.Decoders
import fr.leslignesclaires.kybernow.model.Host
import fr.leslignesclaires.kybernow.model.Screen
import fr.leslignesclaires.kybernow.model.ScreenMode
import fr.leslignesclaires.kybernow.ui.home.HomeActions
import fr.leslignesclaires.kybernow.ui.home.HomeContent
import fr.leslignesclaires.kybernow.ui.home.HomeState
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** Les jeux et les apps à la télécommande, avec de vraies touches : le focus reste où on l'a mis. */
@OptIn(androidx.compose.ui.test.ExperimentalTestApi::class)
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = Application::class, qualifiers = "fr-w960dp-h540dp-land-television-xhdpi")
class TitlesRemoteTest {
    @get:Rule val rule = createAndroidComposeRule<androidx.activity.ComponentActivity>()
    private val asked = mutableListOf<String>()

    @Before fun fakeCore() = FakeCore.install()
    @After fun realCore() = FakeCore.reset()

    /** Quarante titres : les pairs de Steam, les autres d'Epic Games ; « Zinnia » tous les huit. */
    private fun titles(launch: Boolean = true, order: List<Int> = (0..39).toList(), star: Int? = null) = HomeTitles.of(JSONObject().put("shelf", "ready").put("can_launch", launch).put("titles", JSONArray().apply {
        for (i in order) put(JSONObject().put("id", "t$i").put("name", (if (i % 8 == 3) "Zinnia " else "Titre ") + i).put("game", true).put("source", if (i % 2 == 0) "steam" else "epic").put("source_text", if (i % 2 == 0) "Steam" else "Epic Games").put("favourite", i == star))
    }))
    private var state by mutableStateOf(HomeState(
        listOf(Host("a", "Atelier", "192.168.1.20", 41234, "sha256:ab", "m")), "a", mapOf("a" to HostStatus(true)), emptyMap(), emptyList(),
        Screen(ScreenMode(1, 3840, 2160, 60), listOf(ScreenMode(1, 3840, 2160, 60)), true, false), Decoders(DecoderInfo("avc", 4096, 2160, true), DecoderInfo("hevc", 4096, 2160, true), null, true), titles = mapOf("a" to titles()),
    ))

    private fun home() {
        val actions = HomeActions({}, { _, _ -> }, { asked += "connecter" }, {}, {}, {}, {}, {}, {}, openTitle = { _, t -> asked += "ouvrir $t" }, favourite = { _, t -> asked += "favori $t" })
        rule.setContent {
            LocalInputModeManager.current.requestInputMode(InputMode.Keyboard)
            KnTheme(FormFactor.TV, motion = false) { HomeContent(state, actions) }
        }
        later()
    }
    private fun later() { rule.waitForIdle(); android.os.SystemClock.setCurrentTimeMillis(android.os.SystemClock.uptimeMillis() + 600) }
    private fun name(n: SemanticsNode): String = n.config.getOrNull(SemanticsProperties.ContentDescription)?.joinToString() ?: n.config.getOrNull(SemanticsProperties.Text)?.joinToString("") { it.text } ?: n.children.joinToString(" ") { name(it) }
    private fun at() = rule.onAllNodes(isFocused()).fetchSemanticsNodes().joinToString { name(it) }.trim()
    private fun press(k: Key, times: Int = 1) = repeat(times) { rule.onNode(isFocused()).performKeyInput { pressKey(k) }; rule.waitForIdle() }

    /** De l'ouverture de l'accueil à « Tout voir », au bout de la rangée. */
    private fun all() {
        repeat(6) { if (!at().startsWith("Titre") && !at().startsWith("Zinnia")) press(Key.DirectionDown) }
        repeat(12) { if (at() != "Tout voir") press(Key.DirectionRight) }
        assertEquals("Tout voir", at())
        press(Key.DirectionCenter)
        rule.waitForIdle()
    }

    @Test fun descendre_et_remonter() {
        home(); all()
        assertEquals("Titre 0", at())
        press(Key.DirectionRight, 2)
        val down = (1..4).map { press(Key.DirectionDown); at() }
        assertEquals(listOf("Titre 10", "Titre 18", "Titre 26", "Titre 34"), down)
        // La première jaquette revient à l'écran : elle ne reprend pas le focus.
        val up = (1..4).map { press(Key.DirectionUp); at() }
        assertEquals(listOf("Titre 26", "Titre 18", "Titre 10", "Titre 2"), up)
    }

    @Test fun taper_deux_lettres() {
        home(); all()
        repeat(4) { if (rule.onAllNodes(isFocused()).fetchSemanticsNodes().none { n -> SemanticsProperties.EditableText in n.config }) press(Key.DirectionUp) }
        for (l in listOf("z", "i")) {
            rule.onAllNodes(hasSetTextAction() and isFocused())[0].performTextInput(l)
            rule.waitForIdle()
            assertEquals("après « $l »", "Rechercher un jeu ou une app", at())
        }
        // Plus rien, puis de nouveau des titres : on tape toujours.
        rule.onAllNodes(hasSetTextAction() and isFocused())[0].performTextInput("q")
        rule.waitForIdle()
        assertEquals("Rechercher un jeu ou une app", at())
    }

    @Test fun changer_de_filtre() {
        home(); all()
        press(Key.DirectionUp)
        repeat(4) { if (at() != "Epic Games" && at() != "Epic") press(Key.DirectionRight) }
        val chip = at()
        press(Key.DirectionCenter)
        assertEquals(chip, at())
        press(Key.DirectionDown)
        assertEquals("un titre d'Epic", 1, (at().substringAfter(' ').toIntOrNull() ?: 0) % 2)
        // La liste change toute seule : le focus ne bouge pas.
        press(Key.DirectionRight)
        val here = at()
        state = state.copy(titles = mapOf("a" to titles(order = (0..39).toList().minus(39))))
        rule.waitForIdle()
        assertEquals(here, at())
    }

    @Test fun ok_deux_fois_sur_tout_voir_n_ouvre_rien() {
        home(); all()
        press(Key.DirectionCenter)
        assertEquals(emptyList<String>(), asked)
        assertEquals("Titre 0", at())
        later()
        press(Key.DirectionCenter)
        assertEquals(listOf("ouvrir t0"), asked)
    }

    @Test fun un_invite_garde_la_fenetre() {
        state = state.copy(titles = mapOf("a" to titles(launch = false)))
        home(); all()
        later()
        press(Key.DirectionRight)
        press(Key.DirectionCenter)
        assertEquals(emptyList<String>(), asked)
        assertEquals("Titre 1", at())
    }

    @Test fun un_titre_qui_change_de_place_garde_le_focus() {
        home()
        repeat(6) { if (!at().startsWith("Titre")) press(Key.DirectionDown) }
        repeat(9) { if (at() != "Titre 4") press(if ((at().substringAfter(' ').toIntOrNull() ?: 99) > 4) Key.DirectionLeft else Key.DirectionRight) }
        assertEquals("Titre 4", at())
        state = state.copy(titles = mapOf("a" to titles(order = listOf(4) + (0..39).minus(4), star = 4)))
        rule.waitForIdle()
        assertEquals("Titre 4, Favori", at())
        press(Key.DirectionCenter)
        assertEquals("tout de suite, rien", emptyList<String>(), asked)
        later()
        press(Key.DirectionCenter)
        assertEquals(listOf("ouvrir t4"), asked)
    }
}
