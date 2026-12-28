package fr.leslignesclaires.kybernow.block

import android.graphics.BlurMaskFilter
import android.graphics.Paint
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.ui.KnTokens
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.withTimeoutOrNull
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.ceil

/** Le pont JNI des étapes (`apps/block/src/android.rs`), sur le fil de l'interface. */
internal object NativeSteps {
    external fun create(route: Int, reduced: Boolean): Long
    external fun destroy(h: Long)
    external fun reduced(h: Long, on: Boolean)
    external fun at(h: Long, stage: Int)
    external fun picture(h: Long)
    external fun tick(h: Long, now: Double, out: ByteBuffer): Boolean
    external fun key(what: Int, label: Int): String
}

/**
 * Les étapes d'une connexion (docs/plongee.md, « Les étapes ») : ce que montre l'écran, calculé par
 * kybernow_rules::steps. L'app dit ce que le cœur annonce ; le trait et la lueur du grand bloc suivent tout seuls.
 *
 *     val steps = CrystalSteps(CrystalSteps.Route.Computer, block)
 *     steps.at(CrystalSteps.Stage.Connecting)      // Status du cœur
 *     val moment by steps.watch()                  // dans l'écran Compose ; StepMark pour la marque
 *     steps.picture(); block.open()                // l'image est là : elle n'attend pas
 *     steps.stop(); block.close()                  // annulée, ou en échec ; une nouvelle connexion : un nouvel objet
 *     steps.release()                              // l'écran est parti
 *
 * Tout sur le fil de l'interface.
 */
class CrystalSteps(route: Route, private var block: CrystalBlockView? = null, reduced: Boolean = false) {
    enum class Route { Computer, Console, ConsoleAsleep }
    enum class Stage { Preparing, Connecting, FirstImages, Restarting }
    enum class RowState { Todo, Now, Done }

    /**
     * Une ligne, tout de 0 à 1. [now] et [done] : la couleur du texte, de « à venir » à « en cours », puis « faite ».
     * [labelKey], [noteKey] : ses textes, « domaine:chemin » dans apps/core/src/i18n/ecrans ; la place de la phrase reste
     * réservée quand [noteAlpha] est à 0.
     */
    data class Row(
        val now: Float, val done: Float, val plasterAccent: Float, val plasterFill: Float, val crystalAccent: Float, val crystalFill: Float,
        val line: Float, val light: Float, val from: Float, val to: Float, val noteAlpha: Float,
        val state: RowState, val labelKey: String, val noteKey: String,
    )

    /** [current] part de 0. */
    data class Moment(val rows: List<Row>, val current: Int, val restarting: Boolean, val next: Double)

    /** L'étape affichée change, ou la Station redémarre : l'annonce du lecteur d'écran ([spokenKey] : {i}, {n}, {t}). */
    var onStep: ((Moment) -> Unit)? = null

    private var h = NativeSteps.create(route.ordinal, reduced)
    private val out = ByteBuffer.allocateDirect(160).order(ByteOrder.nativeOrder())
    private var told: Pair<Int, Boolean>? = null
    private val calls = Channel<Unit>(Channel.CONFLATED)

    private fun change(body: () -> Unit) {
        if (h == 0L) return
        body()
        calls.trySend(Unit)
    }

    /** Le cœur annonce une étape ; dans n'importe quel ordre. */
    fun at(stage: Stage) = change { NativeSteps.at(h, stage.ordinal) }
    /** L'image est là. À appeler avec [CrystalBlockView.open]. */
    fun picture() = stop()

    /**
     * La connexion est annulée ou a échoué. À appeler avec [CrystalBlockView.close], avant ou après : l'écran peut encore se
     * dessiner en partant, il ne rallume plus le bloc. Une nouvelle connexion demande un nouvel objet.
     */
    fun stop() {
        block = null
        onStep = null
        change { NativeSteps.picture(h) }
    }

    fun setReduced(on: Boolean) = change { NativeSteps.reduced(h, on) }

    fun release() {
        if (h != 0L) NativeSteps.destroy(h)
        h = 0L
    }

    /** Ce qu'il faut montrer à l'heure [nanos] (celle de Choreographer). */
    fun moment(nanos: Long = System.nanoTime()): Moment? {
        if (h == 0L || !NativeSteps.tick(h, nanos / 1e6, out)) return null
        val rows = List(out.get(152).toInt()) { i ->
            val at = 8 + 48 * i
            fun f(k: Int) = out.getFloat(at + 4 * k)
            Row(f(0), f(1), f(2), f(3), f(4), f(5), f(6), f(7), f(8), f(9), f(10), RowState.entries[out.get(at + 44).toInt()], label(out.get(at + 45).toInt()), note(out.get(at + 46).toInt()))
        }
        val m = Moment(rows, out.get(153).toInt(), out.get(154).toInt() != 0, out.getDouble(0))
        val now = m.current to m.restarting
        if (told != now) {
            told = now
            block?.step(m.current + 1, rows.size)
            onStep?.invoke(m)
        }
        return m
    }

