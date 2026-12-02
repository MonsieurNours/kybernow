package fr.leslignesclaires.kybernow.ui.account

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import fr.leslignesclaires.kybernow.KyberNowApp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.AccessRequest
import fr.leslignesclaires.kybernow.core.AccountCode
import fr.leslignesclaires.kybernow.core.AccountReply
import fr.leslignesclaires.kybernow.core.AccountSummary
import fr.leslignesclaires.kybernow.core.Accounts
import fr.leslignesclaires.kybernow.core.RelayProbe
import fr.leslignesclaires.kybernow.core.StoredAccount
import fr.leslignesclaires.kybernow.core.TvCode
import fr.leslignesclaires.kybernow.core.TvPoll
import fr.leslignesclaires.kybernow.ui.Body
import fr.leslignesclaires.kybernow.ui.FocusCard
import fr.leslignesclaires.kybernow.ui.GlassButton
import fr.leslignesclaires.kybernow.ui.Kn
import fr.leslignesclaires.kybernow.ui.KnFonts
import fr.leslignesclaires.kybernow.ui.KnIcon
import fr.leslignesclaires.kybernow.ui.KnIcons
import fr.leslignesclaires.kybernow.ui.LocalScale
import fr.leslignesclaires.kybernow.ui.Mono
import fr.leslignesclaires.kybernow.ui.PrimaryButton
import fr.leslignesclaires.kybernow.ui.QrCode
import fr.leslignesclaires.kybernow.ui.Title
import fr.leslignesclaires.kybernow.ui.panel
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.withTimeoutOrNull

/*
 * Les écrans des comptes KyberNow (docs/link-ui.md, « Comptes KyberNow » ; contrat : docs/comptes.md) : le code d'Android
 * TV, le choix du relais (« Un autre relais… ») et les comptes des réglages de l'app. L'app ne crée ni ne supprime de
 * compte : elle renvoie à la page du compte, sur le relais.
 */

/**
 * Dernier relais (docs/relais-prive-et-sso.md, 5) : le relais retenu à nommer, tel qu'on le montre (port compris), nul
 * pour share.kybernow.app ; posé par l'activité, lu par chaque « Connecter un compte » ([signInLabel]).
 */
val LocalLastRelay = compositionLocalOf<String?> { null }

/** « Connecter un compte », ou « Se connecter à {relais} » quand l'app a retenu un autre relais que share.kybernow.app. */
@Composable
fun signInLabel(): String = LocalLastRelay.current?.let { stringResource(R.string.account_sign_in_to, it) } ?: stringResource(R.string.account_sign_in)

private val fieldColors
    @Composable get() = OutlinedTextFieldDefaults.colors(focusedBorderColor = Kn.spectre, unfocusedBorderColor = Kn.line, focusedLabelColor = Kn.spectre, cursorColor = Kn.spectre)

// MARK: - Le code (Android TV)

/** Où en est l'écran du code. */
sealed interface CodeStep {
    /** Le relais est vérifié d'abord, comme « Un autre relais… » (docs/relais-prive-et-sso.md, 1) : « Vérification… ». */
    data object Checking : CodeStep
    /** Le code est demandé au relais. */
    data object Asking : CodeStep
    /** Le code à approuver, et les minutes qui lui restent. */
    data class Showing(val code: TvCode, val minutes: Int) : CodeStep
    /** « Ce n'est pas moi » sur le téléphone : « Connexion refusée sur le téléphone. », « Nouveau code ». */
    data object Denied : CodeStep
    /**
     * Le relais refuse ou se tait (le texte du cœur : relais sans comptes, illisible, muet, trop d'essais…). [accessRelay] :
     * un relais sans comptes à appareils approuvés, « Demander l'accès » sous le texte (docs/relais-prive-et-sso.md, 3).
     */
    data class Failed(val message: String, val accessRelay: String? = null) : CodeStep
}

/**
 * La décision après une demande du code (`accountTvPoll`) : continuer d'attendre ([WAIT], aussi quand le relais se tait
 * un moment : le code vaut 10 minutes), attendre plus longtemps ([SLOW], trop d'essais), demander un nouveau code de
 * lui-même ([RENEW], 73), ou s'arrêter (refus : [CodeStep.Denied] pour 72, le texte sinon).
 */
internal enum class PollNext { WAIT, SLOW, RENEW, STOP }

internal fun pollNext(code: Int): PollNext = when (code) {
    AccountCode.EXPIRED -> PollNext.RENEW
    AccountCode.TOO_MANY -> PollNext.SLOW
    AccountCode.UNREACHABLE -> PollNext.WAIT
    else -> PollNext.STOP
}

