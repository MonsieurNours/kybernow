package fr.leslignesclaires.kybernow.ui.home

import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.delay
import androidx.compose.foundation.layout.heightIn
import fr.leslignesclaires.kybernow.ui.ButtonLabel
import fr.leslignesclaires.kybernow.ui.CardName
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.ColorMatrix
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.KyberNowApp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.AccountSummary
import fr.leslignesclaires.kybernow.core.Accounts
import fr.leslignesclaires.kybernow.core.Core
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.core.LendView
import fr.leslignesclaires.kybernow.core.RelayFailure
import fr.leslignesclaires.kybernow.model.Announced
import fr.leslignesclaires.kybernow.model.BorrowedComputer
import fr.leslignesclaires.kybernow.model.Decoders
import fr.leslignesclaires.kybernow.model.Hdr
import fr.leslignesclaires.kybernow.model.HdrState
import fr.leslignesclaires.kybernow.model.Host
import fr.leslignesclaires.kybernow.model.HostSettings
import fr.leslignesclaires.kybernow.model.Profile
import fr.leslignesclaires.kybernow.model.Screen
import fr.leslignesclaires.kybernow.model.SessionMode
import fr.leslignesclaires.kybernow.ui.AppModel
import fr.leslignesclaires.kybernow.ui.Body
import fr.leslignesclaires.kybernow.ui.BorrowStep
import fr.leslignesclaires.kybernow.ui.FriendStatus
import fr.leslignesclaires.kybernow.ui.Eyebrow
import fr.leslignesclaires.kybernow.ui.FitTitle
import fr.leslignesclaires.kybernow.ui.FocusCard
import fr.leslignesclaires.kybernow.ui.GlassButton
import fr.leslignesclaires.kybernow.ui.HdrChip
import fr.leslignesclaires.kybernow.ui.rememberHdrScreen
import fr.leslignesclaires.kybernow.ui.HostStatus
import fr.leslignesclaires.kybernow.ui.RelayRefusal
import fr.leslignesclaires.kybernow.ui.Kn
import fr.leslignesclaires.kybernow.ui.KnFonts
import fr.leslignesclaires.kybernow.ui.neon
import fr.leslignesclaires.kybernow.ui.KnIcon
import fr.leslignesclaires.kybernow.ui.KnIcons
import fr.leslignesclaires.kybernow.ui.LocalForm
import fr.leslignesclaires.kybernow.ui.LocalMotion
import fr.leslignesclaires.kybernow.ui.LocalScale
import fr.leslignesclaires.kybernow.ui.Mono
import fr.leslignesclaires.kybernow.ui.PrimaryButton
import fr.leslignesclaires.kybernow.ui.Title
import fr.leslignesclaires.kybernow.ui.account.signInLabel
import fr.leslignesclaires.kybernow.core.StationOffer
import fr.leslignesclaires.kybernow.ui.StationBannerActions
import fr.leslignesclaires.kybernow.ui.StationBannerView
import fr.leslignesclaires.kybernow.ui.StationTask
import fr.leslignesclaires.kybernow.ui.withUpdateChip
import fr.leslignesclaires.kybernow.ui.stationBannerVisible
import fr.leslignesclaires.kybernow.ui.panel
import fr.leslignesclaires.kybernow.ui.playstation.ConsoleCard
import fr.leslignesclaires.kybernow.ui.playstation.ConsoleHero
import fr.leslignesclaires.kybernow.ui.playstation.FoundCard
import fr.leslignesclaires.kybernow.ui.playstation.PsHdr
import fr.leslignesclaires.kybernow.ui.playstation.PsHomeActions
import fr.leslignesclaires.kybernow.ui.playstation.PsHomeState
import androidx.compose.runtime.DisposableEffect
import java.util.Locale