    /** Suit les étapes : une image quand quelque chose bouge, rien le reste du temps ni quand l'app est cachée. */
    @Composable
    fun watch(): State<Moment?> {
        val shown = remember(this) { mutableStateOf<Moment?>(null) }
        LaunchedEffect(this) {
            while (true) {
                val m = withFrameNanos { moment(it) } ?: break
                shown.value = m
                when {
                    m.next <= 0 -> calls.tryReceive()
                    m.next.isInfinite() -> calls.receive()
                    else -> withTimeoutOrNull(ceil(m.next).toLong()) { calls.receive() }
                }
            }
        }
        return shown
    }

    companion object {
        private val labels = Array(7) { NativeSteps.key(0, it) }
        private val notes = Array(7) { NativeSteps.key(1, it) }
        private fun label(i: Int) = labels[i]
        private fun note(i: Int) = notes[i]
        val spokenKey: String = NativeSteps.key(2, 0)

        /** La couleur du texte d'une ligne. [text] : celle d'un texte ordinaire. */
        fun ink(row: Row, dark: Boolean, text: Color): Color {
            val todo = if (dark) KnTokens.StepMark.todoDark else KnTokens.StepMark.todoLight
            val done = if (dark) KnTokens.StepMark.doneDark else KnTokens.StepMark.doneLight
            val a = (1 - row.now - row.done).coerceAtLeast(0f)
            fun c(get: (Color) -> Float) = (get(todo) * a + get(text) * row.now + get(done) * row.done).coerceIn(0f, 1f)
            return Color(c { it.red }, c { it.green }, c { it.blue })
        }
    }
}

private val plaster: Path by lazy { PathParser().parsePathString(KnTokens.StepMark.plaster).toPath() }
private val crystal: Path by lazy { PathParser().parsePathString(KnTokens.StepMark.crystal).toPath() }

/** La marque d'une étape. [side] : `KnTokens.StepMark.size` fois la taille du texte. [palette] : le thème et la teinte de l'ordinateur. Décorative. */
@Composable
fun StepMark(row: CrystalSteps.Row, side: Dp, palette: KnTokens.Palette, dark: Boolean, modifier: Modifier = Modifier) {
    val blur = remember { Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeCap = Paint.Cap.ROUND } }
    Canvas(modifier.size(side)) {
        val ink = CrystalSteps.ink(row, dark, palette.text)
        val mark = KnTokens.StepMark
        val k = size.width / (48 + 2 * mark.margin)
        val c = mark.cut
        fun cut(p: Float) = Offset(c[0] + (c[2] - c[0]) * p, c[1] + (c[3] - c[1]) * p)
        scale(k, k, Offset.Zero) {
            translate(mark.margin, mark.margin) {
                for ((path, accent, fill) in listOf(Triple(plaster, row.plasterAccent, row.plasterFill), Triple(crystal, row.crystalAccent, row.crystalFill))) {
                    val color = lerp(ink, palette.accent, accent)
                    drawPath(path, color, alpha = fill)
                    drawPath(path, color, style = Stroke(mark.outline))
                }
                if (row.line > 0) drawLine(palette.accent, cut(0f), cut(1f), mark.line, StrokeCap.Round, alpha = row.line)
                if (row.light > 0 && row.to > row.from) {
                    val (a, b) = cut(row.from) to cut(row.to)
                    drawIntoCanvas { canvas ->
                        for (r in mark.glow) {
                            blur.color = palette.sheath.copy(alpha = row.light).toArgb()
                            blur.strokeWidth = mark.light
                            // Le flou compte en dp : ramené à la grille ; Android le veut en rayon, la maquette en écart type.
                            blur.maskFilter = BlurMaskFilter(((r.dp.toPx() / k - 0.5f) / 0.57735f).coerceAtLeast(0.1f), BlurMaskFilter.Blur.NORMAL)
                            canvas.nativeCanvas.drawLine(a.x, a.y, b.x, b.y, blur)
                        }
                    }
                    drawLine(palette.beam, a, b, mark.light, StrokeCap.Round, alpha = row.light)
                }
            }
        }
    }
}
