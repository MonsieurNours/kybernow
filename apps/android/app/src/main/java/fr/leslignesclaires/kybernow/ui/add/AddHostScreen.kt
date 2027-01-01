package fr.leslignesclaires.kybernow.ui.add

import android.Manifest
import android.content.pm.PackageManager
import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.core.content.ContextCompat
import fr.leslignesclaires.kybernow.KyberNowApp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.ConsoleClient
import fr.leslignesclaires.kybernow.core.Core
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.core.Lend
import fr.leslignesclaires.kybernow.core.LendInvite
import fr.leslignesclaires.kybernow.core.LendStatus
import fr.leslignesclaires.kybernow.core.PairAsk
import fr.leslignesclaires.kybernow.core.PairState
import fr.leslignesclaires.kybernow.core.Reply
import fr.leslignesclaires.kybernow.core.Share
import fr.leslignesclaires.kybernow.core.ShareLink
import fr.leslignesclaires.kybernow.core.FriendCheck
import fr.leslignesclaires.kybernow.core.ShareTarget
import fr.leslignesclaires.kybernow.core.friendCheck
import fr.leslignesclaires.kybernow.model.BorrowedComputer
import fr.leslignesclaires.kybernow.model.Host
import fr.leslignesclaires.kybernow.playstation.PsConsole
import fr.leslignesclaires.kybernow.playstation.PsFound
import fr.leslignesclaires.kybernow.ui.cristal.JourneyAct
import fr.leslignesclaires.kybernow.ui.cristal.texts
import fr.leslignesclaires.kybernow.ui.home.HomeBlock
import fr.leslignesclaires.kybernow.ui.playstation.PlayStationPages
import fr.leslignesclaires.kybernow.ui.playstation.PsStep
import fr.leslignesclaires.kybernow.ui.playstation.psStepBack
import fr.leslignesclaires.kybernow.ui.playstation.startPairing
import fr.leslignesclaires.kybernow.ui.start.AccessPage
import fr.leslignesclaires.kybernow.ui.start.AddListPage
import fr.leslignesclaires.kybernow.ui.start.AddWays
import fr.leslignesclaires.kybernow.ui.start.AddedPage
import fr.leslignesclaires.kybernow.ui.start.AddressPage
import fr.leslignesclaires.kybernow.ui.start.CheckPage
import fr.leslignesclaires.kybernow.ui.start.ComparePage
import fr.leslignesclaires.kybernow.ui.start.DeclinedPage
import fr.leslignesclaires.kybernow.ui.start.LentPage
import fr.leslignesclaires.kybernow.ui.start.ScanPage
import fr.leslignesclaires.kybernow.ui.start.Seen
import fr.leslignesclaires.kybernow.ui.start.WrongPage
import fr.leslignesclaires.kybernow.model.UiSound
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** Un ordinateur à joindre : adresse et port d'Admin, nom, empreinte attendue. */
data class Target(val address: String, val port: Int, val name: String, val fingerprint: String?) {
    /** Comme on l'écrirait : « hôte:port », « [IPv6]:port ». */
    val typed get() = if (address.contains(':') && !address.startsWith("[")) "[$address]:$port" else "$address:$port"
}

/** Lien d'appairage d'Admin : `kybernow://adresse:port?name=…&fp=sha256:…` (aucun secret). */
object PairingLink {
    fun parse(text: String): Target? {
        val uri = runCatching { Uri.parse(text.trim()) }.getOrNull() ?: return null
        if (uri.scheme != "kybernow") return null
        val host = uri.host ?: return null
        val port = if (uri.port > 0) uri.port else return null
        return Target(host, port, uri.getQueryParameter("name") ?: host, uri.getQueryParameter("fp"))
    }
}

