package fr.leslignesclaires.kybernow.session.bar

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.core.Near
import fr.leslignesclaires.kybernow.core.NearAsk
import fr.leslignesclaires.kybernow.core.NearDevice
import fr.leslignesclaires.kybernow.core.NearPlace
import fr.leslignesclaires.kybernow.core.NearRequest
import fr.leslignesclaires.kybernow.core.NearWhat
import fr.leslignesclaires.kybernow.model.NearCenter
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.texts

/**
 * Les appareils proches pendant une session (docs/ecran-en-plus.md, docs/envoyer.md) : « Ajouter un écran » et « Continuer
 * sur… » dans le panneau de l'ordinateur, et la demande d'un autre appareil, en avis. [computer] : l'ordinateur de la session.
 */
class SessionNear(val center: NearCenter, val computer: String) {
    /** Cet ordinateur sait ajouter un écran pendant une session (`near.during` de son `info`). */
    var canAdd by mutableStateOf(false)
    /** Cette session peut passer à un autre appareil. */
    var canContinue by mutableStateOf(false)
    /** Le panneau montre les appareils. */
    var adding by mutableStateOf(false)
    /** Ce qu'on leur demande : devenir un écran, ou prendre la suite de la session. */
    var what by mutableStateOf(NearWhat.SCREEN)
        private set
    fun open(w: NearWhat) { what = w; adding = true }
    var place by mutableStateOf(NearPlace.RIGHT)
    /** Une demande partie d'ici depuis l'ouverture du panneau : sa fin se dit. */
    var asking by mutableStateOf(false)
    /** Pourquoi elle n'est pas partie. */
    var problem by mutableStateOf<String?>(null)

    /** L'écran ajouté, ou la demande en cours. */
    fun added(asked: Map<String, List<NearAsk>>) = asked[computer]?.lastOrNull { it.what == NearWhat.SCREEN && it.stage != NearAsk.Stage.ENDED }

    fun request(r: NearRequest?) = r?.takeIf { it.computerId == computer }

    fun ask(d: NearDevice) { problem = null; asking = true; center.ask(computer, d.id, what, place) }
    fun cancel(a: NearAsk) { asking = false; center.end(computer, a.id) }
}

private fun sign(kind: String) = when (kind) { "tablet" -> Icons.tablet; "phone" -> Icons.phone; "tv" -> Icons.tv; else -> Icons.ecran }

/** À quel appareil le demander (et de quel côté, pour un écran), puis où en est la demande. */
@Composable
internal fun AddDisplay(near: SessionNear, name: String) {
    val t = texts()
    val e = LocalEm.current
    val devices by near.center.devices.collectAsState()
    val asked by near.center.asked.collectAsState()
    // Les appareils prêts ne se demandent à l'ordinateur que tant que cette liste est à l'écran.
    DisposableEffect(near) { near.center.look(true); onDispose { near.center.look(false); near.adding = false; near.asking = false; near.problem = null } }
    val moves = near.what == NearWhat.SESSION
    val mine = asked[near.computer]?.lastOrNull { it.what == near.what }
    val list = devices[near.computer].orEmpty().filter { near.what in it.can }
    if (mine?.waits == true) return Column(Modifier.fillMaxWidth().padding(vertical = 1.4f.em).semantics { liveRegion = LiveRegionMode.Polite }, Arrangement.spacedBy(0.4f.em), Alignment.CenterHorizontally) {
        Sign(sign(list.firstOrNull { it.id == mine.to }?.kind.orEmpty()), 2.6f, Glass.text)
        KText(t.session("addDisplay.requestSentTo", "n" to mine.name), KnStyle.body(e * 1.1f, 620, 1.3f), Modifier.padding(top = 0.4f.em), Glass.text, align = 0, shaded = false)
        KText(t.session("addDisplay.acceptItOnThatDevice"), KnStyle.body(e * 0.94f, leading = 1.4f), color = Glass.soft, align = 0, shaded = false)
        Act(t.session("addDisplay.cancel"), { near.cancel(mine) }, Modifier.padding(top = 0.8f.em))
    }
    Column(Modifier.fillMaxWidth()) {
        if (moves) Heading(t.session("continueOn.continueOn"), Modifier.padding(bottom = 0.4f.em))
        Note(if (moves) Near.word("continue_help") else t.session("addDisplay.anotherDeviceBecomesADisplay", "n" to name), Modifier.padding(bottom = 0.6f.em), 0.96f)
        if (!moves) Line(t.session("common.itsPlace"), under = true) {
            Segments(t.session("common.itsPlace"), listOf(NearPlace.LEFT to t.session("side.left"), NearPlace.RIGHT to t.session("side.right")), near.place) { near.place = it }
        }
        Heading(t.session("addDisplay.whichDevice"), Modifier.padding(top = 0.8f.em))
        val why = near.problem ?: mine?.end?.takeIf { near.asking }?.let { if (moves) near.center.why(mine, name) else endText(near, it, mine.name) }
        if (why != null) Note(why, Modifier.padding(top = 0.4f.em).semantics { liveRegion = LiveRegionMode.Polite }, 0.92f, LocalCristal.current.warn)
        if (list.isEmpty()) Note(Near.word(if (moves) "nobody_session" else "nobody"), Modifier.padding(top = 0.5f.em), 0.92f)
        list.forEach { d ->
            val busy = Near.word("busy")
            Command({ near.ask(d) }, Modifier.fillMaxWidth(), 7.dp, enabled = !d.busy, label = if (d.busy) "${d.label}, $busy" else d.label) {
                Row(Modifier.fillMaxWidth().heightIn(min = if (LocalTv.current) 72.dp else 52.dp).padding(horizontal = 0.6f.em), Arrangement.spacedBy(0.9f.em), Alignment.CenterVertically) {
                    Sign(sign(d.kind), 1.5f, if (d.busy) Glass.soft else ink(Glass.text))
                    KText(d.label, KnStyle.body(e, 600, 1.25f), Modifier.weight(1f), if (d.busy) Glass.soft else ink(Glass.text), maxLines = 1, shaded = false, fit = true)
                    if (d.busy) KText(busy, KnStyle.body(e * 0.92f), color = Glass.soft, maxLines = 1, shaded = false) else Sign(Icons.suite, 1f, Glass.soft)
                }
            }
        }
        Act(t.session("addDisplay.cancel"), { near.adding = false }, Modifier.padding(top = 0.6f.em), bare = true)
    }
}

/** Pourquoi la dernière demande n'a pas abouti ; nul si c'était voulu. */
private fun endText(near: SessionNear, end: String, device: String): String? = near.center.ending(end, device)

/** L'écran ajouté, et « Retirer ». */
@Composable
internal fun AddedDisplay(near: SessionNear) {
    val asked by near.center.asked.collectAsState()
    val a = near.added(asked)?.takeIf { it.stage == NearAsk.Stage.OPEN } ?: return
    val t = texts()
    Line(a.name, t.session(if (a.place == NearPlace.LEFT) "side.left" else "side.right")) { Act(t.session("displays.remove"), { near.cancel(a) }) }
}
