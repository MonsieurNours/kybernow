package fr.leslignesclaires.kybernow

import fr.leslignesclaires.kybernow.session.bar.Panel
import android.app.Application
import android.media.AudioDeviceInfo
import android.view.KeyEvent
import androidx.compose.runtime.Composable
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.test.core.app.ApplicationProvider
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.core.ShareGuest
import fr.leslignesclaires.kybernow.core.ShareQuality
import fr.leslignesclaires.kybernow.core.ShortcutContext
import fr.leslignesclaires.kybernow.core.ShortcutKeys
import fr.leslignesclaires.kybernow.core.ShortcutReminder
import fr.leslignesclaires.kybernow.model.AudioOutput
import fr.leslignesclaires.kybernow.model.DecoderInfo
import fr.leslignesclaires.kybernow.model.Decoders
import fr.leslignesclaires.kybernow.model.Gamepads
import fr.leslignesclaires.kybernow.model.Profile
import fr.leslignesclaires.kybernow.model.Screen
import fr.leslignesclaires.kybernow.model.ScreenMode
import fr.leslignesclaires.kybernow.model.ShortcutsPrefs
import fr.leslignesclaires.kybernow.session.Phase
import fr.leslignesclaires.kybernow.session.SessionActions
import fr.leslignesclaires.kybernow.session.SessionOverlay
import fr.leslignesclaires.kybernow.session.SessionShortcuts
import fr.leslignesclaires.kybernow.session.SessionState
import fr.leslignesclaires.kybernow.session.SessionUi
import fr.leslignesclaires.kybernow.session.Shortcut
import fr.leslignesclaires.kybernow.session.ShortcutsSheet
import fr.leslignesclaires.kybernow.ui.KnTheme
import fr.leslignesclaires.kybernow.update.UpdateState
import fr.leslignesclaires.kybernow.ui.settings.AppSettingsActions
import fr.leslignesclaires.kybernow.ui.settings.AppSettingsContent
import fr.leslignesclaires.kybernow.ui.settings.AppSettingsState
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * Les raccourcis (docs/link-ui.md, « Raccourcis ») : la liste du cœur lue et dessinée (rubriques, lignes, croix), la
 * touche « / » de Ctrl+Alt+Maj+/ quelle que soit la disposition du clavier, ce que l'app dit au cœur, l'avis du début de
 * session, l'entrée « Raccourcis » de la barre et du menu, la rubrique des réglages de l'app. Les réponses du cœur sont
 * celles qu'il rend vraiment ([ShortcutsFixtures]).
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], application = Application::class, qualifiers = "fr-w914dp-h411dp-land-xxhdpi")
class ShortcutsTest {
    @get:Rule val rule = createComposeRule()

    private val context get() = ApplicationProvider.getApplicationContext<Application>()
    private val core = ShortcutsCore("fr")

    @Before fun fakeCore() = FakeCore.install(core)

    @After fun realCore() = FakeCore.reset()

    private fun show(form: FormFactor, content: @Composable () -> Unit) = rule.setContent { KnTheme(form, motion = false) { content() } }

    // MARK: - La touche « / »

    @Test
    fun touche_de_la_liste_selon_la_disposition() {
        // QWERTY : « / ? » ; AZERTY : « : / » ; QWERTZ : « 7 / » ; Maj est tenue de toute façon.
        assertTrue(ShortcutKeys.isListKey('/'.code, '?'.code))
        assertTrue(ShortcutKeys.isListKey(':'.code, '/'.code))
        assertTrue(ShortcutKeys.isListKey('7'.code, '/'.code))
        // La touche « / » d'un QWERTY est « ! § » en AZERTY ; le point d'un QWERTY, « ; . » : pas la liste.
        assertFalse(ShortcutKeys.isListKey('!'.code, '§'.code))
        assertFalse(ShortcutKeys.isListKey('.'.code, '>'.code))
        assertFalse(ShortcutKeys.isListKey(0, 0))
        // Une vraie touche, avec Ctrl, Alt et Maj tenues : la disposition de l'appareil (ici, celle d'Android par défaut).
        val meta = KeyEvent.META_CTRL_ON or KeyEvent.META_ALT_ON or KeyEvent.META_SHIFT_ON
        assertTrue(ShortcutKeys.isListKey(KeyEvent(0, 0, KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_SLASH, 0, meta)))
        assertFalse(ShortcutKeys.isListKey(KeyEvent(0, 0, KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_M, 0, meta)))
    }

