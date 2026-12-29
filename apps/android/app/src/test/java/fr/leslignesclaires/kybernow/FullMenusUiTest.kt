package fr.leslignesclaires.kybernow

import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.performKeyInput
import fr.leslignesclaires.kybernow.update.UpdateState
import fr.leslignesclaires.kybernow.ui.settings.AppSettingsState
import fr.leslignesclaires.kybernow.ui.settings.AppSettingsContent
import fr.leslignesclaires.kybernow.ui.settings.AppSettingsActions
import fr.leslignesclaires.kybernow.model.AudioOutput
import fr.leslignesclaires.kybernow.core.AccountSummary
import fr.leslignesclaires.kybernow.ui.AutoTestState
import fr.leslignesclaires.kybernow.ui.AutoTestPanel
import fr.leslignesclaires.kybernow.ui.AutoTestActions
import fr.leslignesclaires.kybernow.model.AutoStep
import fr.leslignesclaires.kybernow.model.AutoChoice
import fr.leslignesclaires.kybernow.ui.cristal.Appearance
import fr.leslignesclaires.kybernow.ui.AppFrame
import fr.leslignesclaires.kybernow.session.bar.Panel
import android.app.Application
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.focus.FocusManager
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.InputModeManager
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.isFocused
import androidx.compose.ui.test.junit4.createEmptyComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.test.core.app.ActivityScenario
import androidx.test.core.app.ApplicationProvider
import com.github.takahirom.roborazzi.captureRoboImage
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.core.LendAvailability
import fr.leslignesclaires.kybernow.core.LendBorrower
import fr.leslignesclaires.kybernow.core.LendHostState
import fr.leslignesclaires.kybernow.core.LendKind
import fr.leslignesclaires.kybernow.core.LendStatus
import fr.leslignesclaires.kybernow.core.LendSteam
import fr.leslignesclaires.kybernow.core.LendView
import fr.leslignesclaires.kybernow.core.ShareRole
import fr.leslignesclaires.kybernow.core.ShareVia
import fr.leslignesclaires.kybernow.core.StationBanner
import fr.leslignesclaires.kybernow.core.StationOffer
import fr.leslignesclaires.kybernow.core.WakeTarget
import fr.leslignesclaires.kybernow.model.BorrowedComputer
import fr.leslignesclaires.kybernow.model.DecoderInfo
import fr.leslignesclaires.kybernow.model.Decoders
import fr.leslignesclaires.kybernow.model.HdrState
import fr.leslignesclaires.kybernow.model.Host
import fr.leslignesclaires.kybernow.model.HostSettings
import fr.leslignesclaires.kybernow.model.Profile
import fr.leslignesclaires.kybernow.model.Screen
import fr.leslignesclaires.kybernow.model.ScreenMode
import fr.leslignesclaires.kybernow.playstation.PsAccount
import fr.leslignesclaires.kybernow.playstation.PsConsole
import fr.leslignesclaires.kybernow.playstation.PsStatus
import fr.leslignesclaires.kybernow.session.Capsule
import fr.leslignesclaires.kybernow.session.SessionOverlay
import fr.leslignesclaires.kybernow.session.SessionUi
import fr.leslignesclaires.kybernow.ui.FriendStatus
import fr.leslignesclaires.kybernow.ui.HostStatus
import fr.leslignesclaires.kybernow.ui.KnTheme
import fr.leslignesclaires.kybernow.ui.home.HomeActions
import fr.leslignesclaires.kybernow.ui.home.HomeContent
import fr.leslignesclaires.kybernow.ui.home.HomeState
import fr.leslignesclaires.kybernow.ui.playstation.PsHomeState
import fr.leslignesclaires.kybernow.core.ShareQuality
import fr.leslignesclaires.kybernow.model.Announced
import fr.leslignesclaires.kybernow.ui.NoticeEntry
import fr.leslignesclaires.kybernow.ui.StationAction
import fr.leslignesclaires.kybernow.ui.StationNotice
import fr.leslignesclaires.kybernow.ui.StationNoticeActions
import fr.leslignesclaires.kybernow.ui.StationNoticePanel
import fr.leslignesclaires.kybernow.ui.StationTask
import fr.leslignesclaires.kybernow.ui.settings.HostSettingsActions
import fr.leslignesclaires.kybernow.ui.settings.HostSettingsContent
import fr.leslignesclaires.kybernow.ui.settings.HostSettingsState
import fr.leslignesclaires.kybernow.ui.welcome.WelcomeActions
import fr.leslignesclaires.kybernow.ui.start.AddListPage
import fr.leslignesclaires.kybernow.ui.start.AddWays
import fr.leslignesclaires.kybernow.ui.start.AskedPage
import fr.leslignesclaires.kybernow.ui.start.CheckPage
import fr.leslignesclaires.kybernow.ui.start.ComparePage
import fr.leslignesclaires.kybernow.ui.start.JoinPage
import fr.leslignesclaires.kybernow.ui.start.JoinWait
import fr.leslignesclaires.kybernow.ui.start.Seen
import fr.leslignesclaires.kybernow.ui.start.WelcomePages
import fr.leslignesclaires.kybernow.ui.welcome.WelcomeUi
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.ParameterizedRobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * L'accueil, la barre, le menu et les panneaux avec TOUT à la fois ([FullSession]), pour chaque rôle, à chaque taille
 * d'écran, en français et en anglais, textes du système à 1 et à 1,3 (docs/link-ui.md, « Principes ») : rien de coupé,
 * d'écrasé, l'un sur l'autre ni hors de l'écran ([LayoutCheck]). « Se connecter » se voit à l'ouverture de l'accueil ;
 * au téléviseur, chaque tuile s'atteint à la télécommande. Captures dans `build/menus/`.
 */
