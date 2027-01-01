package fr.leslignesclaires.kybernow.ui

import fr.leslignesclaires.kybernow.ui.connection.Connecting
import fr.leslignesclaires.kybernow.ui.connection.ConnectionScreen
import fr.leslignesclaires.kybernow.ui.cristal.Form
import android.app.Application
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
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.pressKey
import fr.leslignesclaires.kybernow.FakeCore
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.ui.cristal.Appearance
import fr.leslignesclaires.kybernow.core.AccessRequest
import fr.leslignesclaires.kybernow.core.AccountSummary
import fr.leslignesclaires.kybernow.core.RelayProbe
import fr.leslignesclaires.kybernow.core.ShareLink
import fr.leslignesclaires.kybernow.core.ShareQuality
import fr.leslignesclaires.kybernow.core.ShareTarget
import fr.leslignesclaires.kybernow.core.TvCode
import fr.leslignesclaires.kybernow.model.Announced
import fr.leslignesclaires.kybernow.model.Gamepad
import fr.leslignesclaires.kybernow.model.PadAxes
import fr.leslignesclaires.kybernow.core.Pad
import fr.leslignesclaires.kybernow.playstation.PsConsole
import fr.leslignesclaires.kybernow.playstation.PsStatus
import fr.leslignesclaires.kybernow.ui.account.AccessStep
import fr.leslignesclaires.kybernow.ui.account.CodeStep
import fr.leslignesclaires.kybernow.ui.account.RelayCheck
import fr.leslignesclaires.kybernow.ui.gamepads.GamepadsContent
import fr.leslignesclaires.kybernow.ui.gamepads.PadLive
import fr.leslignesclaires.kybernow.ui.settings.ConsoleSettingsContent
import fr.leslignesclaires.kybernow.ui.start.AccessPage
import fr.leslignesclaires.kybernow.ui.start.AddListPage
import fr.leslignesclaires.kybernow.ui.start.AddWays
import fr.leslignesclaires.kybernow.ui.start.AwayQuestion
import fr.leslignesclaires.kybernow.ui.start.CheckPage
import fr.leslignesclaires.kybernow.ui.start.ComparePage
import fr.leslignesclaires.kybernow.ui.start.DeviceAccessPage
import fr.leslignesclaires.kybernow.ui.start.InvitePage
import fr.leslignesclaires.kybernow.ui.start.JoinOverPage
import fr.leslignesclaires.kybernow.ui.start.JoinPage
import fr.leslignesclaires.kybernow.ui.start.JoinWait
import fr.leslignesclaires.kybernow.ui.start.ManagePage
import fr.leslignesclaires.kybernow.ui.start.RelayPage
import fr.leslignesclaires.kybernow.ui.start.Seen
import fr.leslignesclaires.kybernow.ui.start.TvAccountPage
import fr.leslignesclaires.kybernow.ui.start.WelcomePages
import fr.leslignesclaires.kybernow.ui.welcome.WelcomeActions
import fr.leslignesclaires.kybernow.ui.welcome.WelcomeUi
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

/** Les pages d'ajout, de premiers pas, de compte et des consoles, à la télécommande : on y entre, on va partout, le focus se voit toujours. */
@OptIn(androidx.compose.ui.test.ExperimentalTestApi::class)
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = Application::class, qualifiers = "fr-w960dp-h540dp-land-television-hdpi")
class StartRemoteTest {
    @get:Rule val rule = createAndroidComposeRule<androidx.activity.ComponentActivity>()

    @Before fun fakeCore() = FakeCore.install()
    @After fun realCore() = FakeCore.reset()

    private fun name(n: SemanticsNode): String = (n.config.getOrNull(SemanticsProperties.ContentDescription)?.joinToString() ?: n.config.getOrNull(SemanticsProperties.Text)?.joinToString("") { it.text } ?: n.children.joinToString(" ") { name(it) }).ifEmpty { "?" }

