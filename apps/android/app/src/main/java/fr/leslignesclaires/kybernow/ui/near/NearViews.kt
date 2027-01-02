package fr.leslignesclaires.kybernow.ui.near

import android.os.SystemClock
import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.core.Near
import fr.leslignesclaires.kybernow.core.NearPlace
import fr.leslignesclaires.kybernow.core.NearRequest
import fr.leslignesclaires.kybernow.model.NearCenter
import fr.leslignesclaires.kybernow.model.NearCenter.Answer
import fr.leslignesclaires.kybernow.ui.KnTokens
import fr.leslignesclaires.kybernow.ui.cristal.ChoiceRow
import fr.leslignesclaires.kybernow.ui.cristal.Cristal
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.Dialog
import fr.leslignesclaires.kybernow.ui.cristal.Form
import fr.leslignesclaires.kybernow.ui.cristal.Held
import fr.leslignesclaires.kybernow.ui.cristal.JourneyAct
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCommands
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalFrozen
import fr.leslignesclaires.kybernow.ui.cristal.LocalReduced
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.MiniBlock
import fr.leslignesclaires.kybernow.ui.cristal.Picto
import fr.leslignesclaires.kybernow.ui.cristal.Pressable
import fr.leslignesclaires.kybernow.ui.cristal.TvButton
import fr.leslignesclaires.kybernow.ui.cristal.TvLook
import fr.leslignesclaires.kybernow.ui.cristal.TvPressable
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.cristal.texts
import kotlinx.coroutines.delay
import kotlin.math.ceil

/*
 * Les appareils proches (docs/ecran-en-plus.md) : ce que l'app montre quand un ordinateur demande cet appareil, et quand
 * la personne le propose elle-même comme écran. Les cotes sont celles d'apps/apple/Cristal/KNNear.swift.
 */

/** Les écrans de l'ordinateur, et cet appareil à côté : la place se voit avant de se lire. [height] : 80 sur la maquette. */
@Composable
fun NearDrawing(place: NearPlace, here: String, modifier: Modifier = Modifier, height: Dp = 80.dp) {
    val p = LocalCristal.current
    val s = height / 80
    val still = LocalReduced.current || LocalFrozen.current != null
    val x by animateFloatAsState(if (place == NearPlace.RIGHT) 222f else 8f, if (still) snap() else tween(320, easing = KnTokens.Curves.out), label = "place")
    Box(modifier.size(s * 300, height * 1.1f).clearAndSetSemantics {}) {
        Canvas(Modifier.matchParentSize()) {
            val u = s.toPx()
            for (at in listOf(86f, 152f)) {
                drawRoundRect(p.text.copy(alpha = 0.06f), Offset(at * u, 6 * u), Size(62 * u, 40 * u), CornerRadius(4 * u))
                drawRoundRect(p.muted, Offset(at * u, 6 * u), Size(62 * u, 40 * u), CornerRadius(4 * u), Stroke(1.6f * u))
                foot(at + 18, u, p.muted)
            }
            here(x, u, p)
        }
        Box(Modifier.offset { androidx.compose.ui.unit.IntOffset((x * s.toPx()).toInt(), (61 * s.toPx()).toInt()) }.width(s * 66), Alignment.TopCenter) {
            KText(here, KnStyle.body(14f * s.value, 600), maxLines = 1)
        }
    }
}

private fun DrawScope.foot(x: Float, u: Float, color: androidx.compose.ui.graphics.Color) {
    drawLine(color, Offset((x + 13) * u, 46 * u), Offset((x + 13) * u, 55 * u), 1.6f * u)
    drawLine(color, Offset(x * u, 55 * u), Offset((x + 26) * u, 55 * u), 1.6f * u)
}

/** Cet appareil : une moitié de plâtre, une de cristal, et la coupe. */
private fun DrawScope.here(x: Float, u: Float, p: Cristal) {
    val r = Rect(Offset(x * u, 6 * u), Size(66 * u, 40 * u))
    clipPath(Path().apply { addRoundRect(RoundRect(r, CornerRadius(4 * u))) }) {
        drawRect(p.plaster, r.topLeft, r.size)
        drawPath(Path().apply { moveTo(r.left + 65 * u, r.top); lineTo(r.right, r.top); lineTo(r.right, r.bottom); lineTo(r.left + 20 * u, r.bottom); close() }, p.accent)
        drawLine(p.beam, Offset(r.left + 65 * u, r.top), Offset(r.left + 20 * u, r.bottom), 1.6f * u)
    }
    foot(x + 20, u, p.textSecond)
}

/** L'image qui passe d'un appareil à l'autre. */
@Composable
private fun Passing(height: Dp) {
    val p = LocalCristal.current
    Row(Modifier.height(height).clearAndSetSemantics {}, Arrangement.spacedBy(height * 0.18f), Alignment.CenterVertically) {
        MiniBlock(height * 0.94f)
        Canvas(Modifier.size(height * 0.9f, 2.dp)) { drawRect(p.beam) }
        Picto(KnTokens.Icons.ecran, (height.value * 0.8f).dp)
    }
}

