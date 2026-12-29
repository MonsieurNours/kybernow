package fr.leslignesclaires.kybernow

import android.app.Application
import android.graphics.Bitmap
import android.graphics.Color
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.createAndroidComposeRule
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
    @get:Rule val rule = createAndroidComposeRule<androidx.activity.ComponentActivity>()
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
                .put("favourite", i == 1).put("when", "Hier").put("drawn", JSONObject().put("initials", n.take(2).uppercase()).put("from", "#8A5A1B").put("to", "#3D260A")).apply { if (i % 4 != 3) put("path", cover(i)) })
        }
    }).apply { if (resume) put("resume", "t0") })

    private fun state() = HomeState(listOf(host), "a", mapOf("a" to HostStatus(true)), emptyMap(), emptyList(), screen, decoders, titles = mapOf("a" to titles()))

    private fun home(form: FormFactor, name: String, change: (HomeState) -> HomeState = { it }) {
        val state = change(state())
        show(form) { state }
        rule.onRoot().captureRoboImage("build/titres/$name.png")
    }

    private fun show(form: FormFactor, state: () -> HomeState) {
        val actions = HomeActions(
            {}, { _, _ -> }, { asked += "connecter" }, {}, {}, {}, {}, {}, { asked += "réveiller" }, openTitle = { _, t -> asked += "ouvrir $t" }, dropTitle = { asked += "oublier" }, favourite = { _, t -> asked += "favori $t" },
            borrowTitle = { _, t -> asked += "emprunter $t" }, friendShown = { asked += "apps de l'ami" },
        )
        // Le dessin natif de Robolectric se charge d'abord sur le fil principal : depuis un autre, la machine virtuelle s'arrête.
        android.graphics.BitmapFactory.decodeFile(cover(0))
        rule.setContent { KnTheme(form, motion = false) { HomeContent(state(), actions) } }
        settle()
    }

    /** Les jaquettes se lisent hors du fil de l'interface ; puis la demi-seconde sans appui passe. */
    private fun settle() { repeat(20) { rule.waitForIdle(); Thread.sleep(20) }; later() }
    private fun later() { rule.waitForIdle(); android.os.SystemClock.setCurrentTimeMillis(android.os.SystemClock.uptimeMillis() + 600) }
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
        later()
        title("Col de Minuit, Epic Games").performClick()
        assertEquals(listOf("ouvrir t2"), asked)
    }

    @Test fun un_invite_voit_sans_ouvrir() {
        home(FormFactor.PHONE, "invite") { it.copy(titles = mapOf("a" to titles(launch = false, resume = false))) }
        title("Valrouge").assertExists()
        rule.onNodeWithText("Atelier vous montre ses jeux et ses apps.").assertExists()
        assertEquals(0, clickable("Valrouge") + clickable("Cap Mistral"))
        rule.onAllNodes(hasContentDescription("Reprendre", substring = true)).assertCountEquals(0)
        rule.onAllNodes(hasContentDescription("avori", substring = true)).assertCountEquals(0)
        rule.onNodeWithText("Tout voir").performClick()
        later()
        rule.onRoot().captureRoboImage("build/titres/invite-tout.png")
        assertEquals(0, clickable("Navigateur"))
        rule.onNodeWithText("10 titres").assertExists()
    }

    @Test fun eteint_le_titre_choisi_attend() {
        home(FormFactor.PHONE, "eteint") { it.copy(status = mapOf("a" to HostStatus(false)), planned = TitleStore.Planned("a", "t0", "Valrouge", 0)) }
        rule.onNodeWithText("Valrouge\u00a0s’ouvrira quand Atelier répondra.").assertExists()
        rule.onNodeWithText("Ne plus attendre").performClick()
        assertEquals(listOf("oublier"), asked)
    }

    private val lent = mapOf("a" to fr.leslignesclaires.kybernow.core.LendView.parse(JSONObject("""{"enabled":true,"state":"lent","borrower":{"name":"Léa","since":1,"connected":true}}"""))!!)

    private fun prete(form: FormFactor, name: String) {
        home(form, name) { it.copy(lend = lent) }
        title("Valrouge").assertExists()
        rule.onNodeWithText("Reprenez l’ordinateur pour ouvrir un titre.").assertExists()
        rule.onAllNodesWithText("Tout voir").assertCountEquals(0)
        rule.onAllNodes(hasContentDescription("Reprendre", substring = true)).assertCountEquals(0)
    }

    @Test fun prete_la_rangee_reste_sans_s_ouvrir() { prete(FormFactor.PHONE, "prete"); assertEquals(0, clickable("Valrouge")) }
    @Test @Config(qualifiers = "fr-w1280dp-h800dp-land-xhdpi") fun prete_tablette() { prete(FormFactor.TABLET, "prete-tablette"); assertEquals(0, clickable("Valrouge")) }
    @Test @Config(qualifiers = "fr-w960dp-h540dp-land-television-xhdpi") fun prete_tele() { prete(FormFactor.TV, "prete-tele"); title("Valrouge").performClick(); assertEquals(emptyList<String>(), asked) }
    @Test @Config(qualifiers = "fr-w844dp-h390dp-land-xhdpi") fun couche() { home(FormFactor.PHONE, "couche"); rule.onNodeWithText("Tout voir").assertExists() }

    /** Prêté pendant que « Tout voir » est ouvert : il se ferme, et ne revient pas quand l'ordinateur est rendu. */
    @Test fun tout_voir_ne_se_rouvre_pas() {
        var state by mutableStateOf(state())
        show(FormFactor.PHONE) { state }
        rule.onNodeWithText("Tout voir").performClick()
        rule.waitForIdle()
        rule.onNodeWithText("10 titres").assertExists()
        state = state.copy(lend = lent)
        rule.waitForIdle()
        state = state.copy(lend = emptyMap())
        rule.waitForIdle()
        rule.onAllNodesWithText("10 titres").assertCountEquals(0)
    }

    /** Deux titres affichés changent de place : chacun garde son image, même lue d'avance. */
    private fun permute(form: FormFactor, what: String) {
        val all = titles(resume = false)
        fun order(vararg first: Int) = all.copy(titles = first.map { all.titles[it] } + all.titles.filterIndexed { i, _ -> i !in first })
        var state by mutableStateOf(state().copy(titles = mapOf("a" to order(1, 2))))
        show(form) { state }
        fun seen(n: String): Int {
            val at = rule.onAllNodes(hasContentDescription(n, substring = true)).onFirst().fetchSemanticsNode().boundsInWindow
            val view = rule.activity.window.decorView
            val page = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
            rule.runOnUiThread { view.draw(android.graphics.Canvas(page)) }
            return page.getPixel(at.center.x.toInt(), (at.top + at.height / 3).toInt())
        }
        fun own(i: Int) = Color.HSVToColor(floatArrayOf(i * 47f % 360, 0.6f, 0.7f))
        fun near(a: Int, b: Int) = listOf(16, 8, 0).all { kotlin.math.abs((a shr it and 255) - (b shr it and 255)) < 12 }
        for (o in listOf(order(1, 2), order(2, 1), order(1, 2), order(2, 1, 4))) {
            state = state.copy(titles = mapOf("a" to o))
            // Sans attendre la lecture : ni avant, ni après, l'image d'un autre.
            repeat(2) { n ->
                for ((name, i) in listOf("Cap Mistral" to 1, "Col de Minuit" to 2)) { val c = seen(name); assertTrue("$what, $name : ${Integer.toHexString(c)}", near(c, own(i))) }
                if (n == 0) settle()
            }
        }
    }

    @Test fun permuter_telephone() = permute(FormFactor.PHONE, "téléphone")
    @Test @Config(qualifiers = "fr-w1280dp-h800dp-land-xhdpi") fun permuter_tablette() = permute(FormFactor.TABLET, "tablette")
    @Test @Config(qualifiers = "fr-w960dp-h540dp-land-television-xhdpi") fun permuter_tele() = permute(FormFactor.TV, "télé")

    /** La rangée change d'ordre sous le doigt : l'appui parti avant de le voir n'ouvre rien. */
    @Test fun la_liste_change_sous_le_doigt() {
        val all = titles(resume = false)
        var state by mutableStateOf(state().copy(titles = mapOf("a" to all)))
        show(FormFactor.PHONE) { state }
        state = state.copy(titles = mapOf("a" to all.copy(titles = all.titles.reversed())))
        rule.waitForIdle()
        title("Navigateur").performClick()
        rule.waitForIdle()
        assertEquals(emptyList<String>(), asked)
        later()
        title("Navigateur").performClick()
        rule.waitForIdle()
        assertEquals(listOf("ouvrir t9"), asked)
    }

    /** Un double appui sur « Tout voir » n'ouvre pas le titre qui arrive sous le doigt. */
    @Test @Config(qualifiers = "fr-w1280dp-h800dp-land-xhdpi") fun double_appui_sur_tout_voir() {
        val state = state()
        show(FormFactor.TABLET) { state }
        rule.onNodeWithText("Tout voir").performClick()
        rule.waitForIdle()
        title("Col de Minuit, Epic Games").performClick()
        rule.waitForIdle()
        assertEquals(emptyList<String>(), asked)
        later()
        title("Col de Minuit, Epic Games").performClick()
        rule.waitForIdle()
        assertEquals(listOf("ouvrir t2"), asked)
    }

    /** Un favori refusé pendant que « Tout voir » est ouvert : l'avis est au-dessus de la liste. */
    @Test fun favori_refuse_devant_tout_voir() {
        var state by mutableStateOf(state())
        show(FormFactor.PHONE) { state }
        rule.onNodeWithText("Tout voir").performClick()
        rule.waitForIdle()
        state = state.copy(said = fr.leslignesclaires.kybernow.ui.home.TitleSaid.Refused("Refusé par l’ordinateur."))
        rule.waitForIdle()
        rule.onRoot().captureRoboImage("build/titres/favori-refuse.png")
        val order = generateSequence(rule.onRoot().fetchSemanticsNode()) { null }.first().let { r -> buildList { fun walk(n: androidx.compose.ui.semantics.SemanticsNode) { add(name(n)); n.children.forEach(::walk) }; walk(r) } }
        assertTrue(order.toString(), order.indexOfLast { it == "Refusé par l’ordinateur." } > order.indexOfLast { it.startsWith("Navigateur") })
    }

    private fun name(n: androidx.compose.ui.semantics.SemanticsNode) = n.config.getOrNull(SemanticsProperties.ContentDescription)?.joinToString() ?: n.config.getOrNull(SemanticsProperties.Text)?.joinToString("") { it.text } ?: ""

    @Test @Config(qualifiers = "fr-w1280dp-h800dp-land-xhdpi") fun tablette() {
        home(FormFactor.TABLET, "tablette")
        rule.onNodeWithText("Tout voir").performClick()
        rule.waitForIdle()
        rule.onRoot().captureRoboImage("build/titres/tablette-tout.png")
        later()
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