/** Où en est l'ajout. */
private sealed class Step {
    data object Choose : Step()
    /** Le code à comparer avec l'ordinateur choisi. [known] : son empreinte est comparée, ou vient de l'écran d'Admin (QR code). */
    data class Code(val target: Target, val known: Boolean = false) : Step()
    /** La demande n'a pas abouti. */
    data class Declined(val target: Target, val title: String, val why: String, val known: Boolean = false) : Step()
    data object Scan : Step()
    /** [friend] : l'ordinateur d'un ami, qui n'est pas dans la liste ; [typed] : l'adresse d'un lien, à confirmer. */
    data class Address(val friend: Boolean = false, val typed: String = "") : Step()
    /** Premier contact par adresse, ou sans être devant : l'empreinte vue, à confirmer. [code] : avant le code d'une Station d'avant la 0.90. */
    data class Verify(val target: Target, val seen: String, val friend: Boolean = false, val invite: Friend? = null, val code: Boolean = false) : Step()
    data object Wrong : Step()
    data class Account(val target: Target, val known: Boolean = false) : Step()
    data class Added(val host: Host) : Step()
    data object PlayStation : Step()
    /** « Avec un compte d'ami » : l'ordinateur de l'ami se choisit sur le réseau. */
    data object FriendList : Step()
    /**
     * Un compte d'ami (prêt de l'ordinateur, docs/pret.md) : la Station d'un ami, son identifiant (donné par le lien
     * d'invitation), le relais du lien ; [name] : le nom annoncé sur le réseau, à défaut l'adresse ; [invitedBy] : le prénom
     * de l'hôte donné par le lien. [sure] : l'empreinte est comparée ; sinon elle se compare avant que le mot de passe
     * parte, annonce du réseau, lien et QR code compris.
     */
    data class Friend(
        val target: ShareTarget, val name: String, val login: String = "", val relay: String? = null, val sid: String? = null, val route: String? = null, val invitedBy: String? = null,
        val sure: Boolean = false,
    ) : Step() {
        companion object {
            fun of(invite: LendInvite) = Friend(invite.target, invite.target.host, invite.login, invite.relay, invite.sid, invite.route, invite.name)
        }
    }
    /** Le compte d'ami accepté : « {hôte} vous prête son ordinateur. » et « Ajouter ». */
    data class FriendConfirm(val friend: Friend, val login: String, val password: String, val remember: Boolean, val status: LendStatus) : Step()
}

/**
 * « Ajouter un ordinateur » (docs/refonte-0.90, `parcours`) : une page à la fois. Un ordinateur du réseau : le code, sur lui
 * seul ; sans être devant, son empreinte puis l'identifiant. Une adresse, un QR code d'Admin, un compte d'ami, une console.
 * [connect] : ouvrir l'ordinateur qui vient d'être ajouté ; [account] : connecter un compte (nul : il y en a un).
 */
