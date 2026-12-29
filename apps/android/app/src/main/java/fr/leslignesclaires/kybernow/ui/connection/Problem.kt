package fr.leslignesclaires.kybernow.ui.connection

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.Checks
import fr.leslignesclaires.kybernow.ui.cristal.Dot
import fr.leslignesclaires.kybernow.ui.cristal.Form
import fr.leslignesclaires.kybernow.ui.cristal.Journey
import fr.leslignesclaires.kybernow.ui.cristal.JourneyAct
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.Texts
import fr.leslignesclaires.kybernow.ui.cristal.Who
import fr.leslignesclaires.kybernow.ui.cristal.texts

/** Une connexion qui n'aboutit pas, ou une session qui s'arrête : ce qui se passe, et quoi faire. */
@Immutable data class Problem(val who: Who, val title: String, val lead: String = "", val checks: List<String> = emptyList(), val acts: List<JourneyAct>, val journal: Boolean = false)

/** Un nom du moteur entre parenthèses (« ControlPlaneTimeout ») : il va au journal, il n'explique rien à personne. */
private val CODE = Regex("""\((?:[A-Z][a-z0-9]+){2,}""")

/** Les pages d'échec, mot pour mot celles des maquettes. [home] : « Revenir à l'accueil ». */
class Problems(private val t: Texts, private val name: String, private val home: () -> Unit) {
    private fun s(k: String, vararg v: Pair<String, String>) = t.link("start.$k", *v)
    private val back = JourneyAct(s("common.backToHome"), go = home)
    private val who = Who(name)
    private fun main(title: String, icon: String? = null, go: () -> Unit) = JourneyAct(title, Kind.Primary, icon, go = go)

    /** L'ordinateur n'a rien répondu. */
    fun silent(again: () -> Unit) = Problem(
        who, t.link("errors.silent.title"), s("noAnswer.hasntSentAnythingBackFor", "n" to name),
        listOf(s("noAnswer.itsOnAndSignedIn"), s("noAnswer.theStationIconIsNext"), s("noAnswer.thisDeviceAndTheComputer")), listOf(main(s("common.tryAgain"), go = again), back), true,
    )

    /** Éteint ou en veille, et l'on sait le réveiller. */
    fun asleep(again: () -> Unit, wake: () -> Unit) = Problem(who, t.link("errors.asleep.title"), t.link("errors.asleep.text"), acts = listOf(main(s("asleep.wake"), Icons.power, wake), JourneyAct(s("common.tryAgain"), go = again), back), journal = true)

    /** Il répond, mais l'image n'arrive pas. */
    fun noPicture(again: () -> Unit) = Problem(
        who, s("noPicture.thePictureIsntComingThrough"), s("noPicture.theStationRestartedButThat"),
        listOf(s("noPicture.restartTheComputerIfYoure"), s("noPicture.checkThatItsGraphicsDriver")), listOf(main(s("common.tryAgain"), go = again), back), true,
    )

    /** L'accès de cet appareil a été retiré dans Admin. */
    fun revoked(ask: () -> Unit) = Problem(who, t.link("errors.revoked.title"), t.link("errors.revoked.text"), acts = listOf(main(s("passwordChanged.askForAccessWithA"), go = ask), back))

    /** L'accès hors de chez vous est coupé dans Admin. */
    fun remoteOff() = Problem(who, t.link("errors.remoteOff.title"), t.link("errors.remoteOff.text"), acts = listOf(main(s("common.backToHome"), go = home)))

    /** Sur un autre réseau, sans compte pour le joindre. */
    fun away(again: () -> Unit, account: () -> Unit) = Problem(who, t.link("errors.away.title"), t.link("errors.away.text"), acts = listOf(main(t.link("errors.away.action"), go = account), JourneyAct(s("common.tryAgain"), go = again), back), journal = true)

    fun offline(again: () -> Unit) = Problem(who, t.link("errors.network.title"), t.link("errors.network.text"), acts = listOf(main(s("common.tryAgain"), go = again), back))

    /** La session s'est arrêtée après l'image. [reason] : ce que le cœur en dit. */
    fun stopped(reason: String, again: () -> Unit) = Problem(who, s("sessionStopped.theSessionStopped"), reason.takeIf { it.isNotEmpty() && !CODE.containsMatchIn(it) } ?: s("sessionStopped.hasntAnsweredFor20Seconds", "n" to name), acts = listOf(main(s("sessionStopped.resume"), go = again), back), journal = true)

    /** Un échec dont le cœur dit la raison lui-même. */
    fun failed(title: String, reason: String, again: (() -> Unit)?) = Problem(who, title, reason, acts = listOfNotNull(again?.let { main(s("common.tryAgain"), go = it) }, back), journal = true)

    /** Une fin voulue par quelqu'un d'autre : sa phrase, et la suite. */
    fun ended(sentence: String, lead: String, first: JourneyAct?) = Problem(Who(name, Dot.Off), sentence.trimEnd('.'), lead, acts = listOfNotNull(first, if (first == null) JourneyAct(s("common.backToHome"), Kind.Primary, go = home) else back))
}

@Composable
fun ProblemPage(p: Problem, form: Form, modifier: Modifier = Modifier, journal: () -> Unit = {}, top: Dp = 0.dp, bottom: Dp = 0.dp, start: Dp = 0.dp, width: Dp = 0.dp) {
    val t = texts()
    Journey(
        form, p.title, modifier, p.who, p.lead, acts = p.acts, foot = if (p.journal) t.link("start.common.sendTheLog") to journal else null, top = top, bottom = bottom, start = start, width = width,
        body = if (p.checks.isEmpty()) null else ({ Checks(t.link("start.failed.thingsToCheck"), p.checks, form == Form.Tv) }),
    )
}
