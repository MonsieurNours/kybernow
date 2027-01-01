package fr.leslignesclaires.kybernow.session.bar

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.LendDuration
import fr.leslignesclaires.kybernow.core.LendSteam
import fr.leslignesclaires.kybernow.core.ShareGuest
import fr.leslignesclaires.kybernow.core.RelayPhase
import fr.leslignesclaires.kybernow.core.RelayWait
import fr.leslignesclaires.kybernow.session.ShareCopy
import fr.leslignesclaires.kybernow.session.SessionUi
import fr.leslignesclaires.kybernow.session.appLabel
import fr.leslignesclaires.kybernow.session.durationLabel
import fr.leslignesclaires.kybernow.session.guestLabel
import fr.leslignesclaires.kybernow.session.lendUnavailableText
import fr.leslignesclaires.kybernow.session.relayPhase
import fr.leslignesclaires.kybernow.session.sinceLabel
import fr.leslignesclaires.kybernow.session.steamLabel
import fr.leslignesclaires.kybernow.ui.QrCode
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalFrozen
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.cristal.texts
import kotlinx.coroutines.delay

/** « Partager » : trois onglets, partager, prêter, enregistrer. */
@Composable
internal fun SharingPanel(ui: SessionUi) {
    val t = texts()
    Column {
        // Une Station qui n'enregistre pas (trop ancienne) : pas d'onglet.
        val record by ui.state.recording.collectAsState()
        val tabs = listOfNotNull(0 to t.session("sharePages.share"), 1 to t.session("sharePages.lend"), (2 to t.session("sharePages.record")).takeIf { record != null })
        Segments(t.session("group.share"), tabs, ui.shareTab) { ui.shareTab = it; if (it == 1) ui.actions.lend() }
        Gap(1.1f)
        when (ui.shareTab) { 1 -> Lend(ui); 2 -> Record(ui); else -> Share(ui) }
    }
}

@Composable
private fun Trouble(text: String?) { if (!text.isNullOrBlank()) Note(text, Modifier.padding(top = 0.8f.em), color = LocalCristal.current.warn) }

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Share(ui: SessionUi) {
    val t = texts()
    val share by ui.state.share.collectAsState()
    val s = share
    if (!ui.shareUsable) return Note(ui.shareUnavailable.orEmpty())
    if (s == null) return Column {
        Note(t.session("share.someoneWatchesOrPlaysWith"), Modifier.padding(bottom = 0.7f.em), 1f)
        Act(t.session("share.createACode"), { ui.actions.share() }, primary = true, enabled = !ui.shareBusy)
        Trouble(ui.shareError)
    }
    val relay = relayPhase(s.code, s.relay, RelayWait.shared)
    Column {
        s.requests.forEach { r ->
            Request(r.name, listOfNotNull(appLabel(r.app), stringResource(R.string.share_away)).joinToString(" · "), t.session("share.wantsToJoin", "n" to r.name), s.full || ui.shareBusy, { ui.actions.shareAccept(r) }, ui.shareBusy) { ui.actions.shareRefuse(r) }
        }
        CodeBlock(s.codeText, s.link, s.web, stringResource(if (relay == RelayPhase.JOINED) R.string.share_help_relay else R.string.share_help), relay, ui.shareCopy, t.session("share.qrCodeForTheShare"), { ui.actions.shareCopyLink() }) {
            Act(t.session("share.newCode"), { ui.actions.shareNewCode() }, bare = true, enabled = !ui.shareBusy)
        }
        Column(Modifier.fillMaxWidth().drawBehind { drawRect(Glass.line, size = Size(size.width, 1.dp.toPx())) }.padding(top = 0.8f.em, bottom = 0.6f.em)) {
            Heading(t.session("share.guests"))
            if (s.guests.isEmpty()) Note(t.session("share.nobodyYet"), Modifier.padding(top = 0.2f.em), 1f)
            s.guests.forEach { Guest(ui, it) }
            if (s.full) Note(stringResource(R.string.share_limit), Modifier.padding(top = 0.5f.em))
        }
        s.guestsSpeak?.let { on -> Switch(t.session("share.letGuestsSpeak"), on, enabled = !ui.shareBusy) { ui.actions.shareSetSpeak(it) } }
        Gap(0.5f)
        Act(t.session("share.stopSharing"), { ui.actions.shareStop() }, enabled = !ui.shareBusy)
        Trouble(ui.shareError)
    }
}

/** À copier au doigt ou à la souris ; à la télé, rien à sélectionner, et le focus ne s'y arrête pas. */
@Composable private fun Selectable(content: @Composable () -> Unit) = if (LocalTv.current) content() else SelectionContainer(content = content)