@Composable
fun AddHostScreen(
    initial: Target?,
    onDone: (Host) -> Unit,
    onBack: () -> Unit,
    onShareLink: (ShareLink) -> Unit = {},
    /** Un lien d'invitation `kybernow://borrow` : l'écran s'ouvre sur le compte d'ami, l'identifiant rempli. */
    invite: LendInvite? = null,
    /** Un lien `kybernow://borrow` illisible : dit sur la page, et l'ordinateur de l'ami se choisit sur le réseau. */
    inviteUnreadable: Boolean = false,
    /** L'ordinateur prêté ajouté à l'accueil (« Ordinateur de {hôte} »). */
    onFriendAdded: (BorrowedComputer) -> Unit = {},
    /** Une console trouvée à associer (carte « Sur le réseau » de l'accueil) : l'association s'ouvre tout de suite. */
    pairConsole: String? = null,
    /** La console associée, et s'il faut y jouer tout de suite : l'accueil la choisit. */
    onConsolePaired: (PsConsole, Boolean) -> Unit = { _, _ -> },
    block: HomeBlock? = null,
    connect: (Host) -> Unit = onDone,
    join: () -> Unit = {},
    account: (() -> Unit)? = null,
    /** Arriver sur la caméra (« Scanner », à l'accueil). */
    scan: Boolean = false,
    /** [initial] vient d'être touché : la demande part tout de suite. */
    ask: Boolean = false,
) {
    val app = KyberNowApp.instance
    val context = LocalContext.current
    val t = texts()
    val scope = rememberCoroutineScope()
    val announced by app.discovery.found.collectAsState()
    val hosts by app.hosts.hosts.collectAsState()
    val tv = app.form == FormFactor.TV
    val hasCamera = remember { !tv && context.packageManager.hasSystemFeature(PackageManager.FEATURE_CAMERA_ANY) }
    var psStep by remember { mutableStateOf<PsStep>(pairConsole?.let { id -> app.ps.found.value[id]?.let { startPairing(app.ps, it) } } ?: PsStep.Tab) }
    var step by remember {
        mutableStateOf(
            when {
                invite != null -> Step.Friend.of(invite)
                // Un lien peut venir de n'importe qui : son adresse d'abord, puis l'empreinte vue d'ici, à comparer à celle
                // d'Admin. Celle du lien ne prouve rien. Un ordinateur touché à l'accueil : sa demande part.
                initial != null -> if (ask) Step.Code(initial) else Step.Address(typed = initial.typed)
                pairConsole != null -> Step.PlayStation
                inviteUnreadable -> Step.FriendList
                scan && hasCamera -> Step.Scan
                else -> Step.Choose
            },
        )
    }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    fun to(s: Step) { busy = false; error = null; step = s }
    // Une réponse qui arrive après un « Retour » ne ramène pas sur la page quittée.
    fun from(at: Step, body: () -> Unit) { if (step === at) body() }
    val list = { to(Step.Choose) }
    LaunchedEffect(Unit) { app.discovery.start() }
    val back = {
        when {
            step is Step.PlayStation && psStepBack(psStep) { psStep = it } -> {}
            step is Step.Choose || step is Step.Added || pairConsole != null || (scan && step is Step.Scan) -> onBack()
            else -> list()
        }
    }
    BackHandler { back() }
    LaunchedEffect(error) { if (error != null) app.sounds.play(UiSound.SNAG) }
    LaunchedEffect(step) { if (step is Step.Declined) app.sounds.play(UiSound.SNAG) }
    val refused = stringResource(R.string.add_account_refused)
    val changed = stringResource(R.string.add_certificate_mismatch)
    val unreachable = stringResource(R.string.add_unreachable)

    when (val st = step) {
        Step.Choose -> AddListPage(
            block, announced.map { a -> Seen(a.serviceName, a.name, a.address, hosts.any { h -> h.fingerprint != null && h.fingerprint == a.fingerprint || fr.leslignesclaires.kybernow.core.Core.sameFingerprint(h.fingerprint, a.fingerprint) || h.address == a.address && h.port == a.port }) },
            { s -> announced.firstOrNull { it.serviceName == s.id }?.let { a -> to(Step.Code(Target(a.address, a.port, a.name, a.fingerprint))) } },
            AddWays(if (hasCamera) ({ to(Step.Scan) }) else null, { to(Step.Address()) }, account, join, { to(Step.FriendList) }, { psStep = PsStep.Tab; to(Step.PlayStation) }), onBack,
        )
        is Step.Code -> {
            // Six cases vides le temps de le calculer avec l'ordinateur.
            var code by remember(st) { mutableStateOf("      ") }
            val declined = t.link("start.compareCode.theRequestWasDeclinedOn", "n" to st.target.name) to t.link("start.compareCode.ifThatWasAMistake")
            val expired = t.link("start.joinNoAnswer.nobodyAnswered") to stringResource(R.string.add_code_expired)
            val old = stringResource(R.string.add_code_update_station)
            LaunchedEffect(st) {
                val asked = ConsoleClient(st.target.address, st.target.port, pinned = st.target.fingerprint).use { it.pairAsk(app.device, st.known) }
                val (id, print) = when (asked) {
                    is Reply.Ok -> when (val a = asked.value) {
                        is PairAsk.Ready -> { code = a.code; a.id to a.fingerprint }
                        is PairAsk.Old -> { from(st) { to(Step.Verify(st.target, a.fingerprint, code = true)) }; return@LaunchedEffect }
                    }
                    is Reply.Failed -> {
                        android.util.Log.w("KyberNow", "code : demande refusée (${asked.code} ${asked.message})")
                        to(Step.Declined(st.target, st.target.name, if (asked.unknownCall) old else if (asked.certificateChanged) changed else asked.message.ifBlank { unreachable }, st.known))
                        return@LaunchedEffect
                    }
                }
                while (true) {
                    delay(2000)
                    val r = ConsoleClient(st.target.address, st.target.port, pinned = print).use { c -> c.pairStatus(id) }
                    val now = (r as? Reply.Ok)?.value ?: continue
                    when (now.state) {
                        PairState.ACCEPTED -> {
                            val h = known(hosts, print)?.copy(address = st.target.address, port = st.target.port, user = now.username ?: "", paired = true)
                                ?: Host(name = st.target.name, address = st.target.address, port = st.target.port, fingerprint = print, user = now.username ?: "", paired = true)
                            app.hosts.put(h, now.password ?: "")
                            app.sounds.play(UiSound.KEY)
                            to(Step.Added(app.hosts.get(h.id) ?: h))
                            return@LaunchedEffect
                        }
                        PairState.REFUSED -> { to(Step.Declined(st.target, declined.first, declined.second, st.known)); return@LaunchedEffect }
                        PairState.EXPIRED -> { to(Step.Declined(st.target, expired.first, expired.second, st.known)); return@LaunchedEffect }
                        PairState.PENDING -> {}
                    }
                }
            }
            ComparePage(block, st.target.name, code, list, {
                // Pas devant l'ordinateur : l'empreinte d'abord, sauf si un lien d'Admin l'a déjà donnée.
                if (st.known) to(Step.Account(st.target, known = true))
                else scope.launch {
                    val seen = st.target.fingerprint ?: ConsoleClient(st.target.address, st.target.port).use { c -> c.probe(); c.fingerprintSeen }
                    from(st) { to(if (seen != null) Step.Verify(st.target, seen) else Step.Declined(st.target, st.target.name, unreachable)) }
                }
            }, back)
        }
        is Step.Declined -> DeclinedPage(block, st.title, st.why, { to(Step.Code(st.target, st.known)) }, list, back)
        Step.Scan -> {
            var granted by remember { mutableStateOf(ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) }
            val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted = it }
            LaunchedEffect(Unit) { if (!granted) ask.launch(Manifest.permission.CAMERA) }
            // Le QR code d'un partage mène à « Rejoindre avec un code » ; celui d'une invitation, au compte d'ami.
            ScanPage(
                block, if (granted) ({ m -> QrScanner(m) { text -> PairingLink.parse(text)?.let { to(Step.Account(it, known = true)) } ?: Share.parseLink(text)?.let(onShareLink) ?: Lend.parseInvite(text)?.let { to(Step.Friend.of(it)) } } }) else null,
                t.link("start.scan.scanTheQrCode"), t.link("start.scan.onTheComputerOpenAdmin"), JourneyAct(t.link("start.add.enterAnAddress")) { to(Step.Address()) }, back,
            )
        }
        is Step.Address -> AddressPage(block, st.typed, busy, error, { text ->
            // Un lien collé à la place d'une adresse : le même chemin que s'il avait été ouvert, sans rien croire de ce qu'il dit.
            Share.parseLink(text)?.let { return@AddressPage onShareLink(it) }
            Lend.parseInvite(text)?.let { return@AddressPage to(Step.Friend.of(it)) }
            val typed = PairingLink.parse(text)?.typed ?: text
            busy = true; error = null; scope.launch { find(typed, { f -> from(st) { psStep = startPairing(app.ps, f); to(Step.PlayStation) } }, { g, seen -> from(st) { to(Step.Verify(g, seen, st.friend)) } }) { from(st) { busy = false; error = t.link("start.address.nothingAnswersAtThisAddress") } } } }, back)
        is Step.Verify -> CheckPage(block, st.target.name, Core.shortFingerprint(st.seen), { to(if (st.invite != null) st.invite.copy(target = st.invite.target.copy(fingerprint = st.seen), sure = true) else if (st.code) Step.Code(st.target.copy(fingerprint = st.seen), known = true) else if (st.friend) Step.Friend(ShareTarget(st.target.address, st.target.port, st.seen), st.target.name, sure = true) else Step.Account(st.target.copy(fingerprint = st.seen), known = true)) }, { to(Step.Wrong) }, back, away = st.friend, who = st.invite?.invitedBy)
        Step.Wrong -> WrongPage(block, list, back)
        is Step.Account -> { // Sans empreinte (un lien abîmé ou recopié à la main) : la comparer d'abord. Aucun mot de passe ne part vers un inconnu.
            val unknown = st.target.fingerprint.isNullOrBlank()
            if (unknown) LaunchedEffect(st) {
                val seen = ConsoleClient(st.target.address, st.target.port).use { c -> c.probe(); c.fingerprintSeen }
                from(st) { to(if (seen != null) Step.Verify(st.target, seen) else Step.Declined(st.target, st.target.name, unreachable, st.known)) }
            }
            AccessPage(
                block, t.link("start.credentials.yourAccessTo", "n" to st.target.name), t.link("start.credentials.theUsernameAndPasswordChosen"), if (busy || unknown) stringResource(R.string.add_contacting) else t.link("start.credentials.addTheComputer"), "", busy || unknown, error,
            { user, password ->
                busy = true; error = null
                scope.launch {
                    val (reply, seen) = ConsoleClient(st.target.address, st.target.port, user, password, st.target.fingerprint).use { c -> c.info() to c.fingerprintSeen }
                    if (step !== st) return@launch
                    busy = false
                    when (reply) {
                        is Reply.Ok -> {
                            val print = st.target.fingerprint ?: seen
                            val h = known(hosts, print)?.copy(address = st.target.address, port = st.target.port, user = user) ?: Host(
                                name = reply.value.hostname.ifBlank { st.target.name }, address = st.target.address, port = st.target.port, fingerprint = print, user = user,
                                os = reply.value.os, gpu = reply.value.gpu, av1 = reply.value.av1, virtualDisplay = reply.value.virtualDisplay,
                            )
                            app.hosts.put(h, password)
                            to(Step.Added(app.hosts.get(h.id) ?: h))
                        }
                        is Reply.Failed -> error = when { reply.unauthorized -> refused; reply.certificateChanged -> changed; else -> unreachable }
                    }
                }
            }, back, byCode = { to(Step.Code(st.target, st.known)) },
            )
        }
        is Step.Added -> AddedPage(block, st.host.name, null, { connect(st.host) }, { onDone(st.host) }, account)
        Step.PlayStation -> PlayStationPages(block, psStep, { psStep = it }, back, onConsolePaired)
        Step.FriendList -> AddListPage(
            block, announced.map { Seen(it.serviceName, it.name, it.address, false) }, { s -> announced.firstOrNull { it.serviceName == s.id }?.let { a -> to(Step.Friend(ShareTarget(a.address, a.port, a.fingerprint), a.name)) } },
            null, back, stringResource(R.string.lend_with_account), if (inviteUnreadable) stringResource(R.string.lend_invite_unreadable) else stringResource(R.string.lend_account_way), address = { to(Step.Address(friend = true)) },
        )
        is Step.Friend -> {
            var keep by remember(st) { mutableStateOf(true) }
            // L'empreinte d'abord, comme pour tout ordinateur : le mot de passe ne part que vers celle qu'on a comparée.
            val old = app.hosts.borrowed.value.firstOrNull { (it.address == st.target.host && it.port == st.target.port || Core.sameFingerprint(it.fingerprint, st.target.fingerprint)) && it.login == st.login }?.fingerprint
            var tries by remember(st) { mutableIntStateOf(0) }
            var silent by remember(st) { mutableStateOf(false) }
            val before = friendCheck(st.target.fingerprint, null, old, st.sure, false)
            val sure = before is FriendCheck.Sure
            if (!sure) LaunchedEffect(st, tries) {
                silent = false
                val seen = if (before == FriendCheck.Changed) null else ConsoleClient(st.target.host, st.target.port).use { c -> c.probe(); c.fingerprintSeen }
                if (step !== st) return@LaunchedEffect
                when (val now = friendCheck(st.target.fingerprint, seen, old, st.sure, st.route != null)) {
                    FriendCheck.Changed -> to(Step.Wrong)
                    FriendCheck.Silent -> { silent = true; error = unreachable }
                    is FriendCheck.Compare -> to(Step.Verify(Target(st.target.host, st.target.port, st.name, now.fingerprint), now.fingerprint, friend = true, invite = st))
                    is FriendCheck.Sure -> {}
                }
            }
            val target = (before as? FriendCheck.Sure)?.let { st.target.copy(fingerprint = it.fingerprint) } ?: st.target
            AccessPage(
                block, st.invitedBy?.let { stringResource(R.string.lend_invited, it).trimEnd('.') } ?: t.link("start.credentials.yourAccessTo", "n" to st.name), stringResource(R.string.lend_account_way),
                if (busy || !sure && !silent) stringResource(R.string.add_contacting) else stringResource(R.string.add_continue), st.login, busy || !sure && !silent, error,
                { login, password ->
                    // Muette tout à l'heure : on la cherche de nouveau, et rien ne part d'ici là.
                    if (!sure) { error = null; tries++ } else {
                    busy = true; error = null
                    scope.launch {
                        val reply = Lend.status(target, st.route, login, password)
                        if (step !== st) return@launch
                        busy = false
                        when (reply) {
                            is Reply.Ok -> to(Step.FriendConfirm(st.copy(target = target, sure = true), login, password, keep, reply.value))
                            is Reply.Failed -> error = reply.message.ifBlank { unreachable }
                        }
                    }
                    }
                }, back, keep = keep, onKeep = { keep = it },
            )
        }
        is Step.FriendConfirm -> {
            val host = st.status.host.ifBlank { st.friend.invitedBy ?: st.status.computer.ifBlank { st.friend.name } }
            LentPage(block, stringResource(R.string.lend_invited, host).trimEnd('.'), st.status.computer, {
                val f = st.friend
                onFriendAdded(app.hosts.putBorrowed(
                    BorrowedComputer(host = host, computer = st.status.computer, address = f.target.host, port = f.target.port, fingerprint = f.target.fingerprint, login = st.login, relay = f.relay, sid = f.sid),
                    if (st.remember) st.password else null,
                ))
            }, back)
        }
    }
}

