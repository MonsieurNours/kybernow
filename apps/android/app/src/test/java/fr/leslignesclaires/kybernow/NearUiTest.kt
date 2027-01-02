package fr.leslignesclaires.kybernow

import android.app.Application
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.isFocused
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.dp
import com.github.takahirom.roborazzi.captureRoboImage
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.core.Near
import fr.leslignesclaires.kybernow.core.NearCall
import fr.leslignesclaires.kybernow.core.NearListener
import fr.leslignesclaires.kybernow.core.NearPlace
import fr.leslignesclaires.kybernow.core.NearRequest
import fr.leslignesclaires.kybernow.core.NearWhat
import fr.leslignesclaires.kybernow.model.NearCenter
import fr.leslignesclaires.kybernow.model.NearComputer
import fr.leslignesclaires.kybernow.model.NearWaiting
import fr.leslignesclaires.kybernow.session.AsDisplay
import fr.leslignesclaires.kybernow.session.DisplayBoard
import fr.leslignesclaires.kybernow.session.bar.AddDisplay
import fr.leslignesclaires.kybernow.session.bar.AddedDisplay
import fr.leslignesclaires.kybernow.session.bar.LocalEm
import fr.leslignesclaires.kybernow.session.bar.SessionNear
import fr.leslignesclaires.kybernow.ui.AppFrame
import fr.leslignesclaires.kybernow.ui.KnTheme
import fr.leslignesclaires.kybernow.ui.KnTokens
import fr.leslignesclaires.kybernow.ui.cristal.Appearance
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.near.NearHost
import fr.leslignesclaires.kybernow.ui.near.NearPages
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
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

/** L'écran en plus à l'écran : la demande, se proposer, « Arrêter », « Ajouter un écran » ; captures dans `build/proches/`. */
@OptIn(androidx.compose.ui.test.ExperimentalTestApi::class)
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = Application::class, qualifiers = "fr-w390dp-h844dp-port-xhdpi")
class NearUiTest {
    @get:Rule val rule = createAndroidComposeRule<androidx.activity.ComponentActivity>()
    private val real = Near.call
    /** Les vrais mots du cœur, lus dans son catalogue. */
    private val words = JSONObject(File("../../core/src/i18n/fr.json").readText()).getJSONObject("near")
    private val fake: NearCall = { _, name, f -> Result.success(when (name) { "word" -> words.optString(f["key"] as String); "end" -> words.optString(f["end"] as String).replace("{device}", f["device"] as String); else -> null }) }

    @Before fun words() { Near.call = fake }
    @After fun back() { Near.call = real }

    private val hosts = listOf(NearHost("a", "Atelier", KnTokens.Tint.Spectre), NearHost("s", "PC du salon", KnTokens.Tint.Glacier))
    private fun request() = NearRequest(
        "q", NearWhat.SCREEN, NearPlace.RIGHT, null, false, "a", "Atelier", android.os.SystemClock.elapsedRealtime() + 42_000,
        words.getString("ask_screen").replace("{computer}", "Atelier"), words.getString("ask_screen_right"), words.getString("ask_here"),
    )
    private fun show(form: FormFactor, content: @Composable () -> Unit) = rule.setContent {
        if (form == FormFactor.TV) LocalInputModeManager.current.requestInputMode(InputMode.Keyboard)
        KnTheme(form) { AppFrame(form, if (form == FormFactor.TABLET) Appearance.LIGHT else Appearance.DARK) { Box(Modifier.fillMaxSize().background(LocalCristal.current.background)) { content() } } }
    }
    private fun name(n: SemanticsNode): String = n.config.getOrNull(SemanticsProperties.ContentDescription)?.joinToString() ?: n.config.getOrNull(SemanticsProperties.Text)?.joinToString("") { it.text } ?: n.children.joinToString(" ") { name(it) }
    private fun at() = rule.onAllNodes(isFocused()).fetchSemanticsNodes().joinToString { name(it) }.trim()
    private fun press(k: Key, times: Int = 1) = repeat(times) { rule.onNode(isFocused()).performKeyInput { pressKey(k) }; rule.waitForIdle() }
    private fun shot(name: String) { rule.waitForIdle(); rule.onRoot().captureRoboImage("build/proches/$name.png") }