    /** Chaque page : un focus dès l'ouverture, puis quarante touches dans les quatre sens ; une phrase par défaut trouvé. */
    private fun walk(vararg pages: Pair<String, @Composable () -> Unit>) {
        var at by mutableStateOf(0)
        rule.setContent {
            LocalInputModeManager.current.requestInputMode(InputMode.Keyboard)
            KnTheme(FormFactor.TV, motion = false) { AppFrame(FormFactor.TV, Appearance.DARK) { androidx.compose.runtime.key(at) { pages[at].second() } } }
        }
        val wrong = mutableListOf<String>()
        for (i in pages.indices) {
            at = i
            rule.waitForIdle()
            val seen = mutableSetOf<String>()
            fun check(step: String): Boolean {
                val all = rule.onAllNodes(isFocused()).fetchSemanticsNodes()
                if (all.size != 1) { wrong += "${pages[i].first}, $step : ${all.size} éléments ont le focus"; return false }
                val n = all[0]
                seen += name(n)
                if (n.boundsInRoot.width < n.size.width - 2 || n.boundsInRoot.height < n.size.height - 2) wrong += "${pages[i].first}, $step : « ${name(n)} » coupé, ${n.boundsInRoot} pour ${n.size}"
                return true
            }
            if (!check("ouverture")) continue
            for (k in listOf(Key.DirectionDown, Key.DirectionRight, Key.DirectionDown, Key.DirectionLeft, Key.DirectionUp, Key.DirectionRight, Key.DirectionUp, Key.DirectionLeft)) for (n in 1..5) {
                rule.onNode(isFocused()).performKeyInput { pressKey(k) }
                rule.waitForIdle()
                if (!check("$k $n")) break
            }
            println("${pages[i].first} : ${seen.size} atteints, $seen")
        }
        assertEquals(emptyList<String>(), wrong.distinct())
    }

    private val found = listOf(Announced("s", "PC du salon", "192.168.1.30", 47990, "sha256:aa"))

    @Test
    fun premiers_pas() = walk(*(0..2).map { p -> "bienvenue $p" to @Composable { WelcomePages(null, WelcomeUi(p, found), WelcomeActions()) } }.toTypedArray())

    @Test
    fun ajouter() = walk(
        "liste" to { AddListPage(null, List(6) { Seen("s$it", "PC $it", "192.168.1.3$it", it == 1) }, {}, AddWays({}, {}, {}, {}, {}, {}), {}) },
        "compte d'ami" to { AddListPage(null, emptyList(), {}, null, {}, title = "Avec un compte d'ami", address = {}) },
        "liste vide" to { AddListPage(null, emptyList(), {}, AddWays(null, {}, null, {}, {}, {}), {}) },
        "code" to { ComparePage(null, "PC du salon", "482913", {}, {}, {}) },
        "empreinte" to { CheckPage(null, "PC du salon", "7F3A 09C2 E41B 5D60", {}, {}, {}) },
        "accès" to { AccessPage(null, "Votre accès à PC du salon", "", "Ajouter l’ordinateur", "", false, "Refusé.", { _, _ -> }, {}) },
    )

    @Test
    fun rejoindre() = walk(
        "code" to { JoinPage(null, null, "SHIELD", ShareQuality.HOST, JoinWait.NONE, null, null, {}, { _, _, _ -> }) },
        "attente" to { JoinPage(null, null, "Léa", ShareQuality.AUTO, JoinWait.HOST, null, null, {}, { _, _, _ -> }, waitingFor = "Camille", cancel = {}) },
        "refusé" to { JoinOverPage(null, false, {}, {}) },
        "invitation" to { InvitePage(null, "PC du salon", false, null, {}) {} },
    )

    @Test
    fun compte() = walk(
        "code" to { TvAccountPage(null, CodeStep.Showing(TvCode("share.kybernow.app", "KQ7M-4XPA", "share.kybernow.app/tv", "https://share.kybernow.app/tv?code=KQ7M4XPA", 5, "{}"), 9), "share.kybernow.app", {}, {}, {}, {}) },
        "refusé" to { TvAccountPage(null, CodeStep.Denied, "relais.exemple.org", {}, {}, {}, {}) },
        "relais" to { RelayPage(null, "", RelayCheck.Empty, {}, {}, {}, {}, {}) },
        "gérer" to { ManagePage(null, AccountSummary("a", "Camille", "camille@exemple.org", "share.kybernow.app", "https://share.kybernow.app/compte"), {}, {}) },
    )