/** Ce que l'accueil demande à l'app. */
class HomeActions(
    val select: (String) -> Unit,
    val setProfile: (String, Profile) -> Unit,
    val connect: (Host) -> Unit,
    /** Hors ligne, sans adresse MAC : interroger Admin de nouveau. */
    val retry: (Host) -> Unit,
    val add: () -> Unit,
    val addAnnounced: (Announced) -> Unit,
    val hostSettings: (Host) -> Unit,
    val appSettings: () -> Unit,
    val wake: (Host) -> Unit,
    /** « Rejoindre avec un code » : KyberNow Share, comme invité (rien n'est ajouté aux ordinateurs). */
    val join: () -> Unit = {},
    // Prêt de l'ordinateur (docs/pret.md).
    /** « Emprunter » / « Demander à {hôte} » : le mot de passe tapé sur l'accueil quand l'app ne le connaît pas. */
    val borrow: (BorrowedComputer, String?) -> Unit = { _, _ -> },
    /** « Annuler » l'attente de l'hôte. */
    val cancelBorrow: (BorrowedComputer) -> Unit = {},
    /** « Retirer cet ordinateur » (un ordinateur prêté), confirmé. */
    val removeBorrowed: (BorrowedComputer) -> Unit = {},
    /** Chez l'hôte : « Reprendre l'ordinateur » (`false` : préavis de 2 min) ou « Reprendre tout de suite » (`true`). */
    val takeBack: (Host, Boolean) -> Unit = { _, _ -> },
    /** Consoles PlayStation (docs/link-ui.md, « Consoles PlayStation »). */
    val ps: PsHomeActions = PsHomeActions(),
    /** La puce « HDR » d'un ordinateur : le choix gardé pour lui (docs/hdr.md). */
    val setHdr: (Host, Boolean) -> Unit = { _, _ -> },
    /** « Connecter un compte » (accueil sans ordinateur) : onglet personnalisé, ou le code au téléviseur. */
    val signIn: () -> Unit = {},
    /** « Regarder » un ordinateur du compte (droit « Regarder ») : comme un invité spectateur de son partage. */
    val watch: (Host) -> Unit = {},
    // Mise à jour des Stations (docs/link-ui.md, « Mise à jour des Stations »).
    /** « Mettre à jour » du bandeau (`true` : « Mettre à jour quand même »). */
    val stationUpdate: (Host, Boolean) -> Unit = { _, _ -> },
    /** « Plus tard » du bandeau, pour cette version. */
    val stationLater: (Host, String) -> Unit = { _, _ -> },
    /** « Annuler » la confirmation du bandeau. */
    val stationCancel: (Host) -> Unit = {},
    // Accueil et compte KyberNow, sans compte (docs/link-ui.md, « Sans compte, ensuite »).
    /** « Créer un compte » : la page d'inscription dans le navigateur (le code au téléviseur). */
    val createAccount: () -> Unit = {},
    /** La croix de la carte du compte (« Fermer », ou « Ne plus afficher »). */
    val closeAccountCard: () -> Unit = {},
    /** « Plus tard » du bandeau après un appairage (« Connecter un compte » le ferme aussi). */
    val dismissPairedBanner: () -> Unit = {},
    /** Le bandeau après l'appairage de cet ordinateur a sa place (pas de bandeau de la Station) : le compter et l'afficher. */
    val showPairedBanner: (Host) -> Unit = {},
    // Le bouton du compte, avec un compte (docs/link-ui.md, « Bouton du compte » ; docs/relais-prive-et-sso.md, 4).
    /** « Changer de compte » : se déconnecter sans confirmation, puis la connexion sur le même relais. */
    val switchAccount: (AccountSummary) -> Unit = {},
    /** « Gérer le compte » : la page du compte dans le navigateur ; au téléviseur, son QR code. */
    val manageAccount: (AccountSummary) -> Unit = {},
    /** « Se déconnecter », une fois confirmé. */
    val signOut: (AccountSummary) -> Unit = {},
    /** La page d'Admin de l'ordinateur, dans le navigateur. */
    val admin: (Host) -> Unit = {},
    /** « Ne plus attendre » un réveil. */
    val stopWaking: (Host) -> Unit = {},
    /** Le mot de passe a changé ; la Station a été réinstallée : leurs pages. */
    val password: (Host) -> Unit = {},
    val reinstalled: (Host) -> Unit = {},
)

/**
 * Tout ce que l'accueil montre. Immuable (copies des états de l'app, jamais modifiées) : Compose compare par contenu et
 * ne refait pas l'accueil quand un sondage rend les mêmes valeurs (AND-29).
 */
