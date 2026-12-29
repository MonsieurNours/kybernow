package fr.leslignesclaires.kybernow.ui

import android.app.Application
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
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
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.pressKey
import fr.leslignesclaires.kybernow.FakeCore
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.model.AutoChoice
import fr.leslignesclaires.kybernow.model.AutoStep
import fr.leslignesclaires.kybernow.ui.cristal.ActionMenu
import fr.leslignesclaires.kybernow.ui.cristal.Appearance
import fr.leslignesclaires.kybernow.ui.cristal.Dialog
import fr.leslignesclaires.kybernow.ui.cristal.Form
import fr.leslignesclaires.kybernow.ui.cristal.JourneyAct
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.MenuEntry
import fr.leslignesclaires.kybernow.ui.cristal.ReturnsFocus
import fr.leslignesclaires.kybernow.ui.cristal.TvButton
import fr.leslignesclaires.kybernow.ui.home.Banner
import fr.leslignesclaires.kybernow.ui.home.BannerView
import fr.leslignesclaires.kybernow.ui.home.Shelf
import fr.leslignesclaires.kybernow.ui.home.StageAct
import fr.leslignesclaires.kybernow.ui.home.StageActions
import fr.leslignesclaires.kybernow.ui.home.StageItem
import fr.leslignesclaires.kybernow.ui.home.Title
import fr.leslignesclaires.kybernow.ui.home.TvHome
import fr.leslignesclaires.kybernow.ui.home.startupReveal
import fr.leslignesclaires.kybernow.ui.cristal.mainButton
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

/** Un parcours à la télécommande : le focus se voit toujours, on remonte d'où l'on est descendu, et rien n'agit sous une fenêtre. */
@OptIn(androidx.compose.ui.test.ExperimentalTestApi::class)
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = Application::class, qualifiers = "fr-w960dp-h540dp-land-television-hdpi")
class RemoteTest {
    @get:Rule val rule = createAndroidComposeRule<androidx.activity.ComponentActivity>()

    @Before fun fakeCore() = FakeCore.install()
    @After fun realCore() = FakeCore.reset()

    private fun tv(content: @Composable () -> Unit) {
        rule.setContent {
            LocalInputModeManager.current.requestInputMode(InputMode.Keyboard)
            KnTheme(FormFactor.TV, motion = false) { AppFrame(FormFactor.TV, Appearance.DARK) { Box(Modifier.fillMaxSize()) { content() } } }
        }
        rule.waitForIdle()
    }

    private fun SemanticsNode.name(): String = (config.getOrNull(SemanticsProperties.ContentDescription)?.joinToString() ?: config.getOrNull(SemanticsProperties.Text)?.joinToString("") { it.text } ?: children.joinToString(" ") { it.name() }).ifEmpty { "?" }

    /** Le nom de ce qui a le focus ; il doit y en avoir un, entier à l'écran. */
    private fun at(what: String): String {
        val all = rule.onAllNodes(isFocused()).fetchSemanticsNodes()
        assertEquals("$what : un seul élément a le focus", 1, all.size)
        val n = all[0]
        val screen = rule.onAllNodes(isRoot()).fetchSemanticsNodes()[0].boundsInRoot
        val r = n.boundsInRoot
        assertTrue("$what : « ${n.name()} » hors de l'écran ou coupé, $r dans $screen", r.width >= n.size.width - 2 && r.height >= n.size.height - 2)
        return n.name()
    }

    private fun press(k: Key) { rule.onNode(isFocused()).performKeyInput { pressKey(k) }; rule.waitForIdle() }
    private fun back() { rule.runOnUiThread { rule.activity.onBackPressedDispatcher.onBackPressed() }; rule.waitForIdle() }

    /** Va jusqu'au bout dans une direction : les noms rencontrés, le focus vérifié à chaque pas. */
    private fun run(k: Key, what: String): List<String> {
        val seen = mutableListOf(at(what))
        repeat(30) { press(k); val n = at("$what, $k"); if (n == seen.last()) return seen; seen += n }
        return seen
    }

    // L'accueil

    private var went = -1

    private fun home(others: Int, shelf: Shelf?, banner: Boolean) {
        val items = List(others + 1) { i -> StageItem("$i", "Ordinateur $i", "Windows 11 Pro", state = "En ligne", primary = StageAct("Se connecter") {}, second = StageAct("Votre ordinateur") {}, shelf = if (i == 0) shelf else null) }
        val card = Banner(Banner.Look.Update, "KyberNow Station 0.90 est disponible", "Environ une minute", StageAct("Mettre à jour") {}, StageAct("Plus tard") {})
        tv { TvHome(items, 0, StageActions(go = { went = it }), null, banner = if (banner) ({ BannerView(card, Form.Tv) }) else null) }
    }