/**
 * « Connecter un compte » au téléviseur : un code de huit signes et son QR code, approuvés depuis le téléphone. Le
 * relais est demandé toutes les `interval` secondes tant que l'écran est là (la boucle s'arrête en le quittant) ; un
 * code échu est remplacé de lui-même ; approuvé, [onApproved] garde le compte.
 */
@Composable
fun AccountCodeScreen(relay: String, onApproved: (StoredAccount) -> Unit, onOtherRelay: () -> Unit, onBack: () -> Unit) {
    // « Nouveau code » relance tout (un nouveau code, une nouvelle attente).
    var attempt by remember { mutableIntStateOf(0) }
    val step = rememberTvCode(relay, attempt, onApproved)
    AccountCodeContent(step, Accounts.relayLabel(relay), onOtherRelay = onOtherRelay, onBack = onBack, onNewCode = { attempt++ })
}

/**
 * La connexion par code (`accountTvCode`, puis `accountTvPoll` toutes les `interval` secondes), tant que l'écran qui
 * l'appelle est là : l'écran du code, et l'écran 2 de l'accueil au téléviseur. Le relais passe d'abord par la même
 * vérification que « Un autre relais… » (`accountProbe`) : muet, pas un relais KyberNow ou sans comptes, son texte à la
 * place du code. [attempt] qui change relance tout (« Nouveau code ») ; approuvé, [onApproved] reçoit le compte.
 */
@Composable
fun rememberTvCode(relay: String, attempt: Int, onApproved: (StoredAccount) -> Unit): CodeStep {
    val app = KyberNowApp.instance
    var step by remember { mutableStateOf<CodeStep>(CodeStep.Asking) }
    val approved by rememberUpdatedState(onApproved)
    LaunchedEffect(relay, attempt) {
        step = CodeStep.Checking
        when (val p = Accounts.probe(relay)) {
            is AccountReply.Ok -> if (!p.value.accounts) {
                step = CodeStep.Failed(
                    listOfNotNull(p.value.status.takeIf { it.isNotBlank() }, p.value.help).joinToString("\n"),
                    accessRelay = p.value.relay.takeIf { p.value.approval },
                )
                return@LaunchedEffect
            }
            // Sans texte (pas de bibliothèque native, réponse illisible) : la demande du code dira ce qu'il en est.
            is AccountReply.Refused -> if (p.message.isNotBlank()) {
                step = CodeStep.Failed(p.message)
                return@LaunchedEffect
            }
        }
        step = CodeStep.Asking
        while (isActive) {
            val code = when (val r = Accounts.tvCode(relay, app.device.name)) {
                is AccountReply.Ok -> r.value
                is AccountReply.Refused -> {
                    step = CodeStep.Failed(r.message)
                    return@LaunchedEffect
                }
            }
            step = CodeStep.Showing(code, Accounts.tvMinutesLeft(code))
            var renew = false
            while (isActive && !renew) {
                delay(code.interval * 1000)
                val r = Accounts.tvPoll(code)
                step = CodeStep.Showing(code, Accounts.tvMinutesLeft(code))
                when (r) {
                    is AccountReply.Ok -> when (val p = r.value) {
                        TvPoll.Pending -> {}
                        is TvPoll.Approved -> {
                            approved(p.account)
                            return@LaunchedEffect
                        }
                    }
                    is AccountReply.Refused -> when (pollNext(r.code)) {
                        PollNext.WAIT -> {}
                        PollNext.SLOW -> delay(30_000)
                        PollNext.RENEW -> renew = true
                        PollNext.STOP -> {
                            step = if (r.code == AccountCode.DENIED) CodeStep.Denied else CodeStep.Failed(r.message)
                            return@LaunchedEffect
                        }
                    }
                }
                // Échu à l'horloge de l'appareil : un nouveau code sans attendre le relais.
                if (Accounts.tvMinutesLeft(code) <= 0) renew = true
            }
        }
    }
    return step
}