    private fun asking(form: FormFactor, name: String): MutableList<NearCenter.Answer> {
        val said = mutableListOf<NearCenter.Answer>()
        show(form) { NearPages(request(), false, hosts, "a", NearPlace.RIGHT, { id, a -> assertEquals("q", id); said += a }, { _, _ -> }, {}) }
        rule.mainClock.advanceTimeBy(1500)
        shot(name)
        // Un appui déjà parti quand la demande arrive ne répond pas.
        if (form != FormFactor.TV) { rule.onNodeWithText("Refuser").performClick(); assertTrue(said.isEmpty()) }
        afterHold()
        return said
    }

    @Test fun demande_au_telephone() {
        val said = asking(FormFactor.PHONE, "demande-tel")
        rule.onNodeWithText("Atelier veut utiliser cet écran").assertExists()
        rule.onNodeWithText("Toujours accepter").performClick()
        assertEquals(listOf(NearCenter.Answer.ALWAYS), said)
    }

    @Test @Config(qualifiers = "fr-w1280dp-h800dp-land-mdpi") fun demande_a_la_tablette() {
        val said = asking(FormFactor.TABLET, "demande-tablette")
        rule.onNodeWithText("Ne plus demander").performClick()
        assertEquals(listOf(NearCenter.Answer.NEVER), said)
    }

    @Test @Config(qualifiers = "fr-w960dp-h540dp-land-television-xhdpi") fun demande_a_la_tele() {
        val said = asking(FormFactor.TV, "demande-tele")
        assertEquals("Toujours accepter", at())
        press(Key.DirectionRight); assertEquals("Accepter une fois", at())
        press(Key.DirectionCenter)
        assertEquals(listOf(NearCenter.Answer.ONCE), said)
    }

    private fun offering(form: FormFactor, name: String, list: List<NearHost> = hosts): MutableList<Pair<String, NearPlace>> {
        val went = mutableListOf<Pair<String, NearPlace>>()
        show(form) { NearPages(null, true, list, "a", NearPlace.RIGHT, { _, _ -> }, { id, p -> went += id to p }, {}) }
        rule.mainClock.advanceTimeBy(1500)
        shot(name)
        return went
    }

    @Test fun se_proposer_au_telephone() {
        val went = offering(FormFactor.PHONE, "proposer-tel")
        rule.onNodeWithContentDescription("PC du salon").performClick()
        rule.onNodeWithText("À gauche").performClick()
        rule.onNodeWithText("Ajouter cet écran").performClick()
        assertEquals(listOf("s" to NearPlace.LEFT), went)
    }

    @Test @Config(qualifiers = "fr-w1280dp-h800dp-land-mdpi") fun se_proposer_a_la_tablette() { offering(FormFactor.TABLET, "proposer-tablette") }
    @Test @Config(qualifiers = "fr-w960dp-h540dp-land-television-xhdpi") fun se_proposer_a_la_tele() {
        val went = offering(FormFactor.TV, "proposer-tele")
        // D'abord l'ordinateur, puis le côté.
        assertEquals("Atelier", at())
        press(Key.DirectionDown); assertEquals("PC du salon", at()); press(Key.DirectionCenter)
        press(Key.DirectionDown); if (at() == "À droite") press(Key.DirectionLeft)
        assertEquals("À gauche", at()); press(Key.DirectionCenter)
        press(Key.DirectionDown); if (at() == "Annuler") press(Key.DirectionLeft)
        assertEquals("Ajouter cet écran", at()); press(Key.DirectionCenter)
        assertEquals(listOf("s" to NearPlace.LEFT), went)
    }
    /** Grands textes : tout reste lisible, la feuille défile. */
    @Test @Config(fontScale = 1.6f) fun se_proposer_en_grands_textes() {
        offering(FormFactor.PHONE, "proposer-grands-textes")
        rule.onNodeWithText("Ajouter cet écran").assertExists()
    }