@OptIn(ExperimentalComposeUiApi::class)
@RunWith(ParameterizedRobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = Application::class)
class FullMenusUiTest(private val size: String, private val qualifiers: String, private val form: FormFactor, private val lang: String, private val font: Float) {
    @get:Rule val rule = createEmptyComposeRule()

    private val context get() = ApplicationProvider.getApplicationContext<Application>()
    private val fr = lang == "fr"
    private val tv = form == FormFactor.TV
    private val full get() = FullSession(context, fr, tv)

    @After fun realCore() = FakeCore.reset()

    /** Rend [content] dans une activité neuve et le donne à [check]. */
    private fun render(name: String, content: @Composable () -> Unit, check: () -> Unit) {
        RuntimeEnvironment.setQualifiers("$lang-$qualifiers")
        RuntimeEnvironment.setFontScale(font)
        FakeCore.install(BilingualCore(fr))
        ActivityScenario.launch(ComponentActivity::class.java).use { scenario ->
            scenario.onActivity { it.setContent { KnTheme(form, motion = false) { Box(Modifier.fillMaxSize()) { content() } } } }
            rule.waitForIdle()
            // Les captures seulement quand on les demande (`recordRoborazziDebug`) : l'essai ne compare rien.
            rule.onRoot().captureRoboImage("build/menus/$name-$lang-$size-$font.png")
            check()
        }
    }

    /** À la télécommande, une page entière : descendre jusqu'au bout, remonter jusqu'en haut ; toujours un seul focus, entier à l'écran. */
    @OptIn(androidx.compose.ui.test.ExperimentalTestApi::class)
    private fun tour(name: String) {
        rule.runOnIdle { input.requestInputMode(InputMode.Keyboard) }
        fun at(): SemanticsNode {
            val all = rule.onAllNodes(isFocused()).fetchSemanticsNodes()
            assertEquals("$name : un seul élément a le focus", 1, all.size)
            val n = all[0]
            assertTrue("$name : focus coupé ou hors de l'écran, ${n.boundsInRoot} pour ${n.size}", n.boundsInRoot.height >= minOf(n.size.height - 2, 400) && n.boundsInRoot.width >= n.size.width - 2)
            return n
        }
        // La touche qui ouvre la page a donné le focus à son bouton ; ici, la première touche le donne.
        if (rule.onAllNodes(isFocused()).fetchSemanticsNodes().isEmpty()) rule.runOnIdle { focus.moveFocus(FocusDirection.Down) }
        for (k in listOf(androidx.compose.ui.input.key.Key.DirectionDown, androidx.compose.ui.input.key.Key.DirectionUp)) {
            var last = at().id
            for (step in 0 until 60) { rule.onNode(isFocused()).performKeyInput { pressKey(k) }; rule.waitForIdle(); val now = at().id; if (now == last) break; last = now }
        }
    }

