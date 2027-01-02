package fr.leslignesclaires.kybernow.session

import android.os.SystemClock
import androidx.compose.runtime.produceState
import fr.leslignesclaires.kybernow.core.Lend
import fr.leslignesclaires.kybernow.ui.home.duration
import kotlinx.coroutines.delay
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.res.stringResource
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.Core
import fr.leslignesclaires.kybernow.core.HostInfo
import fr.leslignesclaires.kybernow.core.Near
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
 * réveiller ; [online] : cet appareil est relié à un réseau ; [elsewhere] : il est, sûrement, sur un autre réseau que
 * l'ordinateur, et aucun compte ne le relie ([otherNetwork]). Dans le doute, l'ordinateur ne répond pas, sans dire pourquoi.
 * Une réponse qu'on ne connaît pas garde la phrase du cœur.
 */
fun diagnose(reply: Reply<HostInfo>, wakes: Boolean, online: Boolean = true, elsewhere: Boolean = false): Diagnosis = when (reply) {
    is Reply.Ok -> Diagnosis.UNKNOWN
    is Reply.Failed -> when {
        !online -> Diagnosis.OFFLINE
        reply.unauthorized -> Diagnosis.PASSWORD
        reply.certificateChanged -> Diagnosis.REINSTALLED
        reply.code == RelayFailure.ACCESS_OFF.code -> Diagnosis.REMOTE_OFF
        reply.code == RelayFailure.STATION_OFFLINE.code || reply.code == UNREACHABLE -> if (elsewhere) Diagnosis.AWAY else if (wakes) Diagnosis.ASLEEP else Diagnosis.SILENT
        else -> Diagnosis.UNKNOWN
    }
}

/**
 * L'ordinateur est-il sûrement sur un autre réseau ? Son adresse est celle d'un réseau privé (« 192.168.1.24 »), et aucun
 * réseau de cet appareil ne la contient. [mine] : les adresses de l'appareil et la taille de leur réseau ; [vpn] : un VPN peut
 * mener partout, on ne sait plus. Une adresse qu'on ne sait pas lire, un nom ou une IPv6 ne prouvent rien.
 */
fun otherNetwork(address: String, mine: List<Pair<String, Int>>, vpn: Boolean): Boolean {
    fun number(a: String): Long? = a.split('.').takeIf { it.size == 4 }?.map { it.toIntOrNull()?.takeIf { n -> n in 0..255 } ?: return null }?.fold(0L) { n, b -> n * 256 + b }
    val his = number(address) ?: return false
    val home = his shr 24 == 10L || his shr 20 == 0xAC1L || his shr 16 == 0xC0A8L
    val ours = mine.mapNotNull { (a, bits) -> number(a)?.let { it to bits } }
    return home && !vpn && ours.isNotEmpty() && ours.none { (a, bits) -> a shr (32 - bits) == his shr (32 - bits) }
}

/** Personne n'a répondu à cette adresse (docs du pont, `Reply`). */
private const val UNREACHABLE = 1

/** Ce que la page demande à l'activité. */
class ProblemActions(val home: () -> Unit, val again: () -> Unit, val join: () -> Unit = {}, val password: () -> Unit = {}, val compare: () -> Unit = {}, val wake: () -> Unit = {}, val account: () -> Unit = {}, val bring: () -> Unit = {})

private val none = kotlinx.coroutines.flow.MutableStateFlow(emptyMap<String, fr.leslignesclaires.kybernow.core.NearSession>())

