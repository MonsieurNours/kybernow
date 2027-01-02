package fr.leslignesclaires.kybernow

import fr.leslignesclaires.kybernow.model.UiSound
import android.content.Intent
import android.graphics.drawable.ColorDrawable
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.view.KeyEvent
import android.view.MotionEvent
import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.appcompat.app.AppCompatActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.toArgb
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import fr.leslignesclaires.kybernow.block.CrystalBlockView
import fr.leslignesclaires.kybernow.core.Late
import fr.leslignesclaires.kybernow.core.Accounts
import fr.leslignesclaires.kybernow.core.BorrowAsk
import fr.leslignesclaires.kybernow.core.Core
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.core.Lend
import fr.leslignesclaires.kybernow.core.LendInvite
import fr.leslignesclaires.kybernow.core.Loan
import fr.leslignesclaires.kybernow.core.Share
import fr.leslignesclaires.kybernow.core.ShareFound
import fr.leslignesclaires.kybernow.core.ShareLink
import fr.leslignesclaires.kybernow.core.Welcome
import fr.leslignesclaires.kybernow.model.Gamepads
import fr.leslignesclaires.kybernow.model.Host
import fr.leslignesclaires.kybernow.playstation.PsConsole
import fr.leslignesclaires.kybernow.playstation.PsRemote
import fr.leslignesclaires.kybernow.playstation.PsStatus
import fr.leslignesclaires.kybernow.session.Handovers
import fr.leslignesclaires.kybernow.session.PsSessionActivity
import fr.leslignesclaires.kybernow.session.SessionActivity
import fr.leslignesclaires.kybernow.session.noTransition
import fr.leslignesclaires.kybernow.tv.TvChannel
import fr.leslignesclaires.kybernow.ui.AppFrame
import fr.leslignesclaires.kybernow.ui.AppModel
import fr.leslignesclaires.kybernow.ui.AutoTestActions
import fr.leslignesclaires.kybernow.ui.KnTheme
import fr.leslignesclaires.kybernow.ui.StationNoticeActions
import fr.leslignesclaires.kybernow.ui.OverPages
import fr.leslignesclaires.kybernow.ui.account.AccountCodeScreen
import fr.leslignesclaires.kybernow.ui.account.AccountRelayScreen
import fr.leslignesclaires.kybernow.ui.account.LocalLastRelay
import fr.leslignesclaires.kybernow.ui.add.AddHostScreen
import fr.leslignesclaires.kybernow.ui.add.PairingLink
import fr.leslignesclaires.kybernow.ui.add.Target
import fr.leslignesclaires.kybernow.ui.connection.PasswordRoute
import fr.leslignesclaires.kybernow.ui.connection.ReinstalledRoute
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.Texts
import fr.leslignesclaires.kybernow.ui.gamepads.GamepadsScreen
import fr.leslignesclaires.kybernow.ui.gamepads.PadMonitor
import fr.leslignesclaires.kybernow.ui.home.HomeActions
import fr.leslignesclaires.kybernow.ui.home.HomeBlock
import fr.leslignesclaires.kybernow.ui.home.HomeBlockSurface
import fr.leslignesclaires.kybernow.ui.home.HomeScreen
import fr.leslignesclaires.kybernow.ui.home.Startup
import fr.leslignesclaires.kybernow.ui.home.StartupClock
import fr.leslignesclaires.kybernow.ui.home.StartupCover
import fr.leslignesclaires.kybernow.ui.home.rememberHomeBlock
import fr.leslignesclaires.kybernow.ui.home.startupReveal
import fr.leslignesclaires.kybernow.ui.home.tint
import fr.leslignesclaires.kybernow.ui.home.TitleSaid
import fr.leslignesclaires.kybernow.ui.near.NearHost
import fr.leslignesclaires.kybernow.ui.near.NearPages
import fr.leslignesclaires.kybernow.core.NearOpened
import fr.leslignesclaires.kybernow.core.NearWhat
import fr.leslignesclaires.kybernow.model.NearCenter
import fr.leslignesclaires.kybernow.ui.playstation.PsHomeActions
import fr.leslignesclaires.kybernow.ui.settings.AppSettingsScreen
import fr.leslignesclaires.kybernow.ui.settings.ConsoleSettingsScreen
import fr.leslignesclaires.kybernow.ui.settings.HostSettingsScreen
import fr.leslignesclaires.kybernow.ui.share.JoinScreen
import fr.leslignesclaires.kybernow.ui.start.Arrival
import fr.leslignesclaires.kybernow.ui.start.AwayQuestion
import fr.leslignesclaires.kybernow.ui.start.ConnectedPage
import fr.leslignesclaires.kybernow.ui.start.ManagePage
import fr.leslignesclaires.kybernow.ui.start.WelcomePages
import fr.leslignesclaires.kybernow.ui.welcome.WelcomeActions
import fr.leslignesclaires.kybernow.ui.welcome.WelcomeUi
import kotlinx.coroutines.launch