/**
 * L'écran du code (maquette, rangée « Apps Link ») : le titre, les trois étapes, le code en chasse fixe, le QR code de la
 * page avec le code, « En attente de votre téléphone… Le code change dans {n} min. », « Relais : {relais} », « Un autre
 * relais… » et « Retour ». Refusé : « Connexion refusée sur le téléphone. » et « Nouveau code ». Le focus de la
 * télécommande est sur le premier bouton.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun AccountCodeContent(
    step: CodeStep, relayLabel: String, onOtherRelay: () -> Unit, onBack: () -> Unit, onNewCode: () -> Unit,
    access: @Composable (String) -> Unit = { RequestAccess(it) },
) {
    val s = LocalScale.current
    val first = remember { FocusRequester() }
    val again = step is CodeStep.Denied || step is CodeStep.Failed
    LaunchedEffect(again) { runCatching { first.requestFocus() } }
    val code = (step as? CodeStep.Showing)?.code
    Box(Modifier.fillMaxSize().background(Kn.ink).statusBarsPadding().navigationBarsPadding()) {
        BoxWithConstraints(Modifier.fillMaxSize()) {
            val wide = maxWidth > maxHeight
            Column(
                Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = s.dp(if (s.tv) 56f else 20f), vertical = s.dp(if (s.tv) 32f else 20f)),
                verticalArrangement = Arrangement.spacedBy(s.dp(16f)),
            ) {
                Title(stringResource(R.string.account_code_title), size = if (s.tv) 36f else 26f)
                val text: @Composable () -> Unit = {
                    Column(verticalArrangement = Arrangement.spacedBy(s.dp(14f))) {
                        Steps(code?.urlLabel ?: "${relayLabel}/tv")
                        // Pas de navigateur au téléviseur : le compte se crée sur la page du code (docs/link-ui.md).
                        Body(stringResource(R.string.welcome_tv_no_account), size = if (s.tv) 16f else 15f, color = Kn.frost2)
                        when (step) {
                            CodeStep.Checking -> Checking()
                            CodeStep.Asking -> Waiting(null)
                            is CodeStep.Showing -> {
                                Text(
                                    step.code.code,
                                    style = TextStyle(fontFamily = KnFonts.mono, fontSize = s.sp(if (s.tv) 54f else 40f), letterSpacing = s.sp(4f), color = Kn.frost),
                                )
                                Waiting(step.minutes)
                            }
                            CodeStep.Denied -> Body(stringResource(R.string.account_code_denied), color = Kn.warn, size = 16f)
                            is CodeStep.Failed -> {
                                Body(step.message.ifBlank { stringResource(R.string.add_unreachable) }, color = Kn.warn, size = 16f)
                                step.accessRelay?.let { access(it) }
                            }
                        }
                        Mono(stringResource(R.string.account_code_relay, relayLabel), size = 13f, color = Kn.frost2)
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(s.dp(10f)), verticalArrangement = Arrangement.spacedBy(s.dp(10f))) {
                            if (again) PrimaryButton(stringResource(R.string.account_code_new), onNewCode, Modifier.focusRequester(first))
                            GlassButton(stringResource(R.string.account_other_relay), onOtherRelay, if (again) Modifier else Modifier.focusRequester(first))
                            GlassButton(stringResource(R.string.account_back), onBack)
                        }
                    }
                }
                val qr: @Composable () -> Unit = {
                    if (code != null) QrCode(code.urlComplete, if (s.tv) 220f else 200f, stringResource(R.string.account_code_qr))
                }
                if (wide) {
                    Row(horizontalArrangement = Arrangement.spacedBy(s.dp(40f)), verticalAlignment = Alignment.Top) {
                        Box(Modifier.weight(1f)) { text() }
                        qr()
                    }
                } else {
                    qr()
                    text()
                }
            }
        }
    }
}

/** « Scannez le QR code avec votre téléphone, », « ou ouvrez {adresse} et entrez le code, », « puis touchez « Connecter ». ». */
@Composable
internal fun Steps(address: String) {
    val s = LocalScale.current
    Column(verticalArrangement = Arrangement.spacedBy(s.dp(8f))) {
        listOf(
            stringResource(R.string.account_code_step_scan),
            stringResource(R.string.account_code_step_open, address),
            stringResource(R.string.account_code_step_connect),
        ).forEachIndexed { i, line ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.size(s.dp(26f)).clip(CircleShape).border(BorderStroke(1.dp, Kn.spectre), CircleShape), contentAlignment = Alignment.Center) {
                    Mono("${i + 1}", size = 12f, color = Kn.spectre)
                }
                Spacer(Modifier.width(s.dp(12f)))
                Body(line, size = if (s.tv) 18f else 16f, color = Kn.frost)
            }
        }
    }
}

/** L'indicateur et « En attente de votre téléphone… Le code change dans {n} min. » ([minutes] nul : le code n'est pas encore là). */
@Composable
internal fun Waiting(minutes: Int?) {
    val s = LocalScale.current
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(s.dp(12f))) {
        CircularProgressIndicator(Modifier.size(s.dp(22f)), color = Kn.spectre, strokeWidth = s.dp(3f))
        if (minutes != null) Body(stringResource(R.string.account_code_waiting, minutes.coerceAtLeast(1)), size = 15f, color = Kn.frost2)
    }
}