    private fun titles(n: Int) = Shelf.Titles(List(n) { Title("t$it", "Jeu $it", false, null, "steam", "Steam") })

    /** Descend partout, remonte partout, puis Retour depuis le bas. */
    private fun tour(others: Int) {
        assertEquals("Se connecter", at("ouverture"))
        val down = run(Key.DirectionDown, "accueil")
        if (others > 0) {
            assertTrue("$down", down.last().startsWith("Ordinateur"))
            run(Key.DirectionLeft, "autres ordinateurs")
            val row = run(Key.DirectionRight, "autres ordinateurs")
            assertEquals(others, row.size)
            assertEquals(row.reversed(), run(Key.DirectionLeft, "autres ordinateurs"))
        }
        val up = run(Key.DirectionUp, "accueil")
        assertEquals("Haut mène jusqu'au sommet : $up", true, up.last() in setOf("Ajouter un ordinateur", "Rejoindre avec un code", "Réglages de l’app", "Ajouter", "Rejoindre", "Réglages"))
        if (others > 0) {
            run(Key.DirectionDown, "accueil")
            back()
            assertTrue("Retour remonte la page", !at("après Retour").startsWith("Ordinateur"))
        }
    }

    @Test fun accueil_un_ordinateur() { home(0, null, false); tour(0) }
    @Test fun accueil_plusieurs_ordinateurs() { home(3, null, false); tour(3) }
    @Test fun accueil_beaucoup_d_ordinateurs() { home(9, null, false); tour(9) }
    @Test fun accueil_avec_bandeau() { home(2, null, true); tour(2) }
    @Test fun accueil_avec_titres() { home(2, titles(9), false); tour(2) }
    @Test fun accueil_avec_titres_et_bandeau() { home(1, titles(4), true); tour(1) }
    @Test fun accueil_sans_titre_trouve() { home(1, Shelf.Empty, false); tour(1) }

    @Test
    fun haut_depuis_les_autres_ordinateurs_revient_au_dernier_bouton() {
        home(3, null, false)
        press(Key.DirectionRight)
        assertEquals("Votre ordinateur", at("second bouton"))
        repeat(4) { if (!at("descente").startsWith("Ordinateur")) press(Key.DirectionDown) }
        val from = at("en bas")
        assertTrue(from, from.startsWith("Ordinateur"))
        press(Key.DirectionRight)
        press(Key.DirectionUp)
        assertTrue("page remontée, focus sur un bouton du haut : ${at("en haut")}", !at("en haut").startsWith("Ordinateur"))
        press(Key.DirectionCenter)
        assertEquals("aucun autre ordinateur ouvert", -1, went)
    }

    // Les fenêtres

    private val KEYS = listOf(
        Key.DirectionUp, Key.DirectionDown, Key.DirectionLeft, Key.DirectionRight, Key.DirectionUp, Key.DirectionUp, Key.DirectionLeft, Key.DirectionLeft, Key.DirectionDown, Key.DirectionDown, Key.DirectionRight, Key.DirectionRight,
        Key.Tab, Key.Menu, Key.MediaPlayPause, Key.Spacebar, Key.Enter, Key.DirectionCenter, Key.NumPadEnter,
    )

    private var open by mutableStateOf(false)
    private var under = 0
    private var acted = 0

    /** Une page de boutons, et [window] par-dessus : ouverte depuis le troisième, toutes les touches, puis fermée. */
    private fun overPage(main: String?, returns: Boolean = false, window: @Composable androidx.compose.foundation.layout.BoxScope.() -> Unit) {
        tv {
            Row { for (i in 1..5) TvButton("Dessous $i", { if (i == 3 && !open) open = true else under++ }) }
            if (returns) ReturnsFocus(open)
            Box(Modifier.fillMaxSize()) { window() }
        }
        repeat(8) { if (rule.onAllNodes(isFocused()).fetchSemanticsNodes().isEmpty()) rule.runOnUiThread { rule.activity.window.decorView.requestFocus() }; if (rule.onAllNodes(isFocused()).fetchSemanticsNodes().isEmpty()) return@repeat; if (at("page") != "Dessous 3") press(if (at("page") < "Dessous 3") Key.DirectionRight else Key.DirectionLeft) }
        assertEquals("Dessous 3", at("page"))
        press(Key.DirectionCenter)
        assertTrue(open)
        if (main != null) assertEquals("le bouton principal a le focus", main, at("ouverture"))
        for (k in KEYS) {
            if (!open) break
            press(k)
            if (open) assertTrue("$k : le focus est sorti, ${at("fenêtre")}", !at("fenêtre").startsWith("Dessous"))
        }
        assertEquals("rien n'a agi dessous", 0, under)
        open = false
        rule.waitForIdle()
        assertEquals("le focus revient d'où il venait", "Dessous 3", at("fermée"))
    }