    /** Ce que les maquettes elles-mêmes posent sur deux lignes, dans le tiroir : partir, et rendre l'ordinateur. */
    private val twoLines = setOf("Se déconnecter", "Disconnect", "Rendre l’ordinateur", "Give back the computer", "Arrêter de regarder", "Stop watching", "Quitter le partage", "Leave the share", "Player, keyboard and mouse", "Joueur, clavier et souris")

    /** Les tuiles du téléviseur ont deux lignes : rien d'autre n'y passe à la ligne. */
    private fun session(name: String, ui: () -> SessionUi) =
        render(name, { SessionOverlay(remember { ui() }) }) { assertEquals(name, emptyList<String>(), LayoutCheck.problems(rule, lines = { tv || "PC-DE-MATTHIEU" in it || "Jean-Christophe" in it || " · " in it || it in twoLines })) }

    @Test
    fun barre_et_menu_de_l_hote() {
        session("hote-simple") { full.plainHost() }
        session("hote-partage") { full.let { f -> f.plainHost { state.share.value = f.shared() } } }
        session("hote-tout") { full.host() }
        session("hote-tout-bandeaux") {
            full.host {
                pyroChosen = true; pyroBanner = true; pyroBannerDone = true
                autoResult = "{}"; otherNetwork = true; otherNetworkDone = true
                state.capsule.value = Capsule.Reconnecting(2, 5)
            }
        }
    }

    @Test
    fun barre_et_menu_des_autres_roles() {
        session("invite-spectateur") { full.guest(ShareRole.SPECTATOR) }
        session("invite-joueur") { full.guest(ShareRole.PLAYER_KBM) }
        session("regarde") { full.watcher() }
        session("emprunt") { full.borrower() }
        session("console") { full.console() }
    }

    @Test
    fun panneaux() {
        fun SessionUi.alone() { barOpen = false; menuOpen = false }
        session("partage") { full.host { alone(); shareOpen = true } }
        session("pret") { full.host { alone(); lendOpen = true } }
        session("pret-code") { full.let { f -> f.host { alone(); lendOpen = true; state.lend.value = f.lent(true) } } }
        session("qualite") { full.guest(ShareRole.PLAYER_KBM) { alone(); qualityOpen = true } }
        session("ecran") { full.watcher { alone(); watchScreenOpen = true } }
        session("rendre") { full.borrower { alone(); giveBackConfirm = true } }
        session("taper") { full.plainHost { alone(); typing = true } }
        session("statistiques") { full.host { alone(); statsOpen = true } }
        // La liste des raccourcis (par-dessus la barre ou le menu, ce qui est dessous ne s'atteint plus) ; l'avis du début de
        // session, en bas de l'image.
        session("raccourcis") { full.let { f -> f.host { alone(); shortcuts = f.shortcuts() } } }
        session("raccourcis-partie") { full.let { f -> f.console { alone(); shortcuts = f.shortcuts(console = true) } } }
        session("rappel-raccourcis") { full.let { f -> f.plainHost { alone(); reminder = f.reminder() } } }
        // Le menu Touches a des valeurs sous les libellés, qui peuvent passer à la ligne sur le plus petit téléphone.
        render("touches", { SessionOverlay(remember { full.plainHost { alone(); if (tv) menuOpen = true else barOpen = true; panel = Panel.CONTROLS } }) }) {
            assertEquals("touches", emptyList<String>(), LayoutCheck.problems(rule, lines = { true }))
        }
    }