/** L'indicateur et « Vérification… » (le texte du cœur), pendant la vérification d'un relais. */
@Composable
internal fun Checking() {
    val s = LocalScale.current
    val text = remember { Accounts.probeCheckingText() } ?: stringResource(R.string.account_probe_checking)
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(s.dp(10f))) {
        CircularProgressIndicator(Modifier.size(s.dp(16f)), color = Kn.spectre, strokeWidth = s.dp(2f))
        Body(text, size = 14f, color = Kn.frost2)
    }
}

// MARK: - Le relais

/** La vérification du relais tapé dans « Un autre relais » (docs/relais-prive-et-sso.md, 1). */
sealed interface RelayCheck {
    /** Rien de tapé. */
    data object Empty : RelayCheck
    /** Pendant la frappe, puis le relais joint (450 ms après la dernière touche) : « Vérification… ». */
    data object Checking : RelayCheck
    /** Le relais joint : « Relais joint · version {version} · comptes activés » (ou « … · sans comptes » et son aide). */
    data class Reached(val probe: RelayProbe) : RelayCheck
    /** Le refus du cœur : « Adresse du relais illisible. », « Le relais ne répond pas. », « Ce n'est pas un relais KyberNow. ». */
    data class Refused(val message: String) : RelayCheck
}

/** « Continuer » : seulement pour un relais joint qui a des comptes KyberNow. */
val RelayCheck.canContinue: Boolean get() = this is RelayCheck.Reached && probe.accounts

/**
 * Le relais tapé, vérifié pendant la frappe (comme l'installateur de la Station) : 450 ms après la dernière touche, le
 * cœur le joint (`accountProbe`, hors du fil principal). Une réponse arrivée après une nouvelle touche est ignorée : la
 * frappe annule la vérification d'avant (son résultat ne revient jamais à l'écran).
 */
@Composable
fun rememberRelayCheck(text: String): RelayCheck {
    var check by remember { mutableStateOf<RelayCheck>(RelayCheck.Empty) }
    LaunchedEffect(text) {
        val relay = text.trim()
        if (relay.isEmpty()) {
            check = RelayCheck.Empty
            return@LaunchedEffect
        }
        check = RelayCheck.Checking
        delay(450)
        val r = Accounts.probe(relay)
        if (!isActive) return@LaunchedEffect
        check = when (r) {
            is AccountReply.Ok -> RelayCheck.Reached(r.value)
            is AccountReply.Refused -> RelayCheck.Refused(r.message)
        }
    }
    return check
}

/**
 * « Ajouter un compte » : le relais d'abord, `share.kybernow.app` proposé, ou « Un autre relais… » (l'adresse tapée,
 * vérifiée pendant la frappe par le cœur, [rememberRelayCheck]). [onChosen] reçoit la forme normale du relais, puis la
 * connexion suit (onglet personnalisé, ou le code au téléviseur) ; « Continuer » n'est actif que pour un relais joint
 * qui a des comptes. [other] : le champ ouvert d'emblée.
 */
@Composable
fun AccountRelayScreen(other: Boolean, onChosen: (String) -> Unit, onBack: () -> Unit) {
    var typing by remember { mutableStateOf(other) }
    var text by remember { mutableStateOf("") }
    val check = rememberRelayCheck(if (typing) text else "")
    AccountRelayContent(
        typing = typing, text = text, check = check,
        onDefault = { onChosen(Accounts.DEFAULT_RELAY) },
        onOther = { typing = true },
        onTextChange = { text = it },
        onContinue = { (check as? RelayCheck.Reached)?.probe?.takeIf { it.accounts }?.let { onChosen(it.relay) } },
        // « Annuler » dans le champ : retour au choix, sauf s'il était ouvert d'emblée (on revient d'où l'on vient).
        onCancel = { if (other) onBack() else { typing = false; text = "" } },
        onBack = onBack,
    )
}

