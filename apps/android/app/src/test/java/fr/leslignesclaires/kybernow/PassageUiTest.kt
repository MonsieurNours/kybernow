package fr.leslignesclaires.kybernow

import android.app.Application
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.SideEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.unit.dp
import androidx.test.core.app.ApplicationProvider
import com.github.takahirom.roborazzi.captureRoboImage
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.core.Near
import fr.leslignesclaires.kybernow.core.NearAsk
import fr.leslignesclaires.kybernow.core.NearCall
import fr.leslignesclaires.kybernow.core.NearListener
import fr.leslignesclaires.kybernow.core.NearPlace
import fr.leslignesclaires.kybernow.core.NearRequest
import fr.leslignesclaires.kybernow.core.NearSession
import fr.leslignesclaires.kybernow.core.NearWhat
import fr.leslignesclaires.kybernow.core.NearWho
import fr.leslignesclaires.kybernow.model.DecoderInfo
import fr.leslignesclaires.kybernow.model.Decoders
import fr.leslignesclaires.kybernow.model.Host
import fr.leslignesclaires.kybernow.model.NearCenter
import fr.leslignesclaires.kybernow.model.NearComputer
import fr.leslignesclaires.kybernow.model.NearWaiting
import fr.leslignesclaires.kybernow.model.Screen
import fr.leslignesclaires.kybernow.model.ScreenMode
import fr.leslignesclaires.kybernow.session.Ended
import fr.leslignesclaires.kybernow.session.ProblemActions
import fr.leslignesclaires.kybernow.session.ProblemState
import fr.leslignesclaires.kybernow.session.SessionOverlay
import fr.leslignesclaires.kybernow.session.SessionUi
import fr.leslignesclaires.kybernow.session.bar.AddDisplay
import fr.leslignesclaires.kybernow.session.bar.LocalEm
import fr.leslignesclaires.kybernow.session.bar.SessionNear
import fr.leslignesclaires.kybernow.session.endSession
import fr.leslignesclaires.kybernow.session.letsSleep
import fr.leslignesclaires.kybernow.session.sessionProblem
import fr.leslignesclaires.kybernow.ui.AppFrame
import fr.leslignesclaires.kybernow.ui.HostStatus
import fr.leslignesclaires.kybernow.ui.KnTheme
import fr.leslignesclaires.kybernow.ui.connection.Problem
import fr.leslignesclaires.kybernow.ui.cristal.Appearance
import fr.leslignesclaires.kybernow.ui.home.HomeActions
import fr.leslignesclaires.kybernow.ui.home.HomeContent
import fr.leslignesclaires.kybernow.ui.home.HomeState
import fr.leslignesclaires.kybernow.ui.near.NearPages
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

