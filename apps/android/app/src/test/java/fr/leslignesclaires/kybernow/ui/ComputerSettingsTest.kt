package fr.leslignesclaires.kybernow.ui

import fr.leslignesclaires.kybernow.ui.cristal.DrawnText
import fr.leslignesclaires.kybernow.model.PyroWaveLink
import fr.leslignesclaires.kybernow.model.PyroWaveChoice
import androidx.compose.ui.semantics.getOrNull
import android.app.Application
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isFocused
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.swipe
import androidx.compose.ui.geometry.Offset
import fr.leslignesclaires.kybernow.FakeCore
import fr.leslignesclaires.kybernow.LayoutCheck
import fr.leslignesclaires.kybernow.core.ComputerLink
import fr.leslignesclaires.kybernow.core.ComputerReply
import fr.leslignesclaires.kybernow.core.ComputerRights
import fr.leslignesclaires.kybernow.core.DownloadProgress
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.core.HostInfo
import fr.leslignesclaires.kybernow.core.Reply
import fr.leslignesclaires.kybernow.core.StationInfo
import fr.leslignesclaires.kybernow.core.StationKept
import fr.leslignesclaires.kybernow.core.StationMay
import fr.leslignesclaires.kybernow.core.StationUpdate
import fr.leslignesclaires.kybernow.core.WakeTarget
import fr.leslignesclaires.kybernow.model.DecoderInfo
import fr.leslignesclaires.kybernow.model.Decoders
import fr.leslignesclaires.kybernow.model.HdrState
import fr.leslignesclaires.kybernow.model.Host
import fr.leslignesclaires.kybernow.model.HostSettings
import fr.leslignesclaires.kybernow.model.Profile
import fr.leslignesclaires.kybernow.model.Screen
import fr.leslignesclaires.kybernow.model.ScreenMode
import fr.leslignesclaires.kybernow.ui.cristal.Appearance
import fr.leslignesclaires.kybernow.ui.cristal.Texts
import fr.leslignesclaires.kybernow.ui.settings.ComputerModel
import fr.leslignesclaires.kybernow.ui.settings.HostSettingsActions
import fr.leslignesclaires.kybernow.ui.settings.HostSettingsContent
import fr.leslignesclaires.kybernow.ui.settings.HostSettingsState
import fr.leslignesclaires.kybernow.ui.settings.Video
import fr.leslignesclaires.kybernow.ui.settings.refreshes
import fr.leslignesclaires.kybernow.ui.settings.size
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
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

private const val TV = "fr-w960dp-h540dp-land-television-hdpi"
private const val PHONE = "fr-w411dp-h891dp-port-xxhdpi"

/** Un ordinateur d'essai : ce qu'il a, ce qu'on lui demande ; [hold] retient ses réponses. */
private class FakeComputer(val all: JSONObject) : ComputerLink {
    val asked = ArrayList<String>()
    var hold: CompletableDeferred<Unit>? = null
    var refuse: ComputerReply.Refused? = null
    var devices = JSONArray("""[{"id":"tel","name":"Téléphone de Sam","launch":null},{"id":"tele","name":"Télé du salon","launch":null}]""")
    var download: (DownloadProgress) -> ComputerReply = { ComputerReply.Ok("stopped") }

    override suspend fun computer(method: String, path: String, body: JSONObject?): ComputerReply {
        asked += "$method $path ${body ?: ""}".trim()
        if (method != "GET") { hold?.await(); refuse?.let { return it } }
        return when {
            method == "GET" && path == "" -> ComputerReply.Ok(JSONObject(all.toString()))
            path == "apps/devices" -> ComputerReply.Ok(JSONObject().put("devices", JSONArray(devices.toString())))
            path == "apps" -> ComputerReply.Ok(JSONObject("""{"suggestions":[{"kind":"steam","target":"big","name":"Steam"}]}"""))
            path == "recordings" && method == "GET" -> ComputerReply.Ok(JSONObject("""{"free":1400000000,"files":[]}"""))
            method == "PUT" && all.has(path) -> { val o = all.getJSONObject(path); for (k in body!!.keys()) o.put(k, body.get(k)); ComputerReply.Ok(JSONObject().put(path, JSONObject(o.toString()))) }
            else -> ComputerReply.Ok(JSONObject())
        }
    }

