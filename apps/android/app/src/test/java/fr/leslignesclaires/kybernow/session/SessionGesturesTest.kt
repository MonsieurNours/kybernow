package fr.leslignesclaires.kybernow.session

import android.app.Application
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.test.core.app.ApplicationProvider
import fr.leslignesclaires.kybernow.FakeCore
import fr.leslignesclaires.kybernow.FullSession
import fr.leslignesclaires.kybernow.afterHold
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.model.Gamepads
import fr.leslignesclaires.kybernow.session.bar.Panel
import fr.leslignesclaires.kybernow.ui.KnTheme
import fr.leslignesclaires.kybernow.ui.KnTokens
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** En session : couper le son ici, les vibrations, alléger l'image, passer à un autre ordinateur. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = Application::class, qualifiers = "fr-w914dp-h411dp-land-xxhdpi")
class SessionGesturesTest {
    @get:Rule val rule = createComposeRule()
    private val context get() = ApplicationProvider.getApplicationContext<Application>()
    private var recorded: fr.leslignesclaires.kybernow.core.RecordingState? = null
    private val asked = mutableListOf<String>()

    @Before fun fakeCore() = FakeCore.install()
    @After fun realCore() = FakeCore.reset()

    private fun session(guest: Boolean = false): SessionUi {
        val inner = FullSession(context, true, false).plainHost()
        lateinit var ui: SessionUi
        ui = SessionUi("Atelier", false, inner.state, object : SessionActions by inner.actions {
            override fun quit() { asked += "quitter vers ${ui.next}" }
            override fun setSilent(on: Boolean) { ui.silent = on; asked += "silence $on" }
            override fun setVibrates(on: Boolean) { ui.vibrates = on; asked += "vibrations $on" }
            override fun setSharp(on: Boolean) { asked += "texte net $on" }
            override fun openSettings() { asked += "réglages"; ui.barOpen = false; ui.settingsOpen = true }
            override fun tryAgain() { asked += "réessayer" }
            override fun lighten() { asked += "alléger" }
            override fun wakeOther(id: String) { asked += "réveiller $id" }
        }, guest = guest, computerName = "Atelier").apply { passageDone = true; settings = inner.settings; vibrates = true }
        ui.state.share.value = null
        recorded = ui.state.recording.value
        ui.state.recording.value = null
        return ui
    }

    private fun show(ui: SessionUi) { rule.setContent { KnTheme(FormFactor.PHONE, motion = false) { SessionOverlay(ui) } }; rule.waitForIdle(); afterHold() }
    private fun open(ui: SessionUi, p: Panel) { rule.runOnIdle { ui.barOpen = true; ui.panel = p }; rule.waitForIdle(); afterHold() }
    private fun flip(name: String) { rule.onAllNodes(hasContentDescription(name) or SemanticsMatcher.expectValue(androidx.compose.ui.semantics.SemanticsProperties.ContentDescription, listOf(name))).onFirst().performScrollTo().performClick(); rule.waitForIdle() }

    @Test fun le_son_se_coupe_ici_et_la_barre_le_dit() {
        val ui = session(); show(ui); open(ui, Panel.SOUND)
        flip("Couper le son ici")
        assertEquals(listOf("silence true"), asked)
        rule.runOnIdle { ui.panel = null }
        rule.waitForIdle()
        assertTrue(rule.onAllNodesWithText("Son coupé", substring = true).fetchSemanticsNodes().isNotEmpty())
    }

    @Test fun les_vibrations_se_coupent_et_une_console_n_en_dit_rien() {
        val ui = session(); show(ui); open(ui, Panel.CONTROLS)
        flip("Vibrations")
        assertEquals(listOf("vibrations false"), asked)
        rule.runOnIdle { ui.vibrates = null }
        rule.onNodeWithText("Vibrations").assertDoesNotExist()
    }

    @Test fun le_choix_des_vibrations_se_garde() {
        val pads = Gamepads(context)
        assertTrue(pads.vibrates.value)
        pads.setVibrates(false)
        assertFalse(pads.vibrates.value)
        assertFalse("relu au lancement suivant", Gamepads(context).vibrates.value)
    }

    @Test fun l_image_ne_s_allege_que_si_elle_peut() {
        val ui = session()
        ui.state.virtualDisplay.value = true
        fun can(w: Int, h: Int, r: Int): Boolean { ui.state.mode.value = Triple(w, h, r); return ui.canLighten() }
        assertTrue(can(2560, 1440, 120))
        assertTrue("plus d'images que 60", can(1920, 1080, 120))
        assertFalse(can(1920, 1080, 60))
        assertFalse(can(1280, 720, 60))
        ui.state.virtualDisplay.value = false
        assertFalse("le vrai écran de l'ordinateur ne change pas", can(2560, 1440, 120))
        ui.state.virtualDisplay.value = true
        ui.lightened = true
        assertFalse("une fois par session", can(2560, 1440, 120))
        assertFalse(session(guest = true).also { it.state.mode.value = Triple(3840, 2160, 60) }.canLighten())
    }

