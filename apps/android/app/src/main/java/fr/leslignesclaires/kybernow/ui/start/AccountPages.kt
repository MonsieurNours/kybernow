package fr.leslignesclaires.kybernow.ui.start

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.AccessRequest
import fr.leslignesclaires.kybernow.core.AccountSummary
import fr.leslignesclaires.kybernow.core.Accounts
import fr.leslignesclaires.kybernow.ui.KnTokens
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.account.AccessStep
import fr.leslignesclaires.kybernow.ui.account.CodeStep
import fr.leslignesclaires.kybernow.ui.account.RelayCheck
import fr.leslignesclaires.kybernow.ui.account.canContinue
import fr.leslignesclaires.kybernow.ui.account.canRequest
import fr.leslignesclaires.kybernow.ui.account.signInLabel
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.Dialog
import fr.leslignesclaires.kybernow.ui.cristal.Dot
import fr.leslignesclaires.kybernow.ui.cristal.Form
import fr.leslignesclaires.kybernow.ui.cristal.Journey
import fr.leslignesclaires.kybernow.ui.cristal.JourneyAct
import fr.leslignesclaires.kybernow.ui.cristal.JourneyField
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.MiniBlock
import fr.leslignesclaires.kybernow.ui.cristal.Picto
import fr.leslignesclaires.kybernow.ui.cristal.texts
import fr.leslignesclaires.kybernow.ui.home.HomeBlock
import fr.leslignesclaires.kybernow.ui.home.Vignette
import fr.leslignesclaires.kybernow.ui.settings.rememberQr

/** Un QR code à la place du bloc, à la télé. */
@Composable
private fun Code(text: String?, label: String) {
    val qr = text?.let { rememberQr(it) } ?: return
    Image(qr, label, Modifier.offset(180.dp, 280.dp).size(520.dp).clip(CutShape(22.dp)), filterQuality = FilterQuality.None)
}

/**
 * « Connecter un compte KyberNow », à la télé : le QR code, le code à comparer, et l'attente. Le relais refuse ou se tait :
 * sa phrase. Un relais à appareils approuvés : [access], la demande d'accès.
 */
@Composable
fun TvAccountPage(block: HomeBlock?, step: CodeStep, relay: String, other: () -> Unit, back: () -> Unit, again: () -> Unit, access: (String) -> Unit) {
    val t = texts()
    fun s(k: String, vararg v: Pair<String, String>) = t.link("start.tvAccount.$k", *v)
    val without = JourneyAct(t.link("start.account.continueWithoutAnAccount"), go = back)
    if (step == CodeStep.Denied || step is CodeStep.Failed) return StartPage(block, Mood()) { x ->
        val f = step as? CodeStep.Failed
        val lines = f?.message.orEmpty().split('\n').filter { it.isNotBlank() }
        Journey(
            x.form, if (f == null) s("signInDeclinedOnThe") else lines.firstOrNull()?.trimEnd('.') ?: t.link("start.relay.theRelayIsntAnsweringCheck").substringBefore('.'),
            lead = if (f == null) s("ifYouDidntMeanTo") else lines.drop(1).joinToString(" "), top = x.top, bottom = x.bottom, start = x.start, end = x.end, width = x.width,
            acts = listOfNotNull(
                f?.accessRelay?.let { r -> JourneyAct(t.link("start.relay.requestAccess"), Kind.Primary) { access(r) } }, JourneyAct(s("newCode"), if (f?.accessRelay == null) Kind.Primary else Kind.Outline, go = again),
                if (f != null) JourneyAct(s("anotherRelay"), go = other) else null, without,
            ),
        )
    }
    StartPage(block, Mood(size = null)) { x ->
        val tv = x.form == Form.Tv
        val p = LocalCristal.current
        val code = (step as? CodeStep.Showing)?.code
        if (tv) Code(code?.urlComplete, s("qrCodeToSignIn"))
        val line = @Composable { n: String, w: String, more: (@Composable () -> Unit)? ->
            Row(horizontalArrangement = Arrangement.spacedBy(if (tv) 26.dp else 14.dp)) {
                KText(n, KnStyle(false, 640, 125f, if (tv) 32f else 17f, 1.45f), color = p.accent, spoken = "")
                Column { KText(w, KnStyle.body(if (tv) 32f else 16f)); more?.invoke() }
            }
        }
        Journey(x.form, s("connectAKybernowAccount"), titleSize = if (tv) 62f else null, alone = !tv, back = if (tv) null else back, top = x.top, bottom = x.bottom, start = x.start, end = x.end, width = x.width, acts = listOf(without.copy(kind = Kind.Bare), JourneyAct(s("relay").replace("{r}", relay) + " · " + s("anotherRelay"), Kind.Bare, go = other)),
            footer = { KText(s("noAccountYetCreateIt"), KnStyle.body(if (tv) 26f else 14.5f), Modifier.padding(top = if (tv) 30.dp else 14.dp), p.muted) }) {
            Column(verticalArrangement = Arrangement.spacedBy(if (tv) 26.dp else 14.dp)) {
                line("1", s("scanTheQrCodeWith"), null)
                line("2", s("checkThatThisCodeAlso")) { if (code != null) Digits(code.code.filter { it.isLetterOrDigit() }, 4, if (tv) 58f else 26f, Modifier.padding(top = if (tv) 15.dp else 8.dp)) }
                line("3", s("tapConnect"), null)
            }
            KText(s("withoutScanningOpenAndEnter", "a" to (code?.urlLabel ?: "$relay/tv")), KnStyle.body(if (tv) 27f else 15f), Modifier.padding(top = if (tv) 30.dp else 16.dp), p.muted)
            Waits(if (step == CodeStep.Checking) t.link("start.relay.checking") else s("waitingForYourPhone"), Modifier.padding(top = if (tv) 30.dp else 16.dp), (step as? CodeStep.Showing)?.let { s("theCodeChangesInMin", "n" to "${it.minutes.coerceAtLeast(1)}") }.orEmpty())
        }
    }
}