@androidx.compose.runtime.Immutable
data class HomeState(
    val hosts: List<Host>,
    val selectedId: String?,
    val status: Map<String, HostStatus>,
    val images: Map<String, ImageBitmap>,
    val announced: List<Announced>,
    /** L'écran et les décodeurs de cet appareil : l'écran que la session demandera. */
    val screen: Screen,
    val decoders: Decoders,
    /** Manettes branchées : la ligne « 2 manettes » des apps de salon (téléviseur). */
    val pads: Int = 0,
    /** Nouvelle version de l'app proposée (en haut, mène aux réglages de l'app). */
    val update: String? = null,
    /** Ordinateurs qu'on réveille en ce moment. */
    val waking: Set<String> = emptySet(),
    /** Où en est la demande de réveil de chaque ordinateur : qui l'a envoyée, ou pourquoi il n'est pas revenu. */
    val wakeNotes: Map<String, WakeNote> = emptyMap(),
    /** Ordinateurs « Hors de chez vous » qu'on vérifie par le relais avant d'ouvrir la session. */
    val connecting: Set<String> = emptySet(),
    /** Pourquoi un ordinateur n'a pas pu être ouvert hors de chez soi (docs/link-ui.md, « Hors de chez vous »). */
    val refusals: Map<String, RelayRefusal> = emptyMap(),
    // Prêt de l'ordinateur (docs/pret.md).
    /** Les ordinateurs que des amis prêtent à cet appareil (« Ordinateur de {hôte} »), après les siens. */
    val borrowed: List<BorrowedComputer> = emptyList(),
    val friends: Map<String, FriendStatus> = emptyMap(),
    val borrowing: Map<String, BorrowStep> = emptyMap(),
    val borrowErrors: Map<String, String> = emptyMap(),
    /** Les ordinateurs prêtés dont l'app connaît le mot de passe (retenu, ou tapé pendant cette session de l'app). */
    val knownPasswords: Set<String> = emptySet(),
    /** Chez l'hôte : la vue du prêt de ses ordinateurs, et le refus du dernier « Reprendre l'ordinateur ». */
    val lend: Map<String, LendView> = emptyMap(),
    val lendErrors: Map<String, String> = emptyMap(),
    /** Consoles PlayStation : dans la même rangée que les ordinateurs, après eux. */
    val ps: PsHomeState = PsHomeState(),
    /** La puce « HDR » de chaque ordinateur (absente : écran SDR, aucune trace du HDR). */
    val hdr: Map<String, HdrState> = emptyMap(),
    /** Comptes KyberNow : la pastille d'origine de chaque ordinateur, seulement quand un compte est connecté. */
    val origins: Map<String, String> = emptyMap(),
    /** Le retour de la page de connexion s'échange contre le compte : « Connexion au compte… ». */
    val signingIn: Boolean = false,
    /**
     * Comptes KyberNow, droit « Regarder » : vrai quand c'est le seul (« Regarder » à la place de « Se connecter »), faux
     * avec « Ouvrir le bureau » aussi (« Regarder » dans le menu de l'ordinateur) ; absent : pas de « Regarder ».
     */
    val watch: Map<String, Boolean> = emptyMap(),
    /** « Regarder » / “Watch”, le mot du cœur. */
    val watchWord: String = "",
    /** Mise à jour des Stations : le bandeau et la puce de chaque ordinateur (calcul du cœur). */
    val offers: Map<String, StationOffer> = emptyMap(),
    /** La mise à jour (ou le redémarrage) de la Station en cours, par ordinateur : le flux des réglages. */
    val stationTasks: Map<String, StationTask> = emptyMap(),
    /** Les mises à jour lancées par le bandeau ou l'avis : leur confirmation et leur échec s'écrivent dans le bandeau. */
    val fromOffer: Set<String> = emptySet(),
    /** Un compte KyberNow est connecté : ni bouton du compte, ni carte, ni bandeau. */
    val hasAccount: Boolean = true,
    /** La carte du compte en fin de rangée (`welcome::card_visible`), et sa croix : « Ne plus afficher » ([accountCardFinal]). */
    val accountCard: Boolean = false,
    val accountCardFinal: Boolean = false,
    /** L'ordinateur qui vient d'être appairé, sous lequel s'affiche le bandeau du compte. */
    val pairedBanner: String? = null,
    /** L'ordinateur appairé dont le bandeau attend que celui de la mise à jour de la Station soit parti. */
    val pairedPending: String? = null,
    /** Les comptes connectés : le bouton du compte (leur nom) et son menu, une rubrique par compte. */
    val accounts: List<AccountSummary> = emptyList(),
    /** L'ordinateur réveillé d'ici qui vient de répondre : un avis bref. */
    val woken: String? = null,
)