    override suspend fun downloadRecording(name: String, to: java.io.File, progress: DownloadProgress) = withContext(Dispatchers.IO) { download(progress) }
    override suspend fun wakeFromHere(targets: List<WakeTarget>, name: String): JSONObject? = null
    override suspend fun foundTitles(title: String?, shown: Boolean?): fr.leslignesclaires.kybernow.core.Reply<fr.leslignesclaires.kybernow.core.TitlesSettings> {
        if (mute) { if (title != null) asked += "TITRE $title $shown"; return fr.leslignesclaires.kybernow.core.Reply.Failed(0, "") }
        if (title != null) { asked += "TITRE $title $shown"; refuseTitle?.let { return fr.leslignesclaires.kybernow.core.Reply.Failed(-403, it) }; titles = titles.map { if (it.id == title) it.copy(shown = shown!!) else it } }
        return fr.leslignesclaires.kybernow.core.Reply.Ok(fr.leslignesclaires.kybernow.core.TitlesSettings(true, "none", titles.count { it.shown }, titles, listOf("Un disque externe manque.")))
    }
    override suspend fun starTitle(computer: String, title: String, on: Boolean): fr.leslignesclaires.kybernow.core.Reply<fr.leslignesclaires.kybernow.core.TitlesSettings> {
        asked += "FAVORI $computer $title $on"; titles = titles.map { if (it.id == title) it.copy(favourite = on) else it }
        return foundTitles()
    }
    var refuseTitle: String? = null
    /** L'ordinateur ne répond plus du tout. */
    var mute = false
    var titles = (1..6).map { title("s$it", "Jeu $it", "steam", "Steam") } + title("a1", "Notes", "app", "")
    private fun title(id: String, name: String, source: String, text: String) = fr.leslignesclaires.kybernow.core.HomeTitle(id, name, source != "app", source, text, null, null, name.take(1), 0xFF4A3FA8.toInt(), 0xFF231C5E.toInt(), false, true, "")
    override fun close() {}
}

/** Les réglages de l'ordinateur et ceux d'ici, point par point : ce que la relecture de la 0.90 avait trouvé. */
@OptIn(androidx.compose.ui.test.ExperimentalTestApi::class)
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = Application::class, qualifiers = PHONE)
class ComputerSettingsTest {
    @get:Rule val rule = createAndroidComposeRule<androidx.activity.ComponentActivity>()

    @Before fun fakeCore() = FakeCore.install()
    @After fun realCore() = FakeCore.reset()

    private var set by mutableStateOf(HostSettings())
    private var status by mutableStateOf(HostStatus(true))
    private var rights by mutableStateOf<ComputerRights?>(ComputerRights("open", restart = true, update = true))
    private val asked = ArrayList<String>()
    private val far = FakeComputer(JSONObject("""{"screen":{"trigger":"apps","on_mode_change":"follow","hdr":"auto"},"sound":{"trigger":"apps","quality":"hd"},"awake":{"session":true},"idle":{"minutes":0,"choices":[0,15,30,60]},"titles":{"show":true,"guests":"none"},"recordings":{"allowed":true,"keep_days":30,"folder":"KyberNow"},"update":{"channel":"stable"}}"""))
    private val refusals = ArrayList<Int>()
    private val computer = ComputerModel(MainScope(), { refusals += 1 }) { far }

    private fun show(form: FormFactor, hdr: HdrState = HdrState.HIDDEN, start: String? = null, read: Boolean = true) {
        val mode = ScreenMode(1, 1920, 1080, 60)
        val hevc = DecoderInfo("hevc", 4096, 2160, true)
        if (read) { computer.load(); rule.waitForIdle() }
        rule.setContent {
            if (form == FormFactor.TV) LocalInputModeManager.current.requestInputMode(InputMode.Keyboard)
            AppFrame(form, Appearance.DARK) {
                HostSettingsContent(
                    HostSettingsState(Host("a", "Atelier", "192.168.1.20", 41234, "sha256:ab", "m", settings = set), status, Screen(mode, listOf(mode), false, false), Decoders(hevc, hevc, null, true), "https://192.168.1.20:41234/", hdr = hdr),
                    HostSettingsActions({ f -> set = f(set) }, { _, _ -> }, {}, {}, { a, force -> asked += "$a $force" }, {}, {}, {}, {}), start, computer, rights,
                )
            }
        }
        rule.waitForIdle()
    }

