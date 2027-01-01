package fr.leslignesclaires.kybernow.ui

import android.app.Application
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.click
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import fr.leslignesclaires.kybernow.core.AccessRequest
import fr.leslignesclaires.kybernow.core.AccountSummary
import fr.leslignesclaires.kybernow.core.FormFactor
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
import fr.leslignesclaires.kybernow.ui.cristal.Appearance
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
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** Les premiers pas de la 0.90, en français : bienvenue, ajout, partage, invitation, comptes, console, manettes. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = Application::class, qualifiers = "fr-w411dp-h914dp-port-xxhdpi")
class StartUiTest {
    @get:Rule val rule = createComposeRule()

    private fun show(form: FormFactor = FormFactor.PHONE, content: @Composable () -> Unit) = rule.setContent { KnTheme(form, motion = false) { AppFrame(form, Appearance.DARK) { content() } } }.also { rule.waitForIdle(); later() }
    /** Passé la demi-seconde où une liste qui arrive n'obéit pas. */
    private fun later() = fr.leslignesclaires.kybernow.afterHold()
    private fun tap(text: String) = rule.onNodeWithText(text).performClick()
    /** Une commande de la télé, par son texte ou par ce qu'elle dit. */
    private fun press(text: String) = rule.onNode((hasText(text) or hasContentDescription(text)) and hasClickAction()).performClick()
    private fun said(text: String) = rule.onNode(hasContentDescription(text, substring = true))

    // Bienvenue

    @Test fun welcome_threePages() {
        val done = mutableListOf<String>()
        var page by mutableStateOf(0)
        show { WelcomePages(null, WelcomeUi(page, listOf(Announced("s", "PC du salon", "192.168.1.30", 47990, "sha256:aa"))), WelcomeActions(
            next = { page++ }, skip = { done += "passer" }, signIn = { done += "compte" }, createAccount = { done += "creer" }, addAnnounced = { done += it.name }, join = { done += "code" }, download = { done += "station" },
        )) }
        rule.onNodeWithText("Votre ordinateur, sur tous vos appareils").assertExists()
        tap("Passer"); tap("Continuer")
        rule.waitForIdle(); later()
        tap("Connecter un compte"); tap("Créer un compte"); tap("Continuer sans compte")
        rule.waitForIdle(); later()
        said("PC du salon").performClick()
        said("Un ami vous a donné un code").performClick()
        said("La Station n’est pas encore installée").performClick()
        tap("Plus tard")
        assertEquals(listOf("passer", "compte", "creer", "PC du salon", "code", "station", "passer"), done)
    }

    // Ajouter

    @Test fun add_onlyTheChosenComputerIsAsked() {
        val done = mutableListOf<String>()
        show { AddListPage(null, listOf(Seen("s", "PC du salon", "192.168.1.31", false), Seen("b", "PC du bureau", "192.168.1.20", true)), { done += it.id }, AddWays({ done += "scan" }, { done += "adresse" }, { done += "compte" }, { done += "code" }, { done += "ami" }, { done += "console" }), {}) }
        // Un ordinateur déjà là se voit, sans se toucher.
        said("PC du bureau").assertIsNotEnabled()
        said("PC du salon").performClick()
        for (w in listOf("Scanner un QR code", "Entrer une adresse", "Connecter un compte", "Rejoindre avec un code", "Avec un compte d'ami")) said(w).performScrollTo().performClick()
        rule.onNodeWithText("Ajouter une console PlayStation").performScrollTo().performClick()
        assertEquals(listOf("s", "scan", "adresse", "compte", "code", "ami", "console"), done)
    }

    @Test fun add_aComputerThatAppears_takesNoTap() {
        val done = mutableListOf<String>()
        var found by mutableStateOf(emptyList<Seen>())
        show { AddListPage(null, found, { done += it.id }, AddWays(null, { done += "adresse" }, null, {}, {}, {}), {}) }
        said("Entrer une adresse").performClick()
        found = listOf(Seen("s", "PC du salon", "192.168.1.31", false))
        rule.waitForIdle()
        // La liste vient de bouger : ni le nouveau venu, ni ce qu'il a poussé.
        said("PC du salon").performClick()
        said("Entrer une adresse").performClick()
        assertEquals(listOf("adresse"), done)
        later()
        said("PC du salon").performClick()
        assertEquals(listOf("adresse", "s"), done)
    }

