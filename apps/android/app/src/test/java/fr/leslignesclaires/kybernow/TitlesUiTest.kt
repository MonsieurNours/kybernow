package fr.leslignesclaires.kybernow

import android.app.Application
import android.graphics.Bitmap
import android.graphics.Color
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import com.github.takahirom.roborazzi.captureRoboImage
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.core.HomeTitles
import fr.leslignesclaires.kybernow.model.DecoderInfo
import fr.leslignesclaires.kybernow.model.Decoders
import fr.leslignesclaires.kybernow.model.Host
import fr.leslignesclaires.kybernow.model.Screen
import fr.leslignesclaires.kybernow.model.ScreenMode
import fr.leslignesclaires.kybernow.model.TitleStore
import fr.leslignesclaires.kybernow.ui.HostStatus
import fr.leslignesclaires.kybernow.ui.KnTheme
import fr.leslignesclaires.kybernow.ui.home.HomeActions
import fr.leslignesclaires.kybernow.ui.home.HomeContent
import fr.leslignesclaires.kybernow.ui.home.HomeState
import java.io.File
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** Les jeux et les apps à l'accueil, au doigt et à la télécommande ; captures dans `build/titres/`. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = Application::class, qualifiers = "fr-w390dp-h844dp-port-xhdpi")
class TitlesUiTest {
    @get:Rule val rule = createComposeRule()
    private val asked = mutableListOf<String>()
    private val screen = Screen(ScreenMode(1, 3840, 2160, 60), listOf(ScreenMode(1, 3840, 2160, 60)), true, false)
    private val decoders = Decoders(DecoderInfo("avc", 4096, 2160, true), DecoderInfo("hevc", 4096, 2160, true), null, true)
    private val host = Host("a", "Atelier", "192.168.1.20", 41234, "sha256:ab", "m")

    /** Une jaquette de couleur, écrite sur le disque comme le fait le cœur. */
    private fun cover(n: Int): String {
        val f = File.createTempFile("jaquette$n", ".png")
        Bitmap.createBitmap(200, 300, Bitmap.Config.ARGB_8888).apply { eraseColor(Color.HSVToColor(floatArrayOf(n * 47f % 360, 0.6f, 0.7f))) }.compress(Bitmap.CompressFormat.PNG, 100, f.outputStream())
        return f.path
    }

    private fun titles(launch: Boolean = true, resume: Boolean = true, shelf: String = "ready") = HomeTitles.of(JSONObject().put("shelf", shelf).put("can_launch", launch).put("titles", JSONArray().apply {
        val names = listOf("Valrouge", "Cap Mistral", "Col de Minuit", "Quinconce", "Potager & Cie", "Rue Cobalt", "Petite Citadelle", "Profondeur 300", "La Veilleuse", "Navigateur")
        names.forEachIndexed { i, n ->
            put(JSONObject().put("id", "t$i").put("name", n).put("game", i != 9).put("source", if (i == 9) "app" else if (i % 3 == 2) "epic" else "steam").put("source_text", if (i == 9) "Apps" else if (i % 3 == 2) "Epic Games" else "Steam")
                .put("favourite", i == 1).put("when", "Hier").put("drawn", JSONObject().put("initials", n.take(2).uppercase()).put("tint", i)).apply { if (i % 4 != 3) put("path", cover(i)) })
        }
    }).apply { if (resume) put("resume", "t0") })