    // MARK: - Ce que l'app dit au cœur, ce qu'elle en lit

    @Test
    fun contexte_envoye_au_coeur() {
        // Depuis les réglages : l'appareil seul (le cœur y met tout ce que l'app sait faire).
        assertEquals("""{"device":"android"}""", ShortcutContext.settings(tv = false).json())
        assertEquals("""{"device":"androidtv"}""", ShortcutContext.settings(tv = true).json())
        val c = JSONObject(ShortcutContext(tv = false, session = true, keyboard = true, pad = false, macStation = true, backMenu = false, combo = true).json())
        assertEquals("android", c.getString("device"))
        assertTrue(c.getBoolean("session") && c.getBoolean("keyboard") && c.getBoolean("mac_station") && c.getBoolean("combo"))
        assertFalse(c.getBoolean("pad") || c.getBoolean("console") || c.getBoolean("back_menu"))
    }

    @Test
    fun liste_lue_depuis_le_coeur() {
        val settings = ShortcutsFixtures.sheet("reglages_android")
        assertEquals("Raccourcis", settings.title)
        assertEquals("Fermer les raccourcis", settings.close)
        assertEquals(listOf("keyboard", "controller", "pad_mouse", "playstation"), settings.sections.map { it.id })
        val tv = ShortcutsFixtures.sheet("reglages_androidtv")
        assertEquals(listOf("keyboard", "controller", "pad_mouse", "remote", "playstation"), tv.sections.map { it.id })
        // Les écarts d'Android, que la liste dit : M ouvre la barre (le menu au téléviseur), Q se déconnecte comme D.
        val keys = settings.sections.first().rows
        assertEquals("Ctrl+Alt+Maj+/", keys.first().keys)
        assertTrue(keys.any { it.keys == "Ctrl+Alt+Maj+D ou Q" })
        assertTrue(keys.any { it.keys == "Ctrl+Alt+Maj+M" && it.action == "Barre de session" })
        assertTrue(tv.sections.first().rows.any { it.keys == "Ctrl+Alt+Maj+M" && it.action == "Menu" })
        assertNotNull(keys.first { it.keys == "Ctrl+Alt+Maj+C" }.whenText)
        // Une partie : sa rubrique seule.
        assertEquals(listOf("playstation"), ShortcutsFixtures.sheet("partie_android").sections.map { it.id })
        // Illisible ou nul : rien (pas d'entrée, pas de liste).
        assertNull(fr.leslignesclaires.kybernow.core.ShortcutSheet.parse("null"))
        assertNull(fr.leslignesclaires.kybernow.core.ShortcutSheet.parse("pas du json"))
    }

    @Test
    fun avis_selon_l_appareil() {
        assertEquals(ShortcutReminder("Ctrl+Alt+Maj+/ : tous les raccourcis", ShortcutReminder.Icon.KEYBOARD), ShortcutsFixtures.reminder("session_android_clavier_manette"))
        assertEquals(ShortcutReminder.Icon.GAMEPAD, ShortcutsFixtures.reminder("session_android_manette")!!.icon)
        assertEquals(ShortcutReminder.Icon.REMOTE, ShortcutsFixtures.reminder("session_androidtv_manette")!!.icon)
        // Un téléphone sans clavier ni manette : pas d'avis.
        assertNull(ShortcutsFixtures.reminder("session_android_seul"))
    }

    // MARK: - Session