    /** L'adresse d'un lien se cherche seule, une fois ; une page vide ne cherche rien. */
    @Test fun add_aLinkSearchesByItself() {
        val asked = mutableListOf<String>()
        var start by mutableStateOf("")
        show { androidx.compose.runtime.key(start) { fr.leslignesclaires.kybernow.ui.start.AddressPage(null, start, false, null, { asked += it }, {}) } }
        assertEquals(emptyList<String>(), asked)
        start = "192.168.1.20:9443"
        rule.waitForIdle()
        assertEquals(listOf("192.168.1.20:9443"), asked)
    }

    /** Un lien remplit l'adresse, rien de plus : son empreinte ne sert pas. */
    @Test fun add_aLinkOnlyFillsTheAddress() {
        fun typed(a: String) = fr.leslignesclaires.kybernow.ui.add.Target(a, 9443, "PC", "sha256:aa").typed
        assertEquals("192.168.1.20:9443", typed("192.168.1.20"))
        assertEquals("[fe80::1]:9443", typed("fe80::1"))
        assertEquals("[fe80::1]:9443", typed("[fe80::1]"))
    }

    /** Un appui destiné à la page d'avant n'ouvre rien ici. */
    @Test fun add_aTapOnArrival_isIgnored() {
        val done = mutableListOf<String>()
        rule.setContent { KnTheme(FormFactor.PHONE, motion = false) { AppFrame(FormFactor.PHONE, Appearance.DARK) { AddListPage(null, emptyList(), {}, AddWays(null, { done += "adresse" }, null, {}, {}, {}), {}) } } }
        said("Entrer une adresse").performClick()
        assertEquals(emptyList<String>(), done)
        later()
        said("Entrer une adresse").performClick()
        assertEquals(listOf("adresse"), done)
    }

    @Test fun add_theSameComputer_isKeptOnce() {
        val h = fr.leslignesclaires.kybernow.model.Host(id = "a", name = "Mon PC", address = "192.168.1.20", port = 1, fingerprint = "sha256:aa", user = "m")
        assertEquals(h, fr.leslignesclaires.kybernow.ui.add.known(listOf(h), "sha256:aa"))
        assertEquals(null, fr.leslignesclaires.kybernow.ui.add.known(listOf(h), "sha256:bb"))
        assertEquals(null, fr.leslignesclaires.kybernow.ui.add.known(listOf(h), null))
    }

    @Test fun compare_theCode_orElsewhere() {
        val done = mutableListOf<String>()
        show { ComparePage(null, "PC du salon", "482913", { done += "annuler" }, { done += "ailleurs" }, {}) }
        said("4 8 2 9 1 3").assertExists()
        tap("Annuler"); tap("Je ne suis pas devant l’ordinateur")
        assertEquals(listOf("annuler", "ailleurs"), done)
    }

    @Test fun check_theFingerprint_beforeAnything() {
        val done = mutableListOf<String>()
        show { CheckPage(null, "PC du salon", "7F3A 09C2 E41B 5D60", { done += "memes" }, { done += "differents" }, {}) }
        // Une seule fois : le petit Admin dessiné ne recopie pas ce qu'on doit y comparer.
        rule.onAllNodes(hasContentDescription("7F3A 09C2 E41B 5D60")).apply { assertEquals(1, fetchSemanticsNodes().size) }
        tap("Ce sont les mêmes"); tap("Ils sont différents")
        assertEquals(listOf("memes", "differents"), done)
    }

    @Test fun access_refusedUnderThePassword() {
        val sent = mutableListOf<Pair<String, String>>()
        show { AccessPage(null, "Votre accès à PC du salon", "", "Ajouter l’ordinateur", "", false, "Refusé.", { u, p -> sent += u to p }, {}) }
        rule.onNodeWithText("Ajouter l’ordinateur").assertIsNotEnabled()
        rule.onNodeWithContentDescription("Identifiant").performTextInput("camille")
        rule.onNodeWithContentDescription("Mot de passe").performTextInput("essai")
        rule.onNodeWithText("Refusé.").assertExists()
        tap("Ajouter l’ordinateur")
        assertEquals(listOf("camille" to "essai"), sent)
    }

    // Rejoindre

    private val link = ShareLink(ShareTarget("192.168.1.20", 41234, "sha256:ab"), "428913")