/**
 * Le choix du relais : titre « Ajouter un compte », `share.kybernow.app` et « Un autre relais… » ; [typing] : « Un autre
 * relais », le champ « Relais » (exemple `relais.exemple.org:9443`), son aide, sous le champ la vérification ([check] :
 * « Vérification… », l'état du relais joint et l'aide d'un relais sans comptes, ou le refus), « Continuer » (actif pour
 * un relais joint qui a des comptes) et « Annuler ». Un relais sans comptes à appareils approuvés : [access] sous l'aide
 * (« Demander l'accès », [RequestAccess]).
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun AccountRelayContent(
    typing: Boolean, text: String, check: RelayCheck,
    onDefault: () -> Unit, onOther: () -> Unit, onTextChange: (String) -> Unit, onContinue: () -> Unit, onCancel: () -> Unit, onBack: () -> Unit,
    access: @Composable (String) -> Unit = { RequestAccess(it) },
) {
    val s = LocalScale.current
    val first = remember { FocusRequester() }
    LaunchedEffect(typing) { if (s.tv) runCatching { first.requestFocus() } }
    Box(Modifier.fillMaxSize().background(Kn.ink).statusBarsPadding().navigationBarsPadding()) {
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(s.dp(if (s.tv) 56f else 20f)).widthIn(max = s.dp(760f)),
            verticalArrangement = Arrangement.spacedBy(s.dp(16f)),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                FocusCard(onClick = onBack) {
                    Box(Modifier.background(Kn.frost.copy(alpha = 0.08f)).padding(s.dp(10f))) { KnIcon(KnIcons.back, size = 20f) }
                }
                Spacer(Modifier.width(s.dp(14f)))
                Title(stringResource(if (typing) R.string.account_relay_title else R.string.account_add), size = if (s.tv) 36f else 26f)
            }
            if (!typing) {
                FocusCard(onDefault, Modifier.fillMaxWidth().focusRequester(first)) {
                    Row(Modifier.panel().padding(s.dp(16f)).fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                        KnIcon(KnIcons.network, tint = Kn.spectre)
                        Spacer(Modifier.width(s.dp(12f)))
                        Mono(Accounts.DEFAULT_RELAY, Modifier.weight(1f), size = 15f, color = Kn.frost)
                        KnIcon(KnIcons.chevron, size = 18f)
                    }
                }
                GlassButton(stringResource(R.string.account_other_relay), onOther)
                return@Column
            }
            OutlinedTextField(
                value = text,
                onValueChange = { onTextChange(it.take(300)) },
                label = { Text(stringResource(R.string.account_relay_field)) },
                placeholder = { Text("relais.exemple.org:9443", fontFamily = KnFonts.mono, color = Kn.muted) },
                singleLine = true,
                modifier = Modifier.fillMaxWidth().focusRequester(first),
                textStyle = TextStyle(fontFamily = KnFonts.mono, fontSize = s.sp(18f), color = Kn.frost),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, capitalization = KeyboardCapitalization.None, autoCorrectEnabled = false),
                colors = fieldColors,
            )
            Body(stringResource(R.string.account_relay_help), size = 13f, color = Kn.muted)
            when (check) {
                RelayCheck.Empty -> {}
                RelayCheck.Checking -> Checking()
                is RelayCheck.Reached -> {
                    Body(check.probe.status, size = 14f, color = if (check.probe.accounts) Kn.spectre else Kn.warn)
                    check.probe.help?.let { Body(it, size = 13f, color = Kn.frost2) }
                    // Sans comptes mais à appareils approuvés : « Demander l'accès » (docs/relais-prive-et-sso.md, 3).
                    if (!check.probe.accounts && check.probe.approval) access(check.probe.relay)
                }
                is RelayCheck.Refused -> Body(check.message.ifBlank { stringResource(R.string.account_bad_relay) }, color = Kn.warn, size = 14f)
            }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(s.dp(10f)), verticalArrangement = Arrangement.spacedBy(s.dp(10f))) {
                PrimaryButton(stringResource(R.string.add_continue), onContinue, enabled = check.canContinue)
                GlassButton(stringResource(R.string.cancel), onCancel)
            }
        }
    }
}

// MARK: - Demander l'accès (relais à appareils approuvés)

/** Où en est « Demander l'accès » (docs/relais-prive-et-sso.md, 3 ; textes du cœur). */
sealed interface AccessStep {
    /** Le bouton seul. */
    data object Idle : AccessStep
    /** La demande part au relais. */
    data object Sending : AccessStep
    /** « En attente de l'accord du gestionnaire… Code de l'appareil : {code}. », relu toutes les 5 s. */
    data class Waiting(val request: AccessRequest) : AccessStep
    /** « Accès accordé. » */
    data class Accepted(val request: AccessRequest) : AccessStep
    /** « Le gestionnaire de ce relais a refusé cet appareil. » */
    data class Denied(val request: AccessRequest) : AccessStep
    /** 10 minutes sans décision : le dernier texte reste, le bouton revient. */
    data class Expired(val request: AccessRequest) : AccessStep
    /** La demande refusée par le relais ou le cœur (son texte), le bouton revient. */
    data class Failed(val message: String) : AccessStep
}

/** Le bouton « Demander l'accès » est actif : rien d'envoyé, ou une demande finie sans décision. */
val AccessStep.canRequest: Boolean get() = this is AccessStep.Idle || this is AccessStep.Failed || this is AccessStep.Expired

