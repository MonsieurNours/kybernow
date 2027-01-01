package fr.leslignesclaires.kybernow.ui.connection

import fr.leslignesclaires.kybernow.ui.cristal.Held
import fr.leslignesclaires.kybernow.ui.cristal.ArrivalFocus
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.block.CrystalSteps
import fr.leslignesclaires.kybernow.block.StepMark
import fr.leslignesclaires.kybernow.ui.KnTokens
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.Form
import fr.leslignesclaires.kybernow.ui.cristal.Journey
import fr.leslignesclaires.kybernow.ui.cristal.JourneyAct
import fr.leslignesclaires.kybernow.ui.cristal.KButton
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.TvKey
import fr.leslignesclaires.kybernow.ui.cristal.TvPressable
import fr.leslignesclaires.kybernow.ui.cristal.Wrap
import fr.leslignesclaires.kybernow.ui.cristal.focusRing
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.cristal.texts

/** Ce que montre l'écran de connexion. [detail] : le titre lancé, « Invité sur… ». [first] : la première ligne, quand l'app en dit plus que le cœur. */
@Immutable data class Connecting(val name: String, val moment: CrystalSteps.Moment?, val detail: String = "", val first: String = "")

/** Les cotes d'une liste d'étapes : le texte, et la hauteur d'une ligne en part du texte. */
private enum class StepsLook(val text: Float, val row: Float, val width: Dp) {
    Phone(17f, 3.9f, 300.dp), Land(15.5f, 2.7f, 388.dp), Tablet(19f, 2.85f, 475.dp), Tv(30f, 2.85f, 750.dp)
}

/**
 * Les étapes d'une connexion. Toutes visibles d'emblée ; seules la marque et la couleur changent, et chaque ligne garde
 * la place de sa phrase : rien ne bouge, « Annuler » non plus (docs/plongee.md, « Les étapes »).
 */
@Composable
private fun StepList(c: Connecting, look: StepsLook, modifier: Modifier = Modifier) {
    val p = LocalCristal.current
    val t = texts()
    val m = c.moment
    val em = look.text
    val palette = remember(p) { KnTokens.palette(p.dark, p.tint) }
    val said = m?.let {
        val row = it.rows[it.current.coerceIn(it.rows.indices)]
        t.of(CrystalSteps.spokenKey, "i" to "${it.current + 1}", "n" to "${it.rows.size}", "t" to t.of(row.labelKey))
    }.orEmpty()
    Column(
        modifier.width(look.width).drawBehind {
            // Un voile doux : la liste se lit sur n'importe quelle image.
            val u = em * density
            val w = 27 * u
            val h = size.height + 3.9f * u
            withTransform({ translate(-6 * u, -2.4f * u); scale(w / 2, h / 2, Offset.Zero) }) {
                drawCircle(Brush.radialGradient(0f to p.background.copy(alpha = 0.72f), 0.3f to p.background.copy(alpha = 0.72f), 1f to p.background.copy(alpha = 0f), center = Offset(1f, 1f), radius = 1f), 1f, Offset(1f, 1f))
            }
        }.clearAndSetSemantics { contentDescription = said; liveRegion = LiveRegionMode.Polite },
    ) {
        m?.rows?.forEachIndexed { i, r ->
            val ink = CrystalSteps.ink(r, p.dark, p.text)
            Row(Modifier.height((em * look.row).dp)) {
                Box(Modifier.width((em * 2.15f).dp).padding(top = (em * 0.06f).dp)) { StepMark(r, (em * KnTokens.StepMark.size).dp, palette, p.dark) }
                Column {
                    KText(if (i == 0 && c.first.isNotEmpty() && !m.restarting) c.first else t.of(r.labelKey), KnStyle(false, if (r.state == CrystalSteps.RowState.Now) 660 else 480, 100f, em, 1.35f), color = ink, maxLines = 1)
                    // Sa place reste prise quand elle est invisible.
                    if (r.noteKey.isNotEmpty()) KText(t.of(r.noteKey), KnStyle.body(em * 0.87f, leading = 1.3f), Modifier.graphicsLayer { alpha = r.noteAlpha }, if (p.dark) KnTokens.StepMark.doneDark else KnTokens.StepMark.doneLight)
                }
            }
        }
    }
}

/**
 * L'écran d'une connexion. [inPlace] : parti de l'accueil au téléphone ou à la télé, le bloc reste où il est et les
 * étapes prennent la place du nom et des boutons ; sinon, la page des parcours. [y] : le haut du nom, sous le bloc ; [x], à la
 * télé : le bord de sa colonne, celui de l'accueil.
 */
@Composable
fun ConnectionScreen(c: Connecting, form: Form, cancel: () -> Unit, modifier: Modifier = Modifier, inPlace: Boolean = true, y: Dp = 424.dp, x: Dp = 706.dp, top: Dp = 0.dp, bottom: Dp = 0.dp, start: Dp = 0.dp, width: Dp = 0.dp) {
    val t = texts()
    val p = LocalCristal.current
    val stop = t.link("connection.cancel")
    if (inPlace && form == Form.Phone) return Held(Unit) { Column(modifier.fillMaxSize().padding(start = 24.dp, end = 24.dp, top = y), horizontalAlignment = Alignment.CenterHorizontally) {
        KText(c.name, KnStyle(false, 640, 125f, 28f, 1.45f, -0.02f), wrap = Wrap.Balance, align = 0, title = true, maxLines = 2)
        if (c.detail.isNotEmpty()) KText(c.detail, KnStyle.body(16f), Modifier.padding(top = 4.dp), p.muted, align = 0, maxLines = 1)
        StepList(c, StepsLook.Phone, Modifier.padding(top = 20.dp, bottom = 12.dp))
        KButton(stop, cancel, fill = Color.Transparent)
    } }
    if (inPlace && form == Form.Tv) {
        val first = remember { FocusRequester() }
        ArrivalFocus(first)
        return Held(Unit) { Column(modifier.fillMaxSize().padding(start = x, end = 96.dp, top = y)) {
            KText(c.name, KnStyle.title(84f, 1f, -0.032f), Modifier.padding(top = 14.dp).offset(x = (-2.5).dp), wrap = Wrap.Balance, title = true, maxLines = 2)
            if (c.detail.isNotEmpty()) KText(c.detail, KnStyle.body(30f), Modifier.padding(top = 14.dp), p.textSecond, maxLines = 1)
            StepList(c, StepsLook.Tv, Modifier.padding(top = 34.dp, bottom = 24.5.dp))
            TvPressable(cancel, Modifier.offset(x = (-14).dp).focusRequester(first), label = stop) { f ->
                Row(Modifier.focusRing(f, p.accent, 12.dp, 3.dp, 2.dp).ground(Color.Transparent, CutShape(12.dp)).heightIn(min = 68.dp).padding(start = 14.dp, end = 24.dp), androidx.compose.foundation.layout.Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                    TvKey(Icons.retour)
                    KText(stop, KnStyle.body(26f), color = p.textSecond, spoken = "")
                }
            }
        } }
    }
    val look = when (form) { Form.Phone -> StepsLook.Phone; Form.PhoneLand -> StepsLook.Land; Form.Tv -> StepsLook.Tv; else -> StepsLook.Tablet }
    Journey(form, c.name, modifier, lead = c.detail, acts = listOf(JourneyAct(stop, go = cancel)), top = top, bottom = bottom, start = start, width = width, tight = true) { StepList(c, look, if (form == Form.Phone) Modifier.align(Alignment.CenterHorizontally) else Modifier.widthIn(max = look.width)) }
}