    @Test fun join_sendsTheCodeTheNameAndTheQuality() {
        val joins = mutableListOf<Triple<String, String, ShareQuality>>()
        show { JoinPage(null, link, "Léa", ShareQuality.P1080_60, JoinWait.NONE, null, null, {}, { c, w, q -> joins += Triple(c, w, q) }) }
        // Un lien dit où il mène, et rien ne part avant « Rejoindre ».
        rule.onNodeWithText("192.168.1.20:41234").assertExists()
        rule.onNodeWithText("1080p").assertIsSelected()
        rule.onNodeWithText("720p").performScrollTo().performClick()
        assertEquals(emptyList<Any>(), joins)
        rule.onNodeWithText("Rejoindre").performScrollTo().performClick()
        assertEquals(listOf(Triple("428913", "Léa", ShareQuality.P720_30)), joins)
    }

    @Test fun join_waitsForSixDigits_andShowsARefusal() {
        show { JoinPage(null, null, "Léa", ShareQuality.AUTO, JoinWait.NONE, "Aucun partage avec ce code.", {}, {}, { _, _, _ -> }) }
        rule.onNodeWithText("Rejoindre").assertIsNotEnabled()
        rule.onNodeWithContentDescription("Code à six chiffres").performTextInput("30 57-18")
        rule.onNodeWithText("Rejoindre").assertIsEnabled()
        rule.onNodeWithText("Aucun partage avec ce code.").assertExists()
    }

    @Test fun join_theHostDecides() {
        var cancelled = 0
        show { JoinPage(null, null, "Léa", ShareQuality.AUTO, JoinWait.HOST, null, null, {}, { _, _, _ -> }, waitingFor = "Matthieu", cancel = { cancelled++ }) }
        rule.onNodeWithText("Votre demande est partie").assertExists()
        rule.onNodeWithText("En attente de Matthieu", substring = true).assertExists()
        rule.onNodeWithText("Votre prénom").assertDoesNotExist()
        tap("Annuler")
        assertEquals(1, cancelled)
    }

    @Test fun join_refusedOrSilent_askAgain() {
        var again = 0
        var silent by mutableStateOf(false)
        show { JoinOverPage(null, silent, { again++ }, {}) }
        rule.onNodeWithText("Votre demande a été refusée").assertExists()
        tap("Demander de nouveau")
        silent = true
        rule.onNodeWithText("Personne n’a répondu").assertExists()
        assertEquals(1, again)
    }

    @Test fun join_theTvPad() {
        val joins = mutableListOf<String>()
        show(FormFactor.TV) { JoinPage(null, null, "SHIELD", ShareQuality.HOST, JoinWait.NONE, null, null, {}, { c, _, _ -> joins += c }) }
        rule.onNodeWithText("Comme l’hôte").assertIsSelected()
        for (c in "428919") press("$c")
        press("Effacer")
        press("3")
        press("Rejoindre")
        assertEquals(listOf("428913"), joins)
    }

    // Invitation

    @Test fun invitation_asksForThePassword_hidden() {
        val sent = mutableListOf<String>()
        show { InvitePage(null, "PC du salon", false, null, {}) { sent += it } }
        rule.onNodeWithText("Ajouter PC du salon").assertExists()
        rule.onNodeWithText("Ajouter l'ordinateur").assertIsNotEnabled()
        rule.onNode(hasSetTextAction()).performTextInput("k7mq-p2xa-9fz3")
        val clear = SemanticsMatcher("en clair") { it.config.getOrNull(SemanticsProperties.EditableText)?.text == "k7mq-p2xa-9fz3" }
        rule.onNode(clear).assertDoesNotExist()
        tap("Afficher")
        rule.onNode(clear).assertExists()
        tap("Ajouter l'ordinateur")
        assertEquals(listOf("k7mq-p2xa-9fz3"), sent)
    }

    @Test fun invitation_withoutAName_andWhileAdding() {
        show { InvitePage(null, "", true, "Mot de passe refusé.", {}) {} }
        rule.onNodeWithText("Ajout de l'ordinateur…").assertExists()
        rule.onNodeWithText("Mot de passe refusé.").assertExists()
    }

    // Comptes

    private val code = TvCode("share.kybernow.app", "KQ7M-4XPA", "share.kybernow.app/tv", "https://share.kybernow.app/tv?code=KQ7M4XPA", 5, "{}")

