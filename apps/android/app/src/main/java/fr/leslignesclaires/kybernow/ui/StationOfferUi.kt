package fr.leslignesclaires.kybernow.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.StationBanner
import fr.leslignesclaires.kybernow.core.StationOffer
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.Dialog
import fr.leslignesclaires.kybernow.ui.cristal.Dot
import fr.leslignesclaires.kybernow.ui.cristal.Form
import fr.leslignesclaires.kybernow.ui.cristal.JourneyAct
import fr.leslignesclaires.kybernow.ui.cristal.KButton
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.Scale
import fr.leslignesclaires.kybernow.ui.cristal.TvButton
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.start.Waits

/*
 * Mise à jour des Stations proposée par l'app (docs/link-ui.md, « Mise à jour des Stations ») : l'avis après une mise à jour
 * de l'app, et quand le bandeau de l'accueil en parle ([fr.leslignesclaires.kybernow.ui.home.HomeFacts]). « Mettre à jour »
 * suit le flux des réglages ([AppModel.station]) : mêmes confirmation, suivi et textes d'échec.
 */

/** Le texte d'un échec de la Station (rubrique Station des réglages, repris par le bandeau et l'avis). */
@Composable
fun stationFailureText(task: StationTask.Failed, version: String?): String = when (task.reason) {
    StationFailure.TOO_SOON -> stringResource(R.string.station_too_soon)
    StationFailure.TOO_OLD -> stringResource(R.string.station_too_old)
    StationFailure.REQUIRES_SETUP -> stringResource(R.string.station_requires_setup, task.version ?: version ?: "")
    StationFailure.NOT_BACK -> stringResource(R.string.station_not_back)
    StationFailure.UPDATE_FAILED -> stringResource(R.string.station_update_failed)
    StationFailure.OTHER -> task.message.replaceFirstChar { it.uppercase() }
}

/** « {appareil} est connecté » (ou « Un appareil est connecté »). */
@Composable
private fun inSessionTitle(task: StationTask.Confirm): String =
    task.device?.let { stringResource(R.string.station_in_session, it) } ?: stringResource(R.string.station_in_session_unknown)

/** Le bandeau de l'accueil a-t-il une mise à jour de Station à montrer ? Celui du compte attend qu'il n'y en ait plus. */
fun stationBannerVisible(offer: StationOffer?, task: StationTask?, mine: Boolean): Boolean {
    val banner = offer?.banner ?: StationBanner.None
    return when {
        task is StationTask.Done -> false
        task is StationTask.Working && task.action == StationAction.UPDATE || banner == StationBanner.Installing && task !is StationTask.Working -> true
        mine && task is StationTask.Confirm && task.action == StationAction.UPDATE -> true
        mine && task is StationTask.Failed -> true
        banner is StationBanner.Update || banner is StationBanner.Setup || banner is StationBanner.Away -> true
        else -> false
    }
}

// MARK: - L'avis après une mise à jour de l'app

/** Ce que l'avis demande à l'app : « Mettre à jour » d'une ligne ([update], `true` : « quand même »), « Tout mettre à jour », « Plus tard » ou « Fermer ». */
class StationNoticeActions(val update: (id: String, force: Boolean) -> Unit, val updateAll: () -> Unit, val close: () -> Unit)

/**
 * L'avis : une Station ou plusieurs, une ligne par ordinateur. Quand tout est à jour, « Plus tard » devient « Fermer ».
 * Nul : rien à dire (la fenêtre se referme). Retour : « Plus tard ».
 */
@Composable
fun StationNoticePanel(notice: StationNotice?, tasks: Map<String, StationTask>, actions: StationNoticeActions) = BoxWithConstraints(Modifier.fillMaxSize()) {
    var last by remember { mutableStateOf(notice) }
    if (notice != null) last = notice
    val n = last ?: return@BoxWithConstraints
    val one = n.entries.singleOrNull()
    val task = one?.let { tasks[it.id] }
    val done = n.allDone || one != null && one.id in n.updated
    val later = JourneyAct(stringResource(if (done) R.string.session_close else R.string.station_offer_later), if (done) Kind.Primary else Kind.Outline, go = actions.close)
    val go = when {
        done || task is StationTask.Working -> null
        one == null -> JourneyAct(stringResource(R.string.station_notice_update_all), Kind.Primary, first = true, go = actions.updateAll)
        task is StationTask.Confirm -> JourneyAct(stringResource(R.string.station_update_anyway), Kind.Primary) { actions.update(one.id, true) }
        else -> JourneyAct(stringResource(R.string.station_update), Kind.Primary) { actions.update(one.id, false) }
    }
    Dialog(
        notice != null, if (one != null) stringResource(R.string.station_notice_title_one, one.name) else stringResource(R.string.station_notice_title_many), actions.close, Form.of(maxWidth, maxHeight, LocalTv.current),
        lead = if (one != null) stringResource(R.string.station_notice_body_one, n.app) else stringResource(R.string.station_notice_body_many, n.app), acts = listOfNotNull(go, later),
        bottom = WindowInsets.safeDrawing.asPaddingValues().calculateBottomPadding(),
        body = if (one != null && task == null && !done) null else ({
            if (one != null) State(task, one.version, done)
            else Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(if (LocalTv.current) 20.dp else 12.dp)) { n.entries.forEach { e -> Line(e, tasks[e.id], e.id in n.updated) { force -> actions.update(e.id, force) } } }
        }),
    )
}

/** Où en est la mise à jour d'une Station : le voyant et sa phrase. */
@Composable
private fun State(task: StationTask?, version: String, done: Boolean) = when {
    done -> Waits(stringResource(R.string.station_up_to_date), dot = Dot.On)
    task is StationTask.Working -> Waits(stringResource(R.string.station_notice_updating))
    task is StationTask.Confirm -> Waits(inSessionTitle(task), note = stringResource(R.string.station_in_session_update), dot = Dot.Warning)
    task is StationTask.Failed -> Waits(stationFailureText(task, version), dot = Dot.Warning)
    else -> KText(stringResource(R.string.station_notice_version, version), KnStyle.body(if (LocalTv.current) 26f else 15f), color = LocalCristal.current.muted)
}

/** Un ordinateur de l'avis : son nom, où il en est, et « Mettre à jour » ; dessous quand la place manque. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Line(e: NoticeEntry, task: StationTask?, done: Boolean, update: (Boolean) -> Unit) {
    val p = LocalCristal.current
    val tv = LocalTv.current
    FlowRow(Modifier.fillMaxWidth().ground(p.relief, CutShape(if (tv) 18.dp else 12.dp), p.line).padding(horizontal = if (tv) 28.dp else 14.dp, vertical = if (tv) 18.dp else 11.dp), Arrangement.spacedBy(16.dp), Arrangement.spacedBy(8.dp), itemVerticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f).widthIn(min = if (tv) 420.dp else 180.dp)) { KText(e.name, KnStyle.body(if (tv) 30f else 16.5f, 620)); State(task, e.version, done) }
        if (!done && task !is StationTask.Working) {
            val force = task is StationTask.Confirm
            val title = stringResource(if (force) R.string.station_update_anyway else R.string.station_offer_update)
            if (tv) TvButton(title, { update(force) }, label = "$title, ${e.name}") else KButton(title, { update(force) }, scale = Scale.Small, label = "$title, ${e.name}")
        }
    }
}