    @Test
    fun dialogue() = overPage("Oui") {
        Dialog(open, "Question", { open = false }, Form.Tv, lead = "Une phrase.", acts = listOf(JourneyAct("Oui", Kind.Primary) { acted++ }, JourneyAct("Non") { acted++ }))
    }

    @Test
    fun menu() = overPage("Un") { ActionMenu(open, "Menu", "x", listOf(MenuEntry("Un", null) { acted++ }, MenuEntry("Deux", null) { acted++ }), Form.Tv, { open = false }) }

    private val steps = listOf(AutoStep("link", "Liaison", AutoStep.State.DONE, "Câble"), AutoStep("rate", "Débit", AutoStep.State.RUNNING, null))
    private val choices = listOf(AutoChoice("codec", "Format vidéo", "HEVC", "le plus économe"), AutoChoice("mbps", "Débit", "80 Mbit/s", "mesuré"))
    private var test by mutableStateOf(AutoTestState("a", "Atelier", steps))
    private var applied = 0
    private var cancelled = 0
    private var again = 0

    @Composable private fun Test() { if (open) AutoTestPanel(test, AutoTestActions({ applied++ }, { cancelled++ }, { again++; test = AutoTestState("a", "Atelier", steps) }), live = false) }

    @Test fun test_auto_en_cours() = overPage("Annuler", returns = true) { Test() }
    @Test fun test_auto_propose() { test = test.copy(result = "{}", choices = choices); overPage("Appliquer", returns = true) { Test() } }
    @Test fun test_auto_en_echec() { test = test.copy(error = "Pas joint."); overPage(null, returns = true) { Test() } }

    @Test
    fun le_test_auto_se_fait_du_debut_a_appliquer() {
        open = true
        tv { TvButton("Dessous", { under++ }); Test() }
        assertEquals("Annuler", at("en cours"))
        test = test.copy(result = "{}", choices = choices)
        rule.waitForIdle()
        assertEquals("la page change, « Appliquer » a le focus", "Appliquer", at("proposé"))
        press(Key.DirectionRight); press(Key.DirectionRight)
        assertEquals("Refaire le test", at("à droite"))
        press(Key.DirectionCenter)
        assertEquals(1, again)
        assertEquals("Annuler", at("recommencé"))
        press(Key.DirectionCenter)
        assertEquals(1, cancelled)
        test = test.copy(result = "{}", choices = choices)
        rule.waitForIdle()
        press(Key.DirectionCenter)
        assertEquals(1, applied)
        assertEquals(0, under)
    }

    @Test
    fun avis_des_stations() = overPage("Tout mettre à jour", returns = true) {
        if (open) StationNoticePanel(StationNotice("0.90", listOf(NoticeEntry("a", "Atelier", "0.90"), NoticeEntry("b", "Studio", "0.90"))), emptyMap(), StationNoticeActions({ _, _ -> acted++ }, { acted++ }, {}))
    }

    /** Une console éteinte : « Jouer » est grisé, le focus va à « Réglages » ; au bord des boutons, il ne bouge pas. */
    @Test
    fun accueil_bouton_principal_grise() {
        val items = List(2) { i -> StageItem("$i", "Console $i", "PS5", state = "Hors ligne", primary = StageAct("Jouer", enabled = false) {}, second = StageAct("Réglages") {}) }
        tv { TvHome(items, 0, StageActions(go = { went = it }), null) }
        assertEquals("Réglages", at("ouverture"))
        press(Key.DirectionLeft); assertEquals("Réglages", at("à gauche"))
        press(Key.DirectionRight); assertEquals("Réglages", at("à droite"))
        press(Key.DirectionUp)
        repeat(5) { press(Key.DirectionLeft) }
        assertTrue(at("en haut à gauche"), at("en haut à gauche").startsWith("Ajouter"))
    }