/** L'état de la page d'échec : [diagnosis] arrive après la réponse de l'ordinateur. */
class ProblemState { var diagnosis by mutableStateOf(Diagnosis.UNKNOWN); var restarted = false; /** Fermée par un autre appareil, ou depuis Admin. */ var elsewhere = false }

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
    // Partie sur un autre appareil (et le titre le suit, si elle repart), ou pas venue d'un autre : rien ne s'est arrêté (docs/envoyer.md).
    ui.state.moved?.let { to ->
        val here by (ui.near?.center?.sessions ?: none).collectAsState()
        // L'autre ne répond plus : il n'y a personne à qui demander.
        val there = here[ui.near?.computer]
        val asks = there != null
        return p.ended(t.session("continueOn.theSessionContinuesOn", "n" to (there?.device ?: to)), Near.word("moved_text", "computer" to name), JourneyAct(if (asks) Near.word("bring") else t.session("openElsewhere.takeBackControl"), Kind.Primary, go = if (asks) a.bring else a.again))
    }
    ui.state.notPassed?.let { return p.ended(Near.word("on_hold"), it, JourneyAct(t.session("openElsewhere.takeBackControl"), Kind.Primary, go = a.again)) }
    // Fermée faute d'activité : ce n'est pas une panne, « Revenir » refait la même connexion.
    ui.state.idleEnd?.let { x -> return p.ended(x.text, "", x.comeBack?.takeIf { !ui.guest }?.let { JourneyAct(it, Kind.Primary, go = a.again) }) }
    ui.state.shareEndText?.let { return p.ended(it, "", JourneyAct(t.link("home.join"), Kind.Primary, go = a.join)) }
    if (s.elsewhere) return Problem(
        Who(name, Dot.Off), t.session("openElsewhere.theSessionOnHasEnded", "n" to name), t.session("openElsewhere.anotherDeviceTookOverOr"),
        acts = listOf(JourneyAct(t.session("openElsewhere.takeBackControl"), Kind.Primary, go = a.again), JourneyAct(t.link("start.common.backToHome"), go = a.home)),
    )
    if (ui.guest) return p.failed(failedTitle(ui, seen), reason, null)
    if (e.error == Core.relayErrorText(RelayFailure.ACCESS_OFF.code, name)) return p.remoteOff()
    if (seen) return p.stopped(reason, a.again)
    // Relancée sans succès : la raison du cœur d'abord (un format que cet appareil n'affiche pas ne se répare pas sur l'ordinateur).
    if (s.restarted) return if (reason.isBlank()) p.noPicture(a.again) else p.failed(t.link("errors.noPicture.title"), reason, a.again)
    // Joint, mais rien à montrer : la phrase du cœur dit quoi essayer (« Essayez un autre format… »), l'ordinateur n'a rien à ajouter.
    if (ui.state.awaitingImage && reason.isNotBlank()) return p.failed(failedTitle(ui, false), reason, a.again)
    return when (s.diagnosis) {
        Diagnosis.SILENT -> p.silent(a.again)
        Diagnosis.OFFLINE -> p.offline(a.again)
        Diagnosis.AWAY -> p.away(a.again, a.account)
        Diagnosis.REMOTE_OFF -> p.remoteOff()
        Diagnosis.ASLEEP -> p.asleep(a.again, a.wake)
        Diagnosis.PASSWORD -> Problem(Who(name), t.link("errors.password.title"), t.link("start.passwordChanged.noLongerAcceptsTheOne", "n" to name), acts = listOf(JourneyAct(t.link("errors.password.action"), Kind.Primary, go = a.password), JourneyAct(t.link("start.common.backToHome"), go = a.home)))
        Diagnosis.REINSTALLED -> Problem(Who(name), t.link("start.reinstalled.thisDeviceNoLongerRecognises", "n" to name), t.link("start.reinstalled.thatsNormalIfYouReinstalled"), acts = listOf(JourneyAct(t.link("start.reinstalled.compareBeforeAndNow"), Kind.Primary, go = a.compare), JourneyAct(t.link("start.common.backToHome"), go = a.home)))
        Diagnosis.UNKNOWN -> p.failed(stringResource(R.string.session_failed), reason, a.again)
    }
}

/** « L'image n'arrive pas » dès qu'on l'attendait ; avant, « La connexion a échoué ». */
@Composable
private fun failedTitle(ui: SessionUi, seen: Boolean) = if (seen) stringResource(R.string.session_ended_title) else if (ui.state.awaitingImage) texts().link("errors.noPicture.title") else stringResource(R.string.session_failed)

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
    // L'image était là : la connexion s'est coupée, et le prêt tient encore (on le redemande), jusqu'au bout du quart d'heure.
    val title = if (seen) t.settings("lend.theConnectionDropped").trimEnd('.') else failedTitle(ui, seen)
    if (ui.comeBackOver) return Problem(Who(ui.computerName, Dot.Off), stringResource(R.string.lend_end_over).trimEnd('.'), acts = listOf(home.copy(kind = Kind.Primary)))
    val hint = if (seen && ui.comeBackUntil > 0) t.settings("lend.theComputerWillWaitFor", "t" to duration(Lend.roundUpToMinute(remaining(ui.comeBackUntil)))) else stringResource(R.string.lend_come_back_hint)
    return when (back?.step) {
        ComeBack.Step.WAITING -> Problem(Who(ui.computerName, Dot.Waiting), stringResource(R.string.lend_waiting, ui.lender), stringResource(R.string.lend_come_back_hint), acts = listOf(JourneyAct(t.link("start.common.cancel")) { ui.actions.comeBackCancel() }))
        ComeBack.Step.WORKING -> Problem(Who(ui.computerName, Dot.Waiting), title, hint, acts = listOf(JourneyAct(stringResource(R.string.lend_preparing), Kind.Primary, enabled = false) {}, home))
        else -> Problem(
            Who(ui.computerName), title, listOf(back?.message.orEmpty().ifBlank { sentence(text) }, hint).filter { it.isNotBlank() }.joinToString(" "),
            acts = listOf(JourneyAct(stringResource(R.string.lend_come_back), Kind.Primary) { ui.actions.comeBack() }, home), journal = true,
        )
    }
}

/** Les secondes qui restent jusqu'à [until] (`elapsedRealtime`), relues toutes les dix secondes. */
@Composable
private fun remaining(until: Long): Long {
    fun left() = ((until - SystemClock.elapsedRealtime()) / 1000).coerceAtLeast(0)
    val now by produceState(left(), until) { while (true) { delay(10_000); value = left() } }
    return now
}