    @Test fun l_avis_du_reseau_propose_d_alleger() {
        val ui = session()
        ui.state.mode.value = Triple(2560, 1440, 120); ui.state.virtualDisplay.value = true
        show(ui)
        rule.runOnIdle { ui.state.capsule.value = Capsule.Weak(55, 24) }
        rule.waitForIdle(); afterHold()
        rule.onNodeWithText("Alléger l’image").performClick()
        assertEquals(listOf("alléger"), asked)
        rule.runOnIdle { ui.lightened = true }
        rule.onNodeWithText("Alléger l’image").assertDoesNotExist()
        rule.onNodeWithText("Voir pourquoi").assertExists()
    }

    /** Le cœur annonce la nouvelle taille à sa façon : la confirmation reste. */
    @Test fun la_confirmation_de_l_image_allegee_reste() {
        val ui = session(); show(ui)
        ui.state.show(Capsule.PictureLightened, 5000)
        ui.state.onNotice(3, 1920, 1080, false, 0, 0, true, null)
        ui.state.onNotice(1, 1920, 1080, false, 0, 0, true, null)
        org.robolectric.shadows.ShadowLooper.idleMainLooper()
        assertEquals(Capsule.PictureLightened, ui.state.capsule.value)
        rule.waitForIdle(); afterHold()
        rule.onNodeWithText("Image en 1920", substring = true).assertExists()
    }

    /** « Tous les réglages » : la page prend tout l'écran, la barre n'est plus composée dessous. */
    @Test fun tous_les_reglages_s_ouvrent_par_dessus_la_session() {
        val ui = session(); ui.settingsPage = { androidx.compose.foundation.text.BasicText("La page") }
        show(ui); open(ui, Panel.PICTURE)
        rule.onNodeWithText("Tous les réglages").performScrollTo().performClick()
        rule.waitForIdle()
        assertEquals(listOf("réglages"), asked)
        rule.onNodeWithText("La page").assertExists()
        rule.onNodeWithText("Se déconnecter").assertDoesNotExist()
        assertTrue(ui.covering)
        // La session s'arrête : la page s'en va avec le reste.
        rule.runOnIdle { ui.closeAll() }
        rule.onNodeWithText("La page").assertDoesNotExist()
    }

    /** La liaison tombe alors que le son vient de changer : la question reste, l'avis attend le retour de l'image. */
    @Test fun un_avis_ne_prend_pas_la_place_de_la_coupure() {
        val s = session().state
        fun main() = org.robolectric.shadows.ShadowLooper.idleMainLooper()
        fun status(p: Phase) { s.onStatus(p.ordinal, 1, 5, null, false, false, false, null); main() }
        status(Phase.RECONNECTING)
        s.show(Capsule.NextTime); main()
        assertEquals(Capsule.Reconnecting(1, 5), s.capsule.value)
        status(Phase.STREAMING)
        assertTrue("${s.capsule.value}", s.capsule.value is Capsule.Back)
        org.robolectric.shadows.ShadowLooper.idleMainLooper(5, java.util.concurrent.TimeUnit.SECONDS)
        assertEquals(Capsule.NextTime, s.capsule.value)
    }

    /** Une demande se lit, et se répond, par-dessus les réglages ouverts. */
    @Test fun une_demande_se_voit_par_dessus_les_reglages() {
        val ui = session(); ui.settingsPage = { androidx.compose.foundation.text.BasicText("La page") }
        show(ui); rule.runOnIdle { ui.barOpen = false; ui.settingsOpen = true; ui.state.capsule.value = Capsule.ShareRequest("Camille") }
        rule.waitForIdle()
        rule.onNodeWithText("La page").assertExists()
        rule.onNodeWithText("Camille", substring = true).assertExists()
    }

    /** Un invité ou un ami n'a pas les réglages de l'ordinateur. */
    @Test fun sans_ordinateur_a_soi_pas_de_reglages() {
        val ui = session(); show(ui); open(ui, Panel.PICTURE)
        rule.onNodeWithText("Tous les réglages").assertDoesNotExist()
    }

    @Test fun le_texte_net_se_choisit_en_session() {
        val ui = session(); ui.colours = fr.leslignesclaires.kybernow.model.SessionMode.Colours(sharp = false, byProfile = false, refused = null)
        ui.hdrState = fr.leslignesclaires.kybernow.model.HdrState.HIDDEN
        show(ui); open(ui, Panel.PICTURE)
        rule.onNodeWithText("Texte net").performScrollTo().performClick()
        assertEquals(listOf("texte net true"), asked)
        // Le format ne le prend pas : grisé, avec la raison.
        rule.runOnIdle { ui.colours = fr.leslignesclaires.kybernow.model.SessionMode.Colours(false, false, fr.leslignesclaires.kybernow.model.SessionMode.Colours.Refused.H264) }
        rule.onNodeWithText("Le texte net et le HDR demandent HEVC.").assertExists()
        rule.onNodeWithText("Texte net").performClick()
        assertEquals(1, asked.size)
    }