    private class Actions : SessionActions {
        var opened = 0
        override fun openShortcuts() { opened++ }
        override fun resume() {}
        override fun quit() {}
        override fun setProfile(p: Profile) {}
        override fun setMouseMode(m: Int) {}
        override fun setDirectTouch(on: Boolean) {}
        override fun setRemoteMouse(on: Boolean) {}
        override fun setPadMouse(on: Boolean) {}
        override fun shortcut(s: Shortcut) {}
        override fun key(scancode: Int) {}
        override fun text(s: String) {}
        override fun restoreMode() {}
        override fun pickDisplay(id: Int) {}
        override fun openKeyboard(open: Boolean) {}
        override fun setOnScreenPad(on: Boolean) {}
        override fun setPadLayout(simple: Boolean) {}
        override fun share() {}
        override fun shareNewCode() {}
        override fun shareSetPads(guest: ShareGuest, on: Boolean) {}
        override fun shareSetKeyboardMouse(guest: ShareGuest, on: Boolean) {}
        override fun shareAccept(guest: ShareGuest) {}
        override fun shareRefuse(guest: ShareGuest) {}
        override fun shareRemove(guest: ShareGuest) {}
        override fun shareStop() {}
        override fun shareCopyLink() {}
        override fun setShareQuality(quality: ShareQuality) {}
    }

    private fun session(tv: Boolean, actions: SessionActions = Actions(), setup: SessionUi.() -> Unit = {}): SessionUi {
        val state = SessionState(context, Gamepads(context))
        state.phase.value = Phase.STREAMING
        state.firstImageAt.set(1)
        return SessionUi("Atelier", tv, state, actions).apply { passageDone = true; setup() }
    }

    @Test
    fun barre_raccourcis_seulement_avec_un_clavier_ou_une_manette() {
        val actions = Actions()
        val ui = session(tv = false, actions) { barOpen = true; panel = Panel.CONTROLS; shortcutTexts = ShortcutsFixtures.texts("session_android_seul") }
        show(FormFactor.PHONE) { SessionOverlay(ui) }
        rule.onNodeWithText("Touches").assertExists()
        rule.onNodeWithText("Raccourcis").assertDoesNotExist()
        ui.padPlugged = true
        rule.onNodeWithText("Raccourcis").performScrollTo().performClick()
        assertEquals(1, actions.opened)
        ui.padPlugged = false
        ui.keyboardPlugged = true
        rule.onNodeWithText("Raccourcis").assertExists()
    }

    @Test
    fun tuile_raccourcis_au_televiseur_apres_touches() {
        val actions = Actions()
        val ui = session(tv = true, actions) { menuOpen = true; panel = Panel.CONTROLS; shortcutTexts = ShortcutsFixtures.texts("session_androidtv_manette") }
        show(FormFactor.TV) { SessionOverlay(ui) }
        rule.onNodeWithText("Raccourcis").performScrollTo().performClick()
        assertEquals(1, actions.opened)
    }

    @Test
    fun liste_en_session_par_dessus_tout() {
        val ui = session(tv = false) { barOpen = true; shortcuts = ShortcutsFixtures.sheet("session_android_clavier_manette") }
        show(FormFactor.PHONE) { SessionOverlay(ui) }
        rule.onNodeWithTag("raccourcis").assertExists()
        for (title in listOf("Clavier", "Manette", "Manette en souris")) rule.onNodeWithText(title).performScrollTo()
        rule.onNodeWithText("Tous les raccourcis").assertExists()
        // La croix « Fermer les raccourcis » la ferme.
        rule.onNodeWithContentDescription("Fermer les raccourcis").performClick()
        rule.runOnIdle { assertFalse(ui.shortcutsOpen) }
        rule.onNodeWithTag("raccourcis").assertDoesNotExist()
    }

    @Test
    fun liste_d_une_partie_playstation() {
        show(FormFactor.TV) { ShortcutsSheet(ShortcutsFixtures.sheet("partie_android"), {}) }
        rule.onNodeWithText("Partie PlayStation").assertExists()
        rule.onNodeWithText("Options + Create + L1 + R1 (tenus)").assertExists()
        rule.onNodeWithText("Barre de la partie, ou rendre la souris").assertExists()
        rule.onNodeWithText("Clavier").assertDoesNotExist()
    }

