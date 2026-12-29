package fr.leslignesclaires.kybernow

import android.app.Application
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import com.github.takahirom.roborazzi.captureRoboImage
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.model.Announced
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
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * L'accueil et l'incitation au compte à l'écran (docs/link-ui.md, « Accueil et compte KyberNow »), en français : les
 * trois écrans (téléphone, tablette, téléviseur avec le code), le bouton et la carte du compte, le bandeau après un
 * appairage et « Hors de chez vous ? ». Chaque test laisse une capture dans app/screenshots/ (`bienvenue-…`), pour
 * vérifier à l'œil que rien ne se chevauche ni ne passe sur deux lignes.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = Application::class, qualifiers = "fr-w411dp-h914dp-port-xxhdpi")
class WelcomeUiTest {
    @get:Rule val rule = createComposeRule()

    private val n = " "
    private val screen = Screen(ScreenMode(1, 1920, 1080, 60), listOf(ScreenMode(1, 1920, 1080, 60)), false, false)
    private val decoders = Decoders(DecoderInfo("avc", 4096, 2160, true), DecoderInfo("hevc", 4096, 2160, true), null, true)
    private val announced = listOf(Announced("kn", "PC-DU-SALON", "192.168.1.30", 47990, "sha256:aa"))

    private fun show(form: FormFactor, content: @Composable () -> Unit) = rule.setContent { KnTheme(form, motion = false) { content() } }
    private fun capture(name: String) = rule.onRoot().captureRoboImage("screenshots/bienvenue-$name.png")
    private fun androidx.compose.ui.test.junit4.ComposeContentTestRule.onRoot() = this.onNode(androidx.compose.ui.test.isRoot())

    // MARK: - Sans compte, ensuite

    private val atelier = Host(id = "a", name = "Atelier", address = "192.168.1.20", port = 47990, fingerprint = "sha256:aa", user = "m", os = "Windows 11 Pro")
    private val bureau = Host(id = "b", name = "Bureau", address = "192.168.1.21", port = 47990, fingerprint = "sha256:bb", user = "m")

    private fun home(card: Boolean = true, final: Boolean = false, banner: String? = null) = HomeState(
        listOf(atelier, bureau), "a", mapOf("a" to HostStatus(true), "b" to HostStatus(true)), emptyMap(), emptyList(), screen, decoders,
        hasAccount = false, accountCard = card, accountCardFinal = final, pairedBanner = banner,
    )

    @Test
    @Config(qualifiers = "fr-w1280dp-h800dp-land-xhdpi")
    fun sansCompte_boutonEtCarte() {
        var signIn = 0
        var create = 0
        var close = 0
        show(FormFactor.TABLET) {
            HomeContent(home(), HomeActions({}, { _, _ -> }, {}, {}, {}, {}, {}, {}, {}, {}, signIn = { signIn++ }, createAccount = { create++ }, closeAccountCard = { close++ }))
        }
        rule.onNodeWithText("Retrouvez vos ordinateurs partout").assertExists()
        capture("carte-tablette")
        rule.onNodeWithText("Plus tard").performClick()
        // Le bouton du compte en haut, et celui du bandeau ; « Créer un compte » est sur la page de connexion.
        rule.onAllNodes(androidx.compose.ui.test.hasText("Connecter un compte")).apply { fetchSemanticsNodes().indices.forEach { get(it).performClick() } }
        assertEquals(listOf(2, 0, 1), listOf(signIn, create, close))
    }

    @Test
    fun sansCompte_telephone_iconeEtCarteRevenue() {
        show(FormFactor.PHONE) { HomeContent(home(final = true), HomeActions({}, { _, _ -> }, {}, {}, {}, {}, {}, {}, {}, {})) }
        rule.onNodeWithText("Connecter un compte").assertExists()
        rule.onNodeWithContentDescription("Ne plus afficher").assertExists()
        capture("carte-telephone")
    }

    @Test
    fun avecUnCompte_rien() {
        show(FormFactor.PHONE) { HomeContent(home().copy(hasAccount = true, pairedBanner = "a"), HomeActions({}, { _, _ -> }, {}, {}, {}, {}, {}, {}, {}, {})) }
        rule.onNodeWithContentDescription("Connecter un compte").assertDoesNotExist()
        rule.onNodeWithText("Retrouvez vos ordinateurs partout").assertDoesNotExist()
        rule.onNodeWithText("Retrouvez-le aussi", substring = true).assertDoesNotExist()
    }

    @Test
    @Config(qualifiers = "fr-w1280dp-h800dp-land-xhdpi")
    fun apresAppairage_leBandeau() {
        var later = 0
        show(FormFactor.TABLET) { HomeContent(home(card = false, banner = "a"), HomeActions({}, { _, _ -> }, {}, {}, {}, {}, {}, {}, {}, {}, dismissPairedBanner = { later++ })) }
        rule.onNodeWithText("Retrouvez-le aussi hors de chez vous et sur vos autres appareils.").assertExists()
        capture("bandeau-tablette")
        rule.onNodeWithText("Plus tard").performClick()
        assertEquals(1, later)
    }

    @Test
    @Config(qualifiers = "fr-w1280dp-h800dp-land-xhdpi")
    fun apresAppairage_attendQueLaMiseAJourDeLaStationSoitPartie() {
        val shown = mutableListOf<String>()
        val update = mapOf("a" to fr.leslignesclaires.kybernow.core.StationOffer(fr.leslignesclaires.kybernow.core.StationBanner.Update("0.12.0")))
        var state by androidx.compose.runtime.mutableStateOf(home(card = true).copy(pairedPending = "a", offers = update))
        show(FormFactor.TABLET) { HomeContent(state, HomeActions({}, { _, _ -> }, {}, {}, {}, {}, {}, {}, {}, {}, showPairedBanner = { shown += it.id })) }
        // Un seul bandeau : celui de la Station ; le bandeau du compte n'est pas compté comme vu. Le bouton du compte reste.
        rule.onNodeWithText("Retrouvez-le aussi", substring = true).assertDoesNotExist()
        rule.waitForIdle()
        assertEquals(emptyList<String>(), shown)
        capture("bandeau-maj-station-tablette")
        // « Plus tard » sur la mise à jour : le bandeau du compte a sa place.
        state = state.copy(offers = emptyMap())
        rule.waitForIdle()
        assertEquals(listOf("a"), shown)
    }

    @Test
    fun apresAppairage_telephone() {
        show(FormFactor.PHONE) { HomeContent(home(card = false, banner = "a"), HomeActions({}, { _, _ -> }, {}, {}, {}, {}, {}, {}, {}, {})) }
        capture("bandeau-telephone")
    }

}