    @Test fun tvAccount_theCodeAndItsQr() {
        val done = mutableListOf<String>()
        show(FormFactor.TV) { TvAccountPage(null, CodeStep.Showing(code, 9), "share.kybernow.app", { done += "relais" }, { done += "sans" }, {}, {}) }
        said("K Q 7 M 4 X P A").assertExists()
        rule.onNodeWithContentDescription("QR code de connexion").assertExists()
        rule.onNodeWithText("Le code change dans 9 min.").assertExists()
        press("Continuer sans compte")
        rule.onNodeWithText("Un autre relais", substring = true).performClick()
        assertEquals(listOf("sans", "relais"), done)
    }

    @Test fun tvAccount_declined_thenAPrivateRelay() {
        val done = mutableListOf<String>()
        var step by mutableStateOf<CodeStep>(CodeStep.Denied)
        show(FormFactor.TV) { TvAccountPage(null, step, "relais.exemple.org", {}, {}, { done += "neuf" }, { done += it }) }
        rule.onNodeWithText("Connexion refusée sur le téléphone").assertExists()
        press("Nouveau code")
        step = CodeStep.Failed("Relais joint, sans comptes.\nCe relais n'a pas de comptes KyberNow.", accessRelay = "relais.exemple.org")
        rule.onNodeWithText("Relais joint, sans comptes").assertExists()
        rule.waitForIdle(); later()
        press("Demander l’accès")
        assertEquals(listOf("neuf", "relais.exemple.org"), done)
    }

    private fun relay(check: (String) -> RelayCheck, go: () -> Unit = {}, access: (String) -> Unit = {}) = show {
        var text by remember { mutableStateOf("") }
        RelayPage(null, text, if (text.isEmpty()) RelayCheck.Empty else check(text), { text = it }, go, access, {}, {})
    }
    private val probe = RelayProbe("relais.exemple.org", "0.90.0", accounts = true, status = "")

    @Test fun relay_reached() {
        var sent = 0
        relay({ RelayCheck.Reached(probe) }, go = { sent++ })
        rule.onNodeWithText("Continuer").assertIsNotEnabled()
        rule.onNode(hasSetTextAction()).performTextInput("relais.exemple.org")
        rule.onNodeWithText("Relais joint, comptes activés").assertExists()
        rule.onNodeWithText("Continuer").assertIsEnabled().performClick()
        assertEquals(1, sent)
    }

    @Test fun relay_withoutAccounts_orSilent() {
        var answer by mutableStateOf<RelayCheck>(RelayCheck.Reached(probe.copy(accounts = false, help = "Ce relais n'a pas de comptes.")))
        relay({ answer })
        rule.onNode(hasSetTextAction()).performTextInput("relais.exemple.org")
        rule.onNodeWithText("Ce relais n'a pas de comptes.").assertExists()
        rule.onNodeWithText("Continuer").assertIsNotEnabled()
        answer = RelayCheck.Refused("Ce n'est pas un relais KyberNow.")
        rule.onNodeWithText("Ce n'est pas un relais KyberNow.").assertExists()
        answer = RelayCheck.Checking
        rule.onNodeWithText("Vérification…").assertExists()
    }

    @Test fun relay_thatChoosesItsDevices() {
        val asked = mutableListOf<String>()
        relay({ RelayCheck.Reached(probe.copy(accounts = false, approval = true)) }, access = { asked += it })
        rule.onNode(hasSetTextAction()).performTextInput("relais.exemple.org")
        rule.onNodeWithText("Continuer").assertDoesNotExist()
        tap("Demander l’accès")
        assertEquals(listOf("relais.exemple.org"), asked)
    }

    @Test fun deviceAccess_fromTheRequestToTheAnswer() {
        val r = AccessRequest("relais.exemple.org", "7KD2-M9QX", "pending", "", "{}")
        var step by mutableStateOf<AccessStep>(AccessStep.Idle)
        val done = mutableListOf<String>()
        show { DeviceAccessPage(null, "relais.exemple.org", step, { done += "demande" }, { done += "compte" }, { done += "autre" }, {}) }
        tap("Demander l’accès")
        step = AccessStep.Sending
        rule.onNodeWithText("Demander l’accès").assertIsNotEnabled()
        step = AccessStep.Waiting(r)
        said("7 K D 2 M 9 Q X").assertExists()
        rule.onNodeWithText("Demander l’accès").assertDoesNotExist()
        step = AccessStep.Denied(r)
        rule.waitForIdle(); later()
        tap("Un autre relais")
        step = AccessStep.Accepted(r)
        rule.waitForIdle(); later()
        tap("Connecter un compte")
        assertEquals(listOf("demande", "autre", "compte"), done)
    }

