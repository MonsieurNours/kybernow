package fr.leslignesclaires.kybernow.session.bar

import android.content.Context
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import android.widget.FrameLayout
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.asAndroidPath
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import fr.leslignesclaires.kybernow.session.SessionUi
import kotlinx.coroutines.flow.combine
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import androidx.customview.widget.ExploreByTouchHelper
import android.os.Bundle
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.knPath

/**
 * La poignée, au bord droit de l'image : le menu en haut, le clavier (ou la manette) en bas, séparés par la coupe. Une
 * petite vue à elle, dessinée une fois : l'interface de Compose reste retirée tant que rien n'est ouvert, et l'image n'a
 * au-dessus d'elle que ces 44 × 100 points.
 */
class HandleView(context: Context, private val menuLabel: String, private val keyboardLabel: String, private val padLabel: String) : View(context) {
    enum class Lower { NONE, KEYBOARD, PAD }
    var onMenu: () -> Unit = {}
    var onLower: () -> Unit = {}
    var lower = Lower.KEYBOARD
        set(v) { if (field != v) { field = v; invalidate(); helper.invalidateRoot() } }
    /** Le clavier ou la manette est à l'écran : la moitié du bas est claire. */
    var lit = false
        set(v) { if (field != v) { field = v; invalidate() } }

    private val u = resources.displayMetrics.density
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeWidth = 1.6f; strokeCap = Paint.Cap.BUTT }
    private fun poly(vararg p: Float) = Path().apply { moveTo(p[0] * u, p[1] * u); for (i in 2 until p.size step 2) lineTo(p[i] * u, p[i + 1] * u); close() }
    private val whole = poly(8f, 0f, 44f, 0f, 44f, 56f, 0f, 100f, 0f, 8f)
    private val upper = poly(8f, 0f, 44f, 0f, 44f, 27f, 0f, 71f, 0f, 8f)
    private val under = poly(44f, 31f, 44f, 100f, 8f, 100f, 0f, 92f, 0f, 75f)
    private val matrix = Matrix()

    override fun onMeasure(w: Int, h: Int) = setMeasuredDimension((44 * u).toInt(), (100 * u).toInt())

    private fun icon(c: Canvas, d: String, y: Float, color: Int) {
        val side = 21.44f * u
        c.save()
        c.translate((44 * u - side) / 2, y * u)
        c.scale(side / 24, side / 24)
        line.color = color
        c.drawPath(knPath(d).asAndroidPath(), line)
        c.restore()
    }

    override fun onDraw(c: Canvas) {
        fill.color = 0x9E090D12.toInt()
        c.drawPath(if (lower == Lower.NONE) whole else upper, fill)
        icon(c, Icons.retour, if (lower == Lower.NONE) 28f else 14f, TEXT)
        if (lower == Lower.NONE) return
        fill.color = if (lit) TEXT else 0x80090D12.toInt()
        c.drawPath(under, fill)
        icon(c, if (lower == Lower.PAD) Icons.pad else Signs.keyboard, 64.6f, if (lit) 0xFF05070A.toInt() else TEXT)
    }

    /** La coupe à 45° sépare les deux moitiés, sous le doigt aussi. */
    private fun isLower(x: Float, y: Float) = lower != Lower.NONE && x / u + y / u > 73f
    private var downLower = false
    private var x0 = 0f
    private var done = false

    override fun onTouchEvent(e: MotionEvent): Boolean {
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> { downLower = isLower(e.x, e.y); x0 = e.x; done = false }
            // Tirée vers l'image, elle ouvre le menu sans attendre que le doigt se lève.
            MotionEvent.ACTION_MOVE -> if (!done && x0 - e.x > 18 * u) { done = true; performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK); onMenu() }
            MotionEvent.ACTION_UP -> if (!done) { done = true; performClick() }
        }
        return true
    }
    override fun performClick(): Boolean { super.performClick(); if (downLower) onLower() else onMenu(); downLower = false; return true }

    /** Deux commandes pour le lecteur d'écran. */
    private val helper = object : ExploreByTouchHelper(this) {
        override fun getVirtualViewAt(x: Float, y: Float) = if (isLower(x, y)) 1 else 0
        override fun getVisibleVirtualViews(ids: MutableList<Int>) { ids += 0; if (lower != Lower.NONE) ids += 1 }
        @Suppress("DEPRECATION")
        override fun onPopulateNodeForVirtualView(id: Int, node: AccessibilityNodeInfoCompat) {
            node.contentDescription = if (id == 0) menuLabel else if (lower == Lower.PAD) padLabel else keyboardLabel
            node.className = "android.widget.Button"
            node.addAction(AccessibilityNodeInfoCompat.ACTION_CLICK)
            val split = if (lower == Lower.NONE) height else height / 2
            node.setBoundsInParent(android.graphics.Rect(0, if (id == 0) 0 else split, width, if (id == 0) split else height))
        }
        override fun onPerformActionForVirtualView(id: Int, action: Int, args: Bundle?): Boolean {
            if (action != AccessibilityNodeInfoCompat.ACTION_CLICK) return false
            if (id == 0) onMenu() else onLower()
            return true
        }
    }
    init { ViewCompat.setAccessibilityDelegate(this, helper) }
    override fun dispatchHoverEvent(e: MotionEvent) = helper.dispatchHoverEvent(e) || super.dispatchHoverEvent(e)

    /** Au milieu du bord droit ; tout en haut quand la manette ou le clavier prend le bas ; hors de l'encoche. */
    fun place(high: Boolean) {
        val root = parent as? View ?: return
        val cut = ViewCompat.getRootWindowInsets(root)?.getInsets(WindowInsetsCompat.Type.displayCutout())
        val lp = layoutParams as FrameLayout.LayoutParams
        lp.gravity = Gravity.END or if (high) Gravity.TOP else Gravity.CENTER_VERTICAL
        lp.rightMargin = cut?.right ?: 0
        lp.topMargin = if (high) (12 * u).toInt() + (cut?.top ?: 0) else if (root.width / u <= 600) (root.height * 0.16f).toInt() else 0
        layoutParams = lp
    }

    /** Suit la session : là quand rien n'est ouvert, avec ce que le bas montre. [seen] : ce qui compte dans l'état. */
    suspend fun follow(ui: SessionUi) = snapshotFlow {
        val keys = ui.console == null && ui.keyboardMouseAllowed()
        listOf(ui.passageDone && !ui.leaving && !ui.barOpen && !ui.shortcutsOpen && !ui.settingsOpen, ui.padShown, ui.keyboardOpen, keys)
    }.combine(ui.state.ended) { f, e -> f to e }.combine(ui.state.shareRole) { x, _ -> x }.collect { (f, e) ->
        val (free, pad, open, keys) = f
        visibility = if (free && e == null) VISIBLE else GONE
        lower = if (pad || ui.console != null) Lower.PAD else if (keys) Lower.KEYBOARD else Lower.NONE
        lit = pad || open
        place(pad || open)
    }

    /** Son cadre dans la fenêtre : le tiroir naît d'elle. */
    fun frame() = Rect(left.toFloat(), top.toFloat(), right.toFloat(), bottom.toFloat())

    private companion object { const val TEXT = 0xFFE3EDF0.toInt() }
}