    /** « Se déconnecter » et « Fermer » restent à l'écran, quoi qu'il s'affiche, et « Remettre 2560 × 1440 » s'atteint. */
    @Test
    fun partir_reste_a_l_ecran() {
        assumeTrue(!tv)
        render("partir", { SessionOverlay(remember { full.host() }) }) {
            val leave = rule.onNodeWithText(context.getString(R.string.session_disconnect)).fetchSemanticsNode()
            assertTrue("« Se déconnecter » écrasé ou hors de l'écran", leave.boundsInRoot.width >= leave.size.width - 1 && leave.boundsInRoot.height >= leave.size.height - 1)
        }
        // Revenir à la définition d'avant : dans le panneau « Image ».
        render("partir-image", { SessionOverlay(remember { full.host { panel = Panel.PICTURE } }) }) { rule.onNodeWithText("2560 × 1440", substring = true).assertExists() }
    }

    // MARK: - Accueil

    private fun home(): HomeState {
        val host = Host(
            id = "a", name = "PC-DE-MATTHIEU", address = "192.168.1.20", port = 41234, fingerprint = "sha256:ab", user = "m", os = "Windows 11 Pro 24H2",
            settings = HostSettings(profile = Profile.AUTO, codec = "h264"), wake = listOf(WakeTarget("A1:B2:C3:D4:E5:F6", "192.168.1.31", "192.168.1.255", "wifi", true, "Wi-Fi")),
        )
        val decoders = Decoders(DecoderInfo("avc", 4096, 2160, true), DecoderInfo("hevc", 8192, 4320, true), null, true, hevcHdr = true)
        return HomeState(
            listOf(host), "a", mapOf("a" to HostStatus(true)), emptyMap(), emptyList(), Screen(ScreenMode(1, 2560, 1440, 120), listOf(ScreenMode(1, 2560, 1440, 120)), true, false), decoders,
            pads = 2, update = "0.11.13", hdr = mapOf("a" to HdrState(true, true)), origins = mapOf("a" to if (fr) "Compte" else "Account"),
            offers = mapOf("a" to StationOffer(StationBanner.Update("0.11.13"), chip = true)), hasAccount = false, watch = mapOf("a" to false), watchWord = if (fr) "Regarder" else "Watch",
        )
    }

    /** Un écran de l'accueil, sans défaut, et son bouton principal [main] entier à l'ouverture. */
    private fun home(name: String, main: Int, change: HomeState.() -> HomeState = { this }) = home(name, context.getString(main), change)

    private fun home(name: String, main: String, change: HomeState.() -> HomeState = { this }) =
        render(name, { HomeContent(home().change(), HomeActions({}, { _, _ -> }, {}, {}, {}, {}, {}, {}, {}, {})) }) {
            assertEquals(name, emptyList<String>(), LayoutCheck.problems(rule, lines = { it == context.getString(R.string.home_add) || it == context.getString(R.string.home_join) }, beyond = { it.startsWith(if (fr) "Ordinateur " else "Next computer") || it.startsWith("Previous computer") || tv }))
            val node = rule.onNodeWithText(main).fetchSemanticsNode()
            assertTrue("$name : « $main » hors de l'écran à l'ouverture", node.boundsInRoot.height >= node.size.height - 1)
        }

    private fun text(id: Int): String {
        RuntimeEnvironment.setQualifiers("$lang-$qualifiers")
        return context.getString(id)
    }

    @Test
    fun accueil_d_un_ordinateur() {
        home("accueil-tout", text(R.string.home_connect))
        home("accueil-reveiller", if (fr) "Réveiller" else "Wake") { copy(status = mapOf("a" to HostStatus(false))) }
        home("accueil-regarder", if (fr) "Regarder" else "Watch") { copy(watch = mapOf("a" to true)) }
        home("accueil-prete", text(R.string.lend_take_back).replace("'", "’")) {
            copy(lend = mapOf("a" to LendView(true, LendHostState.LENT, borrower = LendBorrower("Jean-Christophe", LendKind.FRIEND, "ios", ShareVia.LAN, 0, System.currentTimeMillis() / 1000 + 3600, LendSteam.FRIEND, true))))
        }
    }

