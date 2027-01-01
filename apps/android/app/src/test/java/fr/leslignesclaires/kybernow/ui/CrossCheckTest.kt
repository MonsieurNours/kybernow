package fr.leslignesclaires.kybernow.ui

import android.app.Application
import android.os.Looper
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.isFocused
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.pressKey
import fr.leslignesclaires.kybernow.FakeCore
import fr.leslignesclaires.kybernow.FullSession
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.core.Lend
import fr.leslignesclaires.kybernow.core.LendRequest
import fr.leslignesclaires.kybernow.model.Host
import fr.leslignesclaires.kybernow.model.HostSettings
import fr.leslignesclaires.kybernow.model.HostStore
import fr.leslignesclaires.kybernow.playstation.PsConsole
import fr.leslignesclaires.kybernow.session.Capsule
import fr.leslignesclaires.kybernow.session.Ended
import fr.leslignesclaires.kybernow.session.ProblemActions
import fr.leslignesclaires.kybernow.session.ProblemState
import fr.leslignesclaires.kybernow.session.SessionActions
import fr.leslignesclaires.kybernow.session.SessionOverlay
import fr.leslignesclaires.kybernow.session.SessionUi
import fr.leslignesclaires.kybernow.session.sessionProblem
import fr.leslignesclaires.kybernow.ui.connection.Problem
import fr.leslignesclaires.kybernow.ui.connection.ReinstalledPage
import fr.leslignesclaires.kybernow.ui.cristal.Appearance
import fr.leslignesclaires.kybernow.ui.cristal.Cristal
import fr.leslignesclaires.kybernow.ui.cristal.Form
import fr.leslignesclaires.kybernow.ui.home.StageAct
import fr.leslignesclaires.kybernow.ui.home.StageActions
import fr.leslignesclaires.kybernow.ui.home.StageItem
import fr.leslignesclaires.kybernow.ui.home.TvHome
import fr.leslignesclaires.kybernow.ui.start.AddressPage
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.util.concurrent.TimeUnit

/** La vérification croisée des règles de la 0.90 (docs/link-ui.md) : un essai par écart corrigé. */
@OptIn(androidx.compose.ui.test.ExperimentalTestApi::class)
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = Application::class, qualifiers = "fr-w960dp-h540dp-land-television-hdpi")
class CrossCheckTest {
    @get:Rule val rule = createAndroidComposeRule<androidx.activity.ComponentActivity>()

    @Before fun fakeCore() = FakeCore.install()
    @After fun realCore() = FakeCore.reset()

    private fun tv(content: @Composable () -> Unit) {
        rule.setContent {
            LocalInputModeManager.current.requestInputMode(InputMode.Keyboard)
            KnTheme(FormFactor.TV, motion = false) { AppFrame(FormFactor.TV, Appearance.DARK) { Box(Modifier.fillMaxSize()) { content() } } }
        }
        rule.waitForIdle()
        fr.leslignesclaires.kybernow.afterHold()
    }
    private fun SemanticsNode.name(): String = (config.getOrNull(SemanticsProperties.ContentDescription)?.joinToString() ?: config.getOrNull(SemanticsProperties.Text)?.joinToString("") { it.text } ?: children.joinToString(" ") { it.name() }).ifEmpty { "?" }
    private fun at() = rule.onAllNodes(isFocused()).fetchSemanticsNodes().joinToString("|") { it.name() }
    private fun press(k: Key) { rule.onNode(isFocused()).performKeyInput { pressKey(k) }; rule.waitForIdle() }
    private fun back() { rule.runOnUiThread { rule.activity.onBackPressedDispatcher.onBackPressed() }; rule.waitForIdle() }
    private fun main(ms: Long = 0) { shadowOf(Looper.getMainLooper()).idleFor(ms, TimeUnit.MILLISECONDS); rule.waitForIdle() }

    private fun item(id: String, primary: StageAct = StageAct("Se connecter") {}) = StageItem(id, "Ordinateur $id", "Windows 11 Pro", state = "En ligne", primary = primary, second = StageAct("Votre ordinateur") {})

    // L'accueil d'une télé