    @Test
    fun console_et_manettes() = walk(
        "console" to { ConsoleSettingsContent(PsConsole("h", "h", "PS5 du salon", "PS5", "", "", settings = "{}", layout = "{}"), PsStatus.ON, emptyList(), {}, {}, {}, {}, null) },
        // « Aucune manette » n'a rien à choisir : seulement Retour.
        "stick corrigé" to { GamepadsContent(lea, { null }, { _, _ -> }, {}, sticks = androidx.compose.runtime.remember { fr.leslignesclaires.kybernow.ui.gamepads.StickFlow(null).apply { bits = 18 shl 16; step = fr.leslignesclaires.kybernow.ui.gamepads.StickStep.ADJUST; choice = true } }) },
        "manettes" to { GamepadsContent(listOf(Gamepad(1, "a", "Manette de Léa", 0x045E, 0, 2, 47, 0, false)), { null }, { _, _ -> }, {}) },
            )

    /** Le cœur de la page « Manettes », sans sa bibliothèque : ce que [bits] dit, et ce qu'on lui demande. */
    private class Desk(var bits: Int = 0) : fr.leslignesclaires.kybernow.ui.gamepads.StickDesk {
        val asked = mutableListOf<String>()
        override fun open(slot: Int) { asked += "ouvre $slot" }
        override fun close() { asked += "ferme" }
        override fun tick(a: fr.leslignesclaires.kybernow.model.PadAxes) = fr.leslignesclaires.kybernow.model.StickShown(bits)
        override fun measure(right: Boolean) { asked += if (right) "mesure à droite" else "mesure à gauche" }
        override fun adjust(right: Boolean?) { adjusted = right }
        var adjusted: Boolean? = null
        var one = true
        override fun onePad(slot: Int) = one
        override fun cancel() { asked += "annule" }
        override fun set(slot: Int, right: Boolean, zone: Int) { asked += "$zone %"; bits = bits and 0xFF00FFFF.toInt() or (zone shl 16) }
        override fun corrected(slot: Int, a: fr.leslignesclaires.kybernow.model.PadAxes) = a
    }
    private val lea = listOf(Gamepad(1, "a", "Manette de Léa", 0x045E, 0, 2, 47, 0, false))

    /** Un stick qui bouge tout seul : proposer, mesurer, régler, remettre, à la télécommande (docs/manettes.md). */
    @Test
    fun corriger_un_stick() {
        val desk = Desk(bits = 1)
        val flow = fr.leslignesclaires.kybernow.ui.gamepads.StickFlow(desk)
        page { GamepadsContent(lea, { null }, { _, _ -> }, {}, sticks = flow) }
        flow.tick(fr.leslignesclaires.kybernow.model.PadAxes.REST)
        rule.waitForIdle()
        rule.onNodeWithText("Le stick gauche bouge tout seul.").assertExists()
        press(Key.DirectionRight)
        assertEquals("Corriger ce stick", at())
        ok()
        rule.onNodeWithText("Lâchez les sticks").assertExists()
        assertEquals(listOf("ouvre 0", "mesure à gauche"), desk.asked)
        // On le tenait : la page le dit, la mesure recommence d'elle-même.
        desk.bits = 1 shl 2 or (1 shl 4)
        flow.tick(fr.leslignesclaires.kybernow.model.PadAxes.REST); rule.waitForIdle()
        rule.onNodeWithText("Le stick a bougé pendant la mesure").assertExists()
        desk.bits = 2 shl 2 or 0x80 or (18 shl 16)
        flow.tick(fr.leslignesclaires.kybernow.model.PadAxes.REST)
        desk.bits = 18 shl 16
        flow.tick(fr.leslignesclaires.kybernow.model.PadAxes.REST); rule.waitForIdle()
        rule.onNodeWithText("Le stick gauche est corrigé").assertExists()
        fr.leslignesclaires.kybernow.afterHold()
        assertEquals("Terminé", at())
        flow.tick(fr.leslignesclaires.kybernow.model.PadAxes.REST)
        assertEquals("le cercle peut grandir sous les yeux de la personne", false, desk.adjusted)
        press(Key.DirectionUp)
        assertEquals("Taille du cercle", at())
        press(Key.DirectionRight); press(Key.DirectionRight); press(Key.DirectionLeft)
        assertEquals(listOf("19 %", "20 %", "19 %"), desk.asked.takeLast(3))
        assertEquals("la barre garde le focus", "Taille du cercle", at())
        press(Key.DirectionDown); press(Key.DirectionRight); press(Key.DirectionRight); press(Key.DirectionRight)
        assertEquals("Remettre comme avant", at())
        ok()
        assertEquals("0 %", desk.asked.last())
        rule.onNodeWithText("Essayer toutes les touches").assertExists()
        flow.tick(fr.leslignesclaires.kybernow.model.PadAxes.REST)
        assertEquals("plus depuis la liste", null, desk.adjusted)
    }