    private fun key(k: Key) { rule.onNode(isFocused()).performKeyInput { pressKey(k) }; rule.waitForIdle() }
    /** À la télé : descend jusqu'à la ligne [name]. */
    private fun aim(name: String) { repeat(20) { if (rule.onAllNodes(isFocused() and hasContentDescription(name, substring = true)).fetchSemanticsNodes().isNotEmpty()) return; key(Key.DirectionDown) }; rule.onNode(hasContentDescription(name, substring = true)).assertIsFocused() }

    /** L'app du début de session : la fermer à la fin, ne rien ouvrir en profil Bureau ; l'autre choix ne change pas. */
    @Test
    fun l_app_du_debut_se_ferme_ou_non_a_la_fin() {
        far.devices = JSONArray("""[{"id":"tel","name":"Téléphone de Sam","launch":null},{"id":"tele","name":"Télé du salon","launch":{"kind":"steam","target":"","name":"Steam Big Picture","close_at_end":true,"can_close":true,"skip_desktop":true}}]""")
        show(FormFactor.PHONE, start = "apps")
        rule.onNodeWithText("Ne rien ouvrir en profil Bureau").assertExists()
        rule.onNodeWithText("Fermer l’app à la fin").performScrollTo().performClick()
        rule.waitForIdle()
        val sent = far.asked.single { it.startsWith("PUT") }
        assertTrue(sent, sent.startsWith("PUT apps/devices/tele ") && "\"close_at_end\":false" in sent && "\"skip_desktop\":true" in sent && "\"kind\":\"steam\"" in sent)
    }

    /** « Laisser les invités parler » ne vaut que pour un partage en cours. */
    @Test
    fun les_invites_parlent_pendant_un_partage_seulement() {
        far.all.put("share", JSONObject("""{"enabled":true,"open":false,"guests_speak":false}"""))
        show(FormFactor.PHONE, start = "invites")
        rule.onNodeWithText("Laisser les invités parler").performScrollTo().performClick()
        assertTrue("${far.asked}", far.asked.none { it.startsWith("PUT") })
        far.all.getJSONObject("share").put("open", true)
        computer.load(); rule.waitForIdle()
        rule.onNodeWithText("Laisser les invités parler").performClick()
        rule.waitForIdle()
        assertTrue("${far.asked}", far.asked.any { it.startsWith("PUT share") && "\"guests_speak\":true" in it })
    }

    /** L'ordinateur ne répond pas : le titre redevient ce qu'il était. */
    @Test
    fun un_titre_sans_reponse_revient() {
        show(FormFactor.PHONE, start = "apps")
        far.mute = true
        rule.runOnUiThread { computer.showTitle("s1", false) }
        rule.waitForIdle()
        assertTrue("${far.asked}", "TITRE s1 false" in far.asked)
        assertEquals(true, computer.titles!!.titles.first { it.id == "s1" }.shown)
        assertEquals(7, computer.titles!!.titles.size)
    }

    /** Cinq cents titres, tous demandés : seuls ceux qui se voient sont composés. */
    @Test
    fun cinq_cents_titres_ne_se_composent_pas_tous() {
        val one = far.titles.first()
        far.titles = (1..500).map { one.copy(id = "s$it", name = "Jeu $it") }
        show(FormFactor.PHONE, start = "apps")
        rule.onNodeWithText("Voir les 500 titres").performScrollTo().performClick(); rule.waitForIdle()
        val shown = rule.onAllNodes(hasText("Jeu ", substring = true)).fetchSemanticsNodes().size
        assertTrue("$shown composés", shown in 6..40)
        rule.onNodeWithText("500 sur l’accueil, 500 trouvés").assertExists()
        rule.onNode(androidx.compose.ui.test.hasScrollToIndexAction()).performScrollToIndex(499); rule.waitForIdle()
        rule.onNodeWithText("Jeu 500").assertExists()
    }