    @Test
    fun retour_depuis_le_haut_revient_a_se_connecter_puis_quitte() {
        var left = 0
        tv { BackHandler { left++ }; TvHome(listOf(item("a")), 0, StageActions(), null) }
        press(Key.DirectionUp)
        assertFalse(at(), at() == "Se connecter")
        back()
        assertEquals("Se connecter", at())
        assertEquals(0, left)
        back()
        assertEquals("de là, l'app se quitte", 1, left)
    }

    @Test
    fun un_bouton_occupe_garde_le_focus_et_ne_fait_rien() {
        var asked = 0
        var busy by mutableStateOf(false)
        tv { TvHome(listOf(item("a", if (busy) StageAct("Connexion…", enabled = false) { asked++ } else StageAct("Se connecter") { busy = true })), 0, StageActions(), null) }
        press(Key.DirectionCenter)
        assertEquals("Connexion…", at())
        press(Key.DirectionCenter)
        assertEquals(0, asked)
        busy = false
        rule.waitForIdle()
        assertEquals("Se connecter", at())
    }

    @Test
    fun un_ordinateur_qui_arrive_ne_prend_pas_la_place_de_celui_qu_on_vise() {
        var items by mutableStateOf(listOf(item("a"), item("b"), item("c")))
        tv { TvHome(items, 0, StageActions(), null) }
        repeat(3) { press(Key.DirectionDown) }
        press(Key.DirectionRight)
        val aimed = at()
        assertTrue(aimed, aimed.startsWith("Ordinateur"))
        items = listOf(items[0], item("nouveau")) + items.drop(1)
        rule.waitForIdle()
        assertEquals(aimed, at())
    }

    // Les pages

    @Test
    fun une_empreinte_changee_vise_ne_pas_se_connecter() {
        var ready by mutableStateOf(false)
        tv { ReinstalledPage("PC du salon", "7C41", "9A02", Form.Tv, {}, {}, {}, ready = ready) }
        assertEquals("Ne pas me connecter", at())
        ready = true
        rule.waitForIdle()
        assertEquals("Ne pas me connecter", at())
    }

    /** Ouvrir un lien ne contacte personne : son adresse est écrite, « Continuer » la cherche. */
    @Test
    fun l_adresse_d_un_lien_attend_continuer() {
        val asked = mutableListOf<String>()
        tv { AddressPage(null, "198.51.100.7:9443", false, null, { asked += it }, {}) }
        main(2000)
        assertTrue("$asked", asked.isEmpty())
    }

    // En session

    private fun session(borrower: Boolean = false, answers: MutableList<String> = mutableListOf()): SessionUi {
        val inner = FullSession(rule.activity, true, true).plainHost()
        val actions = object : SessionActions by inner.actions { override fun lendAnswer(request: LendRequest, accept: Boolean) { answers += "${request.id} $accept" } }
        return SessionUi("Atelier", true, inner.state, actions, borrower = borrower, lender = if (borrower) "Léa" else "", computerName = "Atelier").apply { passageDone = true }
    }

    @Test
    fun partir_pendant_un_enregistrement_vise_rester() {
        val ui = session()
        tv { SessionOverlay(ui) }
        ui.leaveAsk = true
        rule.waitForIdle()
        assertEquals("Rester", at())
    }

    @Test
    fun rendre_l_ordinateur_vise_rester() {
        val ui = session(borrower = true)
        tv { SessionOverlay(ui) }
        ui.giveBackConfirm = true
        rule.waitForIdle()
        assertEquals("Rester", at())
    }

    private fun asks(vararg ids: String) = """{"enabled":true,"state":"free","requests":[${ids.joinToString(",") { """{"id":"$it","name":"$it","kind":"code","app":"ios","via":"lan","since":1}""" }}]}"""

