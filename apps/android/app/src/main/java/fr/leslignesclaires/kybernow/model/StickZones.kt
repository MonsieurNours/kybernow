package fr.leslignesclaires.kybernow.model

import android.content.Context
import fr.leslignesclaires.kybernow.core.Native

/**
 * Un stick qui bouge tout seul (docs/manettes.md) : la zone qui ne compte plus, gardée pour chaque manette sur cet appareil.
 * Le calcul est au cœur ; ici, ce qui se garde ([PREFS], jamais envoyé au compte ni à un autre appareil), et ce que le chemin
 * des commandes lit à chaque mouvement : un tableau, jamais un réglage ni du JSON.
 */
class StickZones(context: Context, private val core: Source = NativeSource) {
    /** Les fonctions du cœur ; les essais JVM, qui n'ont pas la bibliothèque, mettent la leur. */
    interface Source {
        fun load(json: String)
        fun json(): String?
        fun plug(pad: Int, vendor: Int, product: Int, descriptor: String)
        fun unplug(pad: Int)
        fun of(pad: Int): Int
        fun correct(pad: Int, a: PadAxes): Long
        fun set(pad: Int, right: Boolean, zone: Int)
        fun open(pad: Int)
        fun close()
        fun measure(right: Boolean)
        fun cancel()
        fun tick(a: PadAxes): Int
    }

    object NativeSource : Source {
        override fun load(json: String) = Native.zonesLoad(json)
        override fun json() = Native.zonesJson()
        override fun plug(pad: Int, vendor: Int, product: Int, descriptor: String) = Native.zonesPlug(pad, vendor, product, descriptor)
        override fun unplug(pad: Int) = Native.zonesUnplug(pad)
        override fun of(pad: Int) = Native.zonesOf(pad)
        override fun correct(pad: Int, a: PadAxes) = Native.zonesCorrect(pad, a.lx, a.ly, a.rx, a.ry)
        override fun set(pad: Int, right: Boolean, zone: Int) = Native.zonesSet(pad, right, zone)
        override fun open(pad: Int) = Native.stickPageOpen(pad)
        override fun close() = Native.stickPageClose()
        override fun measure(right: Boolean) = Native.stickPageMeasure(right)
        override fun cancel() = Native.stickPageCancel()
        override fun tick(a: PadAxes) = Native.stickPageTick(a.lx, a.ly, a.rx, a.ry)
    }

    private val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
    private var loaded = false
    private val here = HashMap<Int, String>()

    /** Par place : [LEFT], [RIGHT]. Lu par le fil des commandes. */
    @Volatile private var own = IntArray(PLACES)

    /** Les manettes à leur place, dites au cœur avant leur premier mouvement. La manette à l'écran a déjà la sienne. */
    fun places(pads: List<Gamepad>) {
        val now = pads.filter { it.slot in 0 until PLACES && !it.onScreen }.associateBy { it.slot }
        val gone = here.filter { (slot, d) -> now[slot]?.descriptor != d }.keys.toList()
        val new = now.values.filter { here[it.slot] != it.descriptor }
        if (gone.isEmpty() && new.isEmpty()) return
        if (!loaded) { loaded = true; prefs.getString(KEY, null)?.let(core::load) }
        for (slot in gone) { here.remove(slot); core.unplug(slot) }
        for (p in new) { here[p.slot] = p.descriptor; core.plug(p.slot, p.vendorId, p.productId, p.descriptor) }
        refresh()
    }

    private fun refresh() {
        own = IntArray(PLACES) { slot -> if (slot !in here) 0 else core.of(slot).let { (if (it and 0xFF > 0) LEFT else 0) or (if (it shr 8 > 0) RIGHT else 0) } }
    }

    /** Les sticks de cette manette qui ont une zone à nous : celle que la manette déclare (`flat`) n'y compte plus. */
    fun own(slot: Int): Int = own.let { if (slot in it.indices) it[slot] else 0 }

    /** Ce que reçoivent les jeux ; pour ce que l'app calcule elle-même (manette en souris, cadran). */
    fun corrected(slot: Int, a: PadAxes): PadAxes {
        if (own(slot) == 0) return a
        val v = core.correct(slot, a)
        fun at(i: Int) = (v shr (16 * i)).toShort().toInt()
        return a.copy(lx = at(0), ly = at(1), rx = at(2), ry = at(3))
    }

    /** Une zone vient de changer : elle vaut tout de suite, et se garde. */
    private fun keep() {
        refresh()
        core.json()?.let { prefs.edit().putString(KEY, it).apply() }
    }

    // La page « Manettes ».

    fun open(slot: Int) = core.open(slot)
    fun close() = core.close()
    fun measure(right: Boolean) = core.measure(right)
    fun cancel() = core.cancel()

    fun tick(a: PadAxes): StickShown = StickShown(core.tick(a)).also { if (it.changed) keep() }

    fun set(slot: Int, right: Boolean, zone: Int) {
        core.set(slot, right, zone)
        keep()
    }

    companion object {
        /** Exclu du transfert vers un autre appareil (`res/xml/data_extraction_rules.xml`). */
        const val PREFS = "manettes"
        private const val KEY = "zones"
        private const val PLACES = 4
        const val LEFT = 1
        const val RIGHT = 2
        /** Au-delà, le stick est usé (`pad_zone::MOST`). */
        const val MOST = 40
    }
}

/** Ce que montre la page à cet instant (`pad_zone::Shown::packed`). */
@JvmInline
value class StickShown(val bits: Int) {
    /** Le stick qui bouge tout seul : vrai à droite ; nul, aucun. */
    val drifts: Boolean? get() = side(bits and 3)
    val measuring get() = bits shr 2 and 3 == 1
    val measured get() = bits shr 2 and 3 == 2
    val worn get() = bits shr 2 and 3 == 3
    val held get() = bits and 0x10 != 0
    val grew: Boolean? get() = side(bits shr 5 and 3)
    val changed get() = bits and 0x80 != 0
    val done get() = (bits shr 8 and 0xFF) / 200f
    fun zone(right: Boolean) = if (right) bits ushr 24 else bits shr 16 and 0xFF

    private fun side(v: Int) = when (v) { 1 -> false; 2 -> true; else -> null }
}