    @Test fun l_attente_de_sa_proposition_se_voit_et_s_annule() {
        val center = NearCenter(CoroutineScope(Dispatchers.Unconfined), { "" }, {}, { 0 }, { _, n, _ -> Result.success(if (n == "ask") JSONObject("""{"id":"q","what":"screen","state":"waiting"}""") else null) }, silent, Dispatchers.Unconfined)
        center.start(listOf(NearComputer("a", "Atelier", "fp", null)), "{}")
        show(FormFactor.PHONE) { val opening by center.opening.collectAsState(); NearPages(null, false, hosts, "a", NearPlace.RIGHT, { _, _ -> }, { _, _ -> }, {}, opening, center::cancel) }
        rule.runOnUiThread { center.offer("a", NearPlace.RIGHT) }
        rule.mainClock.advanceTimeBy(1500)
        shot("attente-tel")
        rule.onNodeWithText("Demande envoyée à Atelier").assertExists()
        rule.onNodeWithText("Annuler").performClick()
        assertEquals(null, center.opening.value)
    }

    /** Retour pendant l'attente annule ; il quittait l'app. */
    @Test fun retour_pendant_l_attente_annule() {
        val center = NearCenter(CoroutineScope(Dispatchers.Unconfined), { "" }, {}, { 0 }, { _, n, _ -> Result.success(if (n == "ask") JSONObject("""{"id":"q","what":"screen","state":"waiting"}""") else null) }, silent, Dispatchers.Unconfined)
        center.start(listOf(NearComputer("a", "Atelier", "fp", null)), "{}")
        var back: androidx.activity.OnBackPressedDispatcher? = null
        show(FormFactor.PHONE) { back = androidx.activity.compose.LocalOnBackPressedDispatcherOwner.current!!.onBackPressedDispatcher; val opening by center.opening.collectAsState(); NearPages(null, false, hosts, "a", NearPlace.RIGHT, { _, _ -> }, { _, _ -> }, {}, opening, center::cancel) }
        for (wait in listOf(100L, 1500L)) {
            rule.runOnUiThread { center.offer("a", NearPlace.RIGHT) }
            rule.mainClock.advanceTimeBy(wait)
            rule.runOnUiThread { assertTrue(back!!.hasEnabledCallbacks()); back!!.onBackPressed() }
            assertEquals("après $wait ms", null, center.opening.value)
            rule.mainClock.advanceTimeBy(1500)
        }
    }

    /** À la télé, réglages ouverts en session : la demande se voit devant, la flèche du haut y mène, et la page reste. */
    @Test @Config(qualifiers = "fr-w960dp-h540dp-land-television-xhdpi") fun a_la_tele_une_demande_s_atteint_depuis_les_reglages() {
        FakeCore.install()
        try {
            val ui = FullSession(androidx.test.core.app.ApplicationProvider.getApplicationContext<Application>(), true, true).plainHost().apply {
                menuOpen = false; settingsOpen = true
                settingsPage = { AppFrame(FormFactor.TV, Appearance.DARK, true) { fr.leslignesclaires.kybernow.ui.settings.HostSettingsContent(
                    fr.leslignesclaires.kybernow.ui.settings.HostSettingsState(fr.leslignesclaires.kybernow.model.Host("a", "Atelier", "192.168.1.20", 41234, "sha256:ab", "m"), fr.leslignesclaires.kybernow.ui.HostStatus(true), fr.leslignesclaires.kybernow.model.ScreenMode(1, 1920, 1080, 60).let { fr.leslignesclaires.kybernow.model.Screen(it, listOf(it), false, false) }, fr.leslignesclaires.kybernow.model.Decoders(fr.leslignesclaires.kybernow.model.DecoderInfo("hevc", 4096, 2160, true), null, null, false), "https://192.168.1.20:41234/"),
                    fr.leslignesclaires.kybernow.ui.settings.HostSettingsActions({}, { _, _ -> }, {}, {}, { _, _ -> }, {}, {}, {}, {})) } }
            }
            rule.setContent { LocalInputModeManager.current.requestInputMode(InputMode.Keyboard); KnTheme(FormFactor.TV) { fr.leslignesclaires.kybernow.session.SessionOverlay(ui) } }
            rule.mainClock.advanceTimeBy(1200); rule.waitForIdle()
            val row = at()
            assertTrue("la page a le focus : " + row, row.isNotEmpty())
            rule.runOnUiThread { ui.state.capsule.value = fr.leslignesclaires.kybernow.session.Capsule.Weak(49, 17) }
            rule.mainClock.advanceTimeBy(600); rule.waitForIdle()
            shot("demande-sur-reglages-tele")
            assertEquals("le focus ne bouge pas tout seul", row, at())
            press(Key.DirectionUp)
            assertEquals("Voir pourquoi", at().substringBefore(",").trim().ifEmpty { at() })
            press(Key.DirectionDown)
            assertTrue("retour à la page : " + at(), at().isNotEmpty() && at() != "Voir pourquoi")
        } finally { FakeCore.reset() }
    }