    /** « Titres trouvés » : filtrer, tout voir, cacher de l'accueil, mettre en favori ; un refus remet la ligne et se dit. */
    @Test
    fun les_titres_trouves_se_filtrent_se_cachent_et_se_gardent() {
        show(FormFactor.PHONE, start = "apps")
        rule.onNodeWithText("Un disque externe manque.").assertExists()
        rule.onNodeWithText("Jeu 6").assertDoesNotExist()
        rule.onNodeWithText("Voir les 7 titres").performScrollTo().performClick(); rule.waitForIdle()
        rule.onNodeWithText("Jeu 6").assertExists()
        rule.onNode(hasContentDescription("Apps, 1")).performScrollTo().performClick(); rule.waitForIdle()
        rule.onNodeWithText("Jeu 1").assertDoesNotExist()
        rule.onNode((hasContentDescription("Montrer sur l’accueil", substring = true) and hasContentDescription("Notes", substring = true))).performScrollTo().performClick(); rule.waitForIdle()
        assertTrue("${far.asked}", "TITRE a1 false" in far.asked)
        rule.onNodeWithText("App · Caché de l’accueil").assertExists()
        rule.onNodeWithText("6 sur l’accueil, 7 trouvés").assertExists()
        rule.onNode((hasContentDescription("Favori", substring = true) and hasContentDescription("Notes", substring = true))).performClick(); rule.waitForIdle()
        assertTrue("${far.asked}", "FAVORI a a1 true" in far.asked)
        far.refuseTitle = "Ce droit a été retiré."
        rule.onNode((hasContentDescription("Montrer sur l’accueil", substring = true) and hasContentDescription("Notes", substring = true))).performClick(); rule.waitForIdle()
        assertEquals("Ce droit a été retiré.", computer.error)
        assertEquals(false, computer.titles!!.titles.last().shown)
    }

    // 1

    @Test @Config(qualifiers = TV)
    fun a_la_tele_viser_un_appareil_change_celui_la_et_lui_seul() {
        show(FormFactor.TV)
        aim("Applications"); key(Key.DirectionCenter)
        aim("Télé du salon"); key(Key.DirectionCenter)
        aim("Steam"); key(Key.DirectionCenter)
        val sent = far.asked.filter { it.startsWith("PUT") }
        assertEquals(1, sent.size)
        assertTrue("$sent", sent[0].startsWith("PUT apps/devices/tele "))
        // Et le retour vise toujours cette ligne.
        rule.onNode(isFocused() and hasContentDescription("Télé du salon", substring = true)).assertExists()
    }

    // 2

    @Test @Config(qualifiers = TV)
    fun a_la_tele_une_ligne_inactive_se_vise_mais_n_agit_pas() {
        rights = ComputerRights("lent", "L'ordinateur est prêté : ses réglages attendent la fin du prêt.")
        show(FormFactor.TV)
        aim("Veille et réveil"); key(Key.DirectionCenter)
        rule.onNode(isFocused() and hasContentDescription("Rester éveillé", substring = true)).assertExists().assertIsNotEnabled()
        // L'aperçu dit pourquoi.
        rule.onNodeWithText("L'ordinateur est prêté", substring = true).assertExists()
        key(Key.DirectionCenter)
        assertTrue(far.asked.none { it.startsWith("PUT") })
        aim("Sessions inactives"); key(Key.DirectionCenter)
        rule.onNode(isFocused() and hasContentDescription("Sessions inactives", substring = true)).assertExists()
    }

    @Test @Config(qualifiers = TV)
    fun a_la_tele_redemarrer_sans_le_droit_ne_fait_rien() {
        rights = ComputerRights("not_trusted", "Faites-en un appareil de confiance.")
        status = HostStatus(true, info(StationInfo("0.90.0", StationUpdate(true, "0.90.1", installable = true), false)))
        show(FormFactor.TV)
        aim("Mise à jour"); key(Key.DirectionCenter)
        aim("Redémarrer la Station"); key(Key.DirectionCenter)
        assertEquals(emptyList<String>(), asked)
    }

    private fun info(station: StationInfo?) = HostInfo("atelier", "Windows 11", null, false, "0.90.0", true, true, station)

    // 3

    @Test
    fun hors_de_chez_soi_ce_que_l_ordinateur_dit_par_le_relais_ouvre_ses_reglages() {
        status = HostStatus(true, away = true)
        rights = null
        show(FormFactor.PHONE, start = "veille", read = false)
        rule.onNodeWithText("Recherche…").assertExists()
        // Pas joint : la raison remplace l'attente.
        status = status.copy(farError = "Le relais ne répond pas.")
        rule.onNodeWithText("Le relais ne répond pas.").assertExists()
        // Lu : tout s'ouvre, comme chez soi.
        status = HostStatus(true, away = true, far = info(StationInfo("0.90.0", StationUpdate(), false)))
        rights = ComputerRights("open")
        computer.load()
        rule.waitForIdle()
        rule.onNodeWithText("Rester éveillé pendant une session").assertExists()
        rule.onNodeWithText("Recherche…").assertDoesNotExist()
    }