/** Entre deux relectures de la décision du gestionnaire. */
internal const val ACCESS_POLL_MS = 5_000L

/** L'attente de la décision, au plus, tant que l'écran est là. */
internal const val ACCESS_WAIT_MS = 10 * 60_000L

/**
 * La suite d'une réponse du relais : accordé, refusé ou en attente selon `status`. Pendant l'attente ([previous], la
 * demande déjà notée), un relais muet un moment ou trop d'essais ne l'arrêtent pas (comme le code du téléviseur,
 * [pollNext]) : la demande d'avant reste ; tout autre refus s'arrête sur son texte.
 */
internal fun accessStep(reply: AccountReply<AccessRequest>, previous: AccessRequest?): AccessStep = when (reply) {
    is AccountReply.Ok -> when {
        reply.value.accepted -> AccessStep.Accepted(reply.value)
        reply.value.denied -> AccessStep.Denied(reply.value)
        else -> AccessStep.Waiting(reply.value)
    }
    is AccountReply.Refused -> when {
        previous != null && pollNext(reply.code).let { it == PollNext.WAIT || it == PollNext.SLOW } -> AccessStep.Waiting(previous)
        else -> AccessStep.Failed(reply.message)
    }
}

/**
 * « Demander l'accès » à [relay] : la demande (`accountRequestAccess`, hors du fil principal), puis sa relecture toutes
 * les 5 s (`accountAccessStatus`) pendant 10 minutes au plus, tant que l'écran qui l'appelle est là (la boucle s'arrête
 * en le quittant), jusqu'à « Accès accordé. » ou le refus. Rend l'étape et l'action du bouton.
 */
@Composable
fun rememberRequestAccess(relay: String): Pair<AccessStep, () -> Unit> {
    var step by remember(relay) { mutableStateOf<AccessStep>(AccessStep.Idle) }
    var attempt by remember(relay) { mutableIntStateOf(0) }
    LaunchedEffect(relay, attempt) {
        if (attempt == 0) return@LaunchedEffect
        step = AccessStep.Sending
        step = accessStep(Accounts.requestAccess(relay), null)
        var request = (step as? AccessStep.Waiting)?.request ?: return@LaunchedEffect
        val decided = withTimeoutOrNull(ACCESS_WAIT_MS) {
            var next: AccessStep
            do {
                delay(ACCESS_POLL_MS)
                val r = Accounts.accessStatus(request)
                next = accessStep(r, request)
                step = next
                if (next is AccessStep.Waiting) {
                    request = next.request
                    // Trop d'essais : plus lentement.
                    if (r is AccountReply.Refused && pollNext(r.code) == PollNext.SLOW) delay(30_000)
                }
            } while (next is AccessStep.Waiting)
            next
        }
        if (decided == null) step = AccessStep.Expired(request)
    }
    return step to { if (step.canRequest) attempt++ }
}

/** « Demander l'accès » à [relay], avec son attente. */
@Composable
fun RequestAccess(relay: String) {
    val (step, request) = rememberRequestAccess(relay)
    RequestAccessContent(step, request)
}

/**
 * « Demander l'accès » à l'écran : le texte du cœur (en attente avec l'indicateur, accordé, refusé), puis le bouton tant
 * qu'il sert (grisé pendant l'envoi).
 */
@Composable
fun RequestAccessContent(step: AccessStep, onRequest: () -> Unit) {
    val s = LocalScale.current
    Column(verticalArrangement = Arrangement.spacedBy(s.dp(10f))) {
        when (step) {
            AccessStep.Idle -> {}
            AccessStep.Sending -> CircularProgressIndicator(Modifier.size(s.dp(16f)), color = Kn.spectre, strokeWidth = s.dp(2f))
            is AccessStep.Waiting -> Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(s.dp(10f))) {
                CircularProgressIndicator(Modifier.size(s.dp(16f)), color = Kn.spectre, strokeWidth = s.dp(2f))
                Body(step.request.text.ifBlank { step.request.code }, Modifier.weight(1f), size = 14f, color = Kn.frost2)
            }
            is AccessStep.Accepted -> Body(step.request.text.ifBlank { step.request.code }, size = 14f, color = Kn.spectre)
            is AccessStep.Denied -> Body(step.request.text.ifBlank { step.request.code }, size = 14f, color = Kn.warn)
            is AccessStep.Expired -> Body(step.request.text.ifBlank { step.request.code }, size = 14f, color = Kn.frost2)
            // Sans texte du cœur (pas de bibliothèque native, réponse illisible) : « Le relais ne répond pas : … ».
            is AccessStep.Failed -> Body(step.message.ifBlank { stringResource(R.string.journal_unreachable) }, size = 14f, color = Kn.warn)
        }
        if (step.canRequest || step == AccessStep.Sending) PrimaryButton(stringResource(R.string.account_request_access), onRequest, enabled = step.canRequest)
    }
}

