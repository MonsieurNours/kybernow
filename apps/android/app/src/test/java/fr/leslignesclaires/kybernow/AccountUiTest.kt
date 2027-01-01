package fr.leslignesclaires.kybernow

import android.app.Application
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import fr.leslignesclaires.kybernow.core.AccountSummary
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.model.DecoderInfo
import fr.leslignesclaires.kybernow.model.Decoders
import fr.leslignesclaires.kybernow.model.Host
import fr.leslignesclaires.kybernow.model.Screen
import fr.leslignesclaires.kybernow.model.ScreenMode
import fr.leslignesclaires.kybernow.ui.HostStatus
import fr.leslignesclaires.kybernow.ui.KnTheme
import fr.leslignesclaires.kybernow.ui.home.HomeActions
import fr.leslignesclaires.kybernow.ui.home.HomeContent
import fr.leslignesclaires.kybernow.ui.home.HomeState
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * Les comptes KyberNow à l'écran (docs/link-ui.md, « Comptes KyberNow »), en français : l'accueil sans ordinateur
 * (« Retrouvez vos ordinateurs », le bouton, son aide selon la fenêtre du système ou le code, « ou sans compte » et les
 * boutons de toujours, « Connexion au compte… »), la pastille d'origine seulement quand un compte est connecté, l'écran
 * du code d'Android TV (étapes, code, QR code, attente, relais, refus et « Nouveau code »), le choix du relais (« Un
 * autre relais… ») et les comptes des réglages de l'app (« Gérer le compte », « Se déconnecter » confirmé).
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = Application::class, qualifiers = "fr-w914dp-h411dp-land-xxhdpi")
class AccountUiTest {
    @org.junit.Before fun fakeCore() = FakeCore.install()

    @org.junit.After fun realCore() = FakeCore.reset()

    @get:Rule val rule = createComposeRule()

    /** Espace fine insécable (avant : ; ! ?, dans « »), espace insécable (avant min). */
    private val n = " "
    private val nb = " "

    private val screen = Screen(ScreenMode(1, 1920, 1080, 60), listOf(ScreenMode(1, 1920, 1080, 60)), false, false)
    private val decoders = Decoders(DecoderInfo("avc", 4096, 2160, true), DecoderInfo("hevc", 4096, 2160, true), null, true)

    private fun show(form: FormFactor, content: @Composable () -> Unit) = rule.setContent { KnTheme(form, motion = false) { content() } }

    private fun actions(signIn: () -> Unit = {}) = HomeActions({}, { _, _ -> }, {}, {}, {}, {}, {}, {}, {}, {}, signIn = signIn)

    // MARK: - Accueil

    @Test
    fun noComputer_offersToSignIn_thenTheUsualButtons() {
        var signIn = 0
        show(FormFactor.PHONE) { HomeContent(HomeState(emptyList(), null, emptyMap(), emptyMap(), emptyList(), screen, decoders), actions { signIn++ }) }
        rule.onNodeWithText("Ajouter un ordinateur").assertExists()
        rule.onNodeWithText("Rejoindre avec un code").assertExists()
        afterHold()
        rule.onNodeWithText("Connecter un compte").performClick()
        assertEquals(1, signIn)
    }


    @Test
    fun whileTheReturnIsExchanged_signingIn() {
        var signIn = 0
        var cancelled = 0
        show(FormFactor.PHONE) { HomeContent(HomeState(emptyList(), null, emptyMap(), emptyMap(), emptyList(), screen, decoders, signingIn = true), HomeActions({}, { _, _ -> }, {}, {}, {}, {}, {}, {}, {}, signIn = { signIn++ }, cancelSignIn = { cancelled++ })) }
        // « Annuler » à sa place : l'échange s'arrête tout de suite.
        rule.onNodeWithText("Connecter un compte").assertDoesNotExist()
        afterHold()
        rule.onNodeWithText("Annuler").performClick()
        assertEquals(0 to 1, signIn to cancelled)
    }


    @Test
    fun theOrigin_isNextToTheSystem_onlyWhenAnAccountIsSignedIn() {
        val h = Host(id = "a", name = "PC du salon", address = "", port = 0, fingerprint = "sha256:aa", user = "", os = "Windows 11")
        show(FormFactor.TABLET) { HomeContent(HomeState(listOf(h), "a", mapOf("a" to HostStatus(true, away = true)), emptyMap(), emptyList(), screen, decoders).copy(origins = mapOf("a" to "Compte")), actions()) }
        rule.onNodeWithText("Windows 11 · Compte").assertExists()
    }

