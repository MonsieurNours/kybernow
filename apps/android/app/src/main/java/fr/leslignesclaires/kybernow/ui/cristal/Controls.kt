package fr.leslignesclaires.kybernow.ui.cristal

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.VectorConverter
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.error
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.ui.KnTokens
import fr.leslignesclaires.kybernow.ui.KnTokens.Motion
import fr.leslignesclaires.kybernow.ui.KnTokens.Radius
import fr.leslignesclaires.kybernow.ui.KnTokens.Size
import kotlin.math.roundToInt

/** Où en est une commande : survolée, enfoncée, utilisable, tenue par la télécommande ou le clavier. */
data class Press(val hover: Boolean, val pressed: Boolean, val focused: Boolean, val enabled: Boolean) {
    /** Le voile du survol ou de l'appui. */
    fun wash(p: Cristal): Color = if (pressed) p.wash(Cristal.PRESS) else if (hover) p.wash(Cristal.HOVER) else Color.Transparent
}

/**
 * Le focus se montre au clavier et à la télécommande, jamais après un toucher (`:focus-visible`). Les cotes sont celles
 * de l'écran : trois points et demi autour d'une commande à la télé.
 */
data class FocusLook(val radius: Dp = Radius.control, val gap: Dp = Size.focusGap, val width: Dp = Size.focusWidth)

/** Une commande quelconque, sans dessin à elle : survol, appui et focus sont dits à son contenu. [label] : ce que dit le lecteur d'écran, si ce n'est pas le contenu. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun Pressable(
    onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true, role: Role = Role.Button, label: String? = null, focus: FocusLook = FocusLook(),
    align: Alignment = Alignment.Center, onLongClick: (() -> Unit)? = null, selected: Boolean? = null, content: @Composable (Press) -> Unit,
) {
    val i = remember { MutableInteractionSource() }
    val focused by i.collectIsFocusedAsState()
    val hover by i.collectIsHoveredAsState()
    val pressed by i.collectIsPressedAsState()
    val keys = LocalInputModeManager.current.inputMode == InputMode.Keyboard
    val press = Press(hover && enabled, pressed && enabled, focused && keys, enabled)
    val under = covered()
    val onClick = { if (!under()) onClick() }
    Box(
        modifier.remembered()
            .focusRing(press.focused, LocalCristal.current.accent, focus.radius, focus.gap, focus.width)
            .then(when {
                selected != null -> Modifier.selectable(selected, i, null, enabled, role, onClick)
                onLongClick != null -> Modifier.combinedClickable(i, null, enabled, role = role, onLongClick = onLongClick, onClick = onClick)
                else -> Modifier.clickable(i, null, enabled, role = role, onClick = onClick)
            })
            .then(if (label != null) Modifier.semantics { contentDescription = label } else Modifier),
        contentAlignment = align, propagateMinConstraints = true,
    ) { content(press) }
}

// Boutons

enum class Kind { Primary, Outline, Bare }
enum class Scale(val text: Float, val height: Dp, val padding: Dp) {
    Regular(15f, Size.buttonHeight, Size.buttonPadding),
    Small(14.5f, Size.buttonHeight, Size.buttonSmallPadding),
    Large(17f, Size.buttonLargeHeight, Size.buttonLargePadding),
}

/**
 * Un bouton. [text] et [padding] : ceux d'un écran qui ne suit pas la taille d'office. Le nom tient sur une ligne, et se
 * coupe en dernier recours ; [wide] : le bouton prend la largeur donnée.
 */
