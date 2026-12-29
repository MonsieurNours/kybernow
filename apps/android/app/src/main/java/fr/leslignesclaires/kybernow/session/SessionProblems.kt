package fr.leslignesclaires.kybernow.session

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.res.stringResource
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.Core
import fr.leslignesclaires.kybernow.core.HostInfo
import fr.leslignesclaires.kybernow.core.RelayFailure
import fr.leslignesclaires.kybernow.core.Reply
import fr.leslignesclaires.kybernow.ui.connection.Problem
import fr.leslignesclaires.kybernow.ui.connection.Problems
import fr.leslignesclaires.kybernow.ui.cristal.Dot
import fr.leslignesclaires.kybernow.ui.cristal.JourneyAct
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.Who
import fr.leslignesclaires.kybernow.ui.cristal.texts

/** Ce qu'une page d'échec propose, une fois l'ordinateur interrogé. */
enum class Diagnosis { UNKNOWN, SILENT, ASLEEP, PASSWORD, REINSTALLED, OFFLINE, AWAY, REMOTE_OFF }

/**
 * Pourquoi la session n'est pas là, d'après la réponse de l'ordinateur juste après l'échec. [wakes] : on sait le
 * réveiller ; [online] : cet appareil est relié à un réseau ; [local] : l'ordinateur n'est joignable que sur son réseau, et
 * aucun compte n'y changerait rien. Une réponse qu'on ne connaît pas garde la phrase du cœur.
 */
fun diagnose(reply: Reply<HostInfo>, wakes: Boolean, online: Boolean = true, local: Boolean = false): Diagnosis = when (reply) {
    is Reply.Ok -> Diagnosis.UNKNOWN
    is Reply.Failed -> when {
        !online -> Diagnosis.OFFLINE
        reply.unauthorized -> Diagnosis.PASSWORD
        reply.certificateChanged -> Diagnosis.REINSTALLED
        reply.code == RelayFailure.ACCESS_OFF.code -> Diagnosis.REMOTE_OFF
        reply.code == RelayFailure.STATION_OFFLINE.code || reply.code == UNREACHABLE -> if (wakes) Diagnosis.ASLEEP else if (local) Diagnosis.AWAY else Diagnosis.SILENT
        else -> Diagnosis.UNKNOWN
    }
}

/** Personne n'a répondu à cette adresse (docs du pont, `Reply`). */
private const val UNREACHABLE = 1

/** Ce que la page demande à l'activité. */
class ProblemActions(val home: () -> Unit, val again: () -> Unit, val join: () -> Unit = {}, val password: () -> Unit = {}, val compare: () -> Unit = {}, val wake: () -> Unit = {}, val account: () -> Unit = {})

/** L'état de la page d'échec : [diagnosis] arrive après la réponse de l'ordinateur. */
class ProblemState { var diagnosis by mutableStateOf(Diagnosis.UNKNOWN); var restarted = false }

/**
 * La page d'une session qui n'aboutit pas ou qui s'arrête : ce que l'on sait tout de suite, puis ce que l'ordinateur en
 * dit. Les phrases du cœur (fin d'un partage, d'un prêt, refus du relais) sont montrées telles quelles.
 */