    /** La page de l'app, hors de chez soi : [reply], ce que l'ordinateur répond par le relais ; le nombre de lectures. */
    private val reads = ArrayList<Int>()
    private val sessions = kotlinx.coroutines.flow.MutableStateFlow(0)
    private var reply: Reply<HostInfo> = Reply.Failed(30, "Le relais ne répond pas.")
    private fun trusted(settings: String) = info(StationInfo("0.90.0", StationUpdate(), false)).copy(raw = """{"rights":{"settings":"$settings","text":"Prêté.","restart":true,"update":true}}""")

    private fun page() {
        status = HostStatus(true, away = true)
        val mode = ScreenMode(1, 1920, 1080, 60)
        rule.mainClock.autoAdvance = false
        rule.setContent {
            AppFrame(FormFactor.PHONE, Appearance.DARK) {
                fr.leslignesclaires.kybernow.ui.settings.KeepRead("a", status, computer, sessions, { status }) { reads += 1; status = status.heardAway(reply) }
                HostSettingsContent(
                    HostSettingsState(Host("a", "Atelier", "192.168.1.20", 41234, "sha256:ab", "m"), status, Screen(mode, listOf(mode), false, false), Decoders(DecoderInfo("hevc", 4096, 2160, true), null, null, true), "https://192.168.1.20:41234/"),
                    HostSettingsActions({}, { _, _ -> }, {}, {}, { _, _ -> }, {}, {}, {}, {}), "veille", computer, status.known?.rights,
                )
            }
        }
        turn(100)
    }

    private fun turn(ms: Long) { rule.mainClock.advanceTimeBy(ms); rule.waitForIdle(); rule.mainClock.advanceTimeBy(100); rule.waitForIdle() }

    @Test
    fun hors_de_chez_soi_la_page_lit_l_ordinateur_par_le_relais_et_reessaie() {
        page()
        assertEquals("lu dès l'ouverture", 1, reads.size)
        rule.onNodeWithText("Le relais ne répond pas.").assertExists()
        assertTrue("rien demandé sans droit connu", far.asked.isEmpty())
        // Il répond enfin : l'essai suivant ouvre les réglages, sans rien toucher.
        reply = Reply.Ok(trusted("open"))
        turn(10_000)
        assertEquals(2, reads.size)
        rule.onNodeWithText("Rester éveillé pendant une session").assertExists()
        turn(30_000)
        assertEquals("lu, il ne redemande plus", 2, reads.size)
    }

    @Test
    fun hors_de_chez_soi_rien_n_est_lu_pendant_une_session() {
        sessions.value = 1
        page()
        turn(30_000)
        assertEquals(0, reads.size)
        reply = Reply.Ok(trusted("open"))
        sessions.value = 0
        turn(100)
        assertEquals(1, reads.size)
    }

    @Test
    fun au_retour_dans_l_app_droits_et_reglages_sont_relus() {
        reply = Reply.Ok(trusted("open"))
        page()
        turn(100)
        val before = far.asked.count { it == "GET" }
        assertEquals(1, before)
        far.all.getJSONObject("awake").put("session", false)
        rule.activityRule.scenario.moveToState(androidx.lifecycle.Lifecycle.State.CREATED)
        rule.activityRule.scenario.moveToState(androidx.lifecycle.Lifecycle.State.RESUMED)
        turn(200)
        assertEquals(2, reads.size)
        assertFalse("changé ailleurs entre-temps", computer.all!!.getJSONObject("awake").getBoolean("session"))
    }

    @Test
    fun une_coupure_garde_ce_qui_a_ete_lu_un_refus_le_ferme() {
        val st = HostStatus(true, away = true).heardAway(Reply.Ok(trusted("open")))
        assertTrue(st.known!!.rights.open)
        assertTrue(st.heardAway(Reply.Failed(30, "Coupé.")).known!!.rights.open)
        assertNull(st.heardAway(Reply.Failed(-401, "Refusé.")).known)
        assertEquals("Refusé.", st.heardAway(Reply.Failed(-401, "Refusé.")).farError)
    }

    // 4

    /** Bureau envoie le texte net : on le voit choisi, et « Standard » se choisit. Le HDR passe avant lui. */
    @Test
    fun avec_le_profil_bureau_standard_se_choisit() {
        set = HostSettings(profile = Profile.DESKTOP)
        show(FormFactor.PHONE, start = "image")
        rule.onNodeWithText("Couleurs complètes (4:4:4)", substring = true).assertExists()
        plain().performClick()
        assertEquals(false, set.sharp)
        assertTrue(set.custom)
    }