// MARK: - Réglages de l'app › Comptes

/**
 * Les comptes dans les réglages de l'app : chacun avec son nom, son e-mail, son relais, « Gérer le compte » (la page du
 * compte dans le navigateur) et « Se déconnecter » (confirmé : « Se déconnecter de {compte} ? Ses ordinateurs quittent
 * cet appareil ; ceux que vous avez appairés restent. ») ; sans compte, « Aucun compte. », « Connecter un compte »
 * (« Se connecter à {relais} » avec un dernier relais retenu, [signInLabel]) et « Un autre relais… » (un compte sur un autre relais que share.kybernow.app) ; avec, « Ajouter un compte » ; puis l'aide (créer, changer le mot de passe, supprimer : sur la page du compte).
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun AccountsRows(
    accounts: List<AccountSummary>, signingIn: Boolean,
    onManage: (AccountSummary) -> Unit, onSignOut: (AccountSummary) -> Unit, onSignIn: () -> Unit, onAdd: () -> Unit,
    syncSettings: Boolean = true, syncTexts: Pair<String, String>? = null, onSyncSettings: (Boolean) -> Unit = {},
    onOtherRelay: () -> Unit = onAdd,
    deviceCode: String? = null,
) {
    val s = LocalScale.current
    if (accounts.isEmpty()) {
        Column(Modifier.panel().fillMaxWidth().padding(s.dp(16f)), verticalArrangement = Arrangement.spacedBy(s.dp(10f))) {
            Body(stringResource(R.string.account_none), size = 16f, color = Kn.frost2)
            PrimaryButton(if (signingIn) stringResource(R.string.account_signing_in) else signInLabel(), { if (!signingIn) onSignIn() })
            if (!signingIn) GlassButton(stringResource(R.string.account_other_relay), onOtherRelay)
        }
    }
    accounts.forEach { a -> AccountRow(a, { onManage(a) }, { onSignOut(a) }) }
    if (accounts.isNotEmpty()) {
        if (signingIn) Body(stringResource(R.string.account_signing_in), size = 14f, color = Kn.frost2)
        GlassButton(stringResource(R.string.account_add), onAdd, leading = { KnIcon(KnIcons.plus, size = 16f); Spacer(Modifier.width(6.dp)) })
        // Réglages synchronisés (docs/comptes.md) : les textes du cœur ; allumé par défaut, gardé sur l'appareil.
        val (title, help) = syncTexts ?: (stringResource(R.string.account_sync_settings) to stringResource(R.string.account_sync_settings_help))
        fr.leslignesclaires.kybernow.ui.settings.SwitchRow(title, help, syncSettings) { onSyncSettings(it) }
    }
    Body(stringResource(R.string.account_section_help), size = 13f, color = Kn.muted)
    // En bas : le code de cet appareil, que le gestionnaire d'un relais privé compare (sans clé, rien).
    deviceCode?.takeIf { it.isNotBlank() }?.let { DeviceCodeRow(it) }
}

/**
 * « Code de cet appareil : {code} » et son aide « Pour un relais privé : son gestionnaire le compare avant d'accepter cet
 * appareil. » (docs/relais-prive-et-sso.md, 3). Au toucher, un appui long le sélectionne pour le copier ; au téléviseur,
 * la rangée prend le focus (lecture seule).
 */