/** Le même ordinateur, déjà à l'accueil : il garde ses réglages et son nom, et ne s'ajoute pas deux fois. Ceux d'un compte restent à part. */
internal fun known(hosts: List<Host>, fingerprint: String?) = fingerprint?.takeIf { it.isNotEmpty() }?.let { f -> hosts.firstOrNull { !it.fromAccount && (it.fingerprint == f || fr.leslignesclaires.kybernow.core.Core.sameFingerprint(it.fingerprint, f)) } }

/**
 * Ce qui répond à l'adresse tapée, lue par le cœur (`parse_address` : « hôte », « hôte:port », « [IPv6]:port » ou une IPv6
 * nue) : une console d'abord (1,5 s ; une Station et une console ne répondent pas à la même adresse), puis la Station, au
 * port donné ou à celui d'Admin. Un nom (« salon.local », « ps5 ») est d'abord résolu en IPv4 pour les consoles, qui ne
 * répondent qu'ainsi (AND-34).
 */
private suspend fun find(address: String, console: (PsFound) -> Unit, station: (Target, String) -> Unit, nothing: () -> Unit) {
    val ps = KyberNowApp.instance.ps
    val typed = Core.parseAddress(address, null) ?: Core.parseAddress(address, Core.values().adminPort.takeIf { it > 0 })
    val host = typed?.host ?: address
    val ipv4 = consoleIpv4(host)
    ipv4?.let { ps.searchAt(it) }?.let { ps.rememberAddress(ipv4); return console(it) }
    val port = typed?.port ?: Core.values().adminPort.takeIf { it > 0 } ?: return nothing()
    val seen = ConsoleClient(host, port).use { c -> c.probe(); c.fingerprintSeen } ?: return nothing()
    station(Target(host, port, host, null), seen)
}

/**
 * L'IPv4 où chercher une console : l'adresse elle-même, ou le nom résolu (hors du fil principal) ; nulle pour une IPv6
 * ou un nom sans IPv4. Une IPv4 écrite se lit sans requête au DNS.
 */
internal suspend fun consoleIpv4(address: String): String? {
    if (address.contains(':') || address.isBlank()) return null
    return kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) {
        runCatching { java.net.InetAddress.getAllByName(address).firstOrNull { it is java.net.Inet4Address }?.hostAddress }.getOrNull()
    }
}