    /** À la télé, la commande visée disparaît à chaque étape : le focus reste dans le panneau. */
    @Test @Config(qualifiers = "fr-w960dp-h540dp-land-television-xhdpi") fun a_la_tele_le_focus_suit_la_demande() {
        FakeCore.install()
        try {
            var said: NearListener? = null
            val center = NearCenter(CoroutineScope(Dispatchers.Unconfined), { "" }, {}, { 0 }, { _, _, _ -> Result.success(null) }, object : NearWaiting by silent {
                override fun start(computers: List<NearComputer>, hello: String, listener: NearListener): Long { said = listener; return 1 }
            }, Dispatchers.Unconfined)
            center.start(listOf(NearComputer("a", "Atelier", "fp", null)), "{}")
            val ui = FullSession(androidx.test.core.app.ApplicationProvider.getApplicationContext<Application>(), true, true).plainHost().apply { state.virtualDisplay.value = false; state.displays.value = listOf(fr.leslignesclaires.kybernow.session.DisplayInfo(1, 2560, 1440), fr.leslignesclaires.kybernow.session.DisplayInfo(2, 1920, 1080)); near = SessionNear(center, "a").apply { canAdd = true } }
            rule.setContent { LocalInputModeManager.current.requestInputMode(InputMode.Keyboard); KnTheme(FormFactor.TV) { fr.leslignesclaires.kybernow.session.SessionOverlay(ui) } }
            fun settle() { rule.mainClock.advanceTimeBy(600); rule.waitForIdle() }
            fun news(json: String) { rule.runOnUiThread { said!!.onNear("a", json) }; settle() }
            val devices = """"devices":[{"id":"t","name":"Tablette","kind":"tablet","can":["screen"]}]"""
            settle()
            repeat(4) { if (ui.panel != fr.leslignesclaires.kybernow.session.bar.Panel.COMPUTER) press(Key.DirectionLeft) }
            press(Key.DirectionUp); settle()
            repeat(4) { if (at() != "Ajouter un écran") press(Key.DirectionRight) }
            assertEquals("Ajouter un écran", at())
            press(Key.DirectionCenter); settle(); news("{$devices}")
            assertTrue("la liste : " + at(), ui.inPanel)
            repeat(6) { if (at() != "Tablette") press(Key.DirectionDown) }
            assertEquals("Tablette", at()); shot("ajouter-tele")
            press(Key.DirectionCenter); news("""{$devices,"asked":[{"id":"q","what":"screen","to":"t","name":"Tablette","state":"waiting"}]}""")
            assertEquals("Annuler", at())
            press(Key.DirectionCenter); news("""{$devices,"asked":[{"id":"q","what":"screen","to":"t","name":"Tablette","state":"ended","end":"stopped"}]}""")
            assertTrue("la liste revient : " + at(), ui.inPanel)
            repeat(8) { if (at() != "Annuler") press(Key.DirectionDown) }
            press(Key.DirectionCenter); settle()
            assertTrue("le panneau revient : " + at(), ui.inPanel)
            // Une flèche vers le bas en sort toujours, vers son groupe.
            repeat(8) { if (ui.inPanel) press(Key.DirectionDown) }
            settle()
            assertTrue(!ui.inPanel && ui.panel != null)
        } finally { FakeCore.reset() }
    }