@Composable
internal fun DeviceCodeRow(code: String) {
    val s = LocalScale.current
    val row = @Composable {
        Column(Modifier.panel().fillMaxWidth().padding(s.dp(16f)), verticalArrangement = Arrangement.spacedBy(s.dp(4f))) {
            Body(stringResource(R.string.account_device_code, code), size = 16f)
            Body(stringResource(R.string.account_device_code_help), size = 13f, color = Kn.muted)
        }
    }
    if (s.tv) FocusCard({}, Modifier.fillMaxWidth()) { row() } else SelectionContainer { row() }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun AccountRow(a: AccountSummary, onManage: () -> Unit, onSignOut: () -> Unit) {
    val s = LocalScale.current
    var asking by remember(a.key) { mutableStateOf(false) }
    val confirm = remember { FocusRequester() }
    LaunchedEffect(asking) { if (asking && s.tv) runCatching { confirm.requestFocus() } }
    Column(
        Modifier.panel().then(if (asking) Modifier.border(BorderStroke(1.dp, Kn.warn.copy(alpha = 0.5f)), RoundedCornerShape(18.dp)) else Modifier).fillMaxWidth().padding(s.dp(16f)),
        verticalArrangement = Arrangement.spacedBy(s.dp(8f)),
    ) {
        Body(a.displayName, size = 17f, weight = 600, maxLines = 1)
        if (a.name.isNotBlank() && a.email.isNotBlank()) Body(a.email, size = 14f, color = Kn.frost2, maxLines = 1)
        Mono(a.relayLabel, size = 12f, color = Kn.muted, maxLines = 1)
        if (!asking) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(s.dp(8f)), verticalArrangement = Arrangement.spacedBy(s.dp(8f))) {
                GlassButton(stringResource(R.string.account_manage), onManage)
                GlassButton(stringResource(R.string.account_sign_out), { asking = true })
            }
        } else {
            Body(stringResource(R.string.account_sign_out_confirm, a.displayName), size = 15f)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(s.dp(8f)), verticalArrangement = Arrangement.spacedBy(s.dp(8f))) {
                GlassButton(stringResource(R.string.account_sign_out), { asking = false; onSignOut() }, Modifier.focusRequester(confirm))
                GlassButton(stringResource(R.string.cancel), { asking = false })
            }
        }
    }
}

// MARK: - Gérer le compte au téléviseur, confirmation de « Se déconnecter »

/**
 * « Gérer le compte » au téléviseur (pas toujours de navigateur, docs/link-ui.md, « Comptes KyberNow ») : le QR code de
 * `https://{relais}/compte`, dessous « Scannez ce code avec votre téléphone pour ouvrir la page du compte. », et « Retour ».
 */
@Composable
fun AccountManageQrDialog(account: AccountSummary, onClose: () -> Unit) {
    Dialog(onDismissRequest = onClose) { AccountManageQrContent(account, onClose) }
}

/** Le contenu de « Gérer le compte » au téléviseur (à part pour les captures). */
@Composable
fun AccountManageQrContent(account: AccountSummary, onClose: () -> Unit) {
    val s = LocalScale.current
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
    Column(
        Modifier.widthIn(max = s.dp(560f)).clip(RoundedCornerShape(22.dp)).background(Kn.ink).border(BorderStroke(1.dp, Kn.line), RoundedCornerShape(22.dp))
            .verticalScroll(rememberScrollState()).padding(s.dp(26f)),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(s.dp(14f)),
    ) {
        Title(account.displayName, size = 26f, maxLines = 1)
        QrCode(account.console, 200f, stringResource(R.string.account_manage))
        Body(stringResource(R.string.account_manage_qr), size = 15f, color = Kn.frost2)
        Mono(account.console.removePrefix("https://"), size = 13f, color = Kn.frost, maxLines = 1)
        GlassButton(stringResource(R.string.account_back), onClose, Modifier.focusRequester(first))
    }
}

/**
 * « Se déconnecter » depuis le bouton du compte de l'accueil : la confirmation des réglages (« Se déconnecter de
 * {compte} ? Ses ordinateurs quittent cet appareil ; ceux que vous avez appairés restent. »), « Se déconnecter »,
 * « Annuler ».
 */
@Composable
fun SignOutDialog(account: AccountSummary, onConfirm: () -> Unit, onCancel: () -> Unit) {
    Dialog(onDismissRequest = onCancel) { SignOutContent(account, onConfirm, onCancel) }
}

/** Le contenu de la confirmation de « Se déconnecter » (à part pour les captures). */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SignOutContent(account: AccountSummary, onConfirm: () -> Unit, onCancel: () -> Unit) {
    val s = LocalScale.current
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { if (s.tv) runCatching { first.requestFocus() } }
    Column(
        Modifier.widthIn(max = s.dp(560f)).clip(RoundedCornerShape(22.dp)).background(Kn.ink).border(BorderStroke(1.dp, Kn.warn.copy(alpha = 0.5f)), RoundedCornerShape(22.dp))
            .verticalScroll(rememberScrollState()).padding(s.dp(24f)),
        verticalArrangement = Arrangement.spacedBy(s.dp(16f)),
    ) {
        Body(stringResource(R.string.account_sign_out_confirm, account.displayName), size = 16f)
        FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(s.dp(10f), Alignment.End), verticalArrangement = Arrangement.spacedBy(s.dp(10f))) {
            GlassButton(stringResource(R.string.cancel), onCancel)
            GlassButton(stringResource(R.string.account_sign_out), onConfirm, Modifier.focusRequester(first))
        }
    }
}