    // MARK: - Le bouton du compte, avec un compte (docs/link-ui.md, « Bouton du compte »)

    private val lea = AccountSummary("share.kybernow.app|acc_lea", "Léa Martin", "lea@exemple.fr", "share.kybernow.app", "https://share.kybernow.app/compte")

    @Test
    fun withAnAccount_theButtonStays_withItsMenu() {
        val h = Host(id = "a", name = "PC du salon", address = "192.168.1.20", port = 47990, fingerprint = "sha256:aa", user = "m")
        val switched = mutableListOf<String>()
        val managed = mutableListOf<String>()
        val signedOut = mutableListOf<String>()
        val actions = HomeActions(
            {}, { _, _ -> }, {}, {}, {}, {}, {}, {}, {}, {},
            switchAccount = { switched += it.key }, manageAccount = { managed += it.console }, signOut = { signedOut += it.key },
        )
        show(FormFactor.TABLET) { HomeContent(HomeState(listOf(h), "a", mapOf("a" to HostStatus(true)), emptyMap(), emptyList(), screen, decoders, accounts = listOf(lea)), actions) }
        rule.onNodeWithText("Connecter un compte").assertDoesNotExist()
        rule.onNodeWithText("Léa Martin").performClick()
        rule.onNodeWithText("Changer de compte").performClick()
        assertEquals(listOf("share.kybernow.app|acc_lea"), switched)
        rule.onNodeWithText("Léa Martin").performClick()
        rule.onNodeWithText("Gérer le compte").performClick()
        assertEquals(listOf("https://share.kybernow.app/compte"), managed)
        // « Se déconnecter » : confirmé d'abord.
        rule.onNodeWithText("Léa Martin").performClick()
        rule.onNodeWithText("Se déconnecter du compte").performClick()
        assertTrue(signedOut.isEmpty())
        rule.onNodeWithText("Se déconnecter de Léa Martin${n}? Ses ordinateurs quittent cet appareil${n}; ceux que vous avez appairés restent.").assertExists()
        rule.onNodeWithText("Se déconnecter").performClick()
        assertEquals(listOf("share.kybernow.app|acc_lea"), signedOut)
    }

    @Test @Config(qualifiers = "fr-w411dp-h891dp-port-xxhdpi")
    fun withAnAccount_onThePhone_theIconNamedForAccessibility() {
        val h = Host(id = "a", name = "PC du salon", address = "192.168.1.20", port = 47990, fingerprint = "sha256:aa", user = "m")
        show(FormFactor.PHONE) { HomeContent(HomeState(listOf(h), "a", mapOf("a" to HostStatus(true)), emptyMap(), emptyList(), screen, decoders, accounts = listOf(lea)), actions()) }
        rule.onNodeWithContentDescription("Gérer le compte").performClick()
        rule.onNodeWithText("Changer de compte").assertExists()
        rule.onNodeWithText("Léa Martin").assertExists()
    }

    @Test
    fun withoutAccount_noBadge() {
        val h = Host(id = "a", name = "PC du salon", address = "192.168.1.20", port = 47990, fingerprint = "sha256:aa", user = "m")
        show(FormFactor.TABLET) { HomeContent(HomeState(listOf(h), "a", mapOf("a" to HostStatus(true)), emptyMap(), emptyList(), screen, decoders), actions()) }
        rule.onAllNodesWithText("Compte").assertCountEquals(0)
        rule.onAllNodesWithText("Appairé").assertCountEquals(0)
    }

    @Test
    fun emptyHome_lastRelay_signInToIt() {
        var signIn = 0
        show(FormFactor.PHONE) {
            androidx.compose.runtime.CompositionLocalProvider(fr.leslignesclaires.kybernow.ui.account.LocalLastRelay provides "relais.exemple.org:9443") {
                HomeContent(HomeState(emptyList(), null, emptyMap(), emptyMap(), emptyList(), screen, decoders), actions { signIn++ })
            }
        }
        rule.waitForIdle()
        afterHold()
        rule.onNodeWithText("Se connecter à relais.exemple.org:9443").performClick()
        assertEquals(1, signIn)
    }
}