/** Les écrans hors session. */
sealed class Route {
    data object Home : Route()
    /**
     * « Ajouter un ordinateur » ; [invite] : un lien d'invitation `kybernow://borrow` (prêt de l'ordinateur, compte d'ami) ;
     * [inviteUnreadable] : un lien `kybernow://borrow` illisible.
     */
    data class Add(val target: Target? = null, val invite: LendInvite? = null, val inviteUnreadable: Boolean = false, val pairConsole: String? = null, val ask: Boolean = false, val scan: Boolean = false) : Route()
    /** « Réglages de {nom} » d'une console PlayStation. */
    data class ConsoleSettings(val id: String) : Route()
    data class HostSettings(val id: String) : Route()
    data object AppSettings : Route()
    data object Gamepads : Route()
    /** « Rejoindre avec un code » (KyberNow Share) ; [link] : un lien ou un QR code `kybernow://join` qui donne la Station et le code. */
    /** « Rejoindre avec un code » ; [unreadable] : un lien `kybernow://join` illisible (« Ce lien de partage est illisible. »). */
    /** Le mot de passe de l'ordinateur a changé : le nouveau, ou un code. */
    data class Password(val id: String) : Route()
    /** La Station a été réinstallée : ses deux empreintes, avant et maintenant. */
    data class Reinstalled(val id: String) : Route()
    /** À la télé : le QR code du journal, après un échec. */
    data object JournalCode : Route()
    data class Join(val link: ShareLink? = null, val unreadable: Boolean = false) : Route()
    /**
     * Comptes KyberNow, Android TV : le code à approuver depuis le téléphone, sur [relay] ; [back] : l'écran d'où l'on
     * vient (l'accueil, les réglages de l'app).
     */
    data class AccountCode(val relay: String, val back: Route = Home) : Route()
    /**
     * Comptes KyberNow : « Ajouter un compte », le relais d'abord (`share.kybernow.app` proposé, « Un autre relais… ») ;
     * [other] : le champ « Un autre relais » ouvert d'emblée (depuis l'écran du code).
     */
    data class AccountRelay(val back: Route = AppSettings) : Route()
    /** À la télé, après le code approuvé : « Le compte de {personne} est connecté ». */
    data class Connected(val person: String) : Route()
    /** « Gérer votre compte », à la télé : la page du compte s'ouvre sur le téléphone ([key] : lequel). */
    data class ManageAccount(val key: String, val back: Route = Home) : Route()
    /**
     * L'accueil en trois écrans (docs/link-ui.md, « Accueil et compte KyberNow ») : [page] 0, 1 ou 2 ; [accounts] : les
     * comptes connectés à son ouverture (un compte de plus : la connexion a réussi, l'accueil se termine).
     */
    data class Welcome(val page: Int = 0, val accounts: Int = 0) : Route()

    /**
     * L'écran gardé quand l'activité est recréée (langue, police… AND-24) : son nom et ses identifiants, sans ce que
     * l'on ne garde pas sur l'appareil (lien d'invitation, de partage : l'écran se rouvre vide).
     */
    fun saved(): String = when (this) {
        Home -> "home"
        is Add -> "add|${pairConsole ?: ""}"
        is ConsoleSettings -> "console|$id"
        is HostSettings -> "host|$id"
        is Password -> "password|$id"
        is Reinstalled -> "reinstalled|$id"
        JournalCode -> "home"
        AppSettings -> "app"
        Gamepads -> "gamepads"
        is Join -> "join"
        is AccountCode -> "code|$relay|${back.saved()}"
        is AccountRelay -> "relay|${back.saved()}"
        is Connected -> "home"
        is ManageAccount -> "manage|$key|${back.saved()}"
        is Welcome -> "welcome|$page|$accounts"
    }

    companion object {
        fun restore(s: String?): Route? {
            if (s == null) return null
            val p = s.split('|')
            fun rest(from: Int) = p.drop(from).joinToString("|")
            return when (p[0]) {
                "home" -> Home
                "add" -> Add(pairConsole = p.getOrNull(1)?.takeIf { it.isNotEmpty() })
                "console" -> p.getOrNull(1)?.let { ConsoleSettings(it) }
                "host" -> p.getOrNull(1)?.let { HostSettings(it) }
                "password" -> p.getOrNull(1)?.let { Password(it) }
                "reinstalled" -> p.getOrNull(1)?.let { Reinstalled(it) }
                "app" -> AppSettings
                "gamepads" -> Gamepads
                "join" -> Join()
                "code" -> p.getOrNull(1)?.let { AccountCode(it, restore(rest(2)) ?: Home) }
                "relay" -> AccountRelay(restore(rest(1)) ?: AppSettings)
                "manage" -> p.getOrNull(1)?.let { ManageAccount(it, restore(rest(2)) ?: Home) }
                "welcome" -> Welcome(p.getOrNull(1)?.toIntOrNull() ?: 0, p.getOrNull(2)?.toIntOrNull() ?: 0)
                else -> null
            }
        }
    }
}