    /** Le test Auto s'ouvre sans avis des Stations, et l'avis sans test. */
    @Test
    fun test_auto_sans_avis_des_stations() {
        var shown by mutableStateOf<AutoTestState?>(AutoTestState("a", "Atelier", steps))
        var notice by mutableStateOf<StationNotice?>(null)
        tv { TvButton("Dessous", { under++ }); OverPages(notice, emptyMap(), StationNoticeActions({ _, _ -> }, {}, {}), shown, { AutoTestActions({}, { cancelled++ }, {}) }, live = false) }
        assertEquals("Annuler", at("test"))
        press(Key.DirectionCenter)
        assertEquals(1, cancelled)
        shown = null
        notice = StationNotice("0.90", listOf(NoticeEntry("a", "Atelier", "0.90")))
        rule.waitForIdle()
        assertTrue(at("avis"), at("avis") != "Dessous")
        assertEquals(0, under)
    }

    /** Ouvert puis fermé avec le focus sur « Vos autres ordinateurs » : Haut et Retour remontent toujours la page. */
    @Test
    fun avis_ferme_sur_les_autres_ordinateurs() {
        val items = List(4) { i -> StageItem("$i", "Ordinateur $i", "Windows 11 Pro", state = "En ligne", primary = StageAct("Se connecter") {}, second = StageAct("Votre ordinateur") {}) }
        tv {
            TvHome(items, 0, StageActions(go = { went = it }), null)
            ReturnsFocus(open)
            if (open) StationNoticePanel(StationNotice("0.90", listOf(NoticeEntry("a", "Atelier", "0.90"))), emptyMap(), StationNoticeActions({ _, _ -> }, {}, {}))
        }
        for (leave in listOf<() -> Unit>({ press(Key.DirectionUp) }, { back() })) {
            repeat(4) { if (!at("descente").startsWith("Ordinateur")) press(Key.DirectionDown) }
            press(Key.DirectionRight)
            val from = at("en bas")
            assertTrue(from, from.startsWith("Ordinateur"))
            open = true
            rule.waitForIdle()
            assertTrue("l'avis a le focus", !at("avis").startsWith("Ordinateur"))
            open = false
            rule.waitForIdle()
            assertEquals("fermé, le focus revient", from, at("avis fermé"))
            leave()
            assertTrue("la page remonte : ${at("en haut")}", !at("en haut").startsWith("Ordinateur"))
        }
    }

    // Le lecteur d'écran

    /** TalkBack atteint-il ce texte ? Android ne reçoit pas ce qu'une surface recouvre. */
    private fun read(text: String): Boolean {
        val nodes = rule.onAllNodes(androidx.compose.ui.test.hasText(text), useUnmergedTree = true).fetchSemanticsNodes()
        assertTrue("« $text » est à l'écran", nodes.isNotEmpty())
        return nodes.any { n -> generateSequence(n) { it.parent }.any { it.parent != null && (it.root as androidx.compose.ui.platform.ViewRootForTest).view.accessibilityNodeProvider.createAccessibilityNodeInfo(it.id)?.let { i -> text in "${i.text} ${i.contentDescription}" } == true } }
    }

    private fun covers(form: FormFactor) {
        rule.setContent {
            KnTheme(form, motion = false) { AppFrame(form, Appearance.DARK) { Box(Modifier.fillMaxSize()) {
                androidx.compose.foundation.layout.Column { for (i in 1..12) fr.leslignesclaires.kybernow.ui.cristal.KButton("Dessous $i", {}) }
                if (open) StationNoticePanel(StationNotice("0.90", listOf(NoticeEntry("a", "Atelier", "0.90"))), emptyMap(), StationNoticeActions({ _, _ -> }, {}, {}))
            } } }
        }
        rule.waitForIdle()
        assertTrue("sans avis, la page se lit", read("Dessous 1"))
        open = true
        rule.waitForIdle()
        for (i in 1..12) assertTrue("« Dessous $i » se lit sous l'avis", !read("Dessous $i"))
        assertTrue("l'avis se lit", read("Plus tard"))
    }

    @Test fun lecteur_d_ecran_avis_tele() = covers(FormFactor.TV)
    @Test @Config(qualifiers = "fr-w1280dp-h800dp-land-mdpi") fun lecteur_d_ecran_avis_tablette() = covers(FormFactor.TABLET)
    @Test @Config(qualifiers = "fr-w412dp-h915dp-port-xhdpi") fun lecteur_d_ecran_avis_telephone() = covers(FormFactor.PHONE)

    // Au doigt, puis au clavier