    @Test
    fun accueil_d_une_console_et_d_un_ordinateur_emprunte() {
        val console = PsConsole(hostId = "AA", id = "ps", name = "PlayStation-Salon", model = "PS5", address = "192.168.1.9", target = "ps5")
        val account = PsAccount("1", "Jean-Christophe_75")
        home("accueil-console", text(R.string.ps_wake_play)) {
            copy(
                selectedId = "ps",
                ps = PsHomeState(
                    listOf(console), mapOf("ps" to PsStatus.STANDBY), mapOf("ps" to "Horizon Forbidden West™ Complete Edition"),
                    mapOf("ps" to listOf(account, PsAccount("2", "Lea"))), mapOf("ps" to account), hdrScreen = true, hdrDecoder = true,
                ),
            )
        }
        val friend = BorrowedComputer(id = "f", host = "Jean-Christophe", computer = "PC-SALON", address = "1.2.3.4", port = 1, fingerprint = null, login = "lea")
        home("accueil-emprunte", context.getString(R.string.lend_ask, "Jean-Christophe")) {
            copy(borrowed = listOf(friend), selectedId = "f", knownPasswords = setOf("f"), friends = mapOf("f" to FriendStatus(LendStatus(LendAvailability.BUSY, "Jean-Christophe", "PC-SALON"))))
        }
    }

    // MARK: - Autres écrans