    /** Gardé pour cette manette, ou pour toutes celles de son modèle : la page dit lequel. */
    @Test
    fun la_page_dit_pour_quelles_manettes() {
        val desk = Desk(bits = 18 shl 16).apply { one = false }
        val flow = fr.leslignesclaires.kybernow.ui.gamepads.StickFlow(desk)
        page { GamepadsContent(lea, { null }, { _, _ -> }, {}, sticks = flow) }
        flow.tick(fr.leslignesclaires.kybernow.model.PadAxes.REST); flow.adjust(); rule.waitForIdle()
        rule.onNodeWithText("Vaut pour toutes vos manettes «\u202fManette de Léa\u202f» sur cette télé.", substring = true).assertExists()
        rule.runOnUiThread { flow.onePad = true }; rule.waitForIdle()
        rule.onNodeWithText("Gardé pour cette manette, sur cette télé.", substring = true).assertExists()
    }

    /** « Régler les sticks », sans rien qui dérive : passer de l'un à l'autre, mesurer quand même ; Retour annule la mesure. */
    @Test
    fun regler_un_stick_sain() {
        val desk = Desk()
        val flow = fr.leslignesclaires.kybernow.ui.gamepads.StickFlow(desk)
        var left = 0
        page { GamepadsContent(lea, { null }, { _, _ -> }, { left++ }, sticks = flow) }
        flow.tick(fr.leslignesclaires.kybernow.model.PadAxes.REST)
        press(Key.DirectionDown)
        assertEquals("Régler les sticks", at())
        ok()
        assertEquals("Terminé", at())
        rule.onNodeWithText("Il revient bien au centre. Rien à corriger.").assertExists()
        press(Key.DirectionRight)
        assertEquals("Mesurer quand même", at())
        press(Key.DirectionUp)
        assertEquals("Taille du cercle", at())
        press(Key.DirectionUp)
        if (at() == "Stick gauche") press(Key.DirectionRight)
        assertEquals("Stick droit", at())
        ok()
        flow.measure(); rule.waitForIdle()
        assertEquals("mesure à droite", desk.asked.last())
        rule.runOnUiThread { rule.activity.onBackPressedDispatcher.onBackPressed() }
        rule.waitForIdle()
        assertEquals("annule", desk.asked.last())
        assertEquals("Retour quitte la mesure, pas la page", 0, left)
        rule.onNodeWithText("Régler les sticks").assertExists()
    }

    /** Rien n'est encore venu de la manette : la page ne dit pas que le stick va bien, et ne mesure rien. */
    @Test
    fun sans_position_recue_rien_n_est_mesure() {
        val desk = Desk()
        val flow = fr.leslignesclaires.kybernow.ui.gamepads.StickFlow(desk)
        page { GamepadsContent(lea, { null }, { _, _ -> }, {}, sticks = flow) }
        press(Key.DirectionDown); ok()
        rule.onNodeWithText("Il revient bien au centre. Rien à corriger.").assertDoesNotExist()
        press(Key.DirectionRight); ok()
        rule.onNodeWithText("Bougez le stick, puis lâchez-le").assertExists()
        assertEquals("aucune mesure", listOf("ouvre 0"), desk.asked)
        flow.tick(fr.leslignesclaires.kybernow.model.PadAxes(4_000, 0, 0, 0, 0, 0, 0, 0)); rule.waitForIdle()
        assertEquals("elle part à la première position", "mesure à gauche", desk.asked.last())
        rule.onNodeWithText("Lâchez les sticks").assertExists()
    }