/** « Un autre relais » : son adresse, vérifiée pendant la frappe ; un relais à appareils approuvés mène à la demande d'accès. */
@Composable
fun RelayPage(block: HomeBlock?, text: String, check: RelayCheck, onText: (String) -> Unit, go: () -> Unit, access: (String) -> Unit, official: () -> Unit, back: () -> Unit) = StartPage(block, Mood()) { x ->
    val t = texts()
    fun s(k: String, vararg v: Pair<String, String>) = t.link("start.relay.$k", *v)
    val tv = x.form == Form.Tv
    val relay = Accounts.relayLabel(Accounts.DEFAULT_RELAY)
    val asks = (check as? RelayCheck.Reached)?.probe?.takeIf { !it.accounts && it.approval }
    val refused = (check as? RelayCheck.Refused)?.let { it.message.ifBlank { stringResource(R.string.account_bad_relay) } }
    Journey(
        x.form, s("anotherRelay"), lead = s("forAnAccountOpenedAt", "relais" to relay), back = back, top = x.top, bottom = x.bottom, start = x.start, end = x.end, width = x.width, focusFirst = false,
        acts = listOf(
            if (asks != null) JourneyAct(s("requestAccess"), Kind.Primary) { access(asks.relay) } else JourneyAct(s("continue"), Kind.Primary, enabled = check.canContinue, go = go),
            JourneyAct(s("backTo", "relais" to relay), Kind.Bare, go = official),
        ),
    ) {
        JourneyField(
            s("relayAddress"), text, { onText(it.trim().take(300)) }, Modifier.widthIn(max = if (tv) 860.dp else 460.dp), note = refused.orEmpty(), error = refused != null, mono = true, prompt = t.settings("app.relaisE"),
            keyboard = KeyboardOptions(KeyboardCapitalization.None, false, KeyboardType.Uri, ImeAction.Go), actions = KeyboardActions(onGo = { if (check.canContinue) go() }), focusFirst = tv,
        )
        // Sous le champ, la place d'un refus est gardée : l'état ne bouge pas pendant la frappe.
        val m = Modifier.padding(top = if (refused != null) 0.dp else if (tv) 62.dp else 31.dp)
        when (check) {
            RelayCheck.Checking -> Waits(s("checking"), m)
            is RelayCheck.Reached -> {
                Waits(s(if (check.probe.accounts) "relayReachedAccountsOn" else "relayReachedNoAccounts"), m, dot = if (check.probe.accounts) Dot.On else Dot.Warning)
                if (!check.probe.accounts) KText(check.probe.help ?: s("thisRelayHasNoKybernow"), KnStyle.body(if (tv) 28f else 16f), Modifier.padding(top = if (tv) 14.dp else 11.dp), LocalCristal.current.textSecond)
            }
            else -> {}
        }
    }
}

