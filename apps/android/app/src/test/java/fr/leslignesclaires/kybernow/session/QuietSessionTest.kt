package fr.leslignesclaires.kybernow.session

import android.app.Application
import androidx.compose.runtime.Recomposer
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.test.core.app.ApplicationProvider
import fr.leslignesclaires.kybernow.FakeCore
import fr.leslignesclaires.kybernow.FullSession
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

/**
 * Pendant une session, l'image a l'écran pour elle : tant que rien n'est à montrer, les mesures qui arrivent chaque
 * seconde ne recomposent rien et l'interface n'a aucun élément.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = Application::class, qualifiers = "fr-w914dp-h411dp-land-xxhdpi")
class QuietSessionTest {
    @get:Rule val rule = createComposeRule()

    @Before fun fakeCore() = FakeCore.install()

    @After fun realCore() = FakeCore.reset()

    private fun changes() = Recomposer.runningRecomposers.value.sumOf { it.changeCount }

    private fun seconds(ui: SessionUi) = repeat(5) { i ->
        rule.runOnIdle { ui.state.second.value = ui.state.second.value!!.copy(latencyMs = 8.0 + i, mbps = 200.0 + i); ui.state.history.value = ui.state.history.value.drop(1) + ui.state.second.value!! }
        rule.waitForIdle()
    }

    private fun run(tv: Boolean) {
        val ui = FullSession(ApplicationProvider.getApplicationContext(), true, tv).plainHost { menuOpen = false; barOpen = false; overlaid = false }
        rule.setContent { SessionOverlay(ui) }
        rule.waitForIdle()
        val before = changes()
        seconds(ui)
        assertEquals("recompositions, rien à l'écran", 0L, changes() - before)
        // Le menu ouvert, elles se voient : l'essai mesure bien quelque chose.
        rule.runOnIdle { ui.overlaid = true; if (tv) ui.menuOpen = true else ui.barOpen = true }
        rule.onNodeWithText("Image").assertExists()
        val open = changes()
        seconds(ui)
        assertTrue(changes() > open)
    }

    @Test fun telephone() = run(false)

    @Test fun television() = run(true)
}