    /** La demande tient deux minutes ; les autres avis attendent, une coupure passe devant puis la rend. */
    @Test
    fun une_demande_d_emprunt_reste_jusqu_a_la_reponse() {
        val s = session().state
        fun said() = (s.capsule.value as? Capsule.LendRequest)?.id
        s.onLend(asks("Léa"))
        main()
        assertEquals("Léa", said())
        s.show(Capsule.ByRelay, 6000)
        main(30_000)
        assertEquals("l'autre avis attend", "Léa", said())
        s.show(Capsule.Reconnecting(1, 5), 0)
        main()
        assertTrue("${s.capsule.value}", s.capsule.value is Capsule.Reconnecting)
        s.show(Capsule.Back(4))
        main(4100)
        assertEquals("après la coupure, elle revient", "Léa", said())
        s.onLend(asks())
        main()
        assertEquals("répondue ou retirée, elle s'en va", null, said())
    }

    @Test
    fun une_demande_sans_reponse_s_efface_apres_deux_minutes() {
        val s = session().state
        s.onLend(asks("Léa"))
        main(119_000)
        assertTrue(s.capsule.value is Capsule.LendRequest)
        main(2_000)
        assertEquals(null, s.capsule.value)
    }

    @Test
    fun la_reponse_se_donne_dans_l_avis() {
        val answers = mutableListOf<String>()
        val ui = session(answers = answers)
        ui.menuOpen = false
        tv { SessionOverlay(ui) }
        ui.state.onLend(asks("Léa"))
        main()
        rule.onNode(androidx.compose.ui.test.hasText("Refuser")).assertExists()
        fr.leslignesclaires.kybernow.afterHold()
        rule.onNode(androidx.compose.ui.test.hasText("Accepter")).performClickNow()
        assertEquals(listOf("Léa true"), answers)
    }

    private fun slot(since: Long = 1) = asks("Léa").replace("\"since\":1", "\"since\":$since,\"slot\":true")

    /** Un créneau compte à rebours depuis son arrivée, se ferme d'un « Compris », et part de lui-même à la fin. */
    @Test
    fun un_creneau_compte_et_se_ferme() {
        val answers = mutableListOf<String>()
        val ui = session(answers = answers)
        ui.menuOpen = false
        var clock = 1_000_000L
        ui.state.clockMs = { clock }
        var shown by mutableStateOf(false)
        var said = ""
        tv { SessionOverlay(ui); if (shown) said = fr.leslignesclaires.kybernow.session.bar.lendSlotText(ui, "Léa") }
        // La vue d'abord, vide : ce qui suit arrive pendant la session, quoi que dise l'horloge de l'ordinateur.
        ui.state.onLend(asks()); ui.state.onLend(slot())
        main()
        assertEquals(120_000, ui.state.lendLeft("Léa"))
        rule.onNode(androidx.compose.ui.test.hasText("Pas cette fois")).assertExists()
        clock += 62_000
        assertEquals(58_000, ui.state.lendLeft("Léa"))
        // Une coupure passe, puis l'avis revient : avec le temps qui reste, pas deux minutes de plus.
        ui.state.show(Capsule.Reconnecting(1, 5), 0); main()
        ui.state.show(Capsule.Back(4)); main(4100)
        assertTrue(ui.state.capsule.value is Capsule.LendRequest)
        shown = true
        rule.waitForIdle()
        assertEquals("L’ordinateur lui est prêté dans 0:58.", said)
        assertEquals("lu une fois, pas chaque seconde", 1, rule.onAllNodes(androidx.compose.ui.test.hasText("lui est prêté dans 2", substring = true)).fetchSemanticsNodes().size)
        fr.leslignesclaires.kybernow.afterHold()
        rule.onNode(androidx.compose.ui.test.hasText("Compris")).performClickNow()
        assertEquals("compris : rien n'est répondu, l'avis s'en va", null, ui.state.capsule.value)
        assertEquals(emptyList<String>(), answers)
        ui.state.onLend(slot()); main()
        assertEquals("il ne revient pas", null, ui.state.capsule.value)
    }

    @Test
    fun un_creneau_se_refuse_et_finit_a_l_heure() {
        val answers = mutableListOf<String>()
        val ui = session(answers = answers)
        ui.menuOpen = false
        tv { SessionOverlay(ui) }
        ui.state.onLend(asks()); ui.state.onLend(slot())
        main()
        fr.leslignesclaires.kybernow.afterHold()
        rule.onNode(androidx.compose.ui.test.hasText("Pas cette fois")).performClickNow()
        assertEquals(listOf("Léa false"), answers)
        main(121_000)
        assertEquals("la fin du compte le retire", null, ui.state.capsule.value)
    }