    /** Pendant une session, la demande d'un autre appareil : un appui déjà parti n'y répond pas. */
    @Test @Config(qualifiers = "fr-w914dp-h411dp-land-xhdpi") fun l_avis_en_session_attend_d_etre_lu() {
        FakeCore.install()
        try {
            var said: NearListener? = null
            val calls = mutableListOf<Pair<String, Map<String, Any?>>>()
            val center = NearCenter(CoroutineScope(Dispatchers.Unconfined), { "" }, {}, { 0 }, { h, n, f -> calls += n to f; if (n == "words") Result.success(org.json.JSONArray(listOf("iPad veut ajouter un écran", "Votre session continue.", ""))) else fake(h, n, f) }, object : NearWaiting by silent {
                override fun start(computers: List<NearComputer>, hello: String, listener: NearListener): Long { said = listener; return 1 }
            }, Dispatchers.Unconfined)
            center.start(listOf(NearComputer("a", "Atelier", "fp", null)), "{}")
            val ui = FullSession(androidx.test.core.app.ApplicationProvider.getApplicationContext<Application>(), true, false).plainHost().apply { barOpen = false; menuOpen = false; near = SessionNear(center, "a") }
            rule.setContent { KnTheme(FormFactor.PHONE) { fr.leslignesclaires.kybernow.session.SessionOverlay(ui) } }
            rule.runOnUiThread { said!!.onNear("a", """{"ask":{"id":"q","what":"screen","adds":true,"from":{"id":"i","name":"iPad"}}}"""); ui.nearAsks = true }
            rule.waitForIdle()
            rule.onNodeWithText("Accepter").performClick()
            assertTrue(calls.none { it.first == "answer" })
            afterHold()
            rule.onNodeWithText("Accepter").performClick()
            assertEquals(mapOf("ask" to "q", "reply" to "once"), calls.single { it.first == "answer" }.second)
        } finally { FakeCore.reset() }
    }

    private val silent = object : NearWaiting {
        override fun start(computers: List<NearComputer>, hello: String, listener: NearListener) = 1L
        override fun present(watch: Long, hello: String) {}
        override fun look(watch: Long, on: Boolean) {}
        override fun computers(watch: Long, computers: List<NearComputer>) {}
        override fun free(watch: Long) {}
    }

    private fun display(form: FormFactor, name: String, board: DisplayBoard = DisplayBoard()): () -> Int {
        var stopped = 0
        rule.setContent { if (form == FormFactor.TV) LocalInputModeManager.current.requestInputMode(InputMode.Keyboard); KnTheme(form) { AppFrame(form, Appearance.DARK, alwaysDark = true) { Box(Modifier.fillMaxSize().background(Color(0xFF35506B))) { AsDisplay(board, "Atelier", NearPlace.RIGHT, form == FormFactor.TV, {}) { stopped++ } } } } }
        rule.mainClock.advanceTimeBy(400)
        shot(name)
        return { stopped }
    }

    @Test @Config(qualifiers = "fr-w844dp-h390dp-land-xhdpi") fun arreter_au_telephone() {
        val stopped = display(FormFactor.PHONE, "ecran-tel")
        rule.onNodeWithText("Écran de droite d’Atelier").assertExists()
        rule.onNodeWithText("Arrêter").performClick()
        assertEquals("un appui déjà parti", 0, stopped())
        afterHold()
        rule.onNodeWithText("Arrêter").performClick()
        assertEquals(1, stopped())
    }