    @Test
    fun le_hdr_allume_laisse_la_place_au_standard() {
        set = HostSettings(profile = Profile.DESKTOP, hdr = true)
        show(FormFactor.PHONE, hdr = HdrState(true, true), start = "image")
        plain().performClick()
        assertFalse(set.hdr)
        assertEquals(false, set.sharp)
    }

    private fun plain() = rule.onNode(hasContentDescription("Standard") or hasText("Standard") and SemanticsMatcher.keyIsDefined(SemanticsActions.OnClick) and SemanticsMatcher.keyIsDefined(SemanticsProperties.Selected)).performScrollTo()

    // 5 et 6

    @Test
    fun de_loin_la_mise_a_jour_passe_si_la_station_le_permet_par_ce_chemin() {
        status = HostStatus(true, away = true, far = info(StationInfo("0.90.0", StationUpdate(true, "0.90.1", installable = true), false)))
        show(FormFactor.PHONE, start = "maj")
        rule.onNodeWithText("Il sera injoignable quelques minutes.", substring = true).assertExists()
        rule.onNode(hasContentDescription("Mettre à jour") or hasText("Mettre à jour")).performClick()
        assertEquals(listOf("UPDATE false"), asked)
    }

    @Test
    fun de_loin_sans_le_droit_la_raison_est_ecrite_et_aucun_bouton_n_agit() {
        rights = ComputerRights("open")
        status = HostStatus(true, away = true, far = info(StationInfo("0.90.0", StationUpdate(true, "0.90.1", installable = true), false)))
        show(FormFactor.PHONE, start = "maj")
        rule.onAllNodes(hasText("Hors de chez vous", substring = true))[0].assertExists()
        rule.onNode(hasText("Mettre à jour")).assertDoesNotExist()
        rule.onNode((hasContentDescription("Redémarrer") or hasText("Redémarrer")) and SemanticsMatcher.keyIsDefined(SemanticsActions.OnClick)).assertIsNotEnabled()
    }

    @Test
    fun ce_que_la_station_permet_vient_de_ses_droits_puis_de_l_annonce_gardee() {
        val station = StationInfo("0.90.0", StationUpdate(true, "0.90.1", installable = true), false)
        fun may(r: ComputerRights?, away: Boolean, kept: Boolean?) = StationMay.of(r, station, away, kept?.let { StationKept(station, it) }).run { restart to update }
        assertEquals(true to false, may(ComputerRights("open", restart = true), away = false, kept = true))
        assertEquals("pas encore lue, de loin", false to true, may(null, away = true, kept = true))
        assertEquals(false to false, may(null, away = true, kept = null))
        assertEquals(StationKept(station, true), StationKept.parse(StationKept(station, true).json()))
    }

    // 7

    @Test
    fun deux_changements_rapproches_se_voient_tout_de_suite_et_arrivent_dans_l_ordre() {
        computer.load(); rule.waitForIdle()
        far.asked.clear()
        val gate = CompletableDeferred<Unit>()
        far.hold = gate
        computer.put("screen", JSONObject().put("trigger", "all"))
        computer.put("screen", JSONObject().put("hdr", "never"))
        rule.waitForIdle()
        assertEquals("un seul appel à la fois", 1, far.asked.size)
        assertEquals("all", computer.all!!.getJSONObject("screen").getString("trigger"))
        assertEquals("never", computer.all!!.getJSONObject("screen").getString("hdr"))
        gate.complete(Unit)
        rule.waitForIdle()
        assertEquals(listOf("PUT screen {\"trigger\":\"all\"}", "PUT screen {\"hdr\":\"never\"}"), far.asked)
        assertEquals("all never", computer.all!!.getJSONObject("screen").run { getString("trigger") + " " + getString("hdr") })
    }

    // 8

    @Test
    fun un_refus_ne_defait_que_son_changement_et_fait_relire_les_droits() {
        computer.load(); rule.waitForIdle()
        far.refuse = ComputerReply.Refused("not_trusted", "Ce droit a été retiré.", true, null, null)
        computer.put("awake", JSONObject().put("session", false))
        rule.waitForIdle()
        assertTrue(computer.all!!.getJSONObject("awake").getBoolean("session"))
        assertEquals("Ce droit a été retiré.", computer.locked)
        assertEquals(1, refusals.size)
        // Relu avec succès : le verrou se lève.
        computer.load(); rule.waitForIdle()
        assertNull(computer.locked)
    }

    // 9