@Composable
fun sessionProblem(ui: SessionUi, e: Ended, s: ProblemState, a: ProblemActions): Problem {
    val t = texts()
    val name = ui.computerName
    val p = Problems(t, name, a.home)
    // L'écran ou le son de l'ordinateur n'ont pas pu être remis : dit avec la raison.
    val left = if (e.displayRestored == false || e.audioRestored == false) stringResource(R.string.session_not_restored) else ""
    val reason = listOf(sentence(e.error.orEmpty()), left).filter { it.isNotBlank() }.joinToString(" ")
    val seen = ui.state.firstImageAt.get() != 0L
    if (ui.borrower && ui.state.idleEnd == null) return borrowProblem(ui, e, a)
    // Fermée faute d'activité : ce n'est pas une panne, « Revenir » refait la même connexion.
    ui.state.idleEnd?.let { x -> return p.ended(x.text, "", x.comeBack?.takeIf { !ui.guest }?.let { JourneyAct(it, Kind.Primary, go = a.again) }) }
    ui.state.shareEndText?.let { return p.ended(it, "", JourneyAct(t.link("home.join"), Kind.Primary, go = a.join)) }
    if (ui.guest) return p.failed(stringResource(if (seen) R.string.session_ended_title else R.string.session_failed), reason, null)
    if (e.error == Core.relayErrorText(RelayFailure.ACCESS_OFF.code, name)) return p.remoteOff()
    if (seen) return p.stopped(reason, a.again)
    // Relancée sans succès : la raison du cœur d'abord (un format que cet appareil n'affiche pas ne se répare pas sur l'ordinateur).
    if (s.restarted) return if (reason.isBlank()) p.noPicture(a.again) else p.failed(t.link("errors.noPicture.title"), reason, a.again)
    return when (s.diagnosis) {
        Diagnosis.SILENT -> p.silent(a.again)
        Diagnosis.OFFLINE -> p.offline(a.again)
        Diagnosis.AWAY -> p.away(a.account)
        Diagnosis.REMOTE_OFF -> p.remoteOff()
        Diagnosis.ASLEEP -> p.asleep(a.wake)
        Diagnosis.PASSWORD -> Problem(Who(name), t.link("errors.password.title"), t.link("start.passwordChanged.noLongerAcceptsTheOne", "n" to name), acts = listOf(JourneyAct(t.link("errors.password.action"), Kind.Primary, go = a.password), JourneyAct(t.link("start.common.backToHome"), go = a.home)))
        Diagnosis.REINSTALLED -> Problem(Who(name), t.link("start.reinstalled.thisDeviceNoLongerRecognises", "n" to name), t.link("start.reinstalled.thatsNormalIfYouReinstalled"), acts = listOf(JourneyAct(t.link("start.reinstalled.compareBeforeAndNow"), Kind.Primary, go = a.compare), JourneyAct(t.link("start.common.backToHome"), go = a.home)))
        Diagnosis.UNKNOWN -> p.failed(stringResource(R.string.session_failed), reason, a.again)
    }
}

/** Un emprunt : sa fin, ou « Revenir » pendant quinze minutes. */
@Composable
private fun borrowProblem(ui: SessionUi, e: Ended, a: ProblemActions): Problem {
    val t = texts()
    val home = JourneyAct(t.link("start.common.backToHome"), go = a.home)
    val over = ui.state.lendEnd != null
    val seen = ui.state.firstImageAt.get() != 0L
    val text = e.error.orEmpty()
    if (over) return Problem(Who(ui.computerName, Dot.Off), text.trimEnd('.'), acts = listOf(home.copy(kind = Kind.Primary)))
    val back = ui.comeBack
    val title = stringResource(if (seen) R.string.session_ended_title else R.string.session_failed)
    return when (back?.step) {
        ComeBack.Step.WAITING -> Problem(Who(ui.computerName, Dot.Waiting), stringResource(R.string.lend_waiting, ui.lender), stringResource(R.string.lend_come_back_hint), acts = listOf(JourneyAct(t.link("start.common.cancel")) { ui.actions.comeBackCancel() }))
        ComeBack.Step.WORKING -> Problem(Who(ui.computerName, Dot.Waiting), title, stringResource(R.string.lend_come_back_hint), acts = listOf(JourneyAct(stringResource(R.string.lend_preparing), Kind.Primary, enabled = false) {}, home))
        else -> Problem(
            Who(ui.computerName), title, listOf(back?.message.orEmpty().ifBlank { sentence(text) }, stringResource(R.string.lend_come_back_hint)).filter { it.isNotBlank() }.joinToString(" "),
            acts = listOf(JourneyAct(stringResource(R.string.lend_come_back), Kind.Primary) { ui.actions.comeBack() }, home), journal = true,
        )
    }
}
