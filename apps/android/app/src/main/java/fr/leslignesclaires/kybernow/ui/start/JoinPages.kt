package fr.leslignesclaires.kybernow.ui.start

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.error
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.Invite
import fr.leslignesclaires.kybernow.core.ShareLink
import fr.leslignesclaires.kybernow.core.ShareQuality
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.ChoiceRow
import fr.leslignesclaires.kybernow.ui.cristal.Form
import fr.leslignesclaires.kybernow.ui.cristal.Journey
import fr.leslignesclaires.kybernow.ui.cristal.JourneyAct
import fr.leslignesclaires.kybernow.ui.cristal.JourneyBlock
import fr.leslignesclaires.kybernow.ui.cristal.JourneyField
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.TvButton
import fr.leslignesclaires.kybernow.ui.cristal.TvLook
import fr.leslignesclaires.kybernow.ui.cristal.textWidth
import fr.leslignesclaires.kybernow.ui.cristal.texts
import fr.leslignesclaires.kybernow.ui.home.HomeBlock
import kotlinx.coroutines.delay

/** Ce que « Rejoindre » attend : rien, le partage cherché, l'accord de l'hôte, ou l'ordinateur prêté qui se prépare. */
enum class JoinWait { NONE, SEARCHING, HOST, PREPARING }

/**
 * « Rejoindre avec un code » : six cases, le prénom, la qualité de l'image. Le clavier d'Android au toucher, un pavé à la
 * télé. [link] : un lien ou un QR code a donné l'ordinateur et le code ; on dit où il mène, et rien ne part avant « Rejoindre ».
 */
@Composable
fun JoinPage(
    block: HomeBlock?, link: ShareLink?, name: String, quality: ShareQuality, wait: JoinWait, error: String?, scan: (() -> Unit)?, back: () -> Unit,
    join: (String, String, ShareQuality) -> Unit, waitingFor: String? = null, cancel: () -> Unit = {}, typed: String = "",
) {
    val t = texts()
    fun s(k: String, vararg v: Pair<String, String>) = t.link("start.join.$k", *v)
    var code by remember(link) { mutableStateOf(link?.code ?: typed) }
    var who by remember(name) { mutableStateOf(name) }
    var how by remember(quality) { mutableStateOf(quality) }
    if (wait == JoinWait.HOST) return AskedPage(block, who, waitingFor, cancel)
    val busy = wait != JoinWait.NONE
    val ready = code.length == 6 && !busy
    val go = { if (ready) join(code, who, how) }
    val action = if (wait == JoinWait.PREPARING) stringResource(R.string.lend_preparing) else s("join")
    StartPage(block, Mood(size = if (LocalConfiguration.current.let { it.screenWidthDp >= 600 && it.screenHeightDp >= 520 } && !LocalTv.current) JourneyBlock.Small else null)) { x ->
        val tv = x.form == Form.Tv
        val wide = LocalWide.current
        val p = LocalCristal.current
        val label = @Composable { w: String, top: Int -> KText(w, KnStyle.body(if (tv) 26f else 14.5f, 600), Modifier.padding(top = top.dp, bottom = if (tv) 14.dp else 7.dp)) }
        val entry = @Composable {
            Column {
                label(s("sixDigitCode"), 0)
                CodeEntry(code, { code = it }, s("sixDigitCode"), 6, error, go, pad = false)
                Box(Modifier.padding(top = if (tv) (if (error != null) 18.dp else 29.dp) else if (error != null) 15.dp else 18.dp).heightIn(min = if (tv) 40.dp else 24.dp)) {
                    if (error != null) KText(error, KnStyle.body(if (tv) 27f else 15f, 550), Modifier.widthIn(max = 760.dp), p.bad)
                    else if (wait == JoinWait.SEARCHING) Waits(s("lookingForTheShare"))
                    else if (wait == JoinWait.PREPARING) Waits(stringResource(R.string.lend_preparing))
                    else if (link != null) KText("${link.target.host}:${link.target.port}", KnStyle.mono(if (tv) 25f else 14f), color = p.muted)
                }
            }
        }
        val rest = @Composable {
            Column {
                JourneyField(s("yourName"), who, { who = it.take(40) }, if (wide) Modifier.width(380.dp) else Modifier.fillMaxWidth(), note = s("thePersonSharingWillSee"), keyboard = KeyboardOptions(KeyboardCapitalization.Words, false, KeyboardType.Text, ImeAction.Go), actions = KeyboardActions(onGo = { go() }))
                label(s("pictureQuality"), if (tv) 34 else 16)
                Qualities(how) { how = it }
            }
        }
        if (tv) Journey(x.form, s("joinWithACode"), lead = s("theCodeOfAShare"), alone = true, back = back, width = x.width, focusFirst = false, high = 140.dp) {
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(90.dp)) {
                Column(Modifier.width(760.dp)) { entry(); Pad(code, 6, Modifier.padding(top = if (error != null) 9.dp else 10.dp)) { code = it } }
                Column(Modifier.weight(1f)) { rest(); TvButton(action, go, Modifier.padding(top = 90.dp), TvLook.Primary, enabled = ready) }
            }
        } else Journey(
            x.form, s("joinWithACode"), lead = s("theCodeOfAShare"), alone = !wide, small = wide, back = back, top = x.top, bottom = x.bottom, start = x.start, end = x.end, width = x.width,
            acts = listOfNotNull(JourneyAct(action, Kind.Primary, enabled = ready, go = go), scan?.let { JourneyAct(s("scanAQrCodeInstead"), Kind.Bare, Icons.scan, go = it) }),
        ) {
            if (x.form == Form.Phone || wide) { entry(); Spacer(Modifier.height(20.dp)); rest() }
            else Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(40.dp)) { Box(Modifier.weight(1f)) { entry() }; Box(Modifier.weight(1f)) { rest() } }
        }
    }
}

