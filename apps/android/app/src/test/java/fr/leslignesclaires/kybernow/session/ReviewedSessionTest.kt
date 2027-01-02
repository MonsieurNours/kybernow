package fr.leslignesclaires.kybernow.session

import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.isFocused
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasAnyAncestor
import android.app.Application
import android.view.KeyEvent
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.InputModeManager
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.unit.dp
import androidx.test.core.app.ApplicationProvider
import fr.leslignesclaires.kybernow.FakeCore
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.core.HostInfo
import fr.leslignesclaires.kybernow.core.Reply
import fr.leslignesclaires.kybernow.model.Gamepads
import fr.leslignesclaires.kybernow.ui.AppFrame
import fr.leslignesclaires.kybernow.ui.connection.Problem
import fr.leslignesclaires.kybernow.ui.connection.ProblemPage
import fr.leslignesclaires.kybernow.ui.cristal.Appearance
import fr.leslignesclaires.kybernow.ui.cristal.Form
import fr.leslignesclaires.kybernow.ui.cristal.JourneyAct
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.Who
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

/** Les défauts trouvés à la relecture des PR de la refonte : chacun a son essai. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = Application::class, qualifiers = "fr-w914dp-h411dp-land-xxhdpi")
class ReviewedSessionTest {
    @get:Rule val rule = createComposeRule()

    @Before fun fakeCore() = FakeCore.install()

    @After fun realCore() = FakeCore.reset()

    private fun failed(code: Int) = Reply.Failed(code, "")

    @Test
    fun `chaque refus a sa page, et ce qu'on ne connaît pas garde la phrase du cœur`() {
        assertEquals(Diagnosis.SILENT, diagnose(failed(1), wakes = false))
        assertEquals(Diagnosis.ASLEEP, diagnose(failed(1), wakes = true))
        assertEquals(Diagnosis.OFFLINE, diagnose(failed(1), wakes = true, online = false))
        assertEquals(Diagnosis.AWAY, diagnose(failed(1), wakes = false, elsewhere = true))
        // Un autre réseau : seulement quand l'adresse le prouve.
        val home = listOf("192.168.1.40" to 24)
        assertEquals("même réseau : éteint, pas ailleurs", false, otherNetwork("192.168.1.24", home, vpn = false))
        assertEquals(true, otherNetwork("192.168.1.24", listOf("10.0.4.7" to 16), vpn = false))
        assertEquals("un VPN peut y mener", false, otherNetwork("192.168.1.24", listOf("10.0.4.7" to 16), vpn = true))
        assertEquals("un grand réseau contient les deux", false, otherNetwork("10.0.9.2", listOf("10.0.4.7" to 16), vpn = false))
        for (a in listOf("pc.local", "fe80::1", "82.64.10.3", "")) assertEquals(a, false, otherNetwork(a, home, vpn = false))
        assertEquals(Diagnosis.REMOTE_OFF, diagnose(failed(32), wakes = true))
        assertEquals(Diagnosis.SILENT, diagnose(failed(31), wakes = false))
        assertEquals("le relais ne répond pas : ce n'est pas l'ordinateur", Diagnosis.UNKNOWN, diagnose(failed(30), wakes = true))
        assertEquals(Diagnosis.PASSWORD, diagnose(failed(-401), wakes = true))
        assertEquals(Diagnosis.REINSTALLED, diagnose(failed(3), wakes = true))
        assertEquals(Diagnosis.UNKNOWN, diagnose(failed(-500), wakes = false))
        assertEquals(Diagnosis.UNKNOWN, diagnose(Reply.Ok(HostInfo("", "", "", false, "", true, true, null)), wakes = true))
    }

    /** Une coupure, le menu de la télé ouvert : le focus tient à la question, quoi que fasse la télécommande et quoi qu'il se ferme dessous. */
    @Test
    fun `à la télé, une coupure garde le focus, menu ouvert compris`() {
        val context = ApplicationProvider.getApplicationContext<Application>()
        val ui = fr.leslignesclaires.kybernow.FullSession(context, true, true).plainHost()
        lateinit var input: InputModeManager
        rule.setContent { input = LocalInputModeManager.current; fr.leslignesclaires.kybernow.ui.KnTheme(FormFactor.TV, motion = false) { SessionOverlay(ui) } }
        // La télécommande, pas le doigt : sans cela, rien ne prend le focus.
        rule.runOnIdle { input.requestInputMode(InputMode.Keyboard) }
        rule.waitForIdle()
        ui.state.capsule.value = Capsule.Reconnecting(2, 5)
        rule.waitForIdle()
        // Celui de la question, pas celui du menu resté dessous.
        val inside = hasAnyAncestor(SemanticsMatcher.expectValue(SemanticsProperties.PaneTitle, "La connexion est coupée"))
        fun on(name: String) = rule.onNode(hasText(name) and inside).assertIsFocused()
        // D'office sur « Réessayer » : un OK de trop ne déconnecte pas.
        on("Réessayer")
        for (k in listOf(Key.DirectionDown, Key.DirectionLeft, Key.DirectionUp, Key.DirectionRight)) {
            rule.onRoot().performKeyInput { pressKey(k) }
            rule.waitForIdle()
            on(if (k == Key.DirectionLeft || k == Key.DirectionUp) "Se déconnecter" else "Réessayer")
        }
        ui.menuOpen = false
        rule.mainClock.advanceTimeBy(200)
        rule.waitForIdle()
        on("Réessayer")
    }

    /** On martèle A dans le jeu, l'image se coupe : l'appui de trop ne déconnecte pas, une nouvelle tentative non plus. */
    @Test
    fun `à la télé, un appui déjà parti ne déconnecte pas`() {
        var quits = 0
        val inner = fr.leslignesclaires.kybernow.FullSession(ApplicationProvider.getApplicationContext<Application>(), true, true).plainHost()
        val ui = SessionUi("Atelier", true, inner.state, object : SessionActions by inner.actions { override fun quit() { quits++ } }, computerName = "Atelier").apply { passageDone = true }
        lateinit var input: InputModeManager
        rule.setContent { input = LocalInputModeManager.current; fr.leslignesclaires.kybernow.ui.KnTheme(FormFactor.TV, motion = false) { SessionOverlay(ui) } }
        rule.runOnIdle { input.requestInputMode(InputMode.Keyboard) }
        fun ok() { rule.onRoot().performKeyInput { pressKey(Key.DirectionCenter) }; rule.waitForIdle() }
        ui.state.capsule.value = Capsule.Reconnecting(1, 5)
        rule.waitForIdle()
        repeat(3) { ok() }
        assertEquals(0, quits)
        fr.leslignesclaires.kybernow.afterHold()
        // Deuxième tentative : la même question, déjà lue.
        ui.state.capsule.value = Capsule.Reconnecting(2, 5)
        rule.waitForIdle()
        ok()
        assertEquals(1, quits)
    }

    /** Un bouton tenu dans le jeu quand l'image se coupe : Android le répète, puis il se relâche bien après la demi-seconde. Il n'a pas choisi « Se déconnecter ». */
    @Test
    fun `à la télé, un bouton tenu pendant la coupure ne déconnecte pas`() {
        var quits = 0
        val inner = fr.leslignesclaires.kybernow.FullSession(ApplicationProvider.getApplicationContext<Application>(), true, true).plainHost()
        val ui = SessionUi("Atelier", true, inner.state, object : SessionActions by inner.actions { override fun quit() { quits++ } }, computerName = "Atelier").apply { passageDone = true }
        lateinit var input: InputModeManager
        lateinit var view: android.view.View
        rule.setContent { input = LocalInputModeManager.current; view = androidx.compose.ui.platform.LocalView.current; fr.leslignesclaires.kybernow.ui.KnTheme(FormFactor.TV, motion = false) { SessionOverlay(ui) } }
        rule.runOnIdle { input.requestInputMode(InputMode.Keyboard) }
        val keys = UiKeys()
        /** [toUi] : comme `dispatchKeyEvent` pendant une question ; sinon, la touche part au jeu. */
        fun key(action: Int, repeat: Int = 0, toUi: Boolean = true, filter: Boolean = true) {
            val t = android.os.SystemClock.uptimeMillis()
            val e = KeyEvent(t, t, action, KeyEvent.KEYCODE_DPAD_CENTER, repeat)
            rule.runOnIdle { keys.pressed(e); if (toUi && (!filter || keys.takes(e))) view.dispatchKeyEvent(e) }
            rule.waitForIdle()
        }
        fun held(filter: Boolean) {
            ui.state.capsule.value = null
            rule.waitForIdle()
            key(KeyEvent.ACTION_DOWN, toUi = false)
            ui.state.capsule.value = Capsule.Reconnecting(1, 5)
            rule.waitForIdle()
            (1..10).forEach { key(KeyEvent.ACTION_DOWN, it, filter = filter) }
            fr.leslignesclaires.kybernow.afterHold(); fr.leslignesclaires.kybernow.afterHold()
            (11..14).forEach { key(KeyEvent.ACTION_DOWN, it, filter = filter) }
            key(KeyEvent.ACTION_UP, filter = filter)
        }
        held(filter = true)
        assertEquals(0, quits)
        // Relâché puis appuyé de nouveau : là, c'est voulu.
        key(KeyEvent.ACTION_DOWN); key(KeyEvent.ACTION_UP)
        assertEquals(1, quits)
        held(filter = false)
        assertEquals("sans le tri, le bouton tenu déconnectait", 2, quits)
    }

    /** B, Retour ou Échap tenu quand la session s'arrête : la page d'échec reste. Relâché puis appuyé, il la ferme. */
    @Test
    fun `une touche tenue ne ferme pas la page d'échec`() {
        for (code in listOf(KeyEvent.KEYCODE_BUTTON_B, KeyEvent.KEYCODE_BACK, KeyEvent.KEYCODE_ESCAPE)) {
            val keys = UiKeys()
            var closed = 0
            fun key(action: Int, repeat: Int = 0) = KeyEvent(0, 0, action, code, repeat).let { keys.pressed(it); pageKey(it, keys, { closed++ }) { error("pas pour la page") } }
            // Le premier appui est parti au jeu.
            keys.pressed(KeyEvent(0, 0, KeyEvent.ACTION_DOWN, code, 0))
            (1..20).forEach { assertTrue(key(KeyEvent.ACTION_DOWN, it)) }
            assertTrue(key(KeyEvent.ACTION_UP))
            assertEquals("$code tenu", 0, closed)
            key(KeyEvent.ACTION_DOWN); key(KeyEvent.ACTION_DOWN, 1)
            assertEquals("pas avant d'être relâché", 0, closed)
            key(KeyEvent.ACTION_UP)
            assertEquals("$code voulu", 1, closed)
        }
        // Le reste va à la page ; A y vaut OK.
        val seen = mutableListOf<Int>()
        val keys = UiKeys()
        for (a in listOf(KeyEvent.ACTION_DOWN, KeyEvent.ACTION_UP)) pageKey(KeyEvent(0, 0, a, KeyEvent.KEYCODE_BUTTON_A, 0), keys, { error("pas fermée") }) { seen += it.keyCode; true }
        assertEquals(listOf(KeyEvent.KEYCODE_DPAD_CENTER, KeyEvent.KEYCODE_DPAD_CENTER), seen)
    }

    /** La connexion revient, le menu encore ouvert : la télécommande y agit de nouveau, sans rien fermer d'abord. */
    @Test
    fun `à la télé, la fin d'une coupure rend le focus au menu`() {
        val context = ApplicationProvider.getApplicationContext<Application>()
        val ui = fr.leslignesclaires.kybernow.FullSession(context, true, true).plainHost()
        lateinit var input: InputModeManager
        rule.setContent { input = LocalInputModeManager.current; fr.leslignesclaires.kybernow.ui.KnTheme(FormFactor.TV, motion = false) { SessionOverlay(ui) } }
        rule.runOnIdle { input.requestInputMode(InputMode.Keyboard) }
        rule.waitForIdle()
        fun focused() = rule.onAllNodes(isFocused()).fetchSemanticsNodes().singleOrNull()?.config?.getOrNull(SemanticsProperties.Text)?.joinToString("")
        ui.panel = null
        rule.runOnIdle { ui.recenter++ }
        rule.waitForIdle()
        assertEquals("Reprendre", focused())
        ui.state.capsule.value = Capsule.Reconnecting(2, 5)
        rule.waitForIdle()
        ui.state.capsule.value = Capsule.Back(4)
        rule.waitForIdle()
        assertEquals("la place d'avant la coupure", "Reprendre", focused())
        rule.onRoot().performKeyInput { pressKey(Key.DirectionRight) }
        rule.waitForIdle()
        assertTrue("la flèche avance : ${focused()}", focused() != null && focused() != "Reprendre")
    }

    /** L'ordinateur est joint, et l'appareil ne montre rien : la phrase du cœur, sous le bon titre, même si l'ordinateur ne répond plus ensuite. */
    @Test
    fun `un décodeur qui ne montre rien garde la phrase du cœur`() {
        val core = "Cet appareil n'arrive pas à afficher l'image en HEVC ni en H.264. Essayez AV1 dans les réglages de l'ordinateur (Image, Format vidéo)."
        fun page(ui: SessionUi, s: ProblemState = ProblemState()): Problem {
            lateinit var p: Problem
            rule.setContent { AppFrame(FormFactor.TV, Appearance.DARK, true) { p = sessionProblem(ui, ui.state.ended.value!!, s, ProblemActions({}, {})) } }
            rule.waitForIdle()
            return p
        }
        val ui = fr.leslignesclaires.kybernow.FullSession(ApplicationProvider.getApplicationContext(), true, true).plainHost()
        ui.state.firstImageAt.set(0)
        ui.state.onStatus(Phase.FIRST_IMAGES.ordinal, 0, 0, null, false, false, false, null)
        ui.state.onStatus(Phase.ENDING.ordinal, 0, 0, null, false, false, false, null)
        ui.state.onStatus(Phase.ENDED.ordinal, 0, 0, core, false, false, false, null)
        val p = page(ui, ProblemState().apply { diagnosis = Diagnosis.SILENT })
        assertEquals("L’image n’arrive pas", p.title)
        assertEquals(core, p.lead)
        assertTrue(p.journal)
        assertEquals("Réessayer", p.acts.first().title)
        assertTrue("aucun redémarrage annoncé", !ui.state.stationRestarting.value && "redémarr" !in p.lead)
    }

    private fun borrower(tv: Boolean, more: SessionUi.() -> Unit = {}): SessionUi {
        val context = ApplicationProvider.getApplicationContext<Application>()
        val state = SessionState(context, Gamepads(context))
        state.phase.value = Phase.STREAMING
        state.firstImageAt.set(1)
        return SessionUi("Atelier", tv, state, fr.leslignesclaires.kybernow.SeenActions(), computerName = "Atelier", borrower = true, lender = "Camille").apply { passageDone = true; more() }
    }

    @Test
    fun `un ami ne voit aucun panneau vide`() {
        val ui = borrower(false) { barOpen = true }
        rule.setContent { AppFrame(FormFactor.PHONE, Appearance.DARK, true) { SessionOverlay(ui) } }
        assertTrue(rule.onAllNodesWithText("Image").fetchSemanticsNodes().isEmpty())
        rule.onNodeWithText("Son").assertExists()
        // Une définition à remettre : le panneau a de quoi se remplir.
        rule.runOnIdle { ui.state.restoreOffer.value = 2560 to 1440 }
        rule.onNodeWithText("Image").assertExists()
    }

    @Test
    fun `une session inactive demande, compte, et « Rester » répond`() {
        val seen = fr.leslignesclaires.kybernow.SeenActions()
        val state = SessionState(ApplicationProvider.getApplicationContext(), Gamepads(ApplicationProvider.getApplicationContext()))
        state.phase.value = Phase.STREAMING
        state.firstImageAt.set(1)
        var stayed = 0
        val ui = SessionUi("Atelier", false, state, object : SessionActions by seen { override fun stay() { stayed++ } }, computerName = "Atelier").apply { passageDone = true }
        rule.setContent { AppFrame(FormFactor.PHONE, Appearance.DARK, true) { SessionOverlay(ui) } }
        val notice = { left: Int -> """{"id":4,"ends_in":$left,"visible":true,"title":"Vous êtes toujours là ?","away":"Atelier : vous êtes toujours là ?","text":"Rien n'a bougé depuis 28 minutes.","stay":"Rester","left":"Il reste {time}"}""" }
        rule.runOnIdle { state.onIdle(notice(105)) }
        rule.onNodeWithText("Vous êtes toujours là ?").assertExists()
        rule.onNodeWithText("Rester").performClick()
        assertEquals(1, stayed)
        rule.runOnIdle { state.onIdle(null) }
        rule.onNodeWithText("Vous êtes toujours là ?").assertDoesNotExist()
    }

    @Test
    fun `la combinaison du menu compte quatre boutons`() {
        assertEquals(setOf(KeyEvent.KEYCODE_BUTTON_L1, KeyEvent.KEYCODE_BUTTON_R1, KeyEvent.KEYCODE_BUTTON_START, KeyEvent.KEYCODE_BUTTON_SELECT), SessionActivity.MENU_COMBO)
    }

    private fun page(form: Form, frame: FormFactor): () -> Int {
        var sent = 0
        val p = Problem(Who("Atelier"), "L'image n'arrive pas", "", acts = listOf(JourneyAct("Réessayer", Kind.Primary) {}), journal = true)
        rule.setContent { AppFrame(frame, Appearance.DARK, true) { ProblemPage(p, form, journal = { sent++ }, width = 914.dp) } }
        rule.onNode(hasText("Envoyer le journal")).assertExists()
        fr.leslignesclaires.kybernow.afterHold()
        rule.onNode(hasText("Envoyer le journal")).performClick()
        return { sent }
    }

    @Test
    fun `le journal s'envoie aussi du téléphone couché`() = assertEquals(1, page(Form.PhoneLand, FormFactor.PHONE)())

    @Test @Config(qualifiers = "fr-w960dp-h540dp-land-television-hdpi")
    fun `le journal s'envoie aussi de la télé`() = assertEquals(1, page(Form.Tv, FormFactor.TV)())
}