    private fun fingerThenKeys(main: String, window: @Composable androidx.compose.foundation.layout.BoxScope.() -> Unit) {
        lateinit var input: androidx.compose.ui.input.InputModeManager
        rule.setContent {
            input = LocalInputModeManager.current
            KnTheme(FormFactor.PHONE, motion = false) { AppFrame(FormFactor.PHONE, Appearance.DARK) { Box(Modifier.fillMaxSize()) {
                androidx.compose.foundation.layout.Column { for (i in 1..4) fr.leslignesclaires.kybernow.ui.cristal.KButton("Dessous $i", { under++ }) }
                window()
            } } }
        }
        rule.waitForIdle()
        assertEquals("au doigt d'abord", InputMode.Touch, input.inputMode)
        open = true
        rule.waitForIdle()
        rule.runOnUiThread { input.requestInputMode(InputMode.Keyboard) }
        rule.waitForIdle()
        assertEquals("au clavier, le bouton principal a le focus", main, at("clavier"))
        for (k in listOf(Key.Tab, Key.DirectionDown, Key.Tab, Key.DirectionUp, Key.DirectionUp, Key.DirectionUp)) {
            press(k)
            assertTrue("$k : le focus est sorti, ${at("feuille")}", !at("feuille").startsWith("Dessous"))
        }
        assertEquals(0, under)
    }

    @Test @Config(qualifiers = "fr-w412dp-h915dp-port-xhdpi")
    fun feuille_au_doigt_puis_au_clavier() = fingerThenKeys("Un") { ActionMenu(open, "Menu", "x", listOf(MenuEntry("Un", null) {}, MenuEntry("Deux", null) {}), Form.Phone, { open = false }) }

    @Test @Config(qualifiers = "fr-w412dp-h915dp-port-xhdpi")
    fun dialogue_au_doigt_puis_au_clavier() = fingerThenKeys("Oui") { Dialog(open, "Question", { open = false }, Form.Phone, lead = "Une phrase.", acts = listOf(JourneyAct("Oui", Kind.Primary) {}, JourneyAct("Non") {})) }

    @Test @Config(qualifiers = "fr-w412dp-h915dp-port-xhdpi")
    fun fenetre_sans_bouton_principal_au_clavier() = fingerThenKeys("Seul") { Dialog(open, "Question", { open = false }, Form.Phone) { fr.leslignesclaires.kybernow.ui.cristal.KButton("Seul", {}) } }

    /** Pendant l'animation du titre, rien n'agit dessous ; la touche relâchée passe l'animation, la suivante agit. */
    @Test
    fun demarrage_par_un_titre_ne_prend_aucune_touche() {
        val s = fr.leslignesclaires.kybernow.ui.home.Startup(fr.leslignesclaires.kybernow.block.CrystalBlockView.Startup.Title)
        tv { Box(Modifier.startupReveal(s)) { TvButton("Se connecter", { under++ }, Modifier.mainButton()) } }
        press(Key.DirectionCenter)
        assertEquals(0, under)
        assertTrue(s.skipped)
        s.over = true
        rule.waitForIdle()
        press(Key.DirectionCenter)
        assertEquals(1, under)
    }

    /** Ouvert, le bloc du test tient dans sa place, quelle qu'elle soit. */
    @Test
    fun test_auto_le_bloc_ouvert_tient_dans_sa_place() {
        val closed = fr.leslignesclaires.kybernow.block.BlockPlace(190.0, 250.0, 236.0)
        for (room in listOf(androidx.compose.ui.geometry.Rect(22f, 22f, 368f, 538f), androidx.compose.ui.geometry.Rect(12f, 47f, 378f, 238f), androidx.compose.ui.geometry.Rect(12f, 12f, 232f, 348f))) {
            val p = openPlace(closed, room)
            val half = p.side * (1 + GAP) / 2
            assertTrue("$room : ${p.x} ± $half", p.x - half >= room.left - 0.01 && p.x + half <= room.right + 0.01 && p.y - half >= room.top - 0.01 && p.y + half <= room.bottom + 0.01)
            // L'écart rendu par le moteur (part puissance 1,7, sur le coin le plus loin) est bien celui voulu.
            val w = Math.pow(openShare(p, 940.0, 560.0), 1.7) * ((940 - p.x + 560 - p.y).coerceAtLeast(p.x + p.y) / Math.sqrt(2.0))
            assertEquals(p.side * GAP, 2 * w / Math.sqrt(2.0), 0.5)
        }
    }
}