/** Une session passe d'un appareil à l'autre (docs/envoyer.md), à l'écran : l'accueil, la page du départ, les avis, le panneau. Captures dans `build/passage/`. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = Application::class, qualifiers = "fr-w390dp-h844dp-port-xhdpi")
@OptIn(androidx.compose.ui.test.ExperimentalTestApi::class)
class PassageUiTest {
    @get:Rule val rule = createAndroidComposeRule<androidx.activity.ComponentActivity>()
    private val real = Near.call
    private val words = JSONObject(File("../../core/src/i18n/fr.json").readText()).getJSONObject("near")
    private val calls = mutableListOf<Pair<String, Map<String, Any?>>>()
    private val fake: NearCall = { _, n, f ->
        calls += n to f
        Result.success(when (n) {
            "word" -> words.optString(f["key"] as String)
            "words" -> JSONArray(listOf("Continuer la session sur iPad ?", "L’image d’Atelier passera sur iPad. Rien ne se ferme sur l’ordinateur.", ""))
            "stops" -> JSONArray(listOf(words.getString("stops_share")))
            "end" -> (f["mine"] as JSONObject).let { m -> words.optString(if (m.getString("end") == "failed") "take_failed" else m.getString("end")).replace("{device}", m.getString("to_name")) }
            else -> null
        })
    }
    private var said: NearListener? = null
    private val waiting = object : NearWaiting {
        override fun start(computers: List<NearComputer>, hello: String, listener: NearListener): Long { said = listener; return 1 }
        override fun present(watch: Long, hello: String) {}
        override fun look(watch: Long, on: Boolean) {}
        override fun computers(watch: Long, computers: List<NearComputer>) {}
        override fun free(watch: Long) {}
    }
    private val center by lazy { NearCenter(CoroutineScope(Dispatchers.Unconfined), { "" }, {}, { 0 }, fake, waiting, Dispatchers.Unconfined).apply { start(listOf(NearComputer("a", "Atelier", "fp", null)), "{}") } }
    private fun news(json: String) = rule.runOnUiThread { said!!.onNear("a", json) }

    @Before fun words() { FakeCore.install(); Near.call = fake }
    @After fun back() { Near.call = real; FakeCore.reset() }
    private fun shot(name: String) { rule.waitForIdle(); rule.onRoot().captureRoboImage("build/passage/$name.png") }
    private fun text(s: String) = rule.onNodeWithText(s, useUnmergedTree = true)

    // La fin

    /** Pas encore à cet appareil : arrêtée tout de suite, sans copier l'image ; sinon, l'image d'abord. */
    @Test fun quitter_avant_le_passage_n_attend_pas_l_image() {
        val did = mutableListOf<String>()
        fun end(atOnce: Boolean) = endSession(atOnce, { did += "arrêt" }, { next -> did += "copie"; next(null) }) { did += "retour" }
        end(true); assertEquals(listOf("arrêt", "retour"), did)
        did.clear(); end(false); assertEquals(listOf("copie", "arrêt", "retour"), did)
    }

    @Test fun la_page_du_depart_laisse_dormir_l_appareil() {
        val keep = android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON
        rule.runOnUiThread {
            rule.activity.window.addFlags(keep); rule.activity.letsSleep()
            assertEquals(0, rule.activity.window.attributes.flags and keep)
        }
    }

    // L'accueil

    private val host = Host(id = "a", name = "Atelier", address = "192.0.2.20", port = 41234, fingerprint = "sha256:ab", user = "m")
    private val did = mutableListOf<String>()
    private fun home(form: FormFactor, name: String, there: NearSession?, ask: NearAsk? = null, online: Boolean? = true) {
        val avc = DecoderInfo("avc", 4096, 2160, true)
        val state = HomeState(
            listOf(host), "a", mapOf("a" to HostStatus(online)), emptyMap(), emptyList(), Screen(ScreenMode(1, 2400, 1080, 60), listOf(ScreenMode(1, 2400, 1080, 60)), true, false), Decoders(avc, avc, null, true),
            elsewhere = there?.let { mapOf("a" to it) } ?: emptyMap(), bringing = ask?.let { mapOf("a" to it) } ?: emptyMap(),
        )
        val actions = HomeActions({}, { _, _ -> }, { did += "main" }, {}, {}, {}, {}, {}, {}, {}, bring = { did += "ici" }, stopBring = { _, a -> did += "annuler " + a.id })
        rule.setContent { if (form == FormFactor.TV) LocalInputModeManager.current.requestInputMode(InputMode.Keyboard); KnTheme(form, motion = false) { HomeContent(state, actions) } }
        shot(name)
    }
    private val ipad = NearSession("iPad")
    private val asked = NearAsk.of(JSONObject("""{"id":"s1","what":"bring","to":"","to_name":"","state":"waiting"}"""))!!

    @Test fun l_accueil_propose_de_reprendre_ici_d_abord() {
        home(FormFactor.PHONE, "accueil-tel", ipad)
        text("En session sur iPad").assertExists()
        text("Se connecter").assertDoesNotExist()
        // Un appui déjà parti ne choisit rien.
        text("Reprendre ici").performClick(); assertTrue(did.isEmpty())
        afterHold()
        text("Reprendre ici").performClick(); text("Reprendre la main").performClick()
        assertEquals(listOf("ici", "main"), did)
    }

    @Test @Config(qualifiers = "fr-w320dp-h568dp-port-xhdpi", fontScale = 1.3f) fun l_accueil_au_plus_etroit() { home(FormFactor.PHONE, "accueil-etroit", ipad); text("Reprendre la main").assertExists() }
    @Test @Config(qualifiers = "fr-w740dp-h360dp-land-xhdpi") fun l_accueil_couche() { home(FormFactor.PHONE, "accueil-couche", ipad); text("Reprendre la main").assertExists() }
    @Test @Config(qualifiers = "fr-w1280dp-h800dp-land-mdpi") fun l_accueil_de_la_tablette() { home(FormFactor.TABLET, "accueil-tablette", ipad); text("Reprendre la main").assertExists() }
    @Test @Config(qualifiers = "fr-w960dp-h540dp-land-television-xhdpi") fun l_accueil_de_la_tele() { home(FormFactor.TV, "accueil-tele", ipad); text("Reprendre la main").assertExists() }

    @Test fun la_demande_partie_se_voit_et_s_annule() {
        home(FormFactor.PHONE, "accueil-demande", ipad, asked)
        text("Demande envoyée à iPad").assertExists(); text("Reprendre la main").assertDoesNotExist()
        text("Annuler").performClick(); assertTrue("le second appui de « Reprendre ici »", did.isEmpty())
        afterHold()
        text("Annuler").performClick()
        assertEquals(listOf("annuler s1"), did)
    }

    /** L'autre appareil n'est pas à soi : ni son nom, ni une phrase qui le laisserait vide. */
    @Test fun sans_nom_l_accueil_ne_l_invente_pas() {
        home(FormFactor.PHONE, "accueil-sans-nom", NearSession(null), asked)
        text(words.getString("bring_sent")).assertExists()
    }

    @Test fun eteint_l_ordinateur_ne_se_reprend_pas() { home(FormFactor.PHONE, "accueil-eteint", ipad, online = false); text("Reprendre ici").assertDoesNotExist() }

    // La page du départ

    private fun ui(tv: Boolean = false): SessionUi = FullSession(ApplicationProvider.getApplicationContext<Application>(), true, tv).plainHost().apply { barOpen = false; menuOpen = false; near = SessionNear(center, "a") }

    /** Elle ne propose que « Reprendre ici », ou « Reprendre la main » quand personne ne répond ; jamais « session arrêtée », et sans tourner en rond. */
    @Test fun la_page_du_depart_suit_l_autre_appareil() {
        val ui = ui()
        ui.state.onMoved("""{"near":"s1","to":{"id":"i","name":"iPad"}}""")
        var p: Problem? = null
        var drawn = 0
        val went = mutableListOf<String>()
        rule.setContent { KnTheme(FormFactor.PHONE) { AppFrame(FormFactor.PHONE, Appearance.DARK) { p = sessionProblem(ui, Ended(null, null, null, null), ProblemState(), ProblemActions({ went += "accueil" }, { went += "main" }, bring = { went += "ici" })); SideEffect { drawn++ } } } }
        news("""{"session":{"id":"i","name":"iPad"}}"""); rule.waitForIdle()
        assertEquals("La session continue sur iPad", p!!.title)
        assertEquals(2, p!!.acts.size)
        assertEquals("Reprendre ici", p!!.acts[0].title); p!!.acts[0].go()
        val before = drawn
        repeat(3) { news("""{"session":{"id":"i","name":"iPad"}}""") }; rule.waitForIdle()
        assertEquals("rien n'a changé, rien ne se refait", before, drawn)
        // Elle repart sur un troisième : le titre suit.
        news("""{"session":{"id":"t","name":"Télé"}}"""); rule.waitForIdle()
        assertEquals("La session continue sur Télé", p!!.title)
        val third = drawn
        // Plus aucun ordinateur ne répond, l'accueil le redit en boucle.
        repeat(5) { rule.runOnUiThread { center.alone() } }; rule.waitForIdle()
        assertEquals("Reprendre la main", p!!.acts[0].title); p!!.acts[0].go()
        assertEquals("une fois, pas sans fin", third + 1, drawn)
        assertEquals(listOf("ici", "main"), went)
    }

    @Test fun pas_venue_elle_dit_pourquoi() {
        val ui = ui()
        ui.state.arriving = true
        ui.state.onPassage(0, null); assertTrue(ui.state.arriving)
        ui.state.onPassage(2, "L’image d’Atelier n’est pas arrivée.")
        assertTrue(!ui.state.arriving)
        var p: Problem? = null
        rule.setContent { KnTheme(FormFactor.PHONE) { AppFrame(FormFactor.PHONE, Appearance.DARK) { p = sessionProblem(ui, Ended("x", null, null, null), ProblemState(), ProblemActions({}, {})) } } }
        rule.waitForIdle()
        assertEquals(listOf(words.getString("on_hold"), "L’image d’Atelier n’est pas arrivée.", "Reprendre la main"), listOf(p!!.title, p!!.lead, p!!.acts[0].title))
        assertNull(ui.state.moved)
    }

    /** « Continuer la session ici ? » : ce qui s'arrêtera se lit, et le bouton mis en avant n'accorde pas pour toujours. */
    private fun demande(form: FormFactor, name: String) {
        val said = mutableListOf<NearCenter.Answer>()
        val r = NearRequest("q", NearWhat.SESSION, NearPlace.RIGHT, NearWho("m", "Mac", null, null), false, "a", "Atelier", android.os.SystemClock.elapsedRealtime() + 42_000, words.getString("ask_session"), "Atelier s’affiche sur Mac.", "Demande envoyée depuis Mac.", stops = listOf(words.getString("stops_recording")), costs = true)
        rule.setContent { if (form == FormFactor.TV) LocalInputModeManager.current.requestInputMode(InputMode.Keyboard); KnTheme(form) { AppFrame(form, Appearance.DARK) { Box(Modifier.fillMaxSize().background(Color(0xFF05070A))) { NearPages(r, false, emptyList(), null, NearPlace.RIGHT, { _, a -> said += a }, { _, _ -> }, {}) } } } }
        rule.mainClock.advanceTimeBy(1500); rule.waitForIdle(); afterHold(); shot(name)
        text(words.getString("stops_recording")).assertExists(); text(words.getString("mobile")).assertExists()
        if (form == FormFactor.TV) rule.onNode(androidx.compose.ui.test.isFocused()).performKeyInput { pressKey(androidx.compose.ui.input.key.Key.DirectionCenter) } else rule.onNodeWithText("Accepter une fois").performClick()
        assertEquals(listOf(NearCenter.Answer.ONCE), said)
    }
    @Test fun continuer_ici_se_demande() = demande(FormFactor.PHONE, "demande-tel")
    @Test @Config(qualifiers = "fr-w960dp-h540dp-land-television-xhdpi") fun continuer_ici_a_la_tele() = demande(FormFactor.TV, "demande-tele")

    // En session

    private fun session(form: FormFactor, ui: SessionUi) = rule.setContent { KnTheme(form) { Box(Modifier.fillMaxSize().background(Color(0xFF35506B))) { SessionOverlay(ui) } } }
    private val bring = """{"ask":{"id":"q","what":"bring","from":{"id":"i","name":"iPad"},"stops":["share"]}}"""

    private fun rendre(form: FormFactor, name: String) {
        session(form, ui(form == FormFactor.TV).also { it.nearAsks = true })
        news(bring); rule.waitForIdle(); afterHold(); shot(name)
        rule.onNodeWithText("Le partage en cours s’arrêtera.", substring = true, useUnmergedTree = true).assertExists()
        rule.onNodeWithText("Refuser").assertExists(); rule.onNodeWithText("Accepter une fois").assertExists()
        rule.onNodeWithText("Toujours accepter").performClick()
        assertEquals("always", calls.single { it.first == "answer" }.second["reply"])
    }
    @Test @Config(qualifiers = "fr-w914dp-h411dp-land-xhdpi") fun rendre_la_session_se_demande_sans_couvrir_l_image() = rendre(FormFactor.PHONE, "avis-tel")
    @Test @Config(qualifiers = "fr-w390dp-h844dp-port-xhdpi") fun rendre_la_session_debout() = rendre(FormFactor.PHONE, "avis-debout")
    @Test @Config(qualifiers = "fr-w960dp-h540dp-land-television-xhdpi") fun rendre_la_session_a_la_tele() = rendre(FormFactor.TV, "avis-tele")

    @Test @Config(qualifiers = "fr-w914dp-h411dp-land-xhdpi") fun l_autre_prend_la_suite_et_cela_s_annule() {
        session(FormFactor.PHONE, ui().also { it.nearAsks = true })
        news("""{"watched":[{"id":"q","what":"session","name":"iPad"}]}"""); rule.waitForIdle()
        rule.onNodeWithText("Annuler").performClick(); assertTrue(calls.none { it.first == "stop" })
        afterHold(); shot("prend-la-suite")
        text("iPad prend la suite").assertExists()
        rule.onNodeWithText("Annuler").performClick()
        assertEquals("q", calls.single { it.first == "stop" }.second["ask"])
    }

    @Test fun continuer_sur_un_autre_appareil() {
        val near = SessionNear(center, "a").apply { open(NearWhat.SESSION) }
        rule.setContent { KnTheme(FormFactor.PHONE) { AppFrame(FormFactor.PHONE, Appearance.DARK, true) { CompositionLocalProvider(LocalEm provides 16f) { Box(Modifier.background(Color(0xFF1B252E)).padding(20.dp).width(360.dp)) { AddDisplay(near, "Atelier") } } } } }
        text(words.getString("nobody_session")).assertExists(); text(words.getString("continue_help")).assertExists()
        text("À gauche").assertDoesNotExist()
        // Un écran seulement : il ne sait pas recevoir une session.
        news("""{"devices":[{"id":"i","name":"iPad","kind":"tablet","can":["screen","session"]},{"id":"v","name":"Télé","kind":"tv","can":["screen"]},{"id":"m","name":"Mac","kind":"laptop","can":["session"],"busy":true}]}""")
        text("Télé").assertDoesNotExist(); text("Déjà occupé").assertExists()
        shot("continuer")
        rule.onNodeWithContentDescription("iPad").performClick()
        calls.last { it.first == "ask" }.second.let { assertEquals("i" to "session", it["to"] to it["what"]) }
        news("""{"asked":[{"id":"q","what":"session","to":"i","to_name":"iPad","state":"waiting"}]}""")
        text("Demande envoyée à iPad").assertExists()
        shot("continuer-attente")
        news("""{"asked":[{"id":"q","what":"session","to":"i","to_name":"iPad","state":"ended","end":"failed"}]}""")
        text(words.getString("take_failed").replace("{device}", "iPad")).assertExists()
    }
}