/** La demande d'un ordinateur. Elle garde ses mots pendant qu'elle se referme ; un appui déjà parti ne l'accepte pas. */
@Composable
fun BoxScope.NearAsking(request: NearRequest?, form: Form, bottom: Dp = 0.dp, answer: (String, Answer) -> Unit) {
    var last by remember { mutableStateOf(request) }
    if (request != null && request != last) last = request
    val r = last ?: return
    // Toujours la demande que l'on lit.
    val answer = { a: Answer -> answer(r.id, a) }
    val t = texts()
    val p = LocalCristal.current
    val size = if (form == Form.Tv) 26f else 14.5f
    fun say(key: String, vararg v: Pair<String, String>) = t.link("titles.request.$key", *v)
    Held(r.id) {
        Dialog(
            request != null, r.title, { answer(Answer.NO) }, form, bottom = bottom, tight = true,
            // Une session qui passe ici : Entrée n'accorde jamais pour toujours.
            acts = (if (r.what.moves) listOf(JourneyAct(say("une"), Kind.Primary) { answer(Answer.ONCE) }, JourneyAct(say("toujours")) { answer(Answer.ALWAYS) })
            else listOf(JourneyAct(say("toujours"), Kind.Primary) { answer(Answer.ALWAYS) }, JourneyAct(say("une")) { answer(Answer.ONCE) })) + JourneyAct(say("non"), Kind.Bare) { answer(Answer.NO) },
            head = { if (r.what.moves) Passing(if (form == Form.Tv) 120.dp else 76.dp) else NearDrawing(r.place, t.link("titles.useAsDisplay.ici"), height = if (form == Form.Tv) 140.dp else 80.dp) },
            foot = {
                Column(Modifier.fillMaxWidth().drawBehind { drawRect(p.line, size = Size(this.size.width, 1.dp.toPx())) }.padding(top = 14.dp), Arrangement.spacedBy(4.dp)) {
                    KText(say("toujoursT", "n" to r.who), KnStyle.body(size), color = p.muted)
                    val never = Near.word("never")
                    if (form == Form.Tv) TvButton(never, { answer(Answer.NEVER) }, look = TvLook.Action)
                    else Pressable({ answer(Answer.NEVER) }, align = Alignment.CenterStart) { s ->
                        KText(never, KnStyle.body(size), Modifier.heightIn(min = 44.dp).drawBehind { drawRect(if (s.hover) p.text else p.muted, Offset(0f, this.size.height / 2 + 10.dp.toPx()), Size(this.size.width, 1.dp.toPx())) }.padding(vertical = 12.dp), if (s.hover) p.text else p.textSecond)
                    }
                    // Seul le nombre change ; le lecteur d'écran n'en dit rien.
                    val left by produceState(0, r.id) { while (true) { value = ceil((r.until - SystemClock.elapsedRealtime()) / 1000.0).toInt().coerceAtLeast(0); delay(1000) } }
                    KText(say("delai", "s" to "$left"), KnStyle.body(size), Modifier.clearAndSetSemantics {}, p.muted)
                }
            },
        ) {
            KText(r.text, KnStyle.body(if (form == Form.Tv) 28f else 16f), color = p.textSecond)
            (r.stops + if (r.costs) listOf(Near.word("mobile")) else emptyList()).forEach { KText(it, KnStyle.body(if (form == Form.Tv) 28f else 16f), Modifier.padding(top = 4.dp), p.warn) }
            KText(r.origin, KnStyle.body(if (form == Form.Tv) 28f else 16f), Modifier.padding(top = 4.dp), p.muted)
        }
    }
}

/** Les deux, par-dessus l'écran du moment de l'app. */
@Composable
fun NearPages(
    request: NearRequest?, offering: Boolean, computers: List<NearHost>, chosen: String?, place: NearPlace,
    answer: (String, Answer) -> Unit, go: (String, NearPlace) -> Unit, cancel: () -> Unit, opening: NearCenter.Opening? = null, stop: () -> Unit = {},
) = BoxWithConstraints(Modifier.fillMaxSize()) {
    val form = Form.of(maxWidth, maxHeight, LocalTv.current)
    val bottom = WindowInsets.safeDrawing.asPaddingValues().calculateBottomPadding()
    val commands = LocalCommands.current
    UseAsDisplay(offering && request == null, computers, chosen, place, form, bottom, { commands[if (form == Form.Phone || form == Form.Tv) "ecran" else "plus"] }, go, cancel)
    NearAsking(request, form, bottom, answer)
    Preparing(opening.takeIf { request == null }, form, bottom, stop)
}