    private fun home(form: FormFactor, name: String, change: (HomeState) -> HomeState = { it }) {
        val state = change(HomeState(listOf(host), "a", mapOf("a" to HostStatus(true)), emptyMap(), emptyList(), screen, decoders, titles = mapOf("a" to titles())))
        val actions = HomeActions(
            {}, { _, _ -> }, { asked += "connecter" }, {}, {}, {}, {}, {}, { asked += "réveiller" }, openTitle = { _, t -> asked += "ouvrir $t" }, dropTitle = { asked += "oublier" }, favourite = { _, t -> asked += "favori $t" },
            borrowTitle = { _, t -> asked += "emprunter $t" }, friendShown = { asked += "apps de l'ami" },
        )
        // Le dessin natif de Robolectric se charge d'abord sur le fil principal : depuis un autre, la machine virtuelle s'arrête.
        android.graphics.BitmapFactory.decodeFile(cover(0))
        rule.setContent { KnTheme(form, motion = false) { HomeContent(state, actions) } }
        // Les jaquettes se lisent hors du fil de l'interface.
        repeat(20) { rule.waitForIdle(); Thread.sleep(20) }
        rule.onRoot().captureRoboImage("build/titres/$name.png")
    }
    private fun title(n: String) = rule.onAllNodes(hasContentDescription(n, substring = true)).onFirst()
    private fun clickable(n: String) = rule.onAllNodes(hasContentDescription(n, substring = true) and hasClickAction()).fetchSemanticsNodes().size

    @Test fun telephone() {
        home(FormFactor.PHONE, "telephone")
        title("Reprendre, Valrouge").performClick()
        title("Cap Mistral").performTouchInput { longClick() }
        assertEquals(listOf("ouvrir t0", "favori t1"), asked)
    }

    @Test fun tout_voir() {
        home(FormFactor.PHONE, "tout-voir-ferme")
        rule.onNodeWithText("Tout voir").performClick()
        rule.waitForIdle()
        rule.onRoot().captureRoboImage("build/titres/telephone-tout.png")
        rule.onAllNodes(hasSetTextAction()).onFirst().performTextInput("CÔL")
        rule.onNodeWithText("1 titre").assertExists()
        title("Col de Minuit, Epic Games").performClick()
        assertEquals(listOf("ouvrir t2"), asked)
    }

    @Test fun un_invite_voit_sans_ouvrir() {
        home(FormFactor.PHONE, "invite") { it.copy(titles = mapOf("a" to titles(launch = false, resume = false))) }
        title("Valrouge").assertExists()
        assertEquals(0, clickable("Valrouge") + clickable("Cap Mistral"))
        rule.onAllNodesWithText("Tout voir").assertCountEquals(0)
        rule.onAllNodes(hasContentDescription("Reprendre", substring = true)).assertCountEquals(0)
        rule.onAllNodes(hasContentDescription("avori", substring = true)).assertCountEquals(0)
    }

    @Test fun eteint_le_titre_choisi_attend() {
        home(FormFactor.PHONE, "eteint") { it.copy(status = mapOf("a" to HostStatus(false)), planned = TitleStore.Planned("a", "t0", "Valrouge", 0)) }
        rule.onNodeWithText("Valrouge\u00a0s’ouvrira quand Atelier répondra.").assertExists()
        rule.onNodeWithText("Ne plus attendre").performClick()
        assertEquals(listOf("oublier"), asked)
    }

    @Test fun prete_pas_de_rangee() {
        home(FormFactor.PHONE, "prete") { it.copy(lend = mapOf("a" to fr.leslignesclaires.kybernow.core.LendView.parse(JSONObject("""{"enabled":true,"state":"lent","borrower":{"name":"Léa","since":1,"connected":true}}"""))!!)) }
        rule.onAllNodes(hasContentDescription("Valrouge", substring = true)).assertCountEquals(0)
    }

    @Test @Config(qualifiers = "fr-w1280dp-h800dp-land-xhdpi") fun tablette() {
        home(FormFactor.TABLET, "tablette")
        rule.onNodeWithText("Tout voir").performClick()
        rule.waitForIdle()
        rule.onRoot().captureRoboImage("build/titres/tablette-tout.png")
        title("Mettre Col de Minuit").performClick()
        assertEquals(listOf("favori t2"), asked)
    }

    @Test @Config(qualifiers = "fr-w960dp-h540dp-land-television-xhdpi") fun tele() {
        home(FormFactor.TV, "tele")
        title("Reprendre, Valrouge").performClick()
        assertEquals(listOf("ouvrir t0"), asked)
        rule.onNodeWithText("Tout voir").performClick()
        rule.waitForIdle()
        rule.onRoot().captureRoboImage("build/titres/tele-tout.png")
        assertTrue(clickable("Potager & Cie") > 0)
    }
}