    /** Le bouton sous le focus s'en va : le focus passe à son voisin, il ne se perd pas. */
    @Test
    fun le_focus_survit_aux_boutons_qui_partent() {
        val desk = Desk(bits = 1)
        val flow = fr.leslignesclaires.kybernow.ui.gamepads.StickFlow(desk)
        page { GamepadsContent(lea, { null }, { _, _ -> }, {}, sticks = flow) }
        fun tick(bits: Int) { desk.bits = bits; flow.tick(fr.leslignesclaires.kybernow.model.PadAxes.REST); rule.mainClock.advanceTimeBy(500); rule.waitForIdle() }
        tick(1)
        press(Key.DirectionRight)
        assertEquals("Corriger ce stick", at())
        tick(0)
        assertEquals("le stick est revenu au centre", "Essayer toutes les touches", at())
        tick(1)
        assertEquals("il dérive de nouveau", "Essayer toutes les touches", at())
        tick(0)
        press(Key.DirectionLeft)
        if (at() != "Régler les sticks") press(Key.DirectionDown)
        assertEquals("Régler les sticks", at())
        tick(1)
        assertEquals("Régler les sticks", at())
        // « Remettre comme avant » s'en va avec la zone.
        desk.bits = 18 shl 16; flow.tick(fr.leslignesclaires.kybernow.model.PadAxes.REST); rule.waitForIdle()
        ok()
        press(Key.DirectionRight); press(Key.DirectionRight)
        assertEquals("Remettre comme avant", at())
        ok()
        rule.mainClock.advanceTimeBy(500); rule.waitForIdle()
        assertEquals("Terminé", at())
    }

    private fun ok() { fr.leslignesclaires.kybernow.afterHold(); press(Key.DirectionCenter) }

    /** Un stick usé : pas de barre, et une nouvelle mesure d'abord. */
    @Test
    fun un_stick_use() {
        val flow = fr.leslignesclaires.kybernow.ui.gamepads.StickFlow(Desk())
        page { GamepadsContent(lea, { null }, { _, _ -> }, {}, sticks = flow) }
        rule.runOnUiThread { flow.worn = true; flow.step = fr.leslignesclaires.kybernow.ui.gamepads.StickStep.ADJUST }
        rule.waitForIdle()
        rule.onNodeWithText("Ce stick est usé").assertExists()
        rule.onNodeWithText("Taille du cercle").assertDoesNotExist()
        assertEquals("Refaire la mesure", at())
    }

    /** L'app s'ouvre à froid : la page est là avant la télécommande (mode tactile), que l'appareil ne passe qu'ensuite. Rend le bouton qui a le focus. */
    private fun cold(vararg pages: Pair<String, @Composable () -> Unit>): List<String> {
        var at by mutableStateOf(0)
        lateinit var input: androidx.compose.ui.input.InputModeManager
        lateinit var view: android.view.View
        androidx.test.platform.app.InstrumentationRegistry.getInstrumentation().setInTouchMode(true)
        rule.setContent {
            input = LocalInputModeManager.current
            view = androidx.compose.ui.platform.LocalView.current
            KnTheme(FormFactor.TV, motion = false) { AppFrame(FormFactor.TV, Appearance.DARK) { androidx.compose.runtime.key(at) { pages[at].second() } } }
        }
        return pages.indices.map { i ->
            rule.runOnIdle { view.clearFocus(); at = i }
            rule.mainClock.advanceTimeBy(2_000)
            rule.waitForIdle()
            androidx.test.platform.app.InstrumentationRegistry.getInstrumentation().setInTouchMode(false)
            // Ce que fait Android : le focus au premier bouton venu.
            rule.runOnIdle { input.requestInputMode(InputMode.Keyboard); view.requestFocus() }
            rule.waitForIdle()
            at().also { println("${pages[i].first} : $it"); androidx.test.platform.app.InstrumentationRegistry.getInstrumentation().setInTouchMode(true) }
        }
    }

    /** « Continuer », jamais « Passer » : un OK machinal ne saute pas les premiers pas. */
    @Test
    fun a_froid_les_premiers_pas_arrivent_sur_continuer() {
        val at = cold(*(0..2).map { p -> "bienvenue $p" to @Composable { WelcomePages(null, WelcomeUi(p, found), WelcomeActions()) } }.toTypedArray())
        assertEquals("Continuer", at[0])
        assertEquals("Continuer sans compte", at[1])
        assertTrue(at[2], at[2].startsWith("PC du salon"))
    }