    @Test fun manage_signOutIsConfirmed() {
        var out = 0
        show(FormFactor.TV) { ManagePage(null, AccountSummary("a", "Camille", "camille@exemple.org", "share.kybernow.app", "https://share.kybernow.app/compte"), { out++ }, {}) }
        press("Se déconnecter du compte")
        assertEquals(0, out)
        rule.onAllNodes(hasText("Se déconnecter du compte")).apply { get(fetchSemanticsNodes().size - 1).performClick() }
        assertEquals(1, out)
    }

    @Test fun awayQuestion_notNowStillGoes() {
        val done = mutableListOf<String>()
        show { AwayQuestion("PC du salon", { done += "tard" }, { done += "creer" }, { done += "compte" }) }
        rule.onNodeWithText("PC du salon n’est pas sur ce réseau", substring = true).assertExists()
        tap("Pas maintenant")
        assertEquals(listOf("tard"), done)
    }

    // Console, manettes

    @Test fun consoleSettings_areKept() {
        var c by mutableStateOf(PsConsole("h", "h", "PS5 du salon", "PS5", "", "", settings = "{}", layout = "{}"))
        var removed = 0
        show { ConsoleSettingsContent(c, PsStatus.ON, emptyList(), { f -> c = f(c) }, {}, { removed++ }, {}, null) }
        press("Image")
        tap("720p")
        assertEquals("p720", org.json.JSONObject(c.settings!!).getString("resolution"))
        press("PS5 du salon")
        press("Console")
        tap("Retirer")
        assertEquals(0, removed)
        rule.onAllNodesWithText("Retirer").apply { get(fetchSemanticsNodes().size - 1).performClick() }
        assertEquals(1, removed)
    }

    @Test fun gamepads_everyButtonIsTried() {
        val pad = Gamepad(1, "a", "Manette de Léa", 0x045E, 0, 2, 47, 0, false)
        val live = mutableStateOf<PadLive?>(null)
        show { GamepadsContent(listOf(pad), { live.value }, { _, _ -> }, {}, live = live) }
        said("Manette de Léa, Bluetooth, Batterie 47").assertExists()
        rule.onAllNodesWithText("Place libre").apply { assertEquals(3, fetchSemanticsNodes().size) }
        rule.onNodeWithText("Essayer toutes les touches").performScrollTo().performClick()
        rule.onNodeWithText("0 touches essayées sur 17").assertExists()
        live.value = PadLive(1, setOf(Pad.A, Pad.L1), PadAxes.REST)
        rule.waitForIdle()
        live.value = PadLive(1, emptySet(), PadAxes(0, 0, 0, 0, 32767, 0, 0, -1))
        rule.waitForIdle()
        rule.onNodeWithText("4 touches essayées sur 17").assertExists()
    }

    /** Au téléphone : la proposition prend la page, Retour la rend à la liste, la mesure et la barre suivent. */
    @Test fun gamepads_aStickIsFixed() {
        val asked = mutableListOf<String>()
        var bits = 1
        val flow = fr.leslignesclaires.kybernow.ui.gamepads.StickFlow(object : fr.leslignesclaires.kybernow.ui.gamepads.StickDesk {
            override fun open(slot: Int) {}
            override fun close() {}
            override fun tick(a: PadAxes) = fr.leslignesclaires.kybernow.model.StickShown(bits)
            override fun measure(right: Boolean) { asked += "mesure" }
            override fun adjust(right: Boolean?) {}
            override fun cancel() { asked += "annule" }
            override fun set(slot: Int, right: Boolean, zone: Int) { asked += "$zone"; bits = zone shl 16 }
            override fun corrected(slot: Int, a: PadAxes) = a
            override fun onePad(slot: Int) = false
        })
        fun tick() { flow.tick(PadAxes.REST); rule.waitForIdle(); later() }
        show { GamepadsContent(listOf(Gamepad(1, "a", "Manette de Léa", 0x045E, 0, 2, 47, 0, false)), { null }, { _, _ -> }, {}, sticks = flow) }
        tick()
        rule.onNodeWithText("Le stick gauche bouge tout seul.", substring = true).assertExists()
        tap("Manettes")
        rule.onNodeWithText("Régler les sticks").assertExists()
        // Il revient au centre, puis se pose de nouveau de travers : la proposition revient.
        bits = 0; tick(); bits = 1; tick()
        rule.onNodeWithText("Corriger ce stick").performScrollTo().performClick()
        rule.onNodeWithText("Lâchez les sticks", substring = true).assertExists()
        rule.onNodeWithText("Posez", substring = true).assertDoesNotExist()
        assertEquals(listOf("mesure"), asked)
        bits = 2 shl 2 or 0x80 or (18 shl 16); tick(); bits = 18 shl 16; tick()
        rule.onNodeWithText("Le stick gauche est corrigé", substring = true).assertExists()
        rule.onNodeWithText("Vaut pour toutes vos manettes «\u202fManette de Léa\u202f» sur ce téléphone.", substring = true).assertExists()
        said("Taille du cercle").performScrollTo().performTouchInput { click(centerRight) }
        rule.waitForIdle()
        assertEquals("40", asked.last())
        rule.onNodeWithText("Remettre comme avant").performScrollTo().performClick()
        assertEquals("0", asked.last())
        rule.onNodeWithText("Essayer toutes les touches").assertExists()
    }