/** Le code en grand, son QR code, ce qu'on en fait. Le lien du relais en préparation : le QR code et la copie l'attendent. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun CodeBlock(code: String, link: String, web: String, help: String, relay: RelayPhase?, copy: ShareCopy?, qr: String, onCopy: () -> Unit, more: @Composable () -> Unit) {
    val t = texts()
    val e = LocalEm.current
    val waiting = relay == RelayPhase.WAITING
    Row(Modifier.fillMaxWidth().padding(bottom = 0.9f.em), Arrangement.spacedBy(1.2f.em)) {
        Box(Modifier.size(7.6f.em).ground(Color.White, CutShape(8.dp)), Alignment.Center) { if (!waiting) QrCode(link, 7.6f * e - 14, qr) }
        Column(Modifier.weight(1f)) {
            Selectable { KText(code, KnStyle.mono(e * 1.75f, 500, 1f, -0.04f), Modifier.padding(top = 0.1f.em, bottom = 0.35f.em), Color.White, maxLines = 1, shaded = false, fit = true) }
            Note(help, size = 0.88f)
            when (relay) {
                RelayPhase.WAITING -> Note(stringResource(R.string.share_relay_preparing), size = 0.88f)
                RelayPhase.UNREACHABLE -> Note(stringResource(R.string.share_relay_unreachable), size = 0.88f, color = LocalCristal.current.warn)
                else -> {}
            }
            if (copy == ShareCopy.COPIED) Note(t.session("share.linkCopied"), size = 0.88f, color = Glass.text)
            if (copy == ShareCopy.FAILED) Selectable { KText(web.ifBlank { link }, KnStyle.mono(e * 0.75f), color = Glass.text, shaded = false) }
            FlowRow(Modifier.padding(top = 0.7f.em), Arrangement.spacedBy(0.5f.em), Arrangement.spacedBy(0.3f.em)) {
                if (!LocalTv.current) Act(t.session("share.copyLink"), onCopy, enabled = !waiting, small = true)
                more()
            }
        }
    }
}

/** Quelqu'un attend une réponse : elle se donne ici. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Request(name: String, detail: String, title: String, busy: Boolean, accept: () -> Unit, waiting: Boolean = busy, no: String = texts().session("common.decline"), refuse: (() -> Unit)?) {
    val t = texts()
    val p = LocalCristal.current
    Column(Modifier.fillMaxWidth().padding(bottom = 0.9f.em).ground(Color(0x1FE3EDF0), CutShape(8.dp)).drawBehind { drawRect(p.accent, size = Size(2.dp.toPx(), size.height)) }.padding(horizontal = 0.8f.em, vertical = 0.7f.em)) {
        KText(title, KnStyle.body(LocalEm.current, 600, 1.25f), color = Glass.text, shaded = false)
        if (detail.isNotEmpty()) Note(detail, size = 0.87f)
        FlowRow(Modifier.padding(top = 0.5f.em), Arrangement.spacedBy(0.4f.em)) {
            Act(t.session("common.accept"), accept, primary = true, enabled = !busy, small = true)
            if (refuse != null) Act(no, refuse, enabled = !waiting, small = true)
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Guest(ui: SessionUi, g: ShareGuest) {
    val t = texts()
    val frozen = LocalFrozen.current != null
    val now by produceState(System.currentTimeMillis() / 1000) { while (!frozen) { delay(15_000); value = System.currentTimeMillis() / 1000 } }
    Column(Modifier.fillMaxWidth().padding(top = 0.5f.em)) {
        KText(guestLabel(g), KnStyle.body(LocalEm.current, 560), color = Glass.text, shaded = false)
        Note(listOfNotNull(appLabel(g.app), if (g.away) stringResource(R.string.share_away) else null, g.ownImageLabel, sinceLabel(g.since, now)).joinToString(" · "), size = 0.88f)
        FlowRow(Modifier.padding(top = 0.5f.em), Arrangement.spacedBy(0.4f.em), Arrangement.spacedBy(0.4f.em)) {
            Pill(t.session("share.controllers"), g.role.pads, !ui.shareBusy) { ui.actions.shareSetPads(g, !g.role.pads) }
            Pill(t.session("share.keyboardAndMouse"), g.role.keyboardMouse, !ui.shareBusy) { ui.actions.shareSetKeyboardMouse(g, !g.role.keyboardMouse) }
            Act(t.session("share.remove"), { ui.actions.shareRemove(g) }, bare = true, enabled = !ui.shareBusy)
        }
    }
}

/** Un droit, donné ou repris d'un toucher. */
@Composable
internal fun Pill(title: String, on: Boolean, enabled: Boolean = true, go: () -> Unit) = Command(go, radius = 7.dp, fill = if (on) Glass.marker else Color.Transparent, line = if (on) Color.Unspecified else Glass.line, enabled = enabled, selected = on) {
    Box(Modifier.padding(horizontal = 0.85f.em, vertical = if (LocalTv.current) 14.dp else 11.dp), Alignment.Center) { KText(title, KnStyle.body(LocalEm.current * 0.92f, 560), color = ink(if (on) Color.White else Glass.soft), maxLines = 1, shaded = false, fit = true) }
}