    @Test
    fun au_clavier_les_fleches_reglent_le_debit() {
        show(FormFactor.PHONE, start = "image")
        val rate = rule.onNode(hasContentDescription("Débit") and SemanticsMatcher.keyIsDefined(SemanticsActions.SetProgress))
        rate.performScrollTo().performSemanticsAction(SemanticsActions.RequestFocus)
        rate.assertIsFocused()
        rate.performKeyInput { pressKey(Key.DirectionRight) }
        val more = set.mbps
        assertTrue("$more", more > 0)
        rate.performKeyInput { pressKey(Key.DirectionLeft); pressKey(Key.DirectionLeft) }
        assertTrue("${set.mbps} < $more", set.mbps < more)
        rate.performKeyInput { pressKey(Key.MoveHome) }
        assertEquals(5, set.mbps)
    }

    // 13

    @Test
    fun faire_defiler_la_page_depuis_la_regle_ne_change_pas_le_debit() {
        show(FormFactor.PHONE, start = "image")
        val rate = rule.onNode(hasContentDescription("Débit") and SemanticsMatcher.keyIsDefined(SemanticsActions.SetProgress))
        rate.performScrollTo()
        rate.performTouchInput { swipe(Offset(width * 0.8f, centerY), Offset(width * 0.8f, centerY - 500f), 300) }
        assertEquals(0, set.mbps)
        rate.performScrollTo()
        rate.performTouchInput { swipe(Offset(width * 0.3f, centerY), Offset(width * 0.7f, centerY), 300) }
        val slid = set.mbps
        assertTrue("$slid", slid > 0)
        rate.performTouchInput { click(Offset(width * 0.1f, centerY)) }
        assertTrue("${set.mbps} < $slid", set.mbps < slid)
    }

    // 10

    @Test
    fun les_frequences_de_l_ecran_sont_toutes_la() {
        fun screen(vararg m: ScreenMode) = Screen(m[0], m.toList(), false, false)
        assertEquals("télé 4K, 120 en 1080p", listOf(0, 120, 60, 50, 30), refreshes(screen(ScreenMode(1, 3840, 2160, 60), ScreenMode(2, 3840, 2160, 50), ScreenMode(3, 1920, 1080, 120), ScreenMode(4, 1920, 1080, 24)), 0))
        assertEquals("téléphone 120", listOf(0, 90, 60, 30), refreshes(screen(ScreenMode(1, 1080, 2400, 120), ScreenMode(2, 1080, 2400, 90), ScreenMode(3, 1080, 2400, 60)), 0))
        assertEquals("un choix fait reste", listOf(0, 120, 60, 30), refreshes(screen(ScreenMode(1, 1080, 2400, 120)), 120))
    }

    // 11

    @Test
    fun les_sessions_inactives_se_reglent_ici() {
        show(FormFactor.PHONE, start = "veille")
        rule.onNodeWithText("Sessions inactives").performScrollTo()
        rule.onNode(hasContentDescription("30\u00a0min") or hasText("30\u00a0min")).performScrollTo().performClick()
        rule.waitForIdle()
        assertTrue("${far.asked}", "PUT idle {\"minutes\":30}" in far.asked)
        assertEquals(30, computer.all!!.getJSONObject("idle").getInt("minutes"))
    }

    // 12

    @Test
    fun les_tailles_suivent_la_langue() {
        val assets = rule.activity.assets
        assertEquals("1,4\u00a0Go", size(Texts(assets, "fr"), 1_400_000_000))
        assertEquals("1.4\u00a0GB", size(Texts(assets, "en"), 1_400_000_000))
        assertEquals("820\u00a0MB", size(Texts(assets, "en"), 820_000_000))
    }

    // 14