class MainActivity : AppCompatActivity() {
    private val model: AppModel by viewModels()
    /** Le démarrage en cours ; nul quand l'écran est recréé. */
    private var startup by mutableStateOf<Startup?>(null)
    /** L'ordinateur à ouvrir dès le lancement (rangée d'Android TV) : quand le bloc est posé. */
    private var toOpen: Host? = null
    /** « Utiliser cet appareil comme écran » est ouvert. */
    private var offering by mutableStateOf(false)
    /** Le bloc de l'accueil : la session le reprend au même endroit, et le rend au retour. */
    private var homeBlock: HomeBlock? = null
    private var route by mutableStateOf<Route>(Route.Home)
    /** « Hors de chez vous ? » : l'ordinateur, et ce que « Pas maintenant » laisse faire (réessayer, réveiller). */
    private var awayHint by mutableStateOf<Pair<Host, () -> Unit>?>(null)

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString("route", route.saved())
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        KyberNowApp.instance.languageSeen()
        // L'app montre elle-même l'image du système : celle-ci s'en va d'un coup, sans fondu.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) splashScreen.setOnExitAnimationListener { it.remove() }
        // Recréée (langue changée…) : le lien qui l'avait ouverte est déjà traité, il ne se rejoue pas (AND-24).
        if (savedInstanceState == null) handle(intent)
        else Route.restore(savedInstanceState.getString("route"))?.let { route = it }
        val app = KyberNowApp.instance
        // Au premier lancement, et une fois après la mise à jour qui l'apporte, sans compte : l'accueil en trois écrans
        // (pas par-dessus un lien qui ouvre un autre écran).
        if (route == Route.Home && app.welcome.shouldShow(app.accounts.accounts.value.isNotEmpty())) route = Route.Welcome()
        if (savedInstanceState == null && app.form != FormFactor.TV) app.appearance.tellSystem()
        if (savedInstanceState == null) startup = Startup(if (toOpen != null) CrystalBlockView.Startup.Title else if (route is Route.Welcome || app.hosts.hosts.value.isEmpty()) CrystalBlockView.Startup.First else CrystalBlockView.Startup.Normal)
        // Les avis brefs des comptes (« Connecté à {compte}. », « Ce compte a été déconnecté de cet appareil… »).
        lifecycleScope.launch { openPlanned() }
        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                app.accounts.notices.collect { Toast.makeText(this@MainActivity, it, Toast.LENGTH_LONG).show() }
            }
        }
        // L'avis bref de la mise à jour de la Station lancée par le bandeau (« KyberNow Station {v} est en place. »).
        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                model.notices.collect { Toast.makeText(this@MainActivity, it, Toast.LENGTH_LONG).show() }
            }
        }
        // Les appareils proches : l'écran est fait, ou pourquoi il ne l'est pas.
        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                app.near.center.events.collect { e ->
                    when (e) {
                        is NearCenter.Event.Open -> if (e.claim()) opened(e.opened)
                        is NearCenter.Event.Ending -> refused(e.text)
                        is NearCenter.Event.Kept -> Toast.makeText(this@MainActivity, Texts.of(this@MainActivity).link("titles.request.acquis", "n" to e.who), Toast.LENGTH_LONG).show()
                        is NearCenter.Event.Problem -> refused(e.text)
                        else -> {}
                    }
                }
            }
        }
        setContent {
            KnTheme(app.form) {
                // Dernier relais (docs/relais-prive-et-sso.md, 5) : « Se connecter à {relais} » sur chaque « Connecter un compte ».
                val lastRelay by app.accounts.lastRelay.collectAsState()
                CompositionLocalProvider(LocalLastRelay provides Accounts.rememberedRelay(lastRelay)?.let(Accounts::relayLabel)) {
                // Le test des manettes s'ouvre depuis les réglages de l'app : Retour y revient.
                BackHandler(route != Route.Home) {
                    route = when (val r = route) {
                        Route.Gamepads -> Route.AppSettings
                        is Route.AccountCode -> r.back
                        is Route.AccountRelay -> r.back
                        is Route.ManageAccount -> r.back
                        // L'accueil : l'écran d'avant ; au premier, comme « Passer ».
                        is Route.Welcome -> if (r.page > 0) r.copy(page = r.page - 1) else { app.welcome.done(); Route.Home }
                        else -> Route.Home
                    }
                }
                val appearance by app.appearance.current.collectAsState()
                AppFrame(app.form, appearance) {
                    // Un seul bloc, posé avec l'app et gardé d'un écran à l'autre : jamais créé près d'une session (docs/plongee.md).
                    val block = rememberHomeBlock()
                    homeBlock = block
                    if (app.form == FormFactor.TV) {
                        val sounds by app.sounds.on.collectAsState()
                        val windows = fr.leslignesclaires.kybernow.ui.cristal.LocalWindows.current
                        val view = androidx.compose.ui.platform.LocalView.current
                        // Le son de déplacement du système doublerait le nôtre.
                        androidx.compose.runtime.SideEffect { windows?.moved = app.sounds::moved; view.isSoundEffectsEnabled = !sounds }
                    }
                    Box(Modifier.fillMaxSize().background(LocalCristal.current.background)) {
                        HomeBlockSurface(block)
                        // L'image fixe de la fenêtre ne sert qu'au lancement : ensuite, une couleur unie (une fenêtre qu'on agrandit la montre).
                        val ground = LocalCristal.current.background.toArgb()
                        LaunchedEffect(ground, startup?.covered != true) { if (startup?.covered != true) window.setBackgroundDrawable(ColorDrawable(ground)) }
                        startup?.let { StartupClock(it, block) }
                        LaunchedEffect(startup?.covered == false) { if (startup?.covered == false) toOpen?.let { toOpen = null; connect(it) } }
                        Box(Modifier.fillMaxSize().startupReveal(startup)) {
                        if (route == Route.Home) HomeScreen(
                        model,
                        HomeActions(
                            select = model::select,
                            setProfile = model::pickProfile,
                            setHdr = { h, on -> app.hosts.update(h.id) { it.copy(settings = it.settings.copy(hdr = on)) } },
                            connect = { h -> awayFirst(h) { connect(h) } },
                            retry = { h -> awayFirst(h) { model.retry(h.id) } },
                            openTitle = { h, title -> if (model.chooseTitle(h.id, title)) awayFirst(h) { connect(h, title) } },
                            dropTitle = { h -> model.dropTitle(h.id) },
                            favourite = { h, title -> model.favouriteTitle(h.id, title) },
                            chooseTitles = { h -> route = Route.HostSettings(h.id) },
                            borrowTitle = { b, title -> if (b.proven) model.borrow(b.id, null, title, Late.onlyHere(::place, ::borrowed, ::lentLater)) else route = Route.Add(invite = b.toCompare()) },
                            friendShown = { b -> model.showLentTitles(b.id) },
                            add = { route = Route.Add() },
                            scan = { route = Route.Add(scan = true) },
                            addAnnounced = { a -> route = Route.Add(Target(a.address, a.port, a.name, a.fingerprint), ask = true) },
                            hostSettings = { h -> route = Route.HostSettings(h.id) },
                            appSettings = { route = Route.AppSettings },
                            // Réveiller : l'ordinateur dort chez vous, il n'est pas « hors de chez vous ».
                            wake = { h -> wake(h) },
                            admin = { h -> openBrowser(fr.leslignesclaires.kybernow.core.Native.adminUrl(h.address, h.port)) },
                            stopWaking = { h -> model.stopWaking(h.id) },
                            password = { h -> route = Route.Password(h.id) },
                            reinstalled = { h -> route = Route.Reinstalled(h.id) },
                            display = { offering = true },
                            bring = { h -> bring(h.id) },
                            stopBring = { h, ask -> app.near.center.end(h.id, ask.id) },
                            join = { route = Route.Join() },
                            signIn = { signIn(app.accounts.signInRelay(), Route.Home) },
                            // Sans compte : « Créer un compte », la carte du compte, le bandeau après un appairage.
                            createAccount = { createAccount(Route.Home) },
                            closeAccountCard = { app.welcome.closeCard() },
                            dismissPairedBanner = app.welcome::dismissPairedBanner,
                            showPairedBanner = { h -> app.welcome.showPaired(app.accounts.accounts.value.isNotEmpty(), h.id) },
                            // Le bouton du compte, avec un compte : « Changer de compte », « Gérer le compte », « Se déconnecter ».
                            switchAccount = { a -> switchAccount(a.key, Route.Home) },
                            manageAccount = { a -> if (app.form == FormFactor.TV) route = Route.ManageAccount(a.key) else openBrowser(a.console) },
                            signOut = { a -> app.accounts.signOut(a.key) },
                            cancelSignIn = app.accounts::cancelSignIn,
                            // « Regarder » (droit d'un compte) : la session d'un invité spectateur, comme « Rejoindre avec un code ».
                            watch = { h -> onMobile { val here = here(); model.watch(h.id, fr.leslignesclaires.kybernow.model.Screen.of(this@MainActivity).current) { found -> if (here()) joined(found) else Share.leave(found) } } },
                            // Partie ailleurs dans l'app, la personne n'y est pas ramenée : un avis le lui dit.
                            borrow = { b, password -> if (b.proven) model.borrow(b.id, password, open = Late.onlyHere(::place, ::borrowed, ::lentLater)) else route = Route.Add(invite = b.toCompare()) },
                            cancelBorrow = { b -> model.cancelBorrow(b.id) },
                            removeBorrowed = { b -> model.removeBorrowed(b.id) },
                            takeBack = { h, now -> model.takeBack(h.id, now) },
                            stationUpdate = { h, force -> model.offerUpdate(h.id, force) },
                            stationLater = { h, version -> model.offerLater(h.id, version) },
                            stationCancel = { h -> model.offerCancel(h.id) },
                            ps = PsHomeActions(
                                play = ::playConsole,
                                pair = { f -> route = Route.Add(pairConsole = f.hostId) },
                                pairConsole = { c -> route = Route.Add(pairConsole = c.hostId) },
                                settings = { c -> route = Route.ConsoleSettings(c.id) },
                                choose = { c, a -> app.ps.store.update(c.id) { it.copy(account = a.id) } },
                                setHdr = { c, on -> app.ps.store.update(c.id) { it.copy(hdr = on) } },
                            ),
                        ),
                        block,
                        )
                        // Les reprises gardent le bloc : même fond, il se range à côté de la page.
                        when (val r = route) {
                            is Route.Password -> PasswordRoute(model, r.id, block, askCode = { route = Route.Add(app.hosts.get(r.id)?.let { h -> Target(h.address, h.port, h.name, h.fingerprint) }, ask = true) }, onBack = { route = Route.Home }, onDone = { h -> route = Route.Home; connect(h) })
                            is Route.Reinstalled -> ReinstalledRoute(model, r.id, block, onBack = { route = Route.Home }, onDone = { h -> route = Route.Home; connect(h) })
                            Route.JournalCode -> fr.leslignesclaires.kybernow.ui.settings.JournalQrScreen(app.accounts.accounts.value.firstOrNull()?.relay ?: Core.values().defaultRelay) { route = Route.Home }
                            is Route.HostSettings -> HostSettingsScreen(model, r.id, onBack = { route = Route.Home }, onRemoved = { route = Route.Home })
                            Route.AppSettings -> AppSettingsScreen(
                                onBack = { route = Route.Home }, onGamepads = { route = Route.Gamepads },
                                onSignIn = { signIn(app.accounts.signInRelay(), Route.AppSettings) },
                                onAddAccount = { route = Route.AccountRelay(back = Route.AppSettings) },
                                onOtherRelay = { route = Route.AccountRelay(back = Route.AppSettings) },
                                onManage = { a -> route = Route.ManageAccount(a.key, Route.AppSettings) },
                                onReplayWelcome = { route = Route.Welcome(accounts = app.accounts.accounts.value.size) },
                            )
                            // Un autre lien, un autre ajout : rien ne reste du précédent.
                            is Route.Add -> key(r) { AddHostScreen(
                                r.target, onDone = { h -> model.select(h.id); paired(h); route = Route.Home }, onBack = { route = Route.Home },
                                onShareLink = { link -> route = Route.Join(link) },
                                invite = r.invite,
                                inviteUnreadable = r.inviteUnreadable,
                                onFriendAdded = { c -> model.select(c.id); route = Route.Home },
                                pairConsole = r.pairConsole,
                                onConsolePaired = { c, play -> model.select(c.id); route = Route.Home; if (play) playConsole(c) },
                                block = block,
                                connect = { h -> model.select(h.id); paired(h); route = Route.Home; connect(h) },
                                join = { route = Route.Join() },
                                account = if (app.accounts.accounts.value.isEmpty()) ({ signIn(app.accounts.signInRelay(), Route.Home) }) else null,
                                scan = r.scan,
                                ask = r.ask,
                            ) }
                            is Route.ConsoleSettings -> ConsoleSettingsScreen(r.id, onBack = { route = Route.Home }, onRemoved = { route = Route.Home }, tryPad = { route = Route.Gamepads }, pairOther = { c -> route = Route.Add(pairConsole = c.hostId) })
                            is Route.Join -> key(r) { JoinScreen(r.link, unreadable = r.unreadable, onBack = { route = Route.Home }, onJoined = ::joined, onBorrowed = ::borrowed, onInvited = ::invited, block = block) }
                            is Route.Welcome -> WelcomeRoute(r, block)
                            is Route.AccountCode -> AccountCodeScreen(
                                r.relay,
                                onApproved = { a -> app.accounts.added(a); route = Route.Connected(Accounts.summary(a).displayName) },
                                onOtherRelay = { route = Route.AccountRelay(back = r) },
                                onBack = { route = r.back },
                                block = block,
                            )
                            is Route.Connected -> {
                                val hosts by app.hosts.hosts.collectAsState()
                                val status by model.status.collectAsState()
                                val images by model.images.collectAsState()
                                ConnectedPage(block, r.person, hosts.filter { it.fromAccount }.map { h -> Arrival(h.name, images[h.id], h.tint(), status[h.id]?.online != false) }) { route = Route.Home }
                            }
                            is Route.AccountRelay -> AccountRelayScreen(
                                onChosen = { relay -> signIn(relay, if (r.back is Route.AccountCode) r.back.back else r.back) },
                                onBack = { route = r.back },
                                block = block,
                            )
                            is Route.ManageAccount -> {
                                val accounts by app.accounts.accounts.collectAsState()
                                val a = accounts.firstOrNull { it.key == r.key }
                                if (a == null) LaunchedEffect(Unit) { route = r.back }
                                else ManagePage(block, Accounts.summary(a), signOut = { app.accounts.signOut(a.key); route = r.back }, back = { route = r.back })
                            }
                            Route.Gamepads -> {
                                DisposableEffect(Unit) {
                                    PadMonitor.start()
                                    app.gamepads.start()
                                    onDispose { PadMonitor.stop(); app.gamepads.stop() }
                                }
                                GamepadsScreen(onBack = { route = Route.AppSettings })
                            }
                            Route.Home -> {}
                        }
                        }
                        startup?.let { StartupCover(it) }
                        // « Hors de chez vous ? » (sans compte), par-dessus l'accueil.
                        AwayQuestion(
                            awayHint?.first?.name,
                            notNow = { val then = awayHint?.second; awayHint = null; then?.invoke() },
                            create = { awayHint = null; createAccount(Route.Home) },
                            signIn = { awayHint = null; signIn(app.accounts.signInRelay(), Route.Home) },
                        )
                        fr.leslignesclaires.kybernow.ui.MobileQuestion(mobileAsk != null, { mobileAsk = null }) { always -> if (always) app.mobile.set(true); mobileAsk.also { mobileAsk = null }?.invoke() }
                        val able by app.near.able.collectAsState()
                        val mine by app.hosts.hosts.collectAsState()
                        val request by app.near.center.request.collectAsState()
                        val opening by app.near.center.opening.collectAsState()
                        NearPages(
                            request, offering && able.isNotEmpty(), mine.filter { it.id in able }.map { NearHost(it.id, it.name, it.tint()) }, app.hosts.selectedId, app.near.place,
                            answer = app.near.center::answer,
                            go = { id, place -> offering = false; app.near.place = place; model.select(id); route = Route.Home; app.near.center.offer(id, place) },
                            cancel = { offering = false },
                            opening = opening, stop = app.near.center::cancel,
                        )
                        // Après une mise à jour de l'app : l'avis des Stations à mettre à jour aussi (docs/link-ui.md, « Mise à jour des Stations »).
                        val notice by model.notice.collectAsState()
                        val stationTasks by model.station.collectAsState()
                        val autoTest by model.autoTest.collectAsState()
                        val images by model.images.collectAsState()
                        // Profil Auto : le panneau du test, par-dessus l'écran du moment (docs/link-ui.md). À la télé, les réglages le suivent dans leur page.
                        OverPages(
                            notice, stationTasks, StationNoticeActions(update = model::noticeUpdate, updateAll = model::noticeUpdateAll, close = model::noticeClose),
                            autoTest?.takeIf { !(app.form == FormFactor.TV && route is Route.HostSettings) },
                            { st -> AutoTestActions(apply = model::applyAutoTest, cancel = model::closeAutoTest, again = { model.openAutoTest(st.hostId) }) },
                            autoTest?.let { app.hosts.get(it.hostId)?.tint } == "glacier", autoTest?.let { images[it.hostId] },
                        )
                }
                }
                }
            }
        }
    }

    /**
     * L'accueil en trois écrans : « Continuer », « Passer » et « Plus tard » ; « Connecter un compte » (la fenêtre du
     * système, ou le code de l'écran 2 au téléviseur) : réussie, l'écran 3 est passé ; « Créer un compte » ; à l'écran 3,
     * les ordinateurs vus sur le réseau, « Rejoindre avec un code » et le lien de la Station.
     */
    @androidx.compose.runtime.Composable
    private fun WelcomeRoute(r: Route.Welcome, block: HomeBlock) {
        val app = KyberNowApp.instance
        val accounts by app.accounts.accounts.collectAsState()
        // Un compte de plus qu'à l'ouverture : la connexion a réussi, l'accueil se termine (ses ordinateurs arrivent).
        LaunchedEffect(accounts.size) { if (accounts.size > r.accounts) finishWelcome(Route.Home) }
        val announced by model.announced.collectAsState()
        val signingIn by app.accounts.signingIn.collectAsState()
        var attempt by androidx.compose.runtime.remember { androidx.compose.runtime.mutableIntStateOf(0) }
        val code = if (app.form == FormFactor.TV && r.page == 1) {
            fr.leslignesclaires.kybernow.ui.account.rememberTvCode(app.accounts.signInRelay(), attempt) { a -> app.accounts.added(a) }
        } else null
        val station = Welcome.stationUrl
        WelcomePages(
            block,
            WelcomeUi(r.page, announced, Accounts.relayLabel(app.accounts.signInRelay()), Welcome.stationLabel(station), code, signingIn),
            WelcomeActions(
                next = { route = r.copy(page = (r.page + 1).coerceAtMost(2)) },
                skip = { finishWelcome(Route.Home) },
                signIn = { signIn(app.accounts.signInRelay(), r) },
                cancelSignIn = app.accounts::cancelSignIn,
                createAccount = { createAccount(r) },
                addAnnounced = { a -> finishWelcome(Route.Add(Target(a.address, a.port, a.name, a.fingerprint), ask = true)) },
                join = { finishWelcome(Route.Join()) },
                download = { openBrowser(station) },
                newCode = { attempt++ },
            ),
        )
    }

    /** L'accueil est vu (« Passer », « Plus tard », fin, ou un compte connecté) : l'écran [next]. */
    private fun finishWelcome(next: Route) {
        KyberNowApp.instance.welcome.done()
        route = next
    }

    /**
     * « Créer un compte » : la page d'inscription du relais dans le navigateur (l'app ne crée pas de compte), puis l'avis
     * « Créez votre compte dans le navigateur, puis revenez ici : « Connecter un compte ». » ; au téléviseur, l'écran du
     * code, qui dit « Pas encore de compte ? Créez-le sur cette page. ».
     */
    private fun createAccount(back: Route) {
        val app = KyberNowApp.instance
        if (app.form == FormFactor.TV) {
            route = Route.AccountCode(Accounts.DEFAULT_RELAY, back)
            return
        }
        if (openBrowser(Welcome.signUpUrl(""))) Toast.makeText(this, R.string.welcome_create_notice, Toast.LENGTH_LONG).show()
    }

    /** Une page dans le navigateur de l'appareil ; faux s'il n'y en a pas (téléviseur sans navigateur). */
    private fun openBrowser(url: String): Boolean =
        url.isNotBlank() && runCatching { startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) }.isSuccess

    /** Un ordinateur vient d'être appairé (ou ajouté par une invitation) : sans compte, le bandeau du compte, une fois. */
    private fun paired(h: Host) {
        val app = KyberNowApp.instance
        app.welcome.paired(app.accounts.accounts.value.isNotEmpty(), h.id)
    }

    /**
     * « Hors de chez vous ? » (sans compte, une fois par ordinateur et par jour) : l'ordinateur appairé ne répond pas sur ce
     * réseau et n'a pas de route par le relais ; « Pas maintenant » laisse faire [then]. Sinon, [then] tout de suite.
     */
    private fun awayFirst(h: Host, then: () -> Unit) {
        val app = KyberNowApp.instance
        val st = model.status.value[h.id]
        val absent = !h.fromAccount && st?.online == false && h.relayRoute == null
        if (absent && app.welcome.takeAwayHint(app.accounts.accounts.value.isNotEmpty(), h.id)) awayHint = h to then else then()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handle(intent)
    }

    /**
     * Lien `kybernow://` (QR code d'Admin, lien de partage de KyberNow Share, lien partagé) ou rangée de
     * l'accueil d'Android TV.
     */
    private fun handle(intent: Intent?) {
        val raw = intent?.data ?: return
        // L'APK d'essai a son propre lien ; la suite ne lit que « kybernow://… ».
        val data = if (raw.scheme == BuildConfig.LINK && BuildConfig.LINK != "kybernow") android.net.Uri.parse("kybernow" + raw.toString().removePrefix(BuildConfig.LINK)) else raw
        // `kybernow://compte?…` : le retour de la page de connexion du relais (comptes KyberNow), avant tout autre lien.
        if (Accounts.isCallback(data.toString())) {
            KyberNowApp.instance.accounts.finishSignIn(data.toString())
            return
        }
        TvChannel.hostIdOf(data)?.let { id ->
            KyberNowApp.instance.hosts.get(id)?.let { if (homeBlock == null) toOpen = it else connect(it) }
            return
        }
        // `kybernow://join?host=…&port=…&fp=…&code=…` : « Rejoindre avec un code », la Station et le code remplis.
        Share.parseLink(data.toString())?.let { route = Route.Join(it); return }
        // Un lien de partage abîmé (`kybernow://join…` que le cœur ne lit pas) : « Ce lien de partage est illisible. »
        if (data.scheme.equals("kybernow", ignoreCase = true) && data.host.equals("join", ignoreCase = true)) { route = Route.Join(unreadable = true); return }
        // `kybernow://borrow?host=…&port=…&fp=…&login=…` : le lien d'invitation d'un compte d'ami (prêt de l'ordinateur).
        Lend.parseInvite(data.toString())?.let { route = Route.Add(invite = it); return }
        // Un lien d'invitation abîmé (coupé dans un message, recopié à la main) : « Ce lien d'invitation est illisible. »
        if (Core.looksLikeInvite(data.toString())) { route = Route.Add(inviteUnreadable = true); return }
        PairingLink.parse(data.toString())?.let { route = Route.Add(it) }
    }

    /** Un invité a rejoint un partage : sa session s'ouvre (la Station et ses jetons restent en mémoire, rien n'est enregistré). */
    private fun joined(found: ShareFound) {
        // L'app est partie en arrière-plan pendant la recherche : Android ne laisse pas ouvrir de fenêtre, la session ne
        // s'ouvrirait jamais. L'invité repart tout de suite (la Station l'attendrait 20 s) et ses jetons ne restent nulle part.
        if (!lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)) {
            Share.leave(found)
            return
        }
        KyberNowApp.instance.handOverGuest(found)
        openSession(Intent(this, SessionActivity::class.java).putExtra(SessionActivity.EXTRA_GUEST, true))
        route = Route.Home
    }

    /** Ce que l'ordinateur vient d'ouvrir pour cet appareil : le seul endroit qui choisit la suite. */
    private fun opened(o: NearOpened) = when (o.what) {
        NearWhat.SCREEN -> asDisplay(o)
        NearWhat.SESSION, NearWhat.BRING -> passage(o)
        // Jamais annoncés par cette version (`NearWhat.offered`) : rendus tout de suite.
        NearWhat.LIVE, NearWhat.WINDOW -> KyberNowApp.instance.near.center.end(o.computerId, o.id)
    }

    /** Un ordinateur ou un autre appareil n'a pas donné suite : l'accueil le dit, ou l'écran du moment. */
    private fun refused(why: String) { if (route == Route.Home) model.say(TitleSaid.Refused(why)) else Toast.makeText(this, why, Toast.LENGTH_LONG).show() }

    /** La session d'un autre appareil vient ici (docs/envoyer.md) : une session ordinaire, qui commence par son image. */
    private fun passage(opened: NearOpened) = near(opened) {
        openSession(Intent(this, SessionActivity::class.java).putExtra(SessionActivity.EXTRA_HOST, opened.computerId).putExtra(SessionActivity.EXTRA_PASSAGE, true))
    }

    /** L'écran de cet appareil est fait : l'image vient du côté où il est posé. */
    private fun asDisplay(opened: NearOpened) = near(opened) { openSession(Intent(this, fr.leslignesclaires.kybernow.session.DisplayActivity::class.java)) }

    private fun near(opened: NearOpened, open: () -> Unit) {
        val app = KyberNowApp.instance
        offering = false
        // L'app partie, une session ouverte entre-temps, ou l'ordinateur retiré : il reprend tout de suite ce qu'il avait ouvert.
        if (!lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED) || app.sessions.value > 0 || app.hosts.get(opened.computerId) == null) return app.near.center.end(opened.computerId, opened.id)
        model.select(opened.computerId)
        route = Route.Home
        app.handOverDisplay(opened)
        open()
    }

    /**
     * L'ordinateur d'un ami est emprunté (code ou compte d'ami) : la session d'emprunt s'ouvre (le prêt et sa demande
     * restent en mémoire, rien n'est enregistré).
     */
    private fun borrowed(loan: Loan, ask: BorrowAsk) {
        // L'app est partie en arrière-plan pendant la préparation : Android n'ouvrirait pas la session. Le prêt reste 15 min
        // à la Station (rien n'est rendu) : l'ami y revient avec « Emprunter » ou le même code.
        if (!lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)) return lentLater(loan, ask)
        KyberNowApp.instance.handOverLoan(loan, ask)
        openSession(Intent(this, SessionActivity::class.java).putExtra(SessionActivity.EXTRA_BORROW, true))
        route = Route.Home
    }

    /** L'ami a dit oui pendant que la personne était ailleurs : rien ne s'ouvre, mais elle le sait, son ordinateur l'attend 15 minutes. */
    private fun lentLater(loan: Loan, ask: BorrowAsk) = Toast.makeText(this, getString(R.string.lend_accepted_late, loan.host), Toast.LENGTH_LONG).show()

    /**
     * Une invitation a ajouté l'ordinateur (docs/invitations.md) : il est sur l'accueil, sélectionné, avec un avis bref
     * « {ordinateur} est ajouté. ». Il s'ouvre ensuite par « Se connecter », sur le réseau ou par le relais.
     */
    private fun invited(h: Host) {
        model.select(h.id)
        paired(h)
        route = Route.Home
        Toast.makeText(this, getString(R.string.invite_added, h.name), Toast.LENGTH_SHORT).show()
    }

    /**
     * « Connecter un compte » sur [relay] : au téléviseur, l'écran du code ; ailleurs, la page de connexion
     * du relais dans un onglet personnalisé (le retour `kybernow://compte` arrive à [handle]), puis l'écran [back].
     * [switching] : « Changer de compte », le relais ne reprend pas en silence la personne encore connectée dans le
     * navigateur (au téléviseur, le code, comme « Connecter un compte »).
     */
    private fun signIn(relay: String, back: Route, switching: Boolean = false) {
        if (KyberNowApp.instance.form == FormFactor.TV) {
            route = Route.AccountCode(relay, back)
            return
        }
        route = back
        val url = KyberNowApp.instance.accounts.beginSignIn(relay, switching) ?: return
        openCustomTab(url)
    }

    /**
     * « Changer de compte » (docs/relais-prive-et-sso.md, 4) : se déconnecte du compte sans la confirmation de « Se
     * déconnecter » (l'action dit déjà ce qu'elle fait), puis ouvre tout de suite la connexion sur le même relais.
     */
    private fun switchAccount(key: String, back: Route) {
        // Un retour de la page en cours d'échange : il finit d'abord (le compte qui arrive n'est pas déconnecté au passage).
        if (KyberNowApp.instance.accounts.signingIn.value) return
        val relay = KyberNowApp.instance.accounts.switchAccount(key) ?: return
        signIn(relay, back, switching = true)
    }

    /**
     * Un onglet personnalisé (Custom Tabs) sans la bibliothèque androidx.browser : un navigateur qui les connaît (Chrome,
     * Firefox, Samsung Internet…) ouvre la page par-dessus l'app ; un autre l'ouvre comme un lien. Le mot de passe, la
     * passkey et la double authentification se font dans cette page, jamais dans l'app.
     */
    private fun openCustomTab(url: String) {
        val i = Intent(Intent.ACTION_VIEW, Uri.parse(url))
            .putExtras(Bundle().apply { putBinder("android.support.customtabs.extra.SESSION", null) })
            .putExtra("android.support.customtabs.extra.TITLE_VISIBILITY", 1)
        runCatching { startActivity(i) }.onFailure { android.util.Log.w("KyberNow", "comptes : aucun navigateur pour la page de connexion") }
    }

    override fun onStart() {
        super.onStart()
        // Les ordinateurs des comptes : au lancement et à chaque retour au premier plan.
        KyberNowApp.instance.accounts.refresh()
        model.startPolling()
        model.refreshAfterSession()
        // « Refaire le test » demandé pendant la session : le panneau du test s'ouvre maintenant.
        KyberNowApp.instance.takeAutoTest()?.let(model::openAutoTest)
        TvChannel.publish(this, KyberNowApp.instance.hosts.hosts.value)
    }

    override fun onResume() {
        super.onResume()
        backFromSession()
        KyberNowApp.instance.updates.onResume()
    }

    override fun onStop() {
        super.onStop()
        model.stopPolling()
    }

    /**
     * « Se connecter » : un ordinateur « Hors de chez vous » est vérifié par le relais d'abord (le refus s'écrit sur
     * l'accueil : éteint, accès coupé, relais muet) ; les autres s'ouvrent aussitôt. La session part en « Auto » : le
     * réseau d'abord, le relais sinon.
     */
    /** Une réponse tardive n'ouvre une session que si la page et l'ordinateur sont encore ceux de la demande. */
    private fun here() = Late.here(::place)
    private fun place() = route to KyberNowApp.instance.hosts.selectedId

    /** [title] : un jeu ou une app de l'accueil, ouvert avec la session. */
    private fun connect(h: Host, title: String? = null) = onMobile { go(h, title) }

    /** La session à ouvrir une fois la question des données mobiles répondue ; nul : rien n'est demandé. */
    private var mobileAsk by mutableStateOf<(() -> Unit)?>(null)

    /** En données mobiles, on demande avant d'ouvrir une session. */
    private fun onMobile(then: () -> Unit) { if (KyberNowApp.instance.form != FormFactor.TV && KyberNowApp.instance.mobile.asks()) mobileAsk = then else then() }

    private fun go(h: Host, title: String?) {
        val here = here()
        val name = title?.let { t -> model.titles.shelves.value[h.id]?.titles?.firstOrNull { it.id == t }?.name }
        // L'app partie en arrière-plan pendant la vérification par le relais : Android n'ouvrirait pas la session.
        fun ready() = here() && lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)
        fun intent(id: String) = Intent(this, SessionActivity::class.java).putExtra(SessionActivity.EXTRA_HOST, id).apply { if (name != null) putExtra(SessionActivity.EXTRA_TITLE, title).putExtra(SessionActivity.EXTRA_TITLE_NAME, name) }
        model.connect(h.id) { open ->
            if (!ready()) return@connect
            // Un ordinateur du compte : ses réglages synchronisés d'abord (un instant au plus, jamais un refus).
            if (open.account == null) openSession(intent(open.id))
            else lifecycleScope.launch {
                KyberNowApp.instance.accounts.syncBeforeSession(open)
                if (ready()) openSession(intent(open.id))
            }
        }
    }

    private fun wake(h: Host) = model.wake(h.id)

    /** « Reprendre ici » : la session d'un autre appareil, demandée à celui-ci. C'est une session qui s'ouvre : les données mobiles s'y demandent aussi. */
    private fun bring(id: String) = onMobile { KyberNowApp.instance.near.center.bring(id) }

    /** Un titre attendait son ordinateur, qui répond : la session s'ouvre avec lui si l'accueil le montre encore. */
    private suspend fun openPlanned() = repeatOnLifecycle(Lifecycle.State.STARTED) {
        model.titleReady.collect { p -> KyberNowApp.instance.hosts.get(p.computer)?.takeIf { route == Route.Home && it.id == KyberNowApp.instance.hosts.selectedId }?.let { connect(it, p.id) } }
    }

    /** La session s'ouvre par-dessus l'accueil, sans l'animation du système : elle y reprend le bloc là où il est. */
    private fun openSession(i: Intent) {
        Handovers.leave(if (route == Route.Home) homeBlock?.handover() else null)
        startActivity(i.addFlags(Intent.FLAG_ACTIVITY_NO_ANIMATION))
        noTransition()
    }

    /** Retour d'une session : le bloc reprend la dernière image, et ce que la page d'échec a demandé se fait. */
    private fun backFromSession() {
        val r = Handovers.takeBack() ?: return
        homeBlock?.back(r.picture)
        val host = KyberNowApp.instance.hosts.get(r.host)
        if (r.display && host != null) model.say(TitleSaid.DisplayEnded(host.name))
        when (r.then) {
            Handovers.Then.PASSWORD -> if (host != null) route = Route.Password(r.host)
            Handovers.Then.REINSTALLED -> if (host != null) route = Route.Reinstalled(r.host)
            Handovers.Then.WAKE -> host?.let(::wake)
            Handovers.Then.JOIN -> route = Route.Join()
            Handovers.Then.ACCOUNT -> signIn(KyberNowApp.instance.accounts.signInRelay(), Route.Home)
            Handovers.Then.JOURNAL -> route = Route.JournalCode
            Handovers.Then.AGAIN -> if (host != null) connect(host, r.title) else KyberNowApp.instance.ps.store.console(r.host)?.let(::playConsole)
            // Depuis la session : l'autre ordinateur s'ouvre à la suite.
            Handovers.Then.OPEN -> r.next?.let { KyberNowApp.instance.hosts.get(it) }?.let { h -> model.select(h.id); connect(h) }
            Handovers.Then.BRING -> bring(r.host)
            Handovers.Then.NEAR -> KyberNowApp.instance.takeDisplay()?.let(::opened)
            Handovers.Then.NOTHING -> {}
        }
    }

    /**
     * « Jouer » une console (docs/link-ui.md, « Consoles PlayStation ») : allumée, la partie s'ouvre ; en veille, elle
     * est réveillée d'abord (« Réveil de la console… ») ; hors de chez vous, elle est jointe par une Station qui la voit
     * (« Connexion à la console… »), réveillée s'il le faut, puis la partie passe par le tunnel du relais.
     */
    private fun playConsole(c: PsConsole) {
        val ps = KyberNowApp.instance.ps
        val here = here()
        lifecycleScope.launch {
            var address = c.address
            var remote: PsRemote? = null
            var woken = false
            when (ps.look(c)) {
                PsStatus.STANDBY -> if (ps.wake(c)) woken = true else return@launch silent(c)
                PsStatus.AWAY -> {
                    remote = ps.reach(c) ?: return@launch KyberNowApp.instance.sounds.play(UiSound.SNAG)
                    address = remote.address
                }
                PsStatus.OFFLINE -> return@launch silent(c)
                else -> ps.live(c.hostId)?.let { address = it.address }
            }
            if (!here() || !lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)) {
                remote?.close()
                return@launch
            }
            val i = Intent(this@MainActivity, PsSessionActivity::class.java).putExtra(PsSessionActivity.EXTRA_CONSOLE, c.id).putExtra(PsSessionActivity.EXTRA_ADDRESS, address)
                .putExtra(PsSessionActivity.EXTRA_WOKEN, woken)
            remote?.let { KyberNowApp.instance.handOverRemote(it); i.putExtra(PsSessionActivity.EXTRA_REMOTE, true) }
            openSession(i)
        }
    }

    /** La console n'a pas répondu : l'accueil le dit, et cela s'entend. */
    private fun silent(c: PsConsole) { KyberNowApp.instance.ps.notAnswering(c); KyberNowApp.instance.sounds.play(UiSound.SNAG) }

    // L'écran de test des manettes lit tout ce qu'elles envoient.
    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        PadMonitor.key(event)
        if (PadMonitor.swallows(event)) return true
        if (event.action == KeyEvent.ACTION_DOWN && event.keyCode in KeyEvent.KEYCODE_DPAD_UP..KeyEvent.KEYCODE_DPAD_RIGHT && !fr.leslignesclaires.kybernow.model.realKeyboard(event.device)) KyberNowApp.instance.sounds.remote()
        // Pendant l'essai d'une manette, ses touches ne pilotent plus l'app (Retour, lui, reste sur l'écran ou la télécommande).
        if (PadMonitor.trying && Gamepads.isGamepadEvent(event)) return true
        return super.dispatchKeyEvent(event)
    }

    override fun dispatchGenericMotionEvent(event: MotionEvent): Boolean {
        PadMonitor.motion(event)
        if (PadMonitor.trying && event.isFromSource(android.view.InputDevice.SOURCE_JOYSTICK)) return true
        return super.dispatchGenericMotionEvent(event)
    }
}