    /** La demande attend derrière une coupure ; l'avis qui suit finit de lui-même ou par le cœur : elle revient. */
    @Test
    fun une_demande_survit_a_une_adaptation() {
        val s = session().state
        s.onLend(asks("Léa")); main()
        s.show(Capsule.Reconnecting(1, 5), 0); main()
        s.show(Capsule.Adapting(1920, 1080), 0); main()
        s.onNotice(4, 0, 0, false, 0, 0, false, null); main()
        assertEquals("Léa", (s.capsule.value as? Capsule.LendRequest)?.id)
    }

    private fun androidx.compose.ui.test.SemanticsNodeInteraction.performClickNow() { rule.runOnUiThread { fetchSemanticsNode().let { n -> generateSequence(n) { it.parent }.firstNotNullOf { it.config.getOrNull(androidx.compose.ui.semantics.SemanticsActions.OnClick) }.action!!.invoke() } }; rule.waitForIdle() }

    // La fin d'une session

    private fun page(ui: SessionUi, s: ProblemState = ProblemState(), error: String? = null): () -> Problem {
        lateinit var p: Problem
        tv { p = sessionProblem(ui, Ended(error, null, null, null), s, ProblemActions({}, {})) }
        return { p }
    }

    @Test
    fun finie_d_ailleurs_elle_le_dit_et_se_reprend() {
        val p = page(session(), ProblemState().apply { elsewhere = true })()
        assertEquals("La session sur Atelier est terminée", p.title)
        assertEquals(listOf("Reprendre la main", "Revenir à l’accueil"), p.acts.map { it.title })
    }

    @Test
    fun un_pret_coupe_dit_la_connexion_puis_la_fin() {
        val ui = session(borrower = true)
        val p = page(ui, error = "l'ordinateur ne répond plus")
        assertEquals("La connexion s’est coupée", p().title)
        assertEquals("Revenir", p().acts.first().title)
        ui.comeBackOver = true
        rule.waitForIdle()
        assertEquals("Le prêt est terminé", p().title)
        assertEquals("rien où revenir", 1, p().acts.size)
    }

    // Ce qui se garde

    @Test
    fun la_derniere_image_ne_se_garde_que_si_on_le_veut() {
        assertTrue(HostSettings.parse(JSONObject()).keepPicture)
        assertFalse(HostSettings.parse(HostSettings(keepPicture = false).json()).keepPicture)
        val c = PsConsole(hostId = "AB", name = "PS5", model = "PS5", address = "", target = "")
        assertTrue(PsConsole.parse(c.json().apply { remove("keep_picture") }).keepPicture)
        assertFalse(PsConsole.parse(c.copy(keepPicture = false).json()).keepPicture)
        val store = HostStore(rule.activity)
        store.put(Host("a", "Atelier", "192.0.2.10", 9443, null, ""))
        store.imageFile("a").writeBytes(byteArrayOf(1))
        store.update("a") { it.copy(name = "Studio") }
        assertTrue(store.imageFile("a").exists())
        store.update("a") { it.copy(settings = it.settings.copy(keepPicture = false)) }
        assertFalse(store.imageFile("a").exists())
    }

    @Test
    fun un_preavis_n_annonce_jamais_plus_de_deux_minutes() {
        assertEquals(118, Lend.noticeLeft(1000, 882))
        assertEquals("l'horloge de l'appareil retarde d'une minute", 120, Lend.noticeLeft(1000, 820))
        assertEquals(0, Lend.noticeLeft(1000, 1060))
    }

    @Test
    fun un_contraste_eleve_ne_laisse_rien_en_demi_teinte() {
        for (dark in listOf(true, false)) for (over in listOf(true, false)) Cristal(dark, overPicture = over, contrast = true).let { c ->
            for (x in listOf(c.textSecond, c.muted, c.faint)) assertEquals(c.text, x)
            assertEquals(c.text.copy(alpha = 0.6f), c.line)
            assertEquals(c.text.copy(alpha = 0.8f), c.lineStrong)
        }
    }
}