/** L'hôte a dit non, ou n'a pas répondu ([silent]) : demander de nouveau, ou revenir à l'accueil. */
@Composable
fun JoinOverPage(block: HomeBlock?, silent: Boolean, again: () -> Unit, home: () -> Unit) = StartPage(block, Mood()) { x ->
    val t = texts()
    Journey(
        x.form, t.link(if (silent) "start.joinNoAnswer.nobodyAnswered" else "start.joinRefused.yourRequestWasDeclined"), lead = t.link(if (silent) "start.joinNoAnswer.thePersonSharingDidntSee" else "start.joinRefused.checkWithThePersonSharing"),
        top = x.top, bottom = x.bottom, start = x.start, end = x.end, width = x.width, acts = listOf(JourneyAct(t.link("start.join.askAgain"), Kind.Primary, go = again), JourneyAct(t.link("start.common.backToHome"), go = home)),
    )
}

/** « Votre demande est partie » : l'hôte doit accepter. Le temps qui reste, deux minutes au plus. [lender] : le prénom de qui prête. */
@Composable
fun AskedPage(block: HomeBlock?, who: String, lender: String?, cancel: () -> Unit, seconds: Int = 120) = StartPage(block, Mood(beam = 0.5)) { x ->
    val t = texts()
    fun s(k: String, vararg v: Pair<String, String>) = t.link("start.joinWaiting.$k", *v)
    var left by remember { mutableIntStateOf(seconds) }
    LaunchedEffect(Unit) { while (left > 0) { delay(1000); left-- } }
    Journey(
        x.form, s("yourRequestHasBeenSent"), lead = s("thePersonSharingHasTo", "p" to who), top = x.top, bottom = x.bottom, start = x.start, end = x.end, width = x.width,
        acts = listOf(JourneyAct(t.link("start.common.cancel"), go = cancel)),
    ) { Waits(if (lender != null) stringResource(R.string.lend_waiting, lender) else t.link("start.deviceAccess.waitingForTheirApproval"), note = s("withNoAnswerTheRequest", "s" to "%d:%02d".format(left / 60, left % 60))) }
}

private val QUALITIES = listOf(ShareQuality.AUTO, ShareQuality.HOST, ShareQuality.P2160_60, ShareQuality.P1080_60, ShareQuality.P720_30)

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Qualities(at: ShareQuality, onPick: (ShareQuality) -> Unit) {
    val t = texts()
    val wide = LocalWide.current
    if (!LocalTv.current) {
        val size = if (wide) 14.5f else 14f
        val context = LocalContext.current
        val density = LocalDensity.current
        val names = QUALITIES.mapIndexed { i, q -> q to t.link("start.join.qualities.$i") }
        return BoxWithConstraints {
            // De très grands textes : deux rangées, plutôt que des mots abrégés.
            val need = names.sumOf { textWidth(context, density, it.second, KnStyle.body(size, 550)).toDouble() + (if (wide) 28 else 8) } + 6
            val rows = if (need > maxWidth.value) listOf(names.take(2), names.drop(2)) else listOf(names)
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) { rows.forEach { ChoiceRow(t.link("start.join.pictureQuality"), it, at, onPick, if (wide) Modifier else Modifier.fillMaxWidth(), text = size, padding = if (wide) 14.dp else 4.dp, stretch = !wide) } }
        }
    }
    FlowRow(horizontalArrangement = Arrangement.spacedBy(0.dp)) { QUALITIES.forEachIndexed { i, q -> TvButton(t.link("start.join.qualities.$i"), { onPick(q) }, look = TvLook.Choice, active = q == at) } }
}

/** « Ajouter {ordinateur} » : une invitation, et le mot de passe donné avec son code. */
@Composable
fun InvitePage(block: HomeBlock?, computer: String, busy: Boolean, error: String?, cancel: () -> Unit, add: (String) -> Unit) = StartPage(block, Mood(beam = 0.75)) { x ->
    val t = texts()
    var password by remember { mutableStateOf("") }
    val ready = !busy && Invite.ready(password)
    val tv = x.form == Form.Tv
    Journey(
        x.form, if (computer.isBlank()) stringResource(R.string.invite_title_unnamed) else stringResource(R.string.invite_title, computer), lead = stringResource(R.string.invite_help), back = cancel,
        top = x.top, bottom = x.bottom, start = x.start, end = x.end, width = x.width, focusFirst = false,
        acts = listOf(JourneyAct(stringResource(R.string.invite_add), Kind.Primary, enabled = ready) { add(password) }, JourneyAct(t.link("start.common.cancel"), go = cancel)),
    ) {
        JourneyField(
            stringResource(R.string.invite_password), password, { password = it.take(64) }, Modifier.widthIn(max = if (tv) 760.dp else 460.dp), note = error.orEmpty(), error = error != null, secret = true, mono = true, prompt = stringResource(R.string.invite_password_placeholder),
            keyboard = KeyboardOptions(KeyboardCapitalization.None, false, KeyboardType.Password, ImeAction.Go), actions = KeyboardActions(onGo = { if (ready) add(password) }), focusFirst = tv,
        )
        if (busy) Waits(if (computer.isBlank()) stringResource(R.string.invite_adding_unnamed) else stringResource(R.string.invite_adding, computer), Modifier.padding(top = 18.dp))
    }
}