@Composable
private fun Lend(ui: SessionUi) {
    val t = texts()
    val view by ui.state.lend.collectAsState()
    if (!ui.lendUsable) return Note(lendUnavailableText(ui.lendAvailable).orEmpty())
    val code = view?.code
    Column {
        view?.requests.orEmpty().forEach { r ->
            Request(r.name, listOfNotNull(appLabel(r.app), if (r.away) stringResource(R.string.share_away) else null, stringResource(R.string.lend_accept_closes)).joinToString(" · "), if (r.slot) t.settings("lend.sTimeSlot", "a" to r.name) + ". " + lendSlotText(ui, r.id) else stringResource(R.string.lend_request_wants, r.name), ui.lendBusy, { ui.actions.lendAnswer(r, true) }, no = if (r.slot) t.settings("lend.notThisTime") else t.session("common.decline"), refuse = { ui.actions.lendAnswer(r, false) })
        }
        if (code == null) {
            Note(t.session("lend.yourFriendPlaysAloneOn"), Modifier.padding(bottom = 0.7f.em), 1f)
            Line(t.session("lend.duration"), under = true, first = true) { Segments(t.session("lend.duration"), LendDuration.entries.map { it to durationLabel(it) }, ui.lendDuration ?: view?.proposed ?: LendDuration.DEFAULT) { ui.lendDuration = it } }
            Line(t.session("lend.steamAccount"), under = true, first = true) { Segments(t.session("lend.steamAccount"), LendSteam.entries.map { it to steamLabel(it) }, ui.lendSteam) { ui.lendSteam = it } }
            if (ui.lendWarning && ui.lendWarningText.isNotEmpty()) Note(ui.lendWarningText, Modifier.padding(top = (if (LocalTv.current) 0.8f else 0.5f).em, bottom = (if (LocalTv.current) 0.2f else 0.5f).em), 0.88f)
            Act(t.session("share.createACode"), { ui.actions.lendCreateCode() }, primary = true, enabled = !ui.lendBusy)
        } else {
            CodeBlock(code.codeText, code.link, code.web, t.session("lend.forOneSessionValidFor"), relayPhase(code.code, code.relay, RelayWait.lend), ui.lendCopy, stringResource(R.string.lend_qr_label), { ui.actions.lendCopyLink() }) {
                Act(t.session("lend.cancelCode"), { ui.actions.lendCancelCode() }, bare = true, enabled = !ui.lendBusy)
            }
            Note(t.session("lend.yourFriendPlaysAloneOn"), size = 1f)
        }
        Trouble(ui.lendError)
    }
}

@Composable
private fun Record(ui: SessionUi) {
    val t = texts()
    val r by ui.state.recording.collectAsState()
    val on = r?.active == true
    Column {
        Note(t.session("recording.thePictureAndSoundGo"), Modifier.padding(bottom = 0.7f.em), 1f)
        if (on) {
            Row(Modifier.padding(bottom = 0.6f.em), Arrangement.spacedBy(0.5f.em), Alignment.CenterVertically) {
                Sign(Signs.dot, 1.3f, LocalCristal.current.bad, filled = true)
                KText(recordingTime(ui), KnStyle.mono(LocalEm.current * 1.9f, tracking = -0.035f), color = Color.White, shaded = false)
            }
            Act(t.session("recording.stopRecording"), { ui.actions.record() })
        } else if (r?.available == true && r?.allowed != false) Act(t.session("recording.record"), { ui.actions.record() }, icon = Signs.dot, primary = true)
        else Note(r?.texts?.disabled?.takeIf { it.isNotBlank() } ?: t.session("recording.pyrowaveAndAv1CantBe"))
    }
}

/** « 02:14 », qui avance chaque seconde. */
@Composable
internal fun recordingTime(ui: SessionUi): String {
    val r by ui.state.recording.collectAsState()
    val frozen = LocalFrozen.current != null
    val now by produceState(ui.state.clockMs(), r?.active) { while (!frozen && r?.active == true) { delay(1000); value = ui.state.clockMs() } }
    val s = r?.let { it.elapsed + ((now - it.receivedAt).coerceAtLeast(0) / 1000) } ?: 0
    return if (s >= 3600) "%d:%02d:%02d".format(s / 3600, s / 60 % 60, s % 60) else "%02d:%02d".format(s / 60, s % 60)
}