    /** Un cœur qui mesure : deux secondes sans bouger, et la position devient la zone. */
    private class Measures : fr.leslignesclaires.kybernow.ui.gamepads.StickDesk {
        var bits = 0
        var left = 0
        val zones = mutableListOf<Int>()
        override fun open(slot: Int) { left = 0 }
        override fun close() {}
        override fun tick(a: PadAxes): fr.leslignesclaires.kybernow.model.StickShown {
            if (left > 0 && --left == 0) { zones += a.lx * 100 / 32767; return fr.leslignesclaires.kybernow.model.StickShown(2 shl 2 or (zones.last() shl 16)) }
            return fr.leslignesclaires.kybernow.model.StickShown(if (left > 0) 1 shl 2 else bits)
        }
        override fun measure(right: Boolean) { left = 100 }
        override fun adjust(right: Boolean?) {}
        override fun cancel() { left = 0 }
        override fun set(slot: Int, right: Boolean, zone: Int) { zones += zone }
        override fun corrected(slot: Int, a: PadAxes) = a
        override fun onePad(slot: Int) = true
    }

    /** L'app quittée pendant une mesure, stick penché : rien ne se pose, et la suite attend un nouveau mouvement. */
    private fun quits(leave: (androidx.lifecycle.LifecycleRegistry, androidx.compose.runtime.MutableState<Boolean>) -> Unit) {
        val desk = Measures()
        val flow = fr.leslignesclaires.kybernow.ui.gamepads.StickFlow(desk)
        val monitor = fr.leslignesclaires.kybernow.ui.gamepads.PadMonitor
        monitor.start()
        lateinit var life: androidx.lifecycle.LifecycleRegistry
        val front = mutableStateOf(true)
        val owner = object : androidx.lifecycle.LifecycleOwner { override val lifecycle get() = life }
        rule.runOnUiThread { life = androidx.lifecycle.LifecycleRegistry(owner); life.currentState = androidx.lifecycle.Lifecycle.State.RESUMED }
        val window = object : androidx.compose.ui.platform.WindowInfo { override val isWindowFocused get() = front.value }
        rule.mainClock.autoAdvance = false
        rule.setContent {
            androidx.compose.runtime.CompositionLocalProvider(androidx.lifecycle.compose.LocalLifecycleOwner provides owner, androidx.compose.ui.platform.LocalWindowInfo provides window) {
                KnTheme(FormFactor.PHONE, motion = false) { AppFrame(FormFactor.PHONE, Appearance.DARK) {
                    GamepadsContent(listOf(Gamepad(1, "a", "Manette de Léa", 0x045E, 0, 2, 47, 0, false)), { null }, { _, _ -> }, {}, sticks = flow, of = { monitor.all.value[it] })
                } }
            }
        }
        val leaning = PadAxes(9_830, 0, 0, 0, 0, 0, 0, 0)
        rule.mainClock.advanceTimeBy(200)
        rule.runOnUiThread { monitor.moved(1, leaning); flow.fix(false) }
        rule.mainClock.advanceTimeBy(500)
        org.junit.Assert.assertTrue("la mesure est partie", desk.left in 1..99)
        rule.runOnUiThread { leave(life, front) }
        rule.mainClock.advanceTimeBy(3_000)
        assertEquals("aucune zone posée", emptyList<Int>(), desk.zones)
        assertEquals(fr.leslignesclaires.kybernow.ui.gamepads.StickStep.LIST, flow.step)
        assertEquals("sa position ne vaut plus", false, flow.heard)
        // De retour : rien avant un nouveau mouvement.
        rule.runOnUiThread { front.value = true; life.currentState = androidx.lifecycle.Lifecycle.State.RESUMED; flow.fix(false) }
        rule.mainClock.advanceTimeBy(3_000)
        assertEquals("rien n'est encore venu de la manette", emptyList<Int>(), desk.zones)
        rule.runOnUiThread { monitor.moved(1, PadAxes(3_277, 0, 0, 0, 0, 0, 0, 0)) }
        rule.mainClock.advanceTimeBy(3_000)
        assertEquals("la mesure reprend avec lui", listOf(10), desk.zones)
        monitor.stop()
    }
    @Test fun gamepads_leavingTheAppStopsMeasuring() = quits { life, _ -> life.currentState = androidx.lifecycle.Lifecycle.State.CREATED }
    @Test fun gamepads_theNotificationShadeStopsMeasuring() = quits { _, front -> front.value = false }