    /** Toutes les pages de l'ordinateur à [scale] fois la taille des textes : ni mot coupé, ni texte abrégé ou rogné. */
    private fun pages(form: FormFactor, scale: Float) {
        org.robolectric.RuntimeEnvironment.setFontScale(scale)
        status = HostStatus(true, info(StationInfo("0.90.0", StationUpdate(true, "0.90.1", installable = true), false)))
        set = HostSettings(profile = Profile.DESKTOP, mbps = 150)
        var page by mutableStateOf("image")
        val mode = ScreenMode(1, 1920, 1080, 60)
        val hevc = DecoderInfo("hevc", 4096, 2160, true)
        computer.load(); rule.waitForIdle()
        computer.videos = listOf(Video("a.mp4", 1_790_000_000, 3725, 1_400_000_000))
        rule.setContent {
            AppFrame(form, Appearance.DARK) {
                androidx.compose.runtime.key(page) {
                    HostSettingsContent(
                        HostSettingsState(
                            Host("a", "Atelier", "192.168.1.20", 41234, "sha256:ab", "m", settings = set, av1 = true), status, Screen(mode, listOf(mode, ScreenMode(2, 1280, 720, 120)), false, false), Decoders(hevc, hevc, hevc, true), "https://192.168.1.20:41234/",
                            hdr = HdrState(true, true), pyrowave = PyroWaveChoice(true, null, PyroWaveLink.WIFI), microphone = true,
                        ),
                        HostSettingsActions({}, { _, _ -> }, {}, {}, { _, _ -> }, {}, {}, {}, {}), page, computer, rights,
                    )
                }
            }
        }
        val found = listOf("image", "son", "commandes", "connexion", "ecrans", "veille", "apps", "videos", "maj", "fiche").flatMap { id ->
            page = id; rule.waitForIdle()
            // Les noms des formats restent lisibles : la colonne s'élargit avec les textes.
            if (id == "image") for (name in listOf("HEVC", "H.264", "PyroWave")) {
                val drawn = rule.onAllNodes(hasText(name), useUnmergedTree = true).fetchSemanticsNodes().mapNotNull { it.config.getOrNull(DrawnText)?.invoke() }
                assertTrue("$name à $scale : ${drawn.map { it.scale }}", drawn.isNotEmpty() && drawn.all { it.scale > 0.85f })
            }
            LayoutCheck.problems(rule, lines = { true }).map { "$id : $it" }
        }
        assertEquals(emptyList<String>(), found)
    }

    @Test fun textes_a_200_au_telephone() = pages(FormFactor.PHONE, 2f)
    @Test @Config(qualifiers = "en-w411dp-h891dp-port-xxhdpi") fun textes_a_200_au_telephone_en_anglais() = pages(FormFactor.PHONE, 2f)
    @Test @Config(qualifiers = "fr-w800dp-h1280dp-port-xhdpi") fun tablette_debout() = pages(FormFactor.TABLET, 1f)
    @Test @Config(qualifiers = "en-w800dp-h1280dp-port-xhdpi") fun tablette_debout_en_anglais() = pages(FormFactor.TABLET, 1f)
    @Test @Config(qualifiers = "fr-w800dp-h1280dp-port-xhdpi") fun tablette_debout_a_200() = pages(FormFactor.TABLET, 2f)
    @Test @Config(qualifiers = "en-w800dp-h1280dp-port-xhdpi") fun tablette_debout_a_200_en_anglais() = pages(FormFactor.TABLET, 2f)
    @Test @Config(qualifiers = "fr-w1280dp-h800dp-land-xhdpi") fun tablette_couchee_a_130() = pages(FormFactor.TABLET, 1.3f)
    @Test @Config(qualifiers = "en-w1280dp-h800dp-land-xhdpi") fun tablette_couchee_a_130_en_anglais() = pages(FormFactor.TABLET, 1.3f)
    @Test @Config(qualifiers = "fr-w1280dp-h800dp-land-xhdpi") fun tablette_couchee_a_200() = pages(FormFactor.TABLET, 2f)
    @Test @Config(qualifiers = "en-w1280dp-h800dp-land-xhdpi") fun tablette_couchee_a_200_en_anglais() = pages(FormFactor.TABLET, 2f)

    // 15

    @Test
    fun une_video_attend_la_fin_de_la_session() {
        var inSession = true
        var pieces = 0
        far.download = { p -> while (pieces < 5 && p.onProgress(pieces.toLong(), 5)) pieces++; ComputerReply.Ok("stopped") }
        val model = ComputerModel(MainScope(), asleep = { inSession }) { far }
        MainScope().launch { model.download(rule.activity, Video("a.mp4", 0, 0, 5)) }
        rule.waitForIdle()
        Thread.sleep(600)
        assertEquals("rien ne passe pendant la session", 0, pieces)
        inSession = false
        rule.waitUntil(5_000) { pieces == 5 }
        // Le fil principal d'un essai n'avance que si on le lui demande.
        rule.waitUntil(5_000) { org.robolectric.Shadows.shadowOf(android.os.Looper.getMainLooper()).idle(); model.loading == null }
        assertFalse(java.io.File(rule.activity.cacheDir, "video-${"a.mp4".hashCode()}.mp4").exists())
    }
}
