package fr.leslignesclaires.kybernow

import android.app.Application
import android.content.Context
import android.view.KeyEvent
import androidx.test.core.app.ApplicationProvider
import fr.leslignesclaires.kybernow.core.Pad
import fr.leslignesclaires.kybernow.model.Gamepad
import fr.leslignesclaires.kybernow.model.Gamepads
import fr.leslignesclaires.kybernow.model.PadAxes
import fr.leslignesclaires.kybernow.model.StickShown
import fr.leslignesclaires.kybernow.model.StickZones
import fr.leslignesclaires.kybernow.session.PadMouse
import fr.leslignesclaires.kybernow.session.PadRouter
import fr.leslignesclaires.kybernow.ui.gamepads.PadMonitor
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** Le cœur, sans sa bibliothèque : une zone par manette (`descriptor`), et le centre exact dedans. */
internal class FakeZones(private val said: MutableList<String> = mutableListOf()) : StickZones.Source {
    val calls get() = said.toList()
    val kept = mutableMapOf<String, Int>()
    private val here = mutableMapOf<Int, String>()
    var next = 0
    override fun load(json: String) { said += "load $json"; json.split(',').filter { '=' in it }.forEach { kept[it.substringBefore('=')] = it.substringAfter('=').toInt() } }
    override fun json() = kept.entries.joinToString(",") { "${it.key}=${it.value}" }
    override fun plug(pad: Int, vendor: Int, product: Int, descriptor: String) { said += "plug $pad $descriptor"; here[pad] = descriptor }
    override fun unplug(pad: Int) { said += "unplug $pad"; here -= pad }
    override fun of(pad: Int) = kept[here[pad]] ?: 0
    override fun correct(pad: Int, a: PadAxes): Long {
        val z = of(pad)
        fun v(x: Int, y: Int, zone: Int) = if (Math.hypot(x / 32767.0, y / 32767.0) * 100 <= zone) 0L else ((x.toLong() and 0xFFFF) or (y.toLong() and 0xFFFF shl 16))
        return v(a.lx, a.ly, z and 0xFF) or (v(a.rx, a.ry, z shr 8) shl 32)
    }
    override fun set(pad: Int, right: Boolean, zone: Int) { val z = of(pad); kept[here.getValue(pad)] = if (right) z and 0xFF or (zone shl 8) else z and 0xFF00 or zone }
    override fun open(pad: Int) { said += "open $pad" }
    override fun close() { said += "close" }
    override fun measure(right: Boolean) { said += "measure ${if (right) "right" else "left"}" }
    override fun cancel() { said += "cancel" }
    override fun tick(a: PadAxes) = next
}