@Composable
fun HomeScreen(model: AppModel, actions: HomeActions, block: HomeBlock?) {
    val app = KyberNowApp.instance
    val context = LocalContext.current
    val hosts by model.hosts.collectAsState()
    val selectedId by model.selected.collectAsState()
    val status by model.status.collectAsState()
    val images by model.images.collectAsState()
    val announced by model.announced.collectAsState()
    val pads by app.gamepads.pads.collectAsState()
    val screen = remember { Screen.of(context) }
    val update by app.updates.state.collectAsState()
    val waking by model.waking.collectAsState()
    // « {ordinateur} est en ligne », un court instant après un réveil.
    var woken by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(model) { model.woken.collectLatest { woken = it; delay(3600); woken = null } }
    val wakeNotes by model.wakeNotes.collectAsState()
    val connecting by model.connecting.collectAsState()
    val refusals by model.refusals.collectAsState()
    val borrowed by model.borrowed.collectAsState()
    val friends by model.friends.collectAsState()
    val borrowing by model.borrowing.collectAsState()
    val borrowErrors by model.borrowErrors.collectAsState()
    val lend by model.lend.collectAsState()
    val lendErrors by model.lendErrors.collectAsState()
    val origins by model.origins.collectAsState()
    val signingIn by app.accounts.signingIn.collectAsState()
    val watch by model.watch.collectAsState()
    val watchWord = remember { fr.leslignesclaires.kybernow.core.Share.watchWord("action") }
    val offers by model.offers.collectAsState()
    val stationTasks by model.station.collectAsState()
    val fromOffer by model.fromOffer.collectAsState()
    // Sans compte : le bouton et la carte du compte, le bandeau après un appairage (règles du cœur, `welcome`).
    val accountList by app.accounts.accounts.collectAsState()
    val welcomeState by app.welcome.state.collectAsState()
    val pairedBanner by app.welcome.pairedBanner.collectAsState()
    val pairedPending by app.welcome.pairedPending.collectAsState()
    val hasAccount = accountList.isNotEmpty()
    val accountSummaries = remember(accountList) { accountList.map(Accounts::summary) }
    val accountCard = remember(welcomeState, hasAccount) { app.welcome.cardVisible(hasAccount) }
    val accountCardFinal = remember(welcomeState) { app.welcome.cardCloseIsFinal() }
    val known = remember(borrowed, friends, borrowing) { borrowed.filter { model.friendPassword(it.id) != null }.map { it.id }.toSet() }
    val ps = app.ps
    val consoles by ps.store.consoles.collectAsState()
    val pairings by ps.store.pairings.collectAsState()
    val accounts by ps.store.accounts.collectAsState()
    val found by ps.found.collectAsState()
    val searched by ps.searched.collectAsState()
    val awayHosts by ps.awayHosts.collectAsState()
    val psWaking by ps.waking.collectAsState()
    val reaching by ps.reaching.collectAsState()
    val reachErrors by ps.reachErrors.collectAsState()
    // L'écran de l'appareil, suivi : un téléviseur qui coupe le HDR fait disparaître les puces.
    val hdrScreen = rememberHdrScreen()
    val hdr = remember(hosts, status, hdrScreen) { hosts.associate { it.id to Hdr.state(it, status[it.id]?.info, app.decoders, hdrScreen) } }
    val psState = remember(consoles, pairings, accounts, found, searched, awayHosts, psWaking, reaching, reachErrors, hdrScreen) {
        PsHomeState(
            consoles = consoles,
            status = consoles.associate { it.id to ps.status(it) },
            running = consoles.mapNotNull { c -> ps.live(c.hostId)?.runningApp?.let { c.id to it } }.toMap(),
            accounts = consoles.associate { it.id to ps.store.pairedAccounts(it) },
            chosen = consoles.mapNotNull { c -> ps.store.chosenAccount(c)?.let { c.id to it } }.toMap(),
            unpaired = found.values.filter { f -> consoles.none { it.hostId == f.hostId } }.sortedBy { it.name },
            waking = psWaking, reaching = reaching, reachErrors = reachErrors,
            hdrScreen = hdrScreen.hdr, hdrDecoder = PsHdr.decoder,
        )
    }
    // Au premier plan seulement : l'accueil reste composé pendant une session, et la recherche diffusait toutes les 3 s
    // sur le Wi-Fi, verrou de multidiffusion tenu, pendant le streaming (AND-19).
    androidx.lifecycle.compose.LifecycleStartEffect(Unit) {
        ps.start()
        onStopOrDispose { ps.stop() }
    }
    HomeView(
        HomeState(
            hosts, selectedId, status, images, announced, screen, app.decoders, pads.count { !it.onScreen }, update.offered, waking, wakeNotes, connecting, refusals,
            borrowed, friends, borrowing, borrowErrors, known, lend, lendErrors, psState, hdr, origins, signingIn, watch, watchWord,
            offers, stationTasks, fromOffer, hasAccount, accountCard, accountCardFinal, pairedBanner, pairedPending, accountSummaries, woken,
        ),
        actions, block,
    )
}