    @Test @Config(qualifiers = "fr-w960dp-h540dp-land-television-xhdpi") fun arreter_a_la_telecommande() {
        val stopped = display(FormFactor.TV, "ecran-tele")
        assertEquals("Arrêter", at())
        press(Key.DirectionCenter); assertEquals("un OK déjà parti", 0, stopped())
        afterHold()
        press(Key.DirectionCenter)
        assertEquals(1, stopped())
    }

    @Test @Config(qualifiers = "fr-w844dp-h390dp-land-xhdpi") fun une_session_commence_puis_la_liaison_se_perd() {
        val board = DisplayBoard().apply { leaving = true }
        display(FormFactor.PHONE, "ecran-se-retire", board)
        rule.onNodeWithText(words.getString("leaving")).assertExists()
        rule.onAllNodesWithText("Arrêter").fetchSemanticsNodes().let { assertTrue(it.isEmpty()) }
        rule.runOnUiThread { board.leaving = false; board.lost = true }
        rule.mainClock.advanceTimeBy(1500)
        shot("ecran-perdu")
        rule.onNodeWithText("Arrêter").assertExists()
    }

    @Test @Config(qualifiers = "fr-w420dp-h800dp-port-xhdpi") fun ajouter_un_ecran_en_session() {
        var said: NearListener? = null
        val calls = mutableListOf<Pair<String, Map<String, Any?>>>()
        val waiting = object : NearWaiting {
            override fun start(computers: List<NearComputer>, hello: String, listener: NearListener): Long { said = listener; return 1 }
            override fun present(watch: Long, hello: String) {}
            override fun look(watch: Long, on: Boolean) {}
            override fun computers(watch: Long, computers: List<NearComputer>) {}
            override fun free(watch: Long) {}
        }
        val center = NearCenter(CoroutineScope(Dispatchers.Unconfined), { "" }, {}, { 0 }, { h, n, f -> calls += n to f; fake(h, n, f) }, waiting, Dispatchers.Unconfined)
        center.start(listOf(NearComputer("a", "Atelier", "fp", null)), "{}")
        val near = SessionNear(center, "a").apply { adding = true }
        rule.setContent { KnTheme(FormFactor.PHONE) { AppFrame(FormFactor.PHONE, Appearance.DARK, true) { CompositionLocalProvider(LocalEm provides 16f) { Box(Modifier.background(Color(0xFF1B252E)).padding(20.dp).width(360.dp)) { if (near.adding) AddDisplay(near, "Atelier") else AddedDisplay(near) } } } } }
        rule.onNodeWithText(words.getString("nobody")).assertExists()
        shot("ajouter-personne")
        rule.runOnUiThread { said!!.onNear("a", """{"devices":[{"id":"t","name":"Tablette","kind":"tablet","can":["screen"]},{"id":"v","name":"Télé","code":"KQ7M-4XPA","kind":"tv","can":["screen"],"busy":true}]}""") }
        shot("ajouter")
        rule.onNodeWithText("À gauche").performClick()
        rule.onNodeWithContentDescription("Tablette").performClick()
        assertEquals(mapOf("to" to "t", "what" to "screen", "place" to "left", "window" to null), calls.last { it.first == "ask" }.second)
        rule.runOnUiThread { said!!.onNear("a", """{"asked":[{"id":"q","what":"screen","to":"t","to_name":"Tablette","place":"left","state":"waiting"}]}""") }
        shot("ajouter-attente")
        rule.onNodeWithText("Demande envoyée à Tablette").assertExists()
        rule.runOnUiThread { said!!.onNear("a", """{"asked":[{"id":"q","what":"screen","to":"t","to_name":"Tablette","place":"left","state":"ended","end":"refused"}]}""") }
        rule.onNodeWithText("La demande a été refusée sur Tablette.").assertExists()
        rule.runOnUiThread { near.adding = false; said!!.onNear("a", """{"asked":[{"id":"q","what":"screen","to":"t","to_name":"Tablette","place":"left","state":"open"}]}""") }
        rule.onNodeWithText("Retirer").performClick()
        assertEquals("q", calls.last { it.first == "stop" }.second["ask"])
    }
}