@Composable
fun KButton(
    title: String, onClick: () -> Unit, modifier: Modifier = Modifier, kind: Kind = Kind.Outline, scale: Scale = Scale.Regular, icon: String? = null, trailing: String? = null,
    enabled: Boolean = true, text: Float = scale.text, padding: Dp = if (kind == Kind.Bare && scale == Scale.Regular) Size.buttonBarePadding else scale.padding,
    height: Dp = scale.height, ink: Color = Color.Unspecified, fill: Color = Color.Unspecified, label: String? = null, focus: FocusLook = FocusLook(), chamfer: Dp = if (kind == Kind.Primary) KnTokens.Chamfer.primaryButton else 0.dp,
    weight: Int = if (kind == Kind.Bare) 550 else 600, iconText: Float = text, onLong: (() -> Unit)? = null,
) {
    val p = LocalCristal.current
    Pressable(onClick, modifier, enabled, label = label, focus = focus, onLongClick = onLong) { s ->
        val color = when {
            !enabled -> p.faint
            ink != Color.Unspecified -> ink
            kind == Kind.Primary -> p.onFill
            kind == Kind.Outline || s.hover -> p.text
            else -> p.textSecond
        }
        Row(
            Modifier.buttonGround(p, kind, s, fill, chamfer).heightIn(min = height).padding(horizontal = padding),
            horizontalArrangement = Arrangement.spacedBy((text * 0.55f).dp, Alignment.CenterHorizontally), verticalAlignment = Alignment.CenterVertically,
        ) {
            if (icon != null) Picto(icon, sideFor(iconText), color = color)
            KText(title, KnStyle.body(text, weight), color = color, maxLines = 1, modifier = Modifier.weight(1f, fill = false), shaded = kind != Kind.Primary)
            if (trailing != null) Picto(trailing, sideFor(text), color = color)
        }
    }
}


private fun Modifier.buttonGround(p: Cristal, kind: Kind, s: Press, fill: Color, chamfer: Dp): Modifier {
    val shape = CutShape(Radius.control, chamfer)
    if (!s.enabled) return ground(Color.Transparent, CutShape(Radius.control), p.line)
    return when (kind) {
        Kind.Primary -> ground(if (fill != Color.Unspecified) fill else if (s.pressed) p.fillPress else if (s.hover) p.fillHover else p.fill, shape)
        Kind.Outline -> ground(if (fill != Color.Unspecified) (if (s.hover || s.pressed) s.wash(p) else fill) else if (p.overPicture) s.wash(p).over(p.background).let { if (s.hover || s.pressed) it.copy(alpha = 0.6f) else p.background.copy(alpha = 0.42f) } else s.wash(p), CutShape(Radius.control), p.lineStrong)
        Kind.Bare -> ground(s.wash(p), CutShape(Radius.control))
    }
}

/** Un bouton rond ou carré, un picto seul. */
@Composable
fun IconButton(icon: String, label: String, onClick: () -> Unit, modifier: Modifier = Modifier, side: Dp = 44.dp, text: Float = 16f, radius: Dp = Radius.group, color: Color = Color.Unspecified, enabled: Boolean = true) {
    val p = LocalCristal.current
    Pressable(onClick, modifier, enabled, label = label, focus = FocusLook(radius)) { s ->
        Box(Modifier.size(side).ground(s.wash(p), CutShape(radius)), Alignment.Center) {
            Picto(icon, sideFor(text), color = if (color != Color.Unspecified) color else if (s.hover) p.text else p.textSecond)
        }
    }
}

// Choix

/**
 * Un choix parmi quelques-uns ; le repère glisse sous celui qui est pris. Les choix se partagent la place libre à parts
 * égales (`flex: 1 1 auto`), et se serrent quand elle manque. [label] : ce que l'on choisit, dit au lecteur d'écran.
 */