    /** D'une page à la suivante, le bouton appuyé s'en va : le focus passe au bouton principal, pas à « Passer ». */
    @Test
    fun d_une_page_a_l_autre_le_focus_suit() {
        var p by mutableStateOf(0)
        page { WelcomePages(null, WelcomeUi(p, found), WelcomeActions(next = { p++ })) }
        assertEquals("Continuer", at())
        press(Key.DirectionCenter)
        assertEquals("Continuer sans compte", at())
        fr.leslignesclaires.kybernow.afterHold()
        press(Key.DirectionCenter)
        assertTrue(at(), at().startsWith("PC du salon"))
    }

    /** Un ordinateur apparaît pendant qu'on lit : le focus reste où il était, et OK ne lui envoie pas le code. */
    @Test
    fun un_ordinateur_qui_apparait_ne_prend_pas_le_focus() {
        val seen = mutableStateOf(emptyList<Announced>())
        val done = mutableListOf<String>()
        page { WelcomePages(null, WelcomeUi(2, seen.value), WelcomeActions(join = { done += "code" }, addAnnounced = { done += it.name })) }
        assertTrue(at(), at().startsWith("Un ami vous a donné un code"))
        val salon = found[0]
        for (list in listOf(listOf(salon), listOf(Announced("b", "Atelier", "192.168.1.31", 47990, "sha256:bb"), salon))) {
            seen.value = list
            rule.waitForIdle()
            assertTrue("${list.size} : ${at()}", at().startsWith("Un ami vous a donné un code"))
        }
        fr.leslignesclaires.kybernow.afterHold()
        press(Key.DirectionCenter)
        assertEquals(listOf("code"), done)
        // Sur un ordinateur : un autre qui se range devant ne le remplace pas sous le focus.
        repeat(3) { if (!at().startsWith("PC du salon")) press(Key.DirectionUp) }
        assertTrue(at(), at().startsWith("PC du salon"))
        seen.value = listOf(Announced("a", "Acier", "192.168.1.32", 47990, "sha256:cc")) + seen.value
        rule.waitForIdle()
        assertTrue(at(), at().startsWith("PC du salon"))
    }

    /** « Se connecter » appuyé deux fois : le second OK n'annule pas la connexion qui commence. */
    @Test
    fun un_double_ok_n_annule_pas_la_connexion() {
        var stops = 0
        var open by mutableStateOf(false)
        page { if (open) ConnectionScreen(Connecting("PC du salon", null), Form.Tv, { stops++ }) }
        open = true
        rule.waitForIdle()
        assertEquals("Annuler", at())
        press(Key.DirectionCenter)
        assertEquals(0, stops)
        fr.leslignesclaires.kybernow.afterHold()
        press(Key.DirectionCenter)
        assertEquals(1, stops)
    }

    /** Deux OK de suite : le second ne répond pas à la page qui vient d'arriver, jamais lue. */
    @Test
    fun un_double_ok_n_accepte_pas_l_empreinte() {
        var step by mutableStateOf(0)
        var same = 0
        page { if (step == 0) WelcomePages(null, WelcomeUi(0, found), WelcomeActions(next = { step = 1 })) else CheckPage(null, "PC du salon", "7F3A 09C2 E41B 5D60", { same++ }, {}, {}) }
        press(Key.DirectionCenter)
        assertEquals("Ce sont les mêmes", at())
        press(Key.DirectionCenter)
        assertEquals(0, same)
        fr.leslignesclaires.kybernow.afterHold()
        press(Key.DirectionCenter)
        assertEquals(1, same)
    }

    @Test
    fun a_froid_les_autres_pages_arrivent_sur_leur_commande() {
        val at = cold(
            "ajouter" to { AddListPage(null, listOf(Seen("s", "PC du salon", "192.168.1.31", false)), {}, AddWays(null, {}, null, {}, {}, {}), {}) },
            "empreinte" to { CheckPage(null, "PC du salon", "7F3A 09C2 E41B 5D60", {}, {}, {}) },
            "gérer" to { ManagePage(null, AccountSummary("a", "Camille", "camille@exemple.org", "share.kybernow.app", "https://share.kybernow.app/compte"), {}, {}) },
        )
        assertTrue("$at", at[0].startsWith("PC du salon") && at[1] == "Ce sont les mêmes" && at[2].startsWith("Se déconnecter"))
    }