    /** Accueil de la première fois, avis des Stations, réglages d'un ordinateur : les textes longs y passent à la ligne, jamais un mot. */
    @Test
    fun autres_ecrans() {
        fun check(name: String, content: @Composable () -> Unit) = render(name, { input = LocalInputModeManager.current; focus = LocalFocusManager.current; content() }) {
            assertEquals(name, emptyList<String>(), LayoutCheck.problems(rule, lines = { true }))
            if (tv) tour(name)
        }
        fun page(name: String, content: @Composable () -> Unit) = check(name) { AppFrame(form, Appearance.DARK) { content() } }
        for (at in 0..2) page("bienvenue-$at") { WelcomePages(null, WelcomeUi(at, listOf(Announced("s", "PC-DE-JEAN-CHRISTOPHE", "192.168.1.34", 40911, null))), WelcomeActions()) }
        page("ajouter") { AddListPage(null, listOf(Seen("s", "PC-DE-JEAN-CHRISTOPHE", "Windows 11", false), Seen("b", "Bureau", "", true)), {}, AddWays(if (tv) null else ({}), {}, {}, {}, {}, {}), {}) }
        page("comparer") { ComparePage(null, "PC-DE-JEAN-CHRISTOPHE", "482913", {}, {}, {}) }
        page("empreinte") { CheckPage(null, "PC-DE-JEAN-CHRISTOPHE", "7F3A 09C2 E41B 5D60", {}, {}, {}) }
        page("rejoindre") { JoinPage(null, null, "Jean-Christophe", ShareQuality.AUTO, JoinWait.NONE, null, if (tv) null else ({}), {}, { _, _, _ -> }) }
        page("attente") { AskedPage(null, "Jean-Christophe", null, {}) }
        page("avis-station") { StationNoticePanel(StationNotice("0.11.13", listOf(NoticeEntry("a", "PC-DE-MATTHIEU", "0.11.13"))), emptyMap(), StationNoticeActions({ _, _ -> }, {}, {})) }
        page("avis-stations") {
            StationNoticePanel(
                StationNotice("0.11.13", listOf(NoticeEntry("a", "PC-DE-MATTHIEU", "0.11.13"), NoticeEntry("b", "Bureau", "0.11.13"))),
                mapOf("a" to StationTask.Confirm(StationAction.UPDATE, "Pixel de Jean-Christophe")), StationNoticeActions({ _, _ -> }, {}, {}),
            )
        }
        val steps = listOf("Liaison" to "Par le relais", "Latence au repos" to "24 ms · gigue 12 ms", "Débit vers cet appareil" to "2 350 Mbit/s", "Décodage de cet appareil" to "PyroWave 4K : 180 images/s", "Encodeur de l'ordinateur" to null)
            .mapIndexed { i, (n, m) -> AutoStep("$i", n, if (m != null) AutoStep.State.DONE else AutoStep.State.RUNNING, m) }
        val proposed = listOf(AutoChoice("codec", "Format vidéo", "PyroWave", "relié par câble, et le réseau le porte"), AutoChoice("reliable", "Quand une image se perd", "Fiable", "réseau irrégulier"))
        for ((n, st) in listOf("etapes" to AutoTestState("a", "PC-DE-MATTHIEU", steps), "propose" to AutoTestState("a", "PC-DE-MATTHIEU", steps, "{}", proposed), "echec" to AutoTestState("a", "PC-DE-MATTHIEU", steps, error = "Le test n'a pas pu joindre PC-DE-MATTHIEU.")))
            check("test-auto-$n") { AppFrame(form, Appearance.DARK) { AutoTestPanel(st, AutoTestActions({}, {}, {}), live = false) } }
        val app = AppSettingsState(
            "auto", "SM-X910 de Jean-Christophe", "Android 16", home().decoders, home().screen, AudioOutput("Ampli du salon de Jean-Christophe", 0, 8, false), UpdateState.Available("0.90.1", "", "", 67_000_000), true, "0.90.0",
            listOf(AccountSummary("a", "Jean-Christophe", "jean-christophe.martin@exemple.org", "share.kybernow.app", ""), AccountSummary("b", "Studio Méridien", "jc@meridien.exemple", "relais.exemple.org", "")),
            mics = if (form == FormFactor.TV) null else listOf("a" to "Casque USB de studio", "b" to "Micro du téléphone"), deviceCode = "7F3A-09C2",
            shortcuts = ShortcutsFixtures.texts(if (form == FormFactor.TV) "reglages_androidtv" else "reglages_android", if (fr) "fr" else "en"),
            shortcutKeys = ShortcutsFixtures.sheet(if (form == FormFactor.TV) "reglages_androidtv" else "reglages_android", if (fr) "fr" else "en").sections.first { it.id == "keyboard" },
        )
        for (r in listOf(null, "comptes", "general", "appareil", "raccourcis", "majapp", "apropos")) if (form != FormFactor.TV || r != "majapp") check("app-$r") { AppFrame(form, Appearance.DARK) { AppSettingsContent(app, AppSettingsActions({}, {}, {}, {}, {}), start = r) } }
        val h = home()
        for (r in listOf(null, "image", "son", "commandes", "connexion", "ecrans", "maj", "fiche")) check("reglages-$r") {
            AppFrame(form, Appearance.DARK) { HostSettingsContent(
                HostSettingsState(h.hosts[0], HostStatus(true), h.screen, h.decoders, "https://192.168.1.20:41234/", null, null, System.currentTimeMillis()),
                HostSettingsActions({}, { _, _ -> }, {}, {}, { _, _ -> }, {}, {}, {}, {}), start = r,
            ) }
        }
    }

    // MARK: - Télécommande

    private lateinit var focus: FocusManager
    private lateinit var input: InputModeManager

    /** Le nom d'un élément, sans le temps de l'enregistrement, qui avance. */
    private fun name(n: SemanticsNode): String = (n.config.getOrNull(SemanticsProperties.ContentDescription)?.joinToString(" / ")?.takeIf { it.isNotEmpty() }
        ?: n.config.getOrNull(SemanticsProperties.Text)?.joinToString(" / ") { it.text } ?: "?").replace(Regex("\\d\\d:\\d\\d"), "…")

