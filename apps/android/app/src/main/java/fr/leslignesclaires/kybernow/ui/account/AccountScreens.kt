package fr.leslignesclaires.kybernow.ui.account

import androidx.activity.compose.BackHandler
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.res.stringResource
import fr.leslignesclaires.kybernow.KyberNowApp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.AccessRequest
import fr.leslignesclaires.kybernow.core.AccountCode
import fr.leslignesclaires.kybernow.core.AccountReply
import fr.leslignesclaires.kybernow.core.Accounts
import fr.leslignesclaires.kybernow.core.RelayProbe
import fr.leslignesclaires.kybernow.core.StoredAccount
import fr.leslignesclaires.kybernow.core.TvCode
import fr.leslignesclaires.kybernow.core.TvPoll
import fr.leslignesclaires.kybernow.ui.home.HomeBlock
import fr.leslignesclaires.kybernow.ui.start.DeviceAccessPage
import fr.leslignesclaires.kybernow.ui.start.RelayPage
import fr.leslignesclaires.kybernow.ui.start.TvAccountPage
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
fun AccountCodeScreen(relay: String, onApproved: (StoredAccount) -> Unit, onOtherRelay: () -> Unit, onBack: () -> Unit, block: HomeBlock? = null) {
    // « Nouveau code » relance tout (un nouveau code, une nouvelle attente).
    var attempt by remember { mutableIntStateOf(0) }
    var asking by remember { mutableStateOf<String?>(null) }
    val step = rememberTvCode(relay, attempt, onApproved)
    asking?.let { r -> return AccessScreen(r, { asking = null; attempt++ }, onOtherRelay, { asking = null }, block) }
    TvAccountPage(block, step, Accounts.relayLabel(relay), onOtherRelay, onBack, { attempt++ }, { asking = it })
}

/** La demande d'accès à [relay], avec son attente. */
@Composable
private fun AccessScreen(relay: String, connect: () -> Unit, other: () -> Unit, back: () -> Unit, block: HomeBlock?) {
    BackHandler { back() }
    val (step, ask) = rememberRequestAccess(relay)
    DeviceAccessPage(block, relay, step, ask, connect, other, back)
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
                // « Retour » pendant la demande : le compte accordé à ce moment-là ne reste pas ouvert chez le relais.
                val r = fr.leslignesclaires.kybernow.core.Late.finish({ Accounts.tvPoll(code) }) { ((it as? AccountReply.Ok)?.value as? TvPoll.Approved)?.let { a -> app.accounts.close(a.account) } }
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
 * « Un autre relais » : l'adresse tapée, vérifiée pendant la frappe par le cœur ([rememberRelayCheck]). [onChosen] reçoit la
 * forme normale du relais, puis la connexion suit (onglet personnalisé, ou le code à la télé) ; « Continuer » n'est actif que
 * pour un relais joint qui a des comptes.
 */
@Composable
fun AccountRelayScreen(onChosen: (String) -> Unit, onBack: () -> Unit, block: HomeBlock? = null) {
    var text by remember { mutableStateOf("") }
    var asking by remember { mutableStateOf<String?>(null) }
    val check = rememberRelayCheck(text)
    asking?.let { r -> return AccessScreen(r, { onChosen(r) }, { asking = null }, { asking = null }, block) }
    RelayPage(block, text, check, { text = it }, { (check as? RelayCheck.Reached)?.probe?.takeIf { it.accounts }?.let { onChosen(it.relay) } }, { asking = it }, { onChosen(Accounts.DEFAULT_RELAY) }, onBack)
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