@Composable
fun <T> ChoiceRow(
    label: String, options: List<Pair<T, String>>, selected: T?, onChoose: (T) -> Unit, modifier: Modifier = Modifier, text: Float = 14.5f, height: Dp = Size.buttonHeight,
    padding: Dp = 14.dp, enabled: (T) -> Boolean = { true }, stretch: Boolean = true, focus: FocusLook = FocusLook(),
) {
    val p = LocalCristal.current
    val still = LocalReduced.current || LocalFrozen.current != null
    val at = options.indexOfFirst { it.first == selected }
    // Où est chaque choix, en pixels : le repère le lit au moment de se dessiner, sans recomposer ni remesurer la rangée.
    val frames = remember(options.size) { mutableStateOf<List<IntArray>>(emptyList()) }
    val marker = remember(options.size) { Animatable(Offset.Zero, Offset.VectorConverter) }
    LaunchedEffect(at, frames.value) {
        val to = frames.value.getOrNull(at)?.let { Offset(it[0].toFloat(), it[1].toFloat()) } ?: return@LaunchedEffect
        // Première pose, ou la rangée a changé de taille : sans animation.
        if (still || marker.value.y == 0f || frames.value.none { it[0].toFloat() == marker.targetValue.x }) marker.snapTo(to)
        else marker.animateTo(to, tween(Motion.markerDuration.toInt(), easing = Motion.markerCurve))
    }
    Layout(
        content = {
            for ((value, name) in options) {
                val on = value == selected
                val able = enabled(value)
                Pressable({ onChoose(value) }, enabled = able, role = Role.RadioButton, selected = on, focus = focus) { s ->
                    Box(Modifier.padding(horizontal = if (options.size > 4 && stretch) 5.dp else padding), Alignment.Center) {
                        KText(name, KnStyle(false, 550, if (options.size > 4 && stretch) 86f else 100f, text, KnStyle.body(text).leading), color = if (!able) p.faint else if (on || s.hover) p.text else p.muted, maxLines = 1)
                    }
                }
            }
        },
        modifier = modifier.ground(p.band, CutShape(Radius.group), p.line).drawBehind {
            // Avant la première pose, la place du choix pris, lue dans la mesure de cette même image.
            val m = if (still || marker.value.y == 0f) frames.value.getOrNull(at)?.let { Offset(it[0].toFloat(), it[1].toFloat()) } ?: return@drawBehind else marker.value
            if (at < 0) return@drawBehind
            val e = Size.choicePadding.toPx()
            val s = androidx.compose.ui.geometry.Size(m.y, size.height - 2 * e)
            val r = CornerRadius(Radius.control.toPx())
            val w = 1.dp.toPx()
            drawRoundRect(p.choiceActive, Offset(m.x, e), s, r)
            drawRoundRect(p.lineStrong, Offset(m.x + w / 2, e + w / 2), androidx.compose.ui.geometry.Size(s.width - w, s.height - w), CornerRadius(r.x - w / 2), Stroke(w))
        }.selectableGroup().semantics { contentDescription = label },
    ) { all, c ->
        val e = Size.choicePadding.roundToPx()
        val h = height.roundToPx()
        val items = all
        val natural = items.map { it.maxIntrinsicWidth(h) }
        val sum = natural.sum() + 2 * e
        val width = if (stretch && c.hasBoundedWidth) c.maxWidth else sum.coerceIn(c.minWidth, c.maxWidth)
        val more = (width - sum) / items.size.coerceAtLeast(1).toFloat()
        // À l'étroit, tous rétrécissent en proportion, comme des boîtes flexibles.
        val sizes = natural.map { if (more >= 0) it + more else it * (width - 2 * e) / (sum - 2f * e) }
        var left = e.toFloat()
        val next = sizes.map { s -> intArrayOf(left.roundToInt(), (left + s).roundToInt() - left.roundToInt()).also { left += s } }
        val placed = items.mapIndexed { i, m -> m.measure(Constraints.fixed(next[i][1].coerceAtLeast(0), h)) }
        frames.value.let { f -> if (f.size != next.size || f.indices.any { !f[it].contentEquals(next[it]) }) frames.value = next }
        layout(width, h + 2 * e) {
            placed.forEachIndexed { i, q -> q.place(next[i][0], e) }
        }
    }
}

// Interrupteur

@Composable
fun Toggle(label: String, on: Boolean, onChange: (Boolean) -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true) {
    val i = remember { MutableInteractionSource() }
    val focused by i.collectIsFocusedAsState()
    val keys = LocalInputModeManager.current.inputMode == InputMode.Keyboard
    Box(
        modifier.focusRing(focused && keys, LocalCristal.current.accent, Radius.toggle)
            .toggleable(on, i, null, enabled, Role.Switch, onChange).semantics { contentDescription = label },
    ) { ToggleFace(on, enabled) }
}

/** L'interrupteur sans commande : la ligne qui le porte se touche tout entière. */
@Composable
fun ToggleFace(on: Boolean, enabled: Boolean = true, modifier: Modifier = Modifier) {
    val p = LocalCristal.current
    val still = LocalReduced.current || LocalFrozen.current != null
    val x by animateDpAsState(if (on) Size.toggleTravel else 0.dp, if (still) snap() else tween(200, easing = KnTokens.Curves.out), label = "inter")
    Box(modifier.size(52.dp, 44.dp), Alignment.CenterStart) {
        Spacer(Modifier.padding(start = 3.dp).size(Size.toggleWidth, Size.toggleHeight).then(
            if (on) Modifier.ground(if (enabled) p.fill else p.faint, CutShape(Radius.toggle)) else Modifier.ground(p.band, CutShape(Radius.toggle), p.faint, 1.5.dp),
        ))
        Spacer(Modifier.offset { IntOffset((7.dp + x).roundToPx(), 0) }.size(Size.toggleKnob).ground(if (on) p.onFill else p.faint, CutShape(Radius.knob)))
    }
}