/** Un stick qui bouge tout seul (docs/manettes.md) : ce qui se garde, ce qui part, et les touches qu'Android fabrique. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = Application::class)
class StickZonesTest {
    private val context: Context = ApplicationProvider.getApplicationContext()
    private fun pad(slot: Int, descriptor: String, onScreen: Boolean = false) = Gamepad(slot + 10, descriptor, "DualSense", 0x054C, 0x0CE6, 2, null, slot, false, onScreen)

    @Before fun quiet() { PadMonitor.start() }
    @After fun off() { PadMonitor.stop(); PadMonitor.sticks = false }

    @Test fun ceQueMontreLaPage() {
        val going = StickShown(1 shl 2 or (1 shl 4) or (100 shl 8) or (18 shl 16) or (40 shl 24))
        assertTrue(going.measuring && going.held && !going.changed)
        assertEquals(0.5f, going.done)
        assertEquals(18 to 40, going.zone(false) to going.zone(true))
        assertNull(going.drifts)
        val grown = StickShown(2 or (1 shl 5) or 0x80)
        assertEquals(true to false, grown.drifts to grown.grew)
        assertTrue(grown.changed)
        assertTrue(StickShown(3 shl 2).worn && StickShown(2 shl 2).measured)
    }

    @Test fun gardeeParManetteEtReluePlusTard() {
        val zones = StickZones(context, FakeZones())
        val two = listOf(pad(0, "a"), pad(1, "b"), pad(2, Gamepads.ON_SCREEN, onScreen = true), pad(-1, "c"))
        zones.places(two)
        assertEquals(0, zones.own(0))
        val drift = PadAxes(4_587, -2_457, 4_587, 0, 900, 0, 0, 1)
        assertEquals("sans zone : rien ne change, pas même l'objet", true, zones.corrected(0, drift) === drift)
        zones.set(0, right = false, zone = 18)
        assertEquals(StickZones.LEFT, zones.own(0))
        assertEquals("deux du même modèle : chacune la sienne", 0, zones.own(1))
        assertEquals("ni en attente, ni inconnue", 0 to 0, zones.own(-1) to zones.own(7))
        assertEquals(PadAxes(0, 0, 4_587, 0, 900, 0, 0, 1), zones.corrected(0, drift))
        assertEquals("les négatifs reviennent entiers", PadAxes(-20_000, -1, 0, 0, 0, 0, 0, 0), zones.corrected(0, PadAxes(-20_000, -1, 0, 0, 0, 0, 0, 0)))
        // L'app repart, la manette revient à une autre place.
        val core = FakeZones()
        val after = StickZones(context, core)
        after.places(emptyList())
        assertEquals("sans manette, le cœur n'est pas appelé", emptyList<String>(), core.calls)
        after.places(listOf(pad(0, "b"), pad(1, "a")))
        assertEquals(0 to StickZones.LEFT, after.own(0) to after.own(1))
        after.places(listOf(pad(0, "b")))
        assertEquals("unplug 1", core.calls.last())
        assertEquals(0, after.own(1))
        val n = core.calls.size
        after.places(listOf(pad(0, "b")))
        assertEquals("rien de neuf : rien à dire", n, core.calls.size)
    }

    @Test fun uneZoneMesureeEstGardee() {
        val core = FakeZones()
        val zones = StickZones(context, core)
        zones.places(listOf(pad(0, "a")))
        core.kept["a"] = 19
        core.next = 0
        zones.tick(PadAxes.REST)
        assertEquals("rien de changé : rien d'écrit", null, context.getSharedPreferences(StickZones.PREFS, Context.MODE_PRIVATE).getString("zones", null))
        core.next = 0x80 or (2 shl 2)
        zones.tick(PadAxes.REST)
        assertEquals("a=19", context.getSharedPreferences(StickZones.PREFS, Context.MODE_PRIVATE).getString("zones", null))
        assertEquals(StickZones.LEFT, zones.own(0))
    }

    /** La manette en souris : une zone, pas deux. */
    @Test fun lePointeurNAjoutePasSaZone() {
        assertEquals(0.0, PadMouse.curve(3_900, zoned = false), 0.0)
        assertTrue(PadMouse.curve(3_900, zoned = true) > 0)
        assertEquals("au centre, il ne bouge pas", 0.0, PadMouse.curve(0, zoned = true), 0.0)
        assertEquals(1.0, PadMouse.curve(32_767, zoned = true), 1e-9)
        assertEquals(1.0, PadMouse.curve(32_767, zoned = false), 1e-9)
    }

    private fun key(code: Int, down: Boolean = true, flags: Int = 0, device: Int = Gamepads.ON_SCREEN_ID) = KeyEvent(0, 0, if (down) KeyEvent.ACTION_DOWN else KeyEvent.ACTION_UP, code, 0, 0, device, 0, flags)

    /** Ce que le jeu voit d'une manette : les touches tenues, comme les tient le cœur. */
    private class Game : fr.leslignesclaires.kybernow.session.GameOut {
        val held = mutableSetOf<Int>()
        val all = mutableListOf<String>()
        override fun button(h: Long, pad: Int, button: Int, pressed: Boolean) { all += "$button ${if (pressed) "appuyée" else "relâchée"}"; if (pressed) held += button else held -= button }
        override fun axis(h: Long, pad: Int, axis: Int, value: Int) {}
        override fun rest(h: Long, pad: Int) { all += "repos"; held.clear() }
        override fun releaseAll(h: Long) {}
    }

    /** Le menu se ferme pendant qu'un stick est tenu : la flèche qu'Android en tire arrive encore. Jamais au jeu ; une vraie croix, si. */
    @Test fun uneFlecheFabriqueeNePartPasAuJeu() {
        val game = Game()
        val router = PadRouter({ 0L }, Gamepads(context).apply { setOnScreen(true) }, game)
        for (code in listOf(KeyEvent.KEYCODE_DPAD_UP, KeyEvent.KEYCODE_DPAD_LEFT, KeyEvent.KEYCODE_BACK)) for (down in listOf(true, false))
            assertTrue("avalée", router.key(key(code, down, KeyEvent.FLAG_FALLBACK)))
        assertEquals(emptyList<String>(), game.all)
        router.key(key(KeyEvent.KEYCODE_DPAD_UP))
        assertEquals("une vraie croix", setOf(Pad.UP), game.held)
        router.captured = true
        assertFalse("menu ouvert : elle navigue", router.key(key(KeyEvent.KEYCODE_DPAD_UP, flags = KeyEvent.FLAG_FALLBACK)))
    }

    /** Une touche dont l'appui est parti au jeu y est toujours relâchée, même si le menu s'ouvre entre les deux. */
    @Test fun uneTouchePartieAuJeuYEstRelachee() {
        val game = Game()
        val router = PadRouter({ 0L }, Gamepads(context).apply { setOnScreen(true) }, game)
        router.key(key(KeyEvent.KEYCODE_BUTTON_A)); router.key(key(KeyEvent.KEYCODE_BUTTON_R1))
        assertEquals(setOf(Pad.A, Pad.R1), game.held)
        router.capture()
        assertEquals("le menu s'ouvre : plus rien n'est tenu", emptySet<Int>(), game.held)
        val before = game.all.size
        assertFalse("le relâchement va au menu", router.key(key(KeyEvent.KEYCODE_BUTTON_A, down = false)))
        assertEquals(before, game.all.size)
        router.release()
        router.key(key(KeyEvent.KEYCODE_BUTTON_R1, down = false))
        assertEquals("relâchée après la fermeture", emptySet<Int>(), game.held)
        router.key(key(KeyEvent.KEYCODE_BUTTON_A))
        assertEquals(setOf(Pad.A), game.held)
    }

    /** « Guide : appui long » : Start tenu, le menu s'ouvre avant les 600 ms ; Guide ne part pas au jeu. */
    @Test fun leGuideNePartPasAuJeuMenuOuvert() {
        val game = Game()
        val router = PadRouter({ 0L }, Gamepads(context).apply { setOnScreen(true) }, game).apply { guide = "long" }
        val main = org.robolectric.Shadows.shadowOf(android.os.Looper.getMainLooper())
        router.key(key(KeyEvent.KEYCODE_BUTTON_START))
        router.capture()
        main.idleFor(java.time.Duration.ofSeconds(1))
        assertEquals(emptySet<Int>(), game.held)
        router.release()
        router.key(key(KeyEvent.KEYCODE_BUTTON_START, down = false))
        main.idleFor(java.time.Duration.ofSeconds(1))
        router.key(key(KeyEvent.KEYCODE_BUTTON_START))
        main.idleFor(java.time.Duration.ofSeconds(1))
        assertEquals("sans menu, Start tenu vaut Guide", setOf(Pad.GUIDE), game.held)
    }

    @Test fun laPageNeMontreQueLesVraiesTouches() {
        assertTrue(Gamepads.madeUp(key(KeyEvent.KEYCODE_DPAD_UP, flags = KeyEvent.FLAG_FALLBACK)))
        assertFalse(Gamepads.madeUp(key(KeyEvent.KEYCODE_DPAD_UP, flags = KeyEvent.FLAG_FROM_SYSTEM)))
        PadMonitor.press(4, KeyEvent.KEYCODE_DPAD_UP, true)
        assertEquals(setOf(Pad.UP), PadMonitor.live.value!!.buttons)
        PadMonitor.press(4, KeyEvent.KEYCODE_DPAD_UP, false)
        assertEquals(emptySet<Int>(), PadMonitor.live.value!!.buttons)
    }

    /** Deux manettes : celle qui bouge n'efface pas la position de l'autre, et une touche ne vaut pas une position. */
    @Test fun chaqueManetteGardeSaPosition() {
        PadMonitor.press(4, KeyEvent.KEYCODE_BUTTON_A, true)
        assertFalse("aucune position reçue", PadMonitor.all.value.getValue(4).heard)
        val drift = PadAxes(4_587, 0, 0, 0, 0, 0, 0, 0)
        PadMonitor.moved(4, drift)
        PadMonitor.moved(5, PadAxes(-20_000, 0, 0, 0, 0, 0, 0, 0))
        PadMonitor.press(5, KeyEvent.KEYCODE_BUTTON_B, true)
        assertEquals(drift to true, PadMonitor.all.value.getValue(4).let { it.axes to it.heard })
        assertEquals("sa touche aussi", setOf(Pad.A), PadMonitor.all.value.getValue(4).buttons)
        assertEquals(5, PadMonitor.live.value!!.deviceId)
        PadMonitor.start()
        assertTrue("une autre visite repart de rien", PadMonitor.all.value.isEmpty())
    }

    /** Pendant la mesure et le réglage, pousser le stick ne fait plus passer d'un bouton à l'autre ; la croix et la télécommande, si. */
    @Test fun leStickQuOnRegleNeNaviguePas() {
        val made = key(KeyEvent.KEYCODE_DPAD_RIGHT, flags = KeyEvent.FLAG_FALLBACK, device = 4)
        assertFalse(PadMonitor.swallows(made))
        PadMonitor.sticks = true
        assertTrue(PadMonitor.swallows(made))
        assertFalse("la télécommande", PadMonitor.swallows(key(KeyEvent.KEYCODE_DPAD_RIGHT, device = 4)))
        assertFalse("le relâché passe toujours", PadMonitor.swallows(key(KeyEvent.KEYCODE_DPAD_RIGHT, down = false, flags = KeyEvent.FLAG_FALLBACK, device = 4)))
    }
}