    /** « Vibrations » coupe celles de l'ordinateur ; une console, qui règle les siennes, vibre toujours. */
    @Test fun les_vibrations_d_une_console_passent_quand_meme() {
        val pads = fr.leslignesclaires.kybernow.model.Gamepads(context)
        val felt = java.util.concurrent.LinkedBlockingQueue<Int>()
        pads.onScreenRumble = { if (!it.off) felt += it.large }
        try {
            pads.setVibrates(false)
            pads.rumble(fr.leslignesclaires.kybernow.model.Gamepads.ON_SCREEN_ID, 65535, 0, 100)
            assertEquals(null, felt.poll(300, java.util.concurrent.TimeUnit.MILLISECONDS))
            pads.rumble(fr.leslignesclaires.kybernow.model.Gamepads.ON_SCREEN_ID, 65535, 0, 100, console = true)
            assertEquals(255, felt.poll(2, java.util.concurrent.TimeUnit.SECONDS))
        } finally { pads.setVibrates(true) }
    }

    /** Pendant le réveil, « Réveiller » reste, grisé. */
    @Test fun reveiller_reste_pendant_le_reveil() {
        val ui = session(); others(ui); show(ui); open(ui, Panel.COMPUTER)
        rule.runOnIdle { ui.others = ui.others.map { if (it.name == "Grenier") Other(it.name, it.on, it.tint, it.id, waking = true, wakes = true) else it } }
        rule.waitForIdle()
        rule.onNodeWithContentDescription("Réveiller, Grenier").performScrollTo().assertIsNotEnabled()
    }

    private val p1440 = Triple(2560, 1440, 60)
    private val p1080 = Triple(1920, 1080, 60)

    /** La liaison tombe pendant que l'on choisit une définition : rien ne part, la question de la coupure reste. */
    @Test fun une_definition_choisie_pendant_une_coupure_attend() {
        val s = session().state
        fun status(p: Phase) { s.onStatus(p.ordinal, 1, 5, null, false, false, false, null); org.robolectric.shadows.ShadowLooper.idleMainLooper() }
        fun choose() = fr.leslignesclaires.kybernow.model.SessionMode.resize(p1080, p1440, p1440, able = true, cut = s.cut)
        assertEquals(fr.leslignesclaires.kybernow.model.SessionMode.Resize.ASK, choose())
        status(Phase.RECONNECTING)
        assertEquals(fr.leslignesclaires.kybernow.model.SessionMode.Resize.LATER, choose())
        // L'ordinateur répond, l'image pas encore : toujours coupé.
        status(Phase.CONNECTING); status(Phase.FIRST_IMAGES)
        assertEquals(fr.leslignesclaires.kybernow.model.SessionMode.Resize.LATER, choose())
        assertEquals(Capsule.Reconnecting(1, 5), s.capsule.value)
        status(Phase.STREAMING)
        assertEquals(fr.leslignesclaires.kybernow.model.SessionMode.Resize.ASK, choose())
    }

    /** 1080p, puis retour à la taille affichée avant que l'écran soit refait : le retour se demande aussi. */
    @Test fun revenir_sur_une_definition_en_route_se_demande() {
        val r = fr.leslignesclaires.kybernow.model.SessionMode
        assertEquals("déjà là", fr.leslignesclaires.kybernow.model.SessionMode.Resize.DONE, r.resize(p1440, asked = p1440, shown = p1440, able = true, cut = false))
        assertEquals("1080p en route, 1440p affiché", fr.leslignesclaires.kybernow.model.SessionMode.Resize.ASK, r.resize(p1440, asked = p1080, shown = p1440, able = true, cut = false))
        assertEquals("l'ordinateur a changé d'écran lui-même", fr.leslignesclaires.kybernow.model.SessionMode.Resize.ASK, r.resize(p1440, asked = p1440, shown = p1080, able = true, cut = false))
        assertEquals("pas encore dit", fr.leslignesclaires.kybernow.model.SessionMode.Resize.DONE, r.resize(p1440, asked = p1440, shown = null, able = true, cut = false))
        assertEquals("autre cadence", fr.leslignesclaires.kybernow.model.SessionMode.Resize.LATER, r.resize(Triple(3840, 2160, 30), asked = p1440, shown = p1440, able = true, cut = false))
        assertEquals("ses propres écrans", fr.leslignesclaires.kybernow.model.SessionMode.Resize.LATER, r.resize(p1080, asked = p1440, shown = p1440, able = false, cut = false))
    }