    // Les fenêtres et OK

    private fun page(content: @Composable () -> Unit) {
        rule.setContent {
            LocalInputModeManager.current.requestInputMode(InputMode.Keyboard)
            KnTheme(FormFactor.TV, motion = false) { AppFrame(FormFactor.TV, Appearance.DARK) { content() } }
        }
        rule.waitForIdle()
        fr.leslignesclaires.kybernow.afterHold()
    }
    private fun at() = rule.onAllNodes(isFocused()).fetchSemanticsNodes().joinToString { name(it) }
    private fun press(k: Key) { rule.onNode(isFocused()).performKeyInput { pressKey(k) }; rule.waitForIdle() }

    /** « Appuyez sur une touche » : la touche va à la fenêtre, pas à « Annuler ». */
    @Test
    fun une_touche_se_donne_au_clavier() {
        var c by mutableStateOf(PsConsole("h", "h", "PS5 du salon", "PS5", "", "", settings = "{}", layout = "{}"))
        page { ConsoleSettingsContent(c, PsStatus.ON, emptyList(), { f -> c = f(c) }, {}, {}, {}, null, start = "console.commandes") }
        press(Key.DirectionCenter)
        // La fenêtre attend la touche elle-même : ce n'est pas un bouton.
        assertEquals("", at())
        rule.onRoot().performKeyInput { pressKey(Key.W) }
        rule.waitForIdle()
        val b = org.json.JSONObject(c.layout!!).getJSONArray("bindings")
        assertEquals(b.toString(), 1, b.length())
        assertEquals(26, b.getJSONArray(0).getJSONObject(0).getInt("key"))
        assertEquals("left_stick_up", b.getJSONArray(0).getString(1))
    }

    /** Les flèches de la télécommande mènent aux boutons, elles ne s'affectent pas. */
    @Test
    fun une_fleche_de_la_telecommande_ne_se_donne_pas() {
        var c by mutableStateOf(PsConsole("h", "h", "PS5 du salon", "PS5", "", "", settings = "{}", layout = "{}"))
        page { ConsoleSettingsContent(c, PsStatus.ON, emptyList(), { f -> c = f(c) }, {}, {}, {}, null, start = "console.commandes") }
        press(Key.DirectionCenter)
        rule.onRoot().performKeyInput { pressKey(Key.DirectionDown) }
        rule.waitForIdle()
        assertEquals("{}", c.layout)
        assertEquals("Annuler", at())
        press(Key.DirectionCenter)
        assertTrue(at(), at() != "Annuler")
    }

    /** Une question qui retire : OK deux fois de suite ne retire rien. */
    @Test
    fun retirer_et_se_deconnecter_visent_annuler() {
        var out = 0
        page { ManagePage(null, AccountSummary("a", "Camille", "camille@exemple.org", "share.kybernow.app", "https://share.kybernow.app/compte"), { out++ }, {}) }
        assertTrue(at(), at().startsWith("Se déconnecter"))
        press(Key.DirectionCenter)
        assertEquals("Annuler", at())
        press(Key.DirectionCenter)
        assertEquals(0, out)
        assertTrue(at(), at().startsWith("Se déconnecter"))
        press(Key.DirectionCenter); press(Key.DirectionLeft); press(Key.DirectionCenter)
        assertEquals(1, out)
    }

    /** OK ouvre bien chaque façon d'ajouter. */
    @Test
    fun ajouter_ok_ouvre() {
        val done = mutableListOf<String>()
        page { AddListPage(null, listOf(Seen("s", "PC", "192.168.1.31", false)), { done += it.id }, AddWays(null, { done += "adresse" }, null, { done += "code" }, { done += "ami" }, { done += "console" }), {}) }
        press(Key.DirectionCenter)
        repeat(4) { press(Key.DirectionDown); press(Key.DirectionCenter) }
        assertEquals(listOf("s", "adresse", "code", "ami", "console"), done)
    }
}