// Champ

/** Les polices des champs de saisie : Compose y dessine lui-même les lettres. */
@OptIn(androidx.compose.ui.text.ExperimentalTextApi::class)
object FieldFonts {
    val text = FontFamily(Font(R.font.archivo, FontWeight(400), variationSettings = FontVariation.Settings(FontVariation.weight(400), FontVariation.width(100f))))
    val mono = FontFamily(Font(R.font.martian_mono, FontWeight(400), variationSettings = FontVariation.Settings(FontVariation.weight(400), FontVariation.width(100f))))
}

/** Un champ de saisie. [error] : la raison, sous le champ, dont le contour devient rouge. */
@Composable
fun KField(
    value: String, onValue: (String) -> Unit, modifier: Modifier = Modifier, title: String? = null, prompt: String = "", icon: String? = null, error: String? = null,
    mono: Boolean = false, keyboard: KeyboardOptions = KeyboardOptions.Default, actions: KeyboardActions = KeyboardActions.Default, hidden: VisualTransformation = VisualTransformation.None,
    enabled: Boolean = true, text: Float = 16f, height: Dp = Size.fieldHeight, trailing: @Composable (() -> Unit)? = null,
) {
    val p = LocalCristal.current
    var focused by remember { mutableStateOf(false) }
    val keys = LocalInputModeManager.current.inputMode == InputMode.Keyboard
    Column(modifier) {
        if (title != null) KText(title, KnStyle.of(KnTokens.Text.fieldLabel), Modifier.padding(bottom = 6.dp), spoken = "")
        BasicTextField(
            value, onValue, enabled = enabled, singleLine = true, keyboardOptions = keyboard, keyboardActions = actions, visualTransformation = hidden, cursorBrush = SolidColor(p.accent),
            textStyle = TextStyle(color = p.text, fontSize = text.sp, fontFamily = if (mono) FieldFonts.mono else FieldFonts.text, fontFeatureSettings = "'lnum','tnum'"),
            modifier = Modifier.fillMaxWidth().onFocusChanged { focused = it.isFocused }.semantics {
                contentDescription = title ?: prompt
                if (error != null) error(error)
            },
            decorationBox = { inner ->
                Row(
                    Modifier.focusRing(focused && keys, p.accent, Radius.field)
                        .ground(p.band, CutShape(Radius.field), if (error == null) p.lineStrong else p.bad, if (error == null) 1.dp else 1.5.dp)
                        .heightIn(min = height).padding(horizontal = Size.fieldPadding),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (icon != null) Picto(icon, sideFor(text), Modifier.padding(end = 9.dp), p.muted)
                    Box(Modifier.weight(1f), Alignment.CenterStart) {
                        if (value.isEmpty()) KText(prompt, KnStyle.body(text), color = p.faint, maxLines = 1, spoken = "")
                        inner()
                    }
                    trailing?.invoke()
                }
            },
        )
        if (error != null) KText(error, KnStyle.body(16f, 550), Modifier.padding(top = 8.dp), color = p.bad)
    }
}