/** L'écran que la session créera (même calcul que la session, `SessionMode`) ; HDR allumé et possible : « …, en HDR ». */
@Composable
fun displayLine(host: Host, screen: Screen, decoders: Decoders, hdr: Boolean = false): String {
    if (!host.virtualDisplay || !host.settings.virtualDisplay) return stringResource(R.string.home_display_as_is)
    val mode = SessionMode.plan(host, decoders, screen).mode
    val (w, h, r) = mode
    val match = SessionMode.matchesScreen(screen, host.settings, mode)
    val text = when {
        match && hdr -> R.string.home_display_match_hdr
        match -> R.string.home_display_match
        hdr -> R.string.home_display_custom_hdr
        else -> R.string.home_display_custom
    }
    return stringResource(text, w, h, r)
}

/** « En ligne », « Hors ligne », « Recherche… » ; « Hors de chez vous » quand l'ordinateur n'est joignable que par le relais. */
@Composable
fun statusLabel(st: HostStatus?) = stringResource(
    when {
        st == null || st.online == null -> R.string.home_searching
        st.away -> R.string.home_away
        st.online -> R.string.home_online
        else -> R.string.home_offline
    },
)

/**
 * Pourquoi un ordinateur n'a pas pu être ouvert hors de chez soi : le texte du cœur, avec le nom de l'ordinateur
 * (« {nom} n'est pas joignable : l'ordinateur est éteint ou en veille. », « {nom} n'est pas joignable hors de chez vous
 * (accès coupé dans Admin). »), ou celui d'Admin tel quel.
 */
@Composable
fun relayRefusalText(why: RelayRefusal, name: String): String = when (why) {
    RelayRefusal.StationOffline -> Core.relayErrorText(RelayFailure.STATION_OFFLINE.code, name).orEmpty()
    RelayRefusal.AccessOff -> Core.relayErrorText(RelayFailure.ACCESS_OFF.code, name).orEmpty()
    is RelayRefusal.Message -> why.text
}.ifBlank { stringResource(R.string.add_unreachable) }

/**
 * « Réglages de Bureau-Salon », « Réglages d'Atelier », « Réglages d'Hugo-PC » : en français, « de »
 * s'élide devant une voyelle (accentuée comprise) ou un h.
 */
@Composable
fun settingsTitle(name: String): String =
    stringResource(if (elides(name)) R.string.settings_for_elided else R.string.settings_for, name)

/** Le nom commence par une voyelle ou un h : « d' » plutôt que « de ». */
fun elides(name: String): Boolean = name.firstOrNull()?.lowercaseChar()?.let { it in "aeiouyhàâäéèêëîïôöùûüÿœæ" } == true

@Composable
fun profileLabel(p: Profile) = stringResource(
    when (p) {
        Profile.GAME -> R.string.profile_game
        Profile.DESKTOP -> R.string.profile_desktop
        Profile.MAX -> R.string.profile_max
        Profile.AUTO -> R.string.profile_auto
    },
)

/** L'icône d'un profil devant son nom : la baguette d'Auto ; rien pour les autres. */
fun profileIcon(p: Profile): (@Composable RowScope.() -> Unit)? =
    if (p != Profile.AUTO) null else ({
        KnIcon(KnIcons.sparkles, size = 16f)
        Spacer(Modifier.width(6.dp))
    })

/** La phrase du profil, ou celle de « Personnalisé ». */
@Composable
fun profileHelp(set: HostSettings) = stringResource(
    when {
        set.custom -> R.string.profile_custom_help
        set.profile == Profile.GAME -> R.string.profile_game_help
        set.profile == Profile.DESKTOP -> R.string.profile_desktop_help
        set.profile == Profile.AUTO -> R.string.profile_auto_help
        else -> R.string.profile_max_help
    },
)

@Composable
fun motorsLabel(m: Int) = when (m) {
    2 -> stringResource(R.string.motors_two)
    1 -> stringResource(R.string.motors_one)
    else -> stringResource(R.string.motors_none)
}

/** « 42 min », « 1 h 12 » (espaces insécables). */
fun duration(seconds: Long): String = if (seconds >= 3600) "${seconds / 3600}\u00a0h\u00a0${String.format(Locale.ROOT, "%02d", (seconds % 3600) / 60)}" else "${seconds / 60}\u00a0min"