/** La demande d'accès à un relais qui choisit ses appareils : la demander, l'attendre avec le code à donner, la réponse. */
@Composable
fun DeviceAccessPage(block: HomeBlock?, relay: String, step: AccessStep, ask: () -> Unit, connect: () -> Unit, other: () -> Unit, back: () -> Unit) {
    val t = texts()
    fun s(k: String, vararg v: Pair<String, String>) = t.link("start.deviceAccess.$k", *v)
    val name = Accounts.relayLabel(relay)
    val mood = when (step) { is AccessStep.Accepted -> Mood(0.5, 1.0); is AccessStep.Waiting, AccessStep.Sending -> Mood(beam = 0.5); else -> Mood() }
    StartPage(block, mood) { x ->
        val tv = x.form == Form.Tv
        val shown = @Composable { r: AccessRequest ->
            KText(s("thisDevicesCode"), KnStyle.body(if (tv) 26f else 15f), Modifier.padding(bottom = if (tv) 14.dp else 10.dp), LocalCristal.current.muted)
            Digits(r.code.filter { it.isLetterOrDigit() }, 4, if (tv) 64f else if (LocalWide.current) 36f else 23f)
        }
        val cancel = JourneyAct(t.link("start.common.cancel"), go = back)
        val again = JourneyAct(t.link("start.relay.requestAccess"), Kind.Primary, enabled = step.canRequest, go = ask)
        @Composable fun page(title: String, lead: String, acts: List<JourneyAct>, body: (@Composable () -> Unit)? = null) = Journey(
            x.form, title, lead = lead, back = if (step is AccessStep.Idle || step is AccessStep.Failed || !tv && step !is AccessStep.Accepted) back else null, top = x.top, bottom = x.bottom, start = x.start, end = x.end, width = x.width, acts = acts, body = body?.let { b -> { b() } },
        )
        when (step) {
            AccessStep.Idle, AccessStep.Sending -> page(s("thisRelayChoosesItsDevices"), s("thePersonWhoManagesHas", "r" to name), listOf(again, cancel))
            is AccessStep.Waiting -> page(s("requestSent"), s("giveThisCodeToThe"), listOf(cancel)) { shown(step.request); Waits(s("waitingForTheirApproval"), Modifier.padding(top = if (tv) 40.dp else 22.dp)) }
            is AccessStep.Accepted -> page(s("accessGranted"), s("youCanNowConnectYour", "r" to name), listOf(JourneyAct(t.link("start.account.connectAnAccount"), Kind.Primary, go = connect)))
            is AccessStep.Denied -> page(s("accessWasRefused"), s("thePersonWhoManagesDidnt", "r" to name), listOf(JourneyAct(t.link("start.relay.requestAccess"), Kind.Primary, go = ask), JourneyAct(t.link("start.relay.anotherRelay"), go = other))) { shown(step.request) }
            is AccessStep.Expired -> page(t.link("start.joinNoAnswer.nobodyAnswered"), s("giveThisCodeToThe"), listOf(again, cancel)) { shown(step.request) }
            is AccessStep.Failed -> page(s("thisRelayChoosesItsDevices"), step.message.ifBlank { t.link("start.relay.theRelayIsntAnsweringCheck") }, listOf(again, cancel))
        }
    }
}

/** Un ordinateur qui arrive avec le compte : son nom, sa dernière image, s'il répond. */
class Arrival(val name: String, val picture: ImageBitmap?, val tint: KnTokens.Tint, val alive: Boolean)