    /** L'ordinateur refuse l'écran : l'app l'apprend, et la ligne dit quand la définition vaudra. */
    @Test fun une_definition_refusee_attend_la_prochaine_connexion() {
        val ui = session(); val told = mutableListOf<Boolean>()
        ui.state.onAdapted = { told += it; if (!it) ui.keepLater("def") }
        show(ui); open(ui, Panel.PICTURE)
        rule.onNodeWithText("À partir de la prochaine connexion").assertDoesNotExist()
        ui.state.onNotice(5, 0, 0, false, 0, 0, false, "refusé")
        org.robolectric.shadows.ShadowLooper.idleMainLooper(); rule.waitForIdle()
        assertEquals(listOf(false), told)
        rule.onNodeWithText("À partir de la prochaine connexion").assertExists()
    }

    /** Une coupure : « Réessayer » pour son ordinateur ; un invité n'a que « Quitter ». */
    @Test fun une_coupure_propose_de_reessayer() {
        val ui = session(); show(ui)
        rule.runOnIdle { ui.barOpen = false; ui.state.capsule.value = Capsule.Reconnecting(1, 5) }
        rule.waitForIdle(); afterHold()
        rule.onNodeWithText("Réessayer").performClick()
        assertEquals(listOf("réessayer"), asked)
        rule.runOnIdle { ui.settings = null }
        rule.onNodeWithText("Réessayer").assertDoesNotExist()
        rule.onNodeWithText("Se déconnecter").assertExists()
    }

    /** Au toucher, une demande pousse la page des réglages : rien de ce qui est en haut n'est couvert. Un avis bref, lui, passe devant. */
    @Test fun une_demande_laisse_la_page_lisible() {
        val ui = session(); ui.settingsPage = { androidx.compose.foundation.text.BasicText("Reprendre") }
        show(ui); rule.runOnIdle { ui.barOpen = false; ui.settingsOpen = true }
        rule.waitForIdle()
        fun top() = rule.onNodeWithText("Reprendre").fetchSemanticsNode().boundsInRoot.top
        assertEquals(0f, top())
        rule.runOnIdle { ui.state.capsule.value = Capsule.NextTime }
        rule.waitForIdle(); assertEquals(0f, top())
        rule.runOnIdle { ui.state.capsule.value = Capsule.Weak(49, 17) }
        rule.mainClock.advanceTimeBy(600); rule.waitForIdle()
        val card = rule.onNodeWithText("Voir pourquoi").fetchSemanticsNode().boundsInRoot
        assertTrue("${top()} sous ${card.bottom}", top() >= card.bottom)
        rule.runOnIdle { ui.state.capsule.value = null }
        rule.mainClock.advanceTimeBy(600); rule.waitForIdle()
        assertEquals(0f, top())
    }

    private fun others(ui: SessionUi) { ui.others = listOf(Other("Studio", true, KnTokens.Tint.Glacier, "s"), Other("Grenier", false, KnTokens.Tint.Spectre, "g"), Other("Cave", false, KnTokens.Tint.Spectre, "c", wakes = false)) }

    @Test fun un_autre_ordinateur_s_ouvre_ou_se_reveille() {
        val ui = session().also(::others); show(ui); open(ui, Panel.COMPUTER)
        rule.onNode(hasContentDescription("Réveiller, Grenier") and hasClickAction()).performScrollTo().performClick()
        // Sans adresse MAC : rien à proposer.
        rule.onNode(hasContentDescription("Réveiller, Cave")).assertDoesNotExist()
        rule.onNode(hasContentDescription("Ouvrir, Studio") and hasClickAction()).performScrollTo().performClick()
        assertEquals(listOf("réveiller g", "quitter vers s"), asked)
        rule.runOnIdle { ui.others = listOf(Other("Grenier", false, KnTokens.Tint.Spectre, "g", waking = true)) }
        rule.onNodeWithText("Réveil de l’ordinateur…").assertExists()
    }

    @Test fun rester_oublie_l_ordinateur_qui_devait_suivre() {
        val ui = session().also(::others)
        ui.state.recording.value = recorded?.copy(active = true)
        show(ui)
        rule.runOnIdle { ui.goTo("s") }
        rule.waitForIdle(); afterHold()
        assertTrue("l'enregistrement s'arrêterait : la question d'abord", asked.isEmpty() && ui.leaveAsk)
        rule.onNodeWithText("Rester").performClick()
        rule.waitForIdle()
        assertNull(ui.next)
        rule.runOnIdle { ui.goTo("s") }
        rule.waitForIdle(); afterHold()
        rule.onNodeWithText("Se déconnecter").performClick()
        assertEquals(listOf("quitter vers s"), asked)
    }
}