    @Test
    fun avis_en_bas_de_l_image_a_la_premiere_image_seulement() {
        val ui = session(tv = false) { keyboardPlugged = true }
        val shortcuts = SessionShortcuts(context, ui) { ShortcutContext(tv = false, session = true, keyboard = ui.keyboardPlugged, pad = ui.padPlugged) }
        shortcuts.remind()
        assertEquals("Ctrl+Alt+Maj+/ : tous les raccourcis", ui.reminder?.text)
        // Ce que l'app a dit au cœur : une session, avec le clavier.
        val asked = JSONObject(core.asked.last())
        assertTrue(asked.getBoolean("session") && asked.getBoolean("keyboard"))
        show(FormFactor.PHONE) { SessionOverlay(ui) }
        rule.onNodeWithTag("rappel-raccourcis").assertExists()
        rule.onNodeWithText("Ctrl+Alt+Maj+/ : tous les raccourcis").assertExists()
        // Après une reconnexion (la même session) : pas une seconde fois.
        rule.runOnIdle { ui.reminder = null }
        shortcuts.remind()
        assertNull(ui.reminder)
    }

    @Test
    fun avis_coupe_dans_les_reglages_de_l_app() {
        assertTrue(ShortcutsPrefs.reminder(context))
        ShortcutsPrefs.setReminder(context, false)
        val ui = session(tv = true)
        SessionShortcuts(context, ui) { ShortcutContext(tv = true, session = true) }.remind()
        assertNull(ui.reminder)
        ShortcutsPrefs.setReminder(context, true)
        SessionShortcuts(context, ui) { ShortcutContext(tv = true, session = true) }.remind()
        assertEquals("Retour : menu et raccourcis", ui.reminder?.text)
    }

    @Test
    fun ouverture_d_apres_le_coeur() {
        val ui = session(tv = false)
        val shortcuts = SessionShortcuts(context, ui) { ShortcutContext(tv = false, session = true, console = true, keyboard = true) }
        assertTrue(shortcuts.open())
        assertEquals(listOf("playstation"), ui.shortcuts?.sections?.map { it.id })
        assertTrue(JSONObject(core.asked.last()).getBoolean("console"))
    }

    // MARK: - Réglages de l'app

    private fun appSettings(open: Boolean = false, reminder: Boolean = true) = AppSettingsState(
        language = "auto", deviceName = "Pixel 8", deviceOs = "Android 15",
        decoders = Decoders(DecoderInfo("avc", 4096, 2160, true), DecoderInfo("hevc", 4096, 2160, true), null, true),
        screen = Screen(ScreenMode(1, 2400, 1080, 120), listOf(ScreenMode(1, 2400, 1080, 120)), true, false),
        audio = AudioOutput("", AudioDeviceInfo.TYPE_BUILTIN_SPEAKER, 2, false),
        update = UpdateState.Idle, beta = false,
        shortcuts = ShortcutsFixtures.texts("reglages_android"), shortcutsReminder = reminder,
        shortcutSheet = if (open) ShortcutsFixtures.sheet("reglages_android") else null,
    )

    @Test
    fun rubrique_raccourcis_des_reglages() {
        var seen = 0
        val reminders = mutableListOf<Boolean>()
        val actions = AppSettingsActions({}, {}, {}, {}, {}, seeShortcuts = { seen++ }, setShortcutsReminder = { reminders += it })
        show(FormFactor.PHONE) { AppSettingsContent(appSettings(), actions, "raccourcis") }
        rule.onNodeWithText("Voir les raccourcis").assertExists()
        rule.onNodeWithText("Voir la liste").performScrollTo().performClick()
        assertEquals(1, seen)
        rule.onNodeWithText("Rappel à chaque session").performScrollTo().performClick()
        assertEquals(listOf(false), reminders)
        rule.onNodeWithText("À l'ouverture d'une session, un avis bref en bas de l'image dit comment ouvrir les raccourcis.").assertExists()
    }

    @Test
    fun liste_depuis_les_reglages() {
        var closed = 0
        show(FormFactor.PHONE) { AppSettingsContent(appSettings(open = true), AppSettingsActions({}, {}, {}, {}, {}, closeShortcuts = { closed++ })) }
        rule.onNodeWithTag("raccourcis").assertExists()
        // Toute la liste de l'app : face à un PC, puis la partie PlayStation.
        rule.onNodeWithText("Partie PlayStation").performScrollTo()
        rule.onNodeWithText("Manette en souris").performScrollTo()
        rule.onNodeWithContentDescription("Fermer les raccourcis").performClick()
        assertEquals(1, closed)
    }
}