/** Un compte vient d'être connecté : ses ordinateurs arrivent. */
@Composable
fun ConnectedPage(block: HomeBlock?, person: String, computers: List<Arrival>, home: () -> Unit) = StartPage(block, Mood(1.0, 0.0, computers.firstNotNullOfOrNull { it.picture })) { x ->
    val t = texts()
    val tv = x.form == Form.Tv
    fun s(k: String, vararg v: Pair<String, String>) = t.link("start.tvAccount.$k", *v)
    Journey(x.form, s("sAccountIsConnected", "personne" to person), lead = s(if (tv) "yourComputersAreArrivingOn" else "yourComputersAreArrivingOnThis"), top = x.top, bottom = x.bottom, start = x.start, end = x.end, width = x.width, acts = listOf(JourneyAct(s("seeMyComputers"), Kind.Primary, go = home))) {
        val phone = x.form == Form.Phone
        Row(horizontalArrangement = Arrangement.spacedBy(if (tv) 34.dp else if (phone) 12.dp else 26.dp)) {
            computers.take(3).forEach { c ->
                Column(if (phone) Modifier.weight(1f) else Modifier.width(if (tv) 250.dp else 150.dp)) {
                    Box(Modifier.fillMaxWidth().height(if (tv) 140.dp else if (phone) 64.dp else 84.dp)) {
                        Vignette(c.picture, c.alive, if (tv) 14.dp else 10.dp)
                        MiniBlock(if (tv) 54.dp else 34.dp, Modifier.align(Alignment.BottomEnd).offset(if (tv) 14.dp else 9.dp, if (tv) 14.dp else 9.dp), tint = c.tint, alive = c.alive)
                    }
                    KText(c.name, KnStyle.body(if (tv) 27f else if (phone) 14.5f else 15.5f, 600, 1.2f), Modifier.padding(top = if (tv) 22.dp else 14.dp), maxLines = 2)
                }
            }
            if (phone) repeat((3 - computers.size).coerceAtLeast(0)) { Spacer(Modifier.weight(1f)) }
        }
    }
}

/** « Gérer votre compte », à la télé : la page du compte s'ouvre sur le téléphone. « Se déconnecter » demande confirmation. */
@Composable
fun ManagePage(block: HomeBlock?, account: AccountSummary, signOut: () -> Unit, back: () -> Unit) {
    val t = texts()
    fun s(k: String) = t.link("start.manageAccount.$k")
    var asking by remember { mutableStateOf(false) }
    StartPage(block, Mood(size = null)) { x ->
        val tv = x.form == Form.Tv
        if (tv) Code(account.console, stringResource(R.string.account_manage))
        Journey(
            x.form, s("manageYourAccount"), lead = s("scanThisQrCodeWith"), alone = !tv, back = back, top = x.top, bottom = x.bottom, start = x.start, end = x.end, width = x.width,
            acts = listOf(JourneyAct(s("signOut")) { asking = true }, JourneyAct(t.link("start.common.close"), Kind.Bare, go = back)),
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(if (tv) 18.dp else 12.dp), verticalAlignment = Alignment.CenterVertically) {
                Picto(Icons.accounts, if (tv) 34.dp else 20.dp, color = LocalCristal.current.accent)
                KText(listOf(account.name, account.email).filter { it.isNotBlank() }.joinToString(" · "), KnStyle.body(if (tv) 28f else 16f, 600))
            }
        }
        Box(Modifier.fillMaxSize()) {
            Dialog(asking, stringResource(R.string.account_sign_out_confirm, account.displayName), { asking = false }, x.form, bottom = x.bottom, acts = listOf(JourneyAct(s("signOut")) { asking = false; signOut() }, JourneyAct(t.link("start.common.cancel"), first = true) { asking = false }))
        }
    }
}

/**
 * « Hors de chez vous ? » : l'ordinateur [name] n'est pas sur ce réseau, et aucun compte n'est connecté. Nul : rien à
 * demander. « Pas maintenant » fait tout de même ce qui était demandé.
 */
@Composable
fun AwayQuestion(name: String?, notNow: () -> Unit, create: () -> Unit, signIn: () -> Unit) = BoxWithConstraints(Modifier.fillMaxSize()) {
    val t = texts()
    var last by remember { mutableStateOf("") }
    if (name != null) last = name
    Dialog(
        name != null, t.link("start.accountHint.awayFromHome"), notNow, Form.of(maxWidth, maxHeight, LocalTv.current), lead = t.link("start.accountHint.isntOnThisNetworkTo", "n" to last),
        acts = listOf(JourneyAct(signInLabel(), Kind.Primary, go = signIn), JourneyAct(t.link("start.account.createAnAccount"), go = create), JourneyAct(t.link("start.accountHint.notNow"), Kind.Bare, go = notNow)),
        bottom = WindowInsets.safeDrawing.asPaddingValues().calculateBottomPadding(),
    )
}