    /** La page change sous le doigt (fin de la mesure) : ni la barre ni les boutons ne prennent l'appui parti avant. */
    @Test fun gamepads_aPageThatJustChangedTakesNoTouch() {
        val desk = Measures()
        val flow = fr.leslignesclaires.kybernow.ui.gamepads.StickFlow(desk)
        show { GamepadsContent(listOf(Gamepad(1, "a", "Manette de Léa", 0x045E, 0, 2, 47, 0, false)), { null }, { _, _ -> }, {}, sticks = flow) }
        desk.bits = 18 shl 16
        rule.runOnUiThread { flow.tick(PadAxes.REST); flow.adjust() }
        rule.waitForIdle()
        said("Taille du cercle").performScrollTo().performTouchInput { click(centerRight) }
        rule.onNodeWithText("Terminé").performScrollTo().performClick()
        rule.waitForIdle()
        assertEquals(emptyList<Int>(), desk.zones)
        assertEquals(fr.leslignesclaires.kybernow.ui.gamepads.StickStep.ADJUST, flow.step)
        later()
        said("Taille du cercle").performScrollTo().performTouchInput { click(centerRight) }
        rule.waitForIdle()
        assertEquals(listOf(40), desk.zones)
    }

    /** Couché, une manette accrochée : le cadran et de quoi agir, ensemble, sans faire défiler. */
    @Config(qualifiers = "fr-w780dp-h345dp-land-xxhdpi")
    @Test fun gamepads_lyingDown() {
        val desk = Measures()
        val flow = fr.leslignesclaires.kybernow.ui.gamepads.StickFlow(desk)
        show { GamepadsContent(listOf(Gamepad(1, "a", "Manette de Léa", 0x045E, 0, 2, 47, 0, false)), { null }, { _, _ -> }, {}, sticks = flow) }
        fun seen(vararg texts: String) {
            val dial = rule.onNode(hasContentDescription("Stick gauche", substring = true)).assertIsDisplayed().fetchSemanticsNode().boundsInRoot
            for (x in texts) {
                val at = rule.onNodeWithText(x, substring = true).assertIsDisplayed().fetchSemanticsNode().boundsInRoot
                org.junit.Assert.assertTrue("« $x » à côté du cadran", at.left >= dial.right)
            }
        }
        desk.bits = 1
        flow.tick(PadAxes(4_587, 0, 0, 0, 0, 0, 0, 0)); rule.waitForIdle(); later()
        seen("Le stick gauche bouge tout seul.", "Corriger ce stick")
        rule.onNodeWithText("Corriger ce stick").performClick(); rule.waitForIdle()
        seen("Lâchez les sticks", "Annuler")
        desk.bits = 18 shl 16
        flow.leave(); flow.tick(PadAxes(4_587, 0, 0, 0, 0, 0, 0, 0)); flow.adjust(); rule.waitForIdle()
        seen("Le stick gauche est corrigé", "Terminé")
    }

    @Test fun gamepads_none() {
        show { GamepadsContent(emptyList(), { null }, { _, _ -> }, {}) }
        rule.onNodeWithText("Aucune manette").assertExists()
        rule.onNodeWithText("Essayer toutes les touches").assertDoesNotExist()
    }
}