/** L'écran se prépare, ou un autre appareil doit accepter : cela se voit, et s'annule. Ce qui va vite ne se montre pas. */
@Composable
private fun BoxScope.Preparing(opening: NearCenter.Opening?, form: Form, bottom: Dp, stop: () -> Unit) {
    var shown by remember { mutableStateOf<NearCenter.Opening?>(null) }
    var name by remember { mutableStateOf("") }
    LaunchedEffect(opening) { if (opening != null) { delay(400); name = opening.name }; shown = opening }
    // Retour annule, même avant que l'attente se montre : il quittait l'app.
    BackHandler(opening != null, stop)
    val t = texts()
    Dialog(shown != null && opening != null, t.session("addDisplay.requestSentTo", "n" to name), stop, form, bottom = bottom, acts = listOf(JourneyAct(t.session("addDisplay.cancel"), go = stop)), dismissible = false)
}

/** Un ordinateur à qui cet appareil peut servir d'écran. */
class NearHost(val id: String, val name: String, val tint: KnTokens.Tint)

/** « Utiliser cet appareil comme écran » : à quel ordinateur, et de quel côté. */
@Composable
fun BoxScope.UseAsDisplay(shown: Boolean, computers: List<NearHost>, chosen: String?, first: NearPlace, form: Form, bottom: Dp = 0.dp, from: () -> Rect? = { null }, go: (String, NearPlace) -> Unit, cancel: () -> Unit) {
    val t = texts()
    val p = LocalCristal.current
    fun say(key: String) = t.link("titles.useAsDisplay.$key")
    var picked by rememberSaveable(shown) { mutableStateOf<String?>(null) }
    var place by rememberSaveable(shown) { mutableStateOf(first) }
    val current = listOfNotNull(picked, chosen).firstOrNull { id -> computers.any { it.id == id } } ?: computers.firstOrNull()?.id
    val tv = form == Form.Tv
    Dialog(
        shown, say("titre"), cancel, form, from = from, lead = say("texte"), bottom = bottom,
        acts = listOf(JourneyAct(say("add"), Kind.Primary, enabled = current != null) { current?.let { go(it, place) } }, JourneyAct(say("annuler"), go = cancel)),
    ) {
        KText(say("ordi"), KnStyle.body(if (tv) 26f else 15f, 600), Modifier.padding(bottom = if (tv) 14.dp else 8.dp), p.textSecond)
        Column(Modifier.fillMaxWidth().selectableGroup().semantics { contentDescription = say("ordi") }, Arrangement.spacedBy(if (tv) 12.dp else 6.dp)) {
            computers.forEach { c -> HostRow(c, c.id == current, tv) { picked = c.id } }
        }
        val sides = listOf(NearPlace.LEFT to say("cotes.0"), NearPlace.RIGHT to say("cotes.1"))
        val choice = @Composable { m: Modifier ->
            if (tv) Row(m.semantics { contentDescription = say("place") }, Arrangement.spacedBy(8.dp)) { sides.forEach { (v, name) -> TvButton(name, { place = v }, look = TvLook.Choice, active = v == place) } }
            else ChoiceRow(say("place"), sides, place, { place = it }, m)
        }
        if (form == Form.Phone) Column(Modifier.fillMaxWidth().padding(top = 22.dp), Arrangement.spacedBy(14.dp), Alignment.CenterHorizontally) { NearDrawing(place, say("ici")); choice(Modifier.fillMaxWidth()) }
        else Row(Modifier.fillMaxWidth().padding(top = if (tv) 34.dp else 22.dp), Arrangement.spacedBy(if (tv) 48.dp else 26.dp), Alignment.CenterVertically) { NearDrawing(place, say("ici"), height = if (tv) 120.dp else 60.dp); choice(Modifier.weight(1f)) }
    }
}

@Composable
private fun HostRow(c: NearHost, on: Boolean, tv: Boolean, pick: () -> Unit) {
    val p = LocalCristal.current
    val state = texts().link("home.states.online")
    val face = @Composable { lit: Boolean, hover: Boolean ->
        val ink = if (lit) p.background else p.text
        Row(
            Modifier.fillMaxWidth().ground(if (lit) p.text else if (on) p.accent.copy(alpha = 0.12f) else if (hover) p.text.copy(alpha = 0.04f) else androidx.compose.ui.graphics.Color.Transparent, CutShape(12.dp), if (on) p.accent else p.line, if (on) 2.dp else 1.dp)
                .heightIn(min = if (tv) 96.dp else 58.dp).padding(start = if (tv) 18.dp else 10.dp, end = 14.dp, top = 6.dp, bottom = 6.dp),
            Arrangement.spacedBy(if (tv) 22.dp else 14.dp), Alignment.CenterVertically,
        ) {
            MiniBlock(if (tv) 70.dp else 42.dp, tint = c.tint)
            Column(Modifier.weight(1f)) {
                KText(c.name, KnStyle.body(if (tv) 30f else 16f, 600), color = ink, maxLines = 1, shaded = !lit)
                KText(state, KnStyle.body(if (tv) 25f else 14.5f), color = if (lit) ink else p.muted, maxLines = 1, shaded = !lit)
            }
        }
    }
    if (tv) TvPressable(pick, label = c.name, selected = on) { f -> face(f, false) }
    else Pressable(pick, role = Role.RadioButton, label = c.name, selected = on, align = Alignment.CenterStart) { s -> face(false, s.hover) }
}