    /**
     * Tout ce que les flèches atteignent à partir de « Reprendre » : depuis chaque élément, les quatre directions. Le
     * panneau suit le focus : un élément se retrouve avec le panneau où il se tient.
     */
    private fun remote(name: String, make: () -> SessionUi) {
        lateinit var ui: SessionUi
        render(name, {
            focus = LocalFocusManager.current
            input = LocalInputModeManager.current
            ui = remember { make() }
            SessionOverlay(ui)
        }) {
            rule.runOnIdle { input.requestInputMode(InputMode.Keyboard) }
            // Deux invités ont les mêmes boutons : chacun compte, par son rang.
            fun shown(): Map<String, SemanticsNode> { val n = mutableMapOf<String, Int>(); return rule.onAllNodes(hasClickAction()).fetchSemanticsNodes().filter { !it.config.contains(SemanticsProperties.Disabled) }.associateBy { val x = name(it); val k = n.merge(x, 1, Int::plus)!!; if (k > 1) "$x ($k)" else x } }
            val resume = shown().keys.first { it.startsWith(context.getString(R.string.session_resume)) }
            val start = null as Panel? to resume
            val seen = mutableSetOf(start)
            val all = mutableSetOf<Pair<Panel?, String>>()
            val queue = ArrayDeque(listOf(start))
            // La commande de la barre qui ouvre chaque panneau : on y repasse avant d'y entrer, comme une personne.
            val doors = mutableMapOf<Panel?, String>(null to resume)
            fun put(key: String?) { rule.runOnIdle { shown()[key]?.config?.get(SemanticsActions.RequestFocus)?.action?.invoke() }; rule.waitForIdle() }
            while (queue.isNotEmpty()) {
                val (panel, from) = queue.removeFirst()
                for (direction in listOf(FocusDirection.Down, FocusDirection.Right, FocusDirection.Left, FocusDirection.Up)) {
                    put(doors[panel])
                    if (from != doors[panel]) put(from)
                    if (ui.panel == panel) all += shown().keys.map { panel to it }
                    rule.runOnIdle { focus.moveFocus(direction) }
                    val now = rule.onAllNodes(isFocused()).fetchSemanticsNodes().firstOrNull()?.id?.let { id -> shown().entries.firstOrNull { it.value.id == id }?.key } ?: continue
                    if (!ui.inPanel) doors.putIfAbsent(ui.panel, now)
                    if (seen.add(ui.panel to now)) queue.addLast(ui.panel to now)
                }
            }
            assertEquals("$name : hors de portée de la télécommande", emptySet<String>(), all.map { it.second }.toSet() - seen.map { it.second }.toSet())
        }
    }

    @Test
    fun chaque_tuile_s_atteint_a_la_telecommande() {
        assumeTrue(tv)
        remote("telecommande-hote") { full.host { pyroBanner = true; pyroBannerDone = true; autoResult = "{}"; otherNetwork = true; otherNetworkDone = true } }
        remote("telecommande-invite") { full.guest(ShareRole.PLAYER_KBM) }
        remote("telecommande-emprunt") { full.borrower() }
        remote("telecommande-console") { full.console() }
    }

    companion object {
        private val sizes = listOf(
            Triple("telephone-360", "w360dp-h640dp-port-hdpi", FormFactor.PHONE),
            Triple("telephone-360-couche", "w640dp-h360dp-land-hdpi", FormFactor.PHONE),
            Triple("telephone-412", "w412dp-h915dp-port-hdpi", FormFactor.PHONE),
            Triple("telephone-412-couche", "w915dp-h412dp-land-hdpi", FormFactor.PHONE),
            Triple("pliable", "w673dp-h841dp-port-hdpi", FormFactor.TABLET),
            Triple("tablette-debout", "w800dp-h1280dp-port-mdpi", FormFactor.TABLET),
            Triple("tablette", "w1280dp-h800dp-land-mdpi", FormFactor.TABLET),
            Triple("tv", "w960dp-h540dp-land-television-hdpi", FormFactor.TV),
        )

        @JvmStatic @ParameterizedRobolectricTestRunner.Parameters(name = "{0}, {3}, {4}")
        fun cases(): List<Array<Any>> = sizes.flatMap { (n, q, f) -> listOf("fr", "en").flatMap { l -> listOf(1f, 1.3f).map { arrayOf<Any>(n, q, f, l, it) } } }
    }
}