/** Le champ d'une page : plus haut, sa note dessous. [secret] : « Afficher » le découvre. */
@Composable
fun JourneyField(
    title: String, value: String, onValue: (String) -> Unit, modifier: Modifier = Modifier, note: String = "", error: Boolean = false, secret: Boolean = false, mono: Boolean = false, prompt: String = "",
    keyboard: KeyboardOptions = KeyboardOptions.Default, actions: KeyboardActions = KeyboardActions.Default, focusFirst: Boolean = false, tv: Boolean = LocalTv.current,
) {
    val p = LocalCristal.current
    val t = texts()
    var focused by remember { mutableStateOf(false) }
    var clear by remember { mutableStateOf(false) }
    val first = remember { FocusRequester() }
    if (focusFirst) LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
    val keys = LocalInputModeManager.current.inputMode == InputMode.Keyboard
    val text = if (tv) (if (mono) 28f else 31f) else if (mono) 15.5f else 17f
    val shape = CutShape(if (tv) 14.dp else Radius.field)
    Column(modifier) {
        KText(title, KnStyle.body(if (tv) 26f else 14.5f, 600), Modifier.padding(bottom = if (tv) 12.dp else 7.dp), spoken = "")
        BasicTextField(
            value, onValue, Modifier.fillMaxWidth().focusRequester(first).onFocusChanged { focused = it.isFocused }.semantics { contentDescription = title; if (error) error(note) },
            singleLine = true, keyboardOptions = keyboard, keyboardActions = actions, cursorBrush = SolidColor(p.accent),
            visualTransformation = if (secret && !clear) PasswordVisualTransformation() else VisualTransformation.None,
            textStyle = TextStyle(color = p.text, fontSize = text.sp, fontFamily = if (mono) FieldFonts.mono else FieldFonts.text, fontFeatureSettings = "'lnum','tnum'"),
            decorationBox = { inner ->
                Row(
                    Modifier.then(if (tv) Modifier.focusRing(focused, p.text, shape.radius, 4.dp, 4.dp) else Modifier.focusRing(focused && keys, p.accent, shape.radius, 1.dp))
                        .ground(if (p.overPicture) p.band.copy(alpha = 0.82f) else p.band, shape, if (error) p.bad else p.lineStrong, if (error) 1.5.dp else 1.dp)
                        .heightIn(min = if (tv) 92.dp else 50.dp).padding(start = if (tv) 30.dp else 16.dp, end = if (secret && !tv) 4.dp else 16.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(Modifier.weight(1f), Alignment.CenterStart) {
                        if (value.isEmpty()) KText(prompt, KnStyle.body(text), color = p.faint, maxLines = 1, spoken = "")
                        inner()
                    }
                    if (secret && !tv) Pressable({ clear = !clear }, focus = FocusLook(8.dp, (-2).dp)) { s ->
                        Box(Modifier.heightIn(min = 44.dp).ground(s.wash(p), CutShape(8.dp)).padding(horizontal = 14.dp), Alignment.Center) { KText(t.link(if (clear) "start.common.hide" else "start.common.show"), KnStyle.body(14.5f, 600), color = p.textSecond, maxLines = 1) }
                    }
                }
            },
        )
        if (note.isNotEmpty()) KText(note, KnStyle.body(if (tv) 25f else 14.5f), Modifier.padding(top = if (tv) 12.dp else 7.dp), if (error) p.bad else p.muted)
    }
}

// Surfaces, lignes

/** Le fond d'une dalle, d'une carte : plein, un bord fin. */
@Composable
fun Modifier.slab(radius: Dp = Radius.card, chamfer: Dp = 0.dp, fill: Color = LocalCristal.current.surface, line: Color = LocalCristal.current.line): Modifier = ground(fill, CutShape(radius, chamfer), line)

/** Une ligne de menu : un picto, une phrase. */
@Composable
fun MenuRow(title: String, icon: String?, onClick: () -> Unit, modifier: Modifier = Modifier, detail: String? = null, enabled: Boolean = true, height: Dp = 46.dp) {
    val p = LocalCristal.current
    Pressable(onClick, modifier.fillMaxWidth(), enabled, align = Alignment.CenterStart, focus = FocusLook(Radius.field, (-2).dp)) { s ->
        Row(Modifier.ground(s.wash(p), CutShape(Radius.field)).heightIn(min = height).padding(horizontal = 14.dp), Arrangement.spacedBy(13.dp), Alignment.CenterVertically) {
            if (icon != null) Picto(icon, sideFor(16f), color = p.muted)
            KText(title, KnStyle.body(16f, 550), Modifier.weight(1f), if (enabled) p.text else p.faint)
            if (detail != null) KText(detail, KnStyle.body(14.5f), color = p.muted, maxLines = 1)
        }
    }
}

/** Les tuiles d'un code à comparer : `123 456`. Dites chiffre par chiffre. */
@Composable
fun CodeTiles(code: String, modifier: Modifier = Modifier, text: Float = 26f) {
    val p = LocalCristal.current
    Row(modifier.clearAndSetSemantics { contentDescription = code.filter { it != ' ' }.toList().joinToString(" ") }, Arrangement.spacedBy(5.dp)) {
        for (c in code) {
            if (c == ' ') Spacer(Modifier.width((text * 0.3f).dp))
            else Box(Modifier.size((text * 1.42f).dp, (text * 1.86f).dp).ground(p.relief, CutShape(Radius.control), p.lineStrong), Alignment.Center) { KText(c.toString(), KnStyle.of(KnTokens.Text.code, text)) }
        }
    }
}
