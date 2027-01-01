package fr.leslignesclaires.kybernow.ui.share

import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.core.content.ContextCompat
import fr.leslignesclaires.kybernow.KyberNowApp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.BorrowAsk
import fr.leslignesclaires.kybernow.core.BorrowReply
import fr.leslignesclaires.kybernow.core.ConsoleClient
import fr.leslignesclaires.kybernow.core.Core
import fr.leslignesclaires.kybernow.core.FriendCheck
import fr.leslignesclaires.kybernow.core.Invite
import fr.leslignesclaires.kybernow.core.InviteCode
import fr.leslignesclaires.kybernow.core.InviteReply
import fr.leslignesclaires.kybernow.core.JoinReply
import fr.leslignesclaires.kybernow.core.Late
import fr.leslignesclaires.kybernow.core.Lend
import fr.leslignesclaires.kybernow.core.Loan
import fr.leslignesclaires.kybernow.core.PendingBorrow
import fr.leslignesclaires.kybernow.core.PendingJoin
import fr.leslignesclaires.kybernow.core.Relays
import fr.leslignesclaires.kybernow.core.Share
import fr.leslignesclaires.kybernow.core.ShareFound
import fr.leslignesclaires.kybernow.core.ShareLink
import fr.leslignesclaires.kybernow.core.ShareQuality
import fr.leslignesclaires.kybernow.core.ShareTarget
import fr.leslignesclaires.kybernow.model.Host
import fr.leslignesclaires.kybernow.model.Screen
import fr.leslignesclaires.kybernow.ui.add.QrScanner
import fr.leslignesclaires.kybernow.ui.cristal.JourneyAct
import fr.leslignesclaires.kybernow.ui.cristal.texts
import fr.leslignesclaires.kybernow.ui.home.HomeBlock
import fr.leslignesclaires.kybernow.ui.lend.Borrowing
import fr.leslignesclaires.kybernow.ui.start.CheckPage
import fr.leslignesclaires.kybernow.ui.start.InvitePage
import fr.leslignesclaires.kybernow.ui.start.WrongPage
import fr.leslignesclaires.kybernow.ui.start.JoinOverPage
import fr.leslignesclaires.kybernow.ui.start.JoinPage
import fr.leslignesclaires.kybernow.ui.start.JoinWait
import fr.leslignesclaires.kybernow.ui.start.ScanPage
import fr.leslignesclaires.kybernow.model.UiSound
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * « Rejoindre avec un code » (KyberNow Share, docs/link-ui.md, « Partage ») : le code à six chiffres
 * (le clavier numérique d'Android au téléphone et à la tablette, un pavé à la télécommande au
 * téléviseur), « Votre prénom » (le nom de l'appareil, retenu), « Qualité de l'image » (« Auto » proposé, le choix retenu),
 * « Rejoindre ». « Auto » envoie ce que l'appareil sait afficher (son écran) et décoder (`MediaCodec`). Le code part aux
 * ordinateurs trouvés sur le réseau, comme l'appairage ; celui qui partage répond. Un lien
 * `kybernow://join` ou un QR code ([link]) fixe la Station et le code : l'écran s'ouvre rempli, et rien ne part
 * avant « Rejoindre » (le QR code lu avec « QR code » de cet écran en fait autant). Rien n'est ajouté aux
 * ordinateurs de l'appareil : [onJoined] ouvre la session d'invité.
 *
 * Hors de chez soi (docs/relais.md) : le code part au réseau et, en même temps, au relais (le relais de KyberNow et ceux des
 * ordinateurs de l'appareil) ; un lien ou un QR code qui porte `relay` et `sid` ouvre le relais de la même façon, Admin
 * épinglé. Un invité venu par le relais attend l'accord de l'hôte (« En attente de l'accord de l'hôte… », « Annuler ») ;
 * s'il refuse, ne répond pas (120 s) ou que le relais se tait, l'écran le dit avec les textes du cœur.
 *
 * Un code d'invitation (docs/invitations.md) : l'écran devient « Ajouter {ordinateur} » et demande le mot de passe de
 * l'invitation ([InvitePage]) ; accepté, l'ordinateur est gardé comme un ordinateur appairé (avec son relais, pour
 * l'ouvrir hors de chez soi ; le même ordinateur déjà sur l'accueil, même empreinte d'Admin, prend le nouvel accès) et
 * [onInvited] le montre sur l'accueil.
 */
@Composable
fun JoinScreen(
    link: ShareLink?,
    unreadable: Boolean = false,
    onBack: () -> Unit,
    onJoined: (ShareFound) -> Unit,
    onBorrowed: (Loan, BorrowAsk) -> Unit = { _, _ -> },
    onInvited: (Host) -> Unit = {},
    block: HomeBlock? = null,
) {
    val app = KyberNowApp.instance
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val hasCamera = remember { context.packageManager.hasSystemFeature(PackageManager.FEATURE_CAMERA_ANY) }
    var busy by remember { mutableStateOf(false) }
    val unreadableText = stringResource(R.string.share_link_unreadable)
    var error by remember { mutableStateOf(if (unreadable) unreadableText else null) }
    // La demande en attente de l'accord de l'hôte, et le travail qui l'attend.
    var waiting by remember { mutableStateOf<PendingJoin?>(null) }
    var work by remember { mutableStateOf<Job?>(null) }
    // Un code de prêt (docs/pret.md) : l'emprunt en cours (« Préparation de l'ordinateur »), puis l'attente de l'hôte.
    var preparing by remember { mutableStateOf(false) }
    var borrowWaiting by remember { mutableStateOf<PendingBorrow?>(null) }
    // Un code d'invitation : le mot de passe, son envoi et son refus (écrit par le cœur, sous le champ).
    var invite by remember { mutableStateOf<InviteCode?>(null) }
    var adding by remember { mutableStateOf(false) }
    var inviteError by remember { mutableStateOf<String?>(null) }
    // Le cœur écrit les refus ; ce texte ne sert que s'il n'en donne aucun.
    val unreachable = stringResource(R.string.add_unreachable)
    // Avec un lien, la Station est donnée : on ne cherche rien sur le réseau (rien ne part avant « Rejoindre »).
    LaunchedEffect(link) { if (link == null) app.discovery.start() }
    // L'écran se ferme (Retour, la session s'ouvre ailleurs) pendant l'attente : la demande quitte la liste de l'hôte.
    val pending by rememberUpdatedState(waiting)
    val pendingBorrow by rememberUpdatedState(borrowWaiting)
    DisposableEffect(Unit) { onDispose { pending?.let(Share::cancel); pendingBorrow?.let(Lend::cancel) } }

    // Retour ou « Annuler » : l'écran revient au code (rien n'a été ajouté).
    val leaveInvite = { work?.cancel(); invite = null; adding = false; inviteError = null }
    // Avant toute autre page de cet écran : le retour du QR code ne rejoue pas une erreur déjà dite.
    LaunchedEffect(error) { if (error != null) app.sounds.play(UiSound.SNAG) }
    LaunchedEffect(inviteError) { if (inviteError != null) app.sounds.play(UiSound.SNAG) }
    BackHandler(enabled = invite != null) { leaveInvite() }
    // L'empreinte d'Admin se compare avant que le mot de passe soit demandé.
    var print by remember(invite) { mutableStateOf<FriendCheck?>(null) }
    var looks by remember(invite) { mutableIntStateOf(0) }
    LaunchedEffect(invite, looks) {
        val code = invite ?: return@LaunchedEffect
        val seen = if (code.route == null) ConsoleClient(code.target.host, code.target.port).use { c -> c.probe(); c.fingerprintSeen } else null
        if (invite === code) print = code.check(seen, app.hosts.hosts.value).also { inviteError = if (it == FriendCheck.Silent) unreachable else null }
    }
    invite?.let { code ->
        (print as? FriendCheck.Compare)?.let { p ->
            return CheckPage(block, code.computer, Core.shortFingerprint(p.fingerprint), { print = FriendCheck.Sure(p.fingerprint) }, { print = FriendCheck.Changed }, leaveInvite, away = true)
        }
        if (print == FriendCheck.Changed) return WrongPage(block, leaveInvite, leaveInvite)
        val sure = (print as? FriendCheck.Sure)?.fingerprint
        InvitePage(
            block, code.computer, adding || print == null, inviteError, leaveInvite,
            add = { password ->
                if (sure == null) { inviteError = null; print = null; looks++ } else if (!adding) {
                    adding = true
                    inviteError = null
                    work = scope.launch {
                        // Annulée pendant l'envoi : l'invitation a pu servir. L'ordinateur est gardé, sans rien ouvrir.
                        val keep = { r: InviteReply.Added -> r.invited.host(app.hosts.hosts.value, code.computer).also { app.hosts.put(it, r.invited.password) } }
                        val reply = Late.finish({ Invite.redeem(code.compared(sure), password, app.device) }) { r -> if (r is InviteReply.Added) keep(r) }
                        adding = false
                        when (reply) {
                            is InviteReply.Added -> {
                                // Gardé comme un ordinateur appairé par code : son compte, son empreinte, son relais.
                                val host = keep(reply)
                                invite = null
                                onInvited(app.hosts.get(host.id) ?: host)
                            }
                            is InviteReply.Refused -> inviteError = reply.message.ifBlank { unreachable }
                        }
                    }
                }
            },
        )
        return
    }

    // Un QR code lu ici fait comme un lien : la Station et le code sont remplis, il reste à toucher « Rejoindre ».
    var scanning by remember { mutableStateOf(false) }
    var scanned by remember(link) { mutableStateOf<ShareLink?>(null) }
    val shown = link ?: scanned
    if (scanning) {
        BackHandler { scanning = false }
        var granted by remember { mutableStateOf(ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) }
        val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted = it }
        LaunchedEffect(Unit) { if (!granted) ask.launch(Manifest.permission.CAMERA) }
        val t = texts()
        ScanPage(
            block, if (granted) ({ m -> QrScanner(m) { text -> Share.parseLink(text)?.let { scanned = it; scanning = false } } }) else null,
            t.link("start.scan.scanTheQrCode"), t.link("start.join.theCodeOfAShare"), JourneyAct(t.link("start.join.joinWithACode")) { scanning = false }, { scanning = false },
        )
        return
    }
    // L'hôte a répondu non, ou pas du tout, à une demande qui l'attendait : sa page, et la même demande de nouveau.
    var over by remember { mutableStateOf<Boolean?>(null) }
    var asked by remember { mutableStateOf<Triple<String, String, ShareQuality>?>(null) }
    val wait = when { waiting != null || borrowWaiting != null -> JoinWait.HOST; preparing -> JoinWait.PREPARING; busy -> JoinWait.SEARCHING; else -> JoinWait.NONE }
    // Le code part au lien ou au QR code ([shown]) ou, sans eux, aux ordinateurs trouvés sur le réseau et aux relais.
    val join = { digits: String, name: String, quality: ShareQuality ->
        if (!busy) {
            busy = true
            error = null
            over = null
            asked = Triple(digits, name, quality)
            val who = name.trim().ifEmpty { app.device.name }
            work = scope.launch {
                // « Auto » : l'écran de l'appareil et ce que son décodeur suit (la Station tranche d'après l'écran du partage).
                val auto = withContext(Dispatchers.Default) { Share.autoQuality(Screen.of(context).current, app.decoders) }
                val reply = if (shown != null) Share.joinLink(shown, digits, who, app.device, app.decoders, quality, auto)
                else Share.join(stations(), digits, who, app.device, app.decoders, quality, auto, relays = relays())
                // Venu par le relais : l'hôte doit accepter (ou refuser, ou ne pas répondre).
                val answer = if (reply is JoinReply.Pending) {
                    waiting = reply.pending
                    Share.waitForHost(reply.pending, app.decoders)
                } else reply
                waiting = null
                when (answer) {
                    is JoinReply.Joined -> {
                        busy = false
                        app.guestName = who
                        app.guestQuality = quality
                        if (reply is JoinReply.Pending) app.sounds.play(UiSound.KEY)
                        onJoined(answer.found)
                    }
                    is JoinReply.Refused -> {
                        busy = false
                        val silent = answer.kind == "expired"
                        if (reply is JoinReply.Pending && (silent || answer.kind == "refused")) over = silent else error = answer.message.ifBlank { unreachable }
                    }
                    // Jamais : `waitForHost` n'en rend pas.
                    is JoinReply.Pending -> { busy = false; error = unreachable }
                    // Un code d'invitation : « Ajouter {ordinateur} », le mot de passe de l'invitation.
                    is JoinReply.Invite -> {
                        busy = false
                        inviteError = null
                        invite = answer.code
                    }
                    // Un code de prêt : emprunter l'ordinateur avec ce code, l'écran de l'appareil (« Préparation de
                    // l'ordinateur »), puis, s'il est utilisé, attendre l'accord de l'hôte (« En attente de {hôte}… »).
                    is JoinReply.Lend -> {
                        val ask = Borrowing.ask(context, answer.code.target, answer.code.route, who, code = answer.code.code)
                        preparing = true
                        val first = Lend.borrow(ask)
                        val reply = if (first is BorrowReply.Pending) {
                            preparing = false
                            borrowWaiting = first.pending
                            Lend.waitForHost(first.pending)
                        } else first
                        borrowWaiting = null
                        preparing = false
                        busy = false
                        when (reply) {
                            is BorrowReply.Ready -> {
                                app.guestName = who
                                if (first is BorrowReply.Pending) app.sounds.play(UiSound.KEY)
                                onBorrowed(reply.loan, ask)
                            }
                            is BorrowReply.Refused -> error = reply.message.ifBlank { unreachable }
                            is BorrowReply.Pending -> error = unreachable
                        }
                    }
                }
            }
        }
    }
    LaunchedEffect(over) { if (over != null) app.sounds.play(UiSound.SNAG) }
    over?.let { silent -> return JoinOverPage(block, silent, { asked?.let { (d, n, q) -> join(d, n, q) } }, onBack) }
    JoinPage(
        block, shown, app.guestName, app.guestQuality, wait, error, if (link == null && hasCamera) ({ scanning = true }) else null, onBack,
        waitingFor = borrowWaiting?.host?.ifBlank { null },
        // « Annuler » : la demande est retirée chez l'hôte, l'écran revient au code.
        cancel = {
            waiting?.let(Share::cancel)
            borrowWaiting?.let(Lend::cancel)
            work?.cancel()
            waiting = null
            borrowWaiting = null
            preparing = false
            busy = false
        },
        join = join,
    )
}

/**
 * Les relais des ordinateurs de l'appareil (`info.relay.server`, gardés avec eux, sous leur forme normale, sans doublon) :
 * le code leur est demandé aussi. Le relais public (`share.kybernow.app`) n'y est pas : le cœur l'interroge toujours.
 */
private fun relays(): List<String> = KyberNowApp.instance.hosts.hosts.value.mapNotNull { it.relay?.server }.map(Relays::normalize).distinct()

/**
 * Les ordinateurs parmi lesquels chercher celui du code : ceux du réseau (on les attend 2 s au plus s'il n'y en a pas
 * encore), et ceux de l'app avec leur empreinte gardée, les seuls à recevoir le code quand aucun relais ne répond.
 */
private suspend fun stations(): List<ShareTarget> {
    val discovery = KyberNowApp.instance.discovery
    var waited = 0
    while (discovery.found.value.isEmpty() && waited < 2000) {
        delay(250)
        waited += 250
    }
    return discovery.found.value.map { ShareTarget(it.address, it.port, null) } +
        KyberNowApp.instance.hosts.hosts.value.filter { it.address.isNotBlank() && !it.fingerprint.isNullOrBlank() }.map { ShareTarget(it.address, it.port, it.fingerprint, known = true) }
}
