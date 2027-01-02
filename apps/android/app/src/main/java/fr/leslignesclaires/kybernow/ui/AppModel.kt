package fr.leslignesclaires.kybernow.ui

import android.app.Application
import android.graphics.BitmapFactory
import android.os.SystemClock
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import fr.leslignesclaires.kybernow.BuildConfig
import fr.leslignesclaires.kybernow.KyberNowApp
import fr.leslignesclaires.kybernow.core.Core
import fr.leslignesclaires.kybernow.core.StationInfo
import fr.leslignesclaires.kybernow.core.StationKept
import fr.leslignesclaires.kybernow.core.StationMay
import fr.leslignesclaires.kybernow.core.StationOffer
import fr.leslignesclaires.kybernow.core.BorrowAsk
import fr.leslignesclaires.kybernow.model.TitleStore
import fr.leslignesclaires.kybernow.core.lentTitles
import fr.leslignesclaires.kybernow.core.BorrowReply
import fr.leslignesclaires.kybernow.core.ConsoleClient
import fr.leslignesclaires.kybernow.core.Lend
import fr.leslignesclaires.kybernow.core.LendAvailable
import fr.leslignesclaires.kybernow.core.LendStatus
import fr.leslignesclaires.kybernow.core.LendView
import fr.leslignesclaires.kybernow.core.Loan
import fr.leslignesclaires.kybernow.core.AccountCode
import fr.leslignesclaires.kybernow.core.WatchReply
import fr.leslignesclaires.kybernow.core.Share
import fr.leslignesclaires.kybernow.core.ShareFound
import fr.leslignesclaires.kybernow.core.ShareTarget
import fr.leslignesclaires.kybernow.model.ScreenMode
import fr.leslignesclaires.kybernow.core.HostInfo
import fr.leslignesclaires.kybernow.core.HostRelay
import fr.leslignesclaires.kybernow.core.Native
import fr.leslignesclaires.kybernow.core.RelayFailure
import fr.leslignesclaires.kybernow.core.Relays
import fr.leslignesclaires.kybernow.core.Reply
import fr.leslignesclaires.kybernow.core.WakeTarget
import fr.leslignesclaires.kybernow.model.Announced
import fr.leslignesclaires.kybernow.model.BorrowedComputer
import fr.leslignesclaires.kybernow.ui.lend.Borrowing
import fr.leslignesclaires.kybernow.model.Host
import fr.leslignesclaires.kybernow.ui.home.tint
import fr.leslignesclaires.kybernow.model.Profile
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.AutotestListener
import fr.leslignesclaires.kybernow.model.AutoChoice
import fr.leslignesclaires.kybernow.model.AutoProfile
import fr.leslignesclaires.kybernow.model.AutoStep
import fr.leslignesclaires.kybernow.model.AutoSummary
import fr.leslignesclaires.kybernow.model.Hdr
import fr.leslignesclaires.kybernow.model.HdrScreen
import fr.leslignesclaires.kybernow.model.PyroWave
import fr.leslignesclaires.kybernow.model.Screen
import fr.leslignesclaires.kybernow.model.UiSound
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import fr.leslignesclaires.kybernow.ui.home.WakeNote
import kotlinx.coroutines.delay
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.flowOn
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/** Ce qu'on demande à la Station depuis cet appareil (rubrique « Station »). */
enum class StationAction { RESTART, UPDATE }

/** Pourquoi un redémarrage ou une mise à jour n'a pas eu lieu (textes de docs/link-ui.md). */
enum class StationFailure { TOO_SOON, TOO_OLD, REQUIRES_SETUP, NOT_BACK, UPDATE_FAILED, OTHER }

/** Où en est un redémarrage ou une mise à jour de la Station demandé depuis cet appareil. */
sealed interface StationTask {
    /** Un appareil est en session ([device], son nom si Admin le donne) : confirmer avant de couper sa session. */
    data class Confirm(val action: StationAction, val device: String?) : StationTask
    /** En cours : l'app suit la Station jusqu'à son retour (et, pour une mise à jour, jusqu'à [version]). */
    data class Working(val action: StationAction, val version: String?) : StationTask
    data class Done(val action: StationAction, val version: String?) : StationTask
    /** [message] : celui d'Admin ou du cœur, dans la langue de l'app ([StationFailure.OTHER]). */
    data class Failed(val reason: StationFailure, val message: String = "", val version: String? = null) : StationTask
}

/** Une Station de l'avis après une mise à jour de l'app : l'ordinateur, son nom, la version à installer. */
data class NoticeEntry(val id: String, val name: String, val version: String)

/**
 * L'avis après une mise à jour de l'app (docs/link-ui.md, « Mise à jour des Stations ») : [app], la version de l'app ;
 * les Stations à mettre à jour ([entries]) et celles qui le sont depuis ([updated]).
 */
data class StationNotice(val app: String, val entries: List<NoticeEntry>, val updated: Set<String> = emptySet()) {
    val allDone get() = entries.all { it.id in updated }
}

/**
 * État d'un ordinateur, sondé toutes les 8 s (comme les autres apps). [away] : « Hors de chez vous » : l'ordinateur ne
 * répond pas sur le réseau mais il est connecté au relais (docs/relais.md) ; [online] vaut alors vrai (on peut s'y
 * connecter), sans [info].
 */
data class HostStatus(
    val online: Boolean? = null,
    val info: HostInfo? = null,
    /** Compte refusé (401) ou certificat changé : à reprendre dans les réglages. */
    val accountRefused: Boolean = false,
    val certificateChanged: Boolean = false,
    val away: Boolean = false,
    /** Hors de chez soi : ce que l'ordinateur a dit de lui par le relais ([AppModel.look]) ; l'accueil n'y demande que la présence. */
    val far: HostInfo? = null,
    /** Pourquoi [far] n'a pas pu être lu ; nul : pas encore essayé, ou lu. */
    val farError: String? = null,
) {
    val checked get() = online != null
    /** Ce que l'ordinateur a dit de lui, par le chemin du moment. */
    val known get() = info ?: far

    /** Ce que l'ordinateur vient de répondre par le relais : un refus ferme ce qui était ouvert, une coupure garde ce qui a été lu. */
    fun heardAway(reply: Reply<HostInfo>) = when (reply) {
        is Reply.Ok -> copy(far = reply.value, farError = null)
        is Reply.Failed -> copy(far = far.takeIf { !reply.unauthorized }, farError = reply.message)
    }
}

/**
 * Pourquoi l'ordinateur n'a pas pu être ouvert hors de chez soi (textes de docs/link-ui.md, « Hors de chez vous »), choisi
 * par le code du cœur ([RelayFailure]), jamais par le texte du message d'Admin.
 */
/** Ce que l'accueil fait d'un refus de « Regarder » ([watchRefusal]). */
sealed interface WatchRefusal {
    /** 70 : la session de l'appareil est fermée, le compte est oublié. */
    data object SignedOut : WatchRefusal
    /** 71 : l'ordinateur n'est plus sur le compte, il quitte l'accueil. */
    data object ComputerGone : WatchRefusal
    /** Le refus écrit sur l'accueil. */
    data class Show(val why: RelayRefusal) : WatchRefusal
}

/** Un refus de « Regarder », choisi par son code (jamais par le texte), comme ceux de « Se connecter ». */
fun watchRefusal(r: WatchReply.Refused): WatchRefusal = when {
    r.code == AccountCode.SIGNED_OUT -> WatchRefusal.SignedOut
    r.code == AccountCode.UNKNOWN_COMPUTER -> WatchRefusal.ComputerGone
    else -> WatchRefusal.Show(RelayRefusal.of(RelayFailure.of(r.code), r.message) ?: RelayRefusal.Message(r.message))
}

sealed interface RelayRefusal {
    /** « {nom} n'est pas joignable : l'ordinateur est éteint ou en veille. » (31) */
    data object StationOffline : RelayRefusal
    /** « {nom} n'est pas joignable hors de chez vous (accès coupé dans Admin). » (32) */
    data object AccessOff : RelayRefusal
    /** Le texte du cœur ou d'Admin tel quel (« Le relais ne répond pas. », le blocage après trop d'essais). */
    data class Message(val text: String) : RelayRefusal

    companion object {
        /** Le refus d'un code du relais ; nul pour un autre ([RelayFailure.UNREACHABLE] garde le texte du cœur : [Message]). */
        fun of(failure: RelayFailure?, message: String): RelayRefusal? = when (failure) {
            RelayFailure.STATION_OFFLINE -> StationOffline
            RelayFailure.ACCESS_OFF -> AccessOff
            RelayFailure.UNREACHABLE -> Message(message)
            null -> null
        }
    }
}

/**
 * La carte « Ordinateur de {hôte} » d'un ordinateur prêté par un ami (docs/pret.md) : ce que la Station dit pour son compte
 * ([status] ; nul tant qu'on ne sait pas, ou sans mot de passe retenu), [offline] (« Hors ligne » : la Station ne répond
 * pas), [refused] : le compte refusé (« Identifiant ou mot de passe refusé. », le texte du cœur).
 */
data class FriendStatus(val status: LendStatus? = null, val offline: Boolean = false, val refused: String? = null)

/** « Emprunter » en cours depuis l'accueil : la Station prépare l'ordinateur, ou l'hôte doit accepter (« En attente de {hôte}… »). */
sealed interface BorrowStep {
    data object Preparing : BorrowStep
    data class Waiting(val host: String) : BorrowStep
}

/**
 * Le panneau du test du profil Auto (docs/link-ui.md, « Profil Auto et débit adaptatif ») pour l'ordinateur [hostId] :
 * les étapes au fil du test ([steps], les textes du cœur), puis « Réglages proposés » ([result], le JSON
 * `AutoResult` à garder, et [choices]), ou l'échec ([error] : « Le test n'a pas pu joindre {nom}. »).
 */
data class AutoTestState(
    val hostId: String,
    val name: String,
    val steps: List<AutoStep> = emptyList(),
    val result: String? = null,
    val choices: List<AutoChoice> = emptyList(),
    val error: String? = null,
) {
    val running get() = result == null && error == null
}

/** Le relais n'est pas interrogé plus d'une fois toutes les 30 s pour savoir qui est connecté. */
private const val PRESENCE_EVERY_MS = 30_000L
/** « L'ordinateur est à vous » : le temps de le lire. */
private const val YOURS_MS = 60_000L

class AppModel(app: Application) : AndroidViewModel(app) {
    private val kn = app as KyberNowApp
    val store = kn.hosts
    val hosts: StateFlow<List<Host>> = store.hosts

    private val _selected = MutableStateFlow(store.selectedId)
    val selected: StateFlow<String?> = _selected.asStateFlow()

    private val _status = MutableStateFlow<Map<String, HostStatus>>(emptyMap())
    val status: StateFlow<Map<String, HostStatus>> = _status.asStateFlow()

    private val _images = MutableStateFlow<Map<String, ImageBitmap>>(emptyMap())
    val images: StateFlow<Map<String, ImageBitmap>> = _images.asStateFlow()

    /** Ordinateurs annoncés sur le réseau et pas encore ajoutés. */
    val announced: StateFlow<List<Announced>> = combine(kn.discovery.found, store.hosts) { found, hosts ->
        found.filter { a -> hosts.none { (it.address == a.address && it.port == a.port) || Core.sameFingerprint(it.fingerprint, a.fingerprint) } }
    }.stateIn(viewModelScope, SharingStarted.Eagerly, emptyList())

    private val _refusals = MutableStateFlow<Map<String, RelayRefusal>>(emptyMap())
    /** Le refus d'ouvrir un ordinateur hors de chez soi, par ordinateur : jusqu'au prochain sondage ou au prochain essai. */
    val refusals: StateFlow<Map<String, RelayRefusal>> = _refusals.asStateFlow()

    private val _connecting = MutableStateFlow<Set<String>>(emptySet())
    /** Ordinateurs qu'on vérifie par le relais avant d'ouvrir la session (« Connexion… »). */
    val connecting: StateFlow<Set<String>> = _connecting.asStateFlow()

    private val _station = MutableStateFlow<Map<String, StationTask>>(emptyMap())
    /** Redémarrage ou mise à jour de la Station en cours, par ordinateur. */
    val station: StateFlow<Map<String, StationTask>> = _station.asStateFlow()

    // Mise à jour des Stations proposée par l'app (docs/link-ui.md, « Mise à jour des Stations »).

    private val appVersion = BuildConfig.BASE_VERSION

    private val _offers = MutableStateFlow<Map<String, StationOffer>>(emptyMap())
    /** Le bandeau, la puce et l'avis de chaque ordinateur (calcul du cœur, `station_offer`). */
    val offers: StateFlow<Map<String, StationOffer>> = _offers.asStateFlow()

    private val _fromOffer = MutableStateFlow<Set<String>>(emptySet())
    /** Les mises à jour lancées par le bandeau ou l'avis : leur confirmation et leur échec s'y écrivent. */
    val fromOffer: StateFlow<Set<String>> = _fromOffer.asStateFlow()

    private val _notice = MutableStateFlow<StationNotice?>(null)
    /** L'avis après une mise à jour de l'app ; nul : fermé. */
    val notice: StateFlow<StationNotice?> = _notice.asStateFlow()

    private val _notices = MutableSharedFlow<String>(extraBufferCapacity = 4)
    /** Les avis brefs (« KyberNow Station {v} est en place. »). */
    val notices: SharedFlow<String> = _notices.asSharedFlow()

    /** Les vérifications demandées en ce moment (`Console::station_check`), par ordinateur. */
    private val checking = MutableStateFlow<Set<String>>(emptySet())

    /** La dernière annonce de la Station lue sur le réseau : le bandeau « Hors de chez vous » (par le relais, pas d'`info`). */
    private val lastStation = mutableMapOf<String, StationInfo>()

    /** L'accueil est à l'écran (entre `onStart` et `onStop`) ; sinon une session est ouverte (ou l'app est cachée). */
    @Volatile private var homeShown = false

    /** Premier lancement après une mise à jour de l'app : l'avis reste à préparer, au retour à l'accueil s'il le faut. */
    private var noticePending = false
    private var noticeJob: Job? = null
    private var updateAllJob: Job? = null

    init {
        // « Réveillé par » choisi pendant qu'un ordinateur dormait (docs/reveil.md).
        store.hosts.value.forEach { Native.wakeRemember(WakeTarget.toJson(it.wake)) }
        val last = store.lastLaunched
        // Sans version gardée mais avec des ordinateurs, l'app vient d'une version
        // d'avant l'avis (`station_notice_before` des valeurs communes du cœur) : c'est une mise à jour.
        val from = last ?: Core.values().stationNoticeBefore?.takeIf { store.hosts.value.isNotEmpty() }
        noticePending = StationOffer.appUpdated(from, appVersion)
        if (last != appVersion) store.lastLaunched = appVersion
    }

    /** Ordinateurs « Hors de chez vous » dont l'`info` a été demandée par le relais, une fois par lancement : savent-ils se servir de cet appareil ? */
    private val nearAsked = mutableSetOf<String>()

    init {
        viewModelScope.launch {
            combine(store.hosts, _status, kn.accounts.accounts, kn.accounts.computers) { hosts, status, _, _ -> hosts to status }.collect { (hosts, status) ->
                val watchOnly = kn.accounts.watchRights(hosts)
                kn.near.seen(hosts.map { h ->
                    val s = status[h.id]
                    if (s?.away == true && s.online == true && s.far == null && s.farError == null && watchOnly[h.id] != true && homeShown && nearAsked.add(h.id)) launch { look(h.id) }
                    fr.leslignesclaires.kybernow.model.NearDesk.Seen(h, s?.known, s?.online == true, s?.away == true, watchOnly[h.id] == true)
                })
            }
        }
    }

    private var polling: Job? = null

    // MARK: - Jeux et apps (docs/titres.md)

    /** La rangée de chaque ordinateur, d'après la copie de l'appareil, et le titre qui attend le sien. */
    val titles = TitleStore(viewModelScope).also { t ->
        t.open(java.io.File(getApplication<Application>().noBackupFilesDir, "titres"), store.hosts.value.map { it.id })
        viewModelScope.launch { store.hosts.collect { l -> t.keep(l.map { it.id }) } }
    }
    private val _titleSaid = MutableSharedFlow<fr.leslignesclaires.kybernow.ui.home.TitleSaid>(extraBufferCapacity = 2)
    /** Un favori mis, retiré ou refusé : un avis bref. */
    val titleSaid: SharedFlow<fr.leslignesclaires.kybernow.ui.home.TitleSaid> = _titleSaid.asSharedFlow()
    fun say(what: fr.leslignesclaires.kybernow.ui.home.TitleSaid) { _titleSaid.tryEmit(what) }

    private val _titleReady = MutableSharedFlow<TitleStore.Planned>(extraBufferCapacity = 1)
    /** Le titre gardé, une fois son ordinateur de retour. */
    val titleReady: SharedFlow<TitleStore.Planned> = _titleReady.asSharedFlow()

    /** L'ordinateur a répondu, son prêt est relu : le titre qui l'attendait, puis sa liste, sans retenir le sondage. */
    private fun syncTitles(h: Host) = viewModelScope.launch {
        titles.takePlan(h.id, lent = _lend.value[h.id]?.lent == true)?.let(_titleReady::tryEmit)
        // Pendant une session, le cœur ne demande rien.
        // Hors de chez soi, par son relais ; sinon, là où il vient de répondre.
        val console = (if (_status.value[h.id]?.away == true) console(h.id) else client(h)) ?: return@launch
        console.use { titles.answered(h.id, it) }
    }

    /** Un titre montré, caché ou favori depuis les réglages : l'accueil relit sa rangée. */
    fun titlesChanged(id: String) { hosts.value.firstOrNull { it.id == id }?.let(::syncTitles) }

    /** Hors de chez soi, la liste passe par le relais : toutes les cinq minutes, ou tout de suite si un titre attend. */
    private fun syncTitlesAway(h: Host) {
        val now = System.currentTimeMillis()
        if (titles.planned.value?.computer != h.id && now - (awayTitles[h.id] ?: 0) < 300_000) return
        awayTitles[h.id] = now
        syncTitles(h)
    }
    private val awayTitles = mutableMapOf<String, Long>()

    /**
     * Un titre choisi : `true`, la session s'ouvre avec lui ; `false`, rien de plus à faire (un invité, un ordinateur prêté,
     * ou l'ordinateur dort : il est réveillé et le titre l'attend).
     */
    fun chooseTitle(id: String, title: String): Boolean {
        val shelf = titles.shelves.value[id]?.takeIf { it.canLaunch } ?: return false
        val x = shelf.titles.firstOrNull { it.id == title } ?: return false
        if (_lend.value[id]?.lent == true) return false
        if (_status.value[id]?.online != false) { titles.dropPlan(); return true }
        titles.plan(id, x.id, x.name)
        if (id !in _waking.value) wake(id)
        viewModelScope.launch {
            delay(TitleStore.PATIENCE)
            titles.planned.value?.let { if (System.currentTimeMillis() - it.since >= TitleStore.PATIENCE) titles.dropPlan() }
        }
        return false
    }

    fun dropTitle(id: String) { titles.dropPlan(id); if (id in _waking.value) stopWaking(id) }

    fun favouriteTitle(id: String, title: String) {
        val x = titles.shelves.value[id]?.takeIf { it.canLaunch }?.titles?.firstOrNull { it.id == title } ?: return
        viewModelScope.launch {
            _titleSaid.tryEmit(fr.leslignesclaires.kybernow.ui.home.TitleSaid.Star(x.name, !x.favourite))
            val why = console(id)?.use { titles.favourite(id, title, it) } ?: return@launch
            _titleSaid.tryEmit(fr.leslignesclaires.kybernow.ui.home.TitleSaid.Refused(why))
        }
    }

    /** La carte d'un ami s'ouvre : ses apps, demandées une fois, avec un mot de passe que la Station n'a pas refusé. */
    fun showLentTitles(id: String) {
        val b = borrowed.value.firstOrNull { it.id == id } ?: return
        if (_friends.value[id]?.refused != null || b.fingerprint == null) return
        val password = friendPassword(id) ?: return
        viewModelScope.launch {
            val r = ConsoleClient(b.address, b.port, pinned = b.fingerprint, route = b.route).use { it.lentTitles(b.login, password) }
            titles.showLent(id, (r as? Reply.Ok)?.value)
        }
    }

    // Prêt de l'ordinateur (docs/pret.md).
    /** Les ordinateurs que des amis prêtent à cet appareil (« Ordinateur de {hôte} »). */
    val borrowed: StateFlow<List<BorrowedComputer>> = store.borrowed

    private val _friends = MutableStateFlow<Map<String, FriendStatus>>(emptyMap())
    val friends: StateFlow<Map<String, FriendStatus>> = _friends.asStateFlow()

    private val _borrowing = MutableStateFlow<Map<String, BorrowStep>>(emptyMap())
    /** « Emprunter » en cours, par ordinateur prêté. */
    val borrowing: StateFlow<Map<String, BorrowStep>> = _borrowing.asStateFlow()

    private val _borrowErrors = MutableStateFlow<Map<String, String>>(emptyMap())
    /** Le refus du dernier « Emprunter » (« {hôte} a refusé. », « L'ordinateur est verrouillé. »…), jusqu'au prochain essai. */
    val borrowErrors: StateFlow<Map<String, String>> = _borrowErrors.asStateFlow()

    private val borrowJobs = mutableMapOf<String, Job>()

    /** Le mot de passe d'un compte d'ami tapé sur l'accueil sans être retenu : gardé en mémoire le temps de l'app. */
    private val typed = mutableMapOf<String, String>()

    private val _lend = MutableStateFlow<Map<String, LendView>>(emptyMap())
    /** Chez l'hôte : la vue du prêt de chacun de ses ordinateurs (« Prêté à Léa », « Reprendre l'ordinateur »). */
    val lend: StateFlow<Map<String, LendView>> = _lend.asStateFlow()

    private val _yours = MutableStateFlow<Set<String>>(emptySet())
    /** Les ordinateurs dont le prêt vient de finir : dit une minute, ou jusqu'à ce qu'on en choisisse un autre. */
    val yours: StateFlow<Set<String>> = _yours.asStateFlow()

    /** La vue du prêt que l'ordinateur vient de donner ; nulle : aucun prêt. */
    private fun setLend(id: String, v: LendView?) {
        val was = _lend.value[id]?.lent == true
        _lend.value = if (v == null) _lend.value - id else _lend.value + (id to v)
        if (v?.lent == true) _yours.value = _yours.value - id
        else if (was) {
            _yours.value = _yours.value + id
            viewModelScope.launch { delay(YOURS_MS); _yours.value = _yours.value - id }
        }
    }

    private val _lendErrors = MutableStateFlow<Map<String, String>>(emptyMap())
    /** Le refus du dernier « Reprendre l'ordinateur ». */
    val lendErrors: StateFlow<Map<String, String>> = _lendErrors.asStateFlow()

    /**
     * Les pastilles d'origine des cartes (docs/link-ui.md, « Comptes KyberNow »), seulement quand un compte est connecté :
     * celle du compte pour un ordinateur du compte (appairé aussi ou non), « Appairé » pour les autres.
     */
    val origins: StateFlow<Map<String, String>> = combine(store.hosts, kn.accounts.accounts, kn.accounts.computers) { h, _, _ -> kn.accounts.origins(h) }
        .flowOn(Dispatchers.Default)
        .stateIn(viewModelScope, SharingStarted.Eagerly, emptyMap())

    fun current(): Host? = hosts.value.firstOrNull { it.id == _selected.value } ?: hosts.value.firstOrNull()

    fun select(id: String) {
        if (_selected.value != id) _yours.value = emptySet()
        _selected.value = id
        store.selectedId = id
        hosts.value.firstOrNull { it.id == id }?.let { poll(it) }
        borrowed.value.firstOrNull { it.id == id }?.let { viewModelScope.launch { checkFriend(it) } }
    }

    /** Choisir un profil remet le format, le débit et le transport aux siens (« Personnalisé » s'efface). */
    fun setProfile(id: String, p: Profile) = store.update(id) { it.copy(settings = it.settings.apply(p)) }

    // MARK: - Profil Auto (docs/profil-auto.md)

    private val _autoTest = MutableStateFlow<AutoTestState?>(null)
    /** Le panneau du test du profil Auto, ouvert par-dessus l'écran du moment ; nul : fermé. */
    val autoTest: StateFlow<AutoTestState?> = _autoTest.asStateFlow()

    /** Le test en cours ([Native.autotestStart]) et son numéro : les rappels d'un test arrêté sont ignorés. */
    private var autoHandle = 0L
    @Volatile private var autoRun = 0

    /**
     * Choisir un profil partout où ils sont listés : Auto avec un test gardé pour cet ordinateur s'applique tout de
     * suite (ses réglages, sa définition et sa fréquence) ; sans test, le panneau du test s'ouvre (rien ne change avant
     * « Appliquer »). Les autres profils, comme [setProfile].
     */
    fun pickProfile(id: String, p: Profile) {
        if (p != Profile.AUTO) return setProfile(id, p)
        val h = hosts.value.firstOrNull { it.id == id } ?: return
        val result = h.settings.autoResult
        if (result == null || AutoSummary.parse(result) == null) return openAutoTest(id)
        val screen = Screen.of(getApplication<Application>())
        store.update(id) { it.copy(settings = AutoProfile.apply(it.settings, result, screen)) }
    }

    /** « Refaire le test », ou Auto choisi sans test : le panneau s'ouvre et le test part. */
    fun openAutoTest(id: String) {
        val h = hosts.value.firstOrNull { it.id == id } ?: return
        freeAutoTest()
        val run = ++autoRun
        _autoTest.value = AutoTestState(id, h.name)
        val app = getApplication<Application>()
        val away = _status.value[id]?.away == true
        viewModelScope.launch {
            val console = withContext(Dispatchers.IO) { testConsole(h, away) }
            if (run != autoRun) { console?.close(); return@launch }
            if (console == null) {
                _autoTest.value = _autoTest.value?.copy(error = app.getString(R.string.autotest_unreachable, h.name))
                return@launch
            }
            val d = kn.decoders
            val hdr = Hdr.wanted(h) && HdrScreen.of(app).hdr && Hdr.decodes(h, d)
            val device = AutoProfile.deviceJson(Screen.of(app), Hdr.capabilities(h, d), hdr, AutoProfile.networkName(app), PyroWave.wired(app))
            val listener = object : AutotestListener {
                override fun onProgress(json: String) {
                    val steps = AutoStep.parseProgress(json)
                    if (run == autoRun && steps.isNotEmpty()) _autoTest.value = _autoTest.value?.copy(steps = steps)
                }

                override fun onDone(json: String) {
                    if (run != autoRun) return
                    val o = runCatching { org.json.JSONObject(json) }.getOrNull()
                    val result = o?.optJSONObject("result")?.toString()
                    _autoTest.value = when {
                        o?.optBoolean("cancelled") == true -> null
                        result != null -> _autoTest.value?.copy(result = result, choices = AutoChoice.parseList(o.optJSONArray("choices")))
                        else -> _autoTest.value?.copy(error = o?.optString("error")?.takeIf { it.isNotEmpty() } ?: app.getString(R.string.autotest_unreachable, h.name))
                    }
                    viewModelScope.launch { if (run == autoRun) freeAutoTest() }
                }
            }
            autoHandle = Native.autotestStart(console.detach(), device, h.name, listener)
            if (autoHandle == 0L) _autoTest.value = _autoTest.value?.copy(error = app.getString(R.string.autotest_unreachable, h.name))
        }
    }

    /** « Annuler » : le test s'arrête (ou le résumé se ferme) ; le profil d'avant reste. */
    fun closeAutoTest() {
        autoRun++
        freeAutoTest()
        _autoTest.value = null
    }

    /**
     * « Appliquer » : Auto devient le profil de cet ordinateur avec ces réglages (gardés avec lui), et le plafond de
     * l'encodeur suit ce nouveau résultat ([AutoProfile.applyTest]).
     */
    fun applyAutoTest() {
        val st = _autoTest.value ?: return
        val result = st.result ?: return
        val screen = Screen.of(getApplication<Application>())
        store.update(st.hostId) { it.copy(settings = AutoProfile.applyTest(it.settings, result, screen)) }
        closeAutoTest()
    }

    private fun freeAutoTest() {
        if (autoHandle != 0L) {
            Native.autotestFree(autoHandle)
            autoHandle = 0L
        }
    }

    /**
     * La console du test (ou d'un réveil), celle que l'app utilise pour cet ordinateur : le compte KyberNow (réseau, sinon relais), le
     * relais quand l'ordinateur n'est joignable que par lui (« Hors de chez vous »), sinon Admin sur le réseau.
     */
    private fun testConsole(h: Host, away: Boolean): ConsoleClient? = when {
        h.fromAccount -> kn.accounts.console(h)
        away -> h.relayRoute?.let { ConsoleClient(h.address, h.port, h.user, store.password(h.id) ?: "", h.fingerprint, it) }
        else -> ConsoleClient(h.address, h.port, h.user, store.password(h.id) ?: "", h.fingerprint)
    }

    override fun onCleared() {
        // Un autre modèle a pu prendre la suite (Android avait fermé l'accueil) : c'est le sien qui sert.
        if (kn.home === this) { kn.home = null; kn.peers = null }
        closeAutoTest()
        super.onCleared()
    }

    /** La console de cet ordinateur, par son chemin du moment ; nulle s'il n'est plus là. */
    fun console(id: String): ConsoleClient? = hosts.value.firstOrNull { it.id == id }?.let { testConsole(it, _status.value[id]?.away == true) }

    /** « Réessayer » : « Recherche… » le temps d'interroger Admin de nouveau. */
    fun retry(id: String) {
        val h = hosts.value.firstOrNull { it.id == id } ?: return
        _status.value = _status.value + (id to HostStatus())
        poll(h)
    }

    fun remove(id: String) {
        store.remove(id)
        _selected.value = store.selectedId
        _images.value = _images.value - id
        _offers.value = _offers.value - id
        lastStation.remove(id)
    }

    /** Sondage d'Admin et découverte, tant que l'accueil est à l'écran. */
    fun startPolling() {
        kn.discovery.start()
        kn.gamepads.start()
        homeShown = true
        prepareNotice()
        if (polling?.isActive == true) return
        polling = viewModelScope.launch {
            while (true) {
                // Un ordinateur appairé depuis le dernier tour peut être celui d'un compte : un seul exemplaire.
                kn.accounts.syncHosts()
                loadImages()
                hosts.value.forEach { poll(it) }
                borrowed.value.forEach { b -> launch { checkFriend(b) } }
                delay(8000)
            }
        }
    }

    fun stopPolling() {
        homeShown = false
        polling?.cancel()
        polling = null
        kn.discovery.stop()
        kn.gamepads.stop()
    }

    /**
     * La console d'Admin de l'ordinateur : son compte sur l'appareil, ou, pour un ordinateur venu d'un compte KyberNow,
     * le jeton d'accès du relais (sur le réseau s'il y est vu, sinon par le relais).
     */
    private fun client(h: Host, pinned: String? = h.fingerprint): ConsoleClient =
        if (h.fromAccount) kn.accounts.console(h) ?: ConsoleClient(h.address, h.port, pinned = pinned)
        else ConsoleClient(h.address, h.port, h.user, store.password(h.id) ?: "", pinned)

    private fun poll(h: Host) = viewModelScope.launch { check(h) }

    /** Aucune session ouverte : sinon le réseau est pour elle, et l'on ne lit que l'état. */
    private val idle get() = kn.sessions.value == 0

    /** Vu chez le relais : ce qu'il a déjà dit par là reste, d'un sondage à l'autre. */
    private fun seenAway(id: String): HostStatus = _status.value[id].let { HostStatus(online = true, away = true, far = it?.far, farError = it?.farError) }

    /**
     * Relit ce que l'ordinateur dit de lui, par le chemin du moment : ses droits, sa Station. Les réglages le demandent à
     * l'ouverture, au retour dans l'app et après un refus.
     */
    suspend fun look(id: String) {
        val h = hosts.value.firstOrNull { it.id == id } ?: return
        if (_status.value[id]?.away != true) { check(h); return }
        val reply = console(id)?.use { it.info() } ?: return
        // Revenu sur le réseau entre-temps : le sondage en dit plus.
        val st = _status.value[id]?.takeIf { it.away } ?: return
        when (reply) {
            is Reply.Ok -> heardAway(id, reply.value)
            is Reply.Failed -> when {
                reply.accountSignedOut -> h.account?.let { kn.accounts.signedOut(it.key, reply.message) }
                reply.accountComputerGone -> kn.accounts.computerGone(h, reply.message)
                else -> _status.value = _status.value + (id to st.heardAway(reply))
            }
        }
    }

    private fun heardAway(id: String, info: HostInfo) {
        val st = _status.value[id]?.takeIf { it.away } ?: return
        _status.value = _status.value + (id to st.heardAway(Reply.Ok(info)))
        info.station?.let { store.keepStationAway(id, StationKept(it, info.rights.update)) }
        hosts.value.firstOrNull { it.id == id }?.let(::refreshOffer)
    }

    /**
     * Interroge Admin une fois et range ce qu'il dit : l'état, et ce qui se garde avec l'ordinateur
     * (système, carte graphique, cartes réseau pour le réveil, accès propre à l'appareil).
     */
    private suspend fun check(h: Host): HostStatus {
        if (h.fromAccount) return checkAccount(h)
        val password = store.password(h.id) ?: ""
        val reply = client(h).use { it.info() }
        val st = when (reply) {
            is Reply.Ok -> HostStatus(true, reply.value)
            is Reply.Failed -> {
                val answered = reply.unauthorized || reply.certificateChanged
                // Rien ne répond sur le réseau : peut-être hors de chez soi, l'ordinateur connecté au relais.
                if (!answered && reachableByRelay(h)) seenAway(h.id)
                else HostStatus(online = answered, accountRefused = reply.unauthorized, certificateChanged = reply.certificateChanged)
            }
        }
        _status.value = _status.value + (h.id to st)
        refreshOffer(h)
        // Consoles PlayStation : la Station joignable par le relais seulement, ou ses consoles quand elle répond sur le réseau.
        kn.ps.setAway(h.id, st.away)
        if (st.away) syncTitlesAway(h)
        if (reply is Reply.Ok) kn.ps.stationReachable(h, password)
        // Un nouveau sondage efface le refus d'un essai précédent (l'état peut avoir changé).
        if (_refusals.value.containsKey(h.id) && h.id !in _connecting.value) _refusals.value = _refusals.value - h.id
        if (reply is Reply.Ok) {
            val i = reply.value
            // Une liste vide (Station d'avant la 0.5.0, cartes illisibles) garde les cartes apprises.
            val wake = i.wake.ifEmpty { h.wake }
            val paired = h.paired || i.ownDevice
            // Le relais de l'ordinateur (hors de chez soi) : gardé avec lui, hors ligne ; retiré quand Admin n'en règle plus.
            // Sans empreinte épinglée (premier contact pas fait), la route n'est pas valable : l'ancienne reste.
            val relay = if (i.relay == null) null else HostRelay.of(i, h.fingerprint) ?: h.relay
            // Les manettes de l'ordinateur (Station Mac : indisponibles tant qu'Apple n'a pas accordé son droit), gardées avec lui.
            val gamepads = Native.gamepadsAvailable(i.raw)
            if (i.os != h.os || i.gpu != h.gpu || i.av1 != h.av1 || i.virtualDisplay != h.virtualDisplay || wake != h.wake || paired != h.paired || relay != h.relay || gamepads != h.gamepads || i.pyrowave != h.pyrowave) {
                store.update(h.id) { it.copy(os = i.os, gpu = i.gpu, av1 = i.av1, virtualDisplay = i.virtualDisplay, wake = wake, paired = paired, relay = relay, gamepads = gamepads, pyrowave = i.pyrowave) }
            }
            // Pas encore d'image : l'aperçu d'Admin (jamais pendant une session).
            if (idle && h.settings.keepPicture && !store.imageFile(h.id).exists()) fetchPreview(h, password)
            // Le prêt activé dans Admin : sa vue, pour « Prêté à {prénom} » et « Reprendre l'ordinateur ».
            if (i.lend == LendAvailable.ON) {
                // Une vue manquée ne dit rien : celle d'avant reste.
                (client(h).use { it.lendState() } as? Reply.Ok)?.let { setLend(h.id, it.value) }
            } else if (_lend.value.containsKey(h.id)) {
                _lend.value = _lend.value - h.id
            }
            syncTitles(h)
        }
        return st
    }

    /**
     * Un ordinateur venu d'un compte KyberNow (docs/comptes.md) : vu sur le réseau (même empreinte d'Admin), Admin est
     * interrogé avec un jeton d'accès du relais, et ce qu'il dit se garde comme pour les autres (système, carte
     * graphique, cartes réseau, adresse sur le réseau) ; sinon, « Hors de chez vous » s'il est connecté au relais. Refus du
     * compte : 70, le compte est oublié ; 71, l'ordinateur quitte l'accueil.
     */
    private suspend fun checkAccount(h: Host): HostStatus = coroutineScope {
        // Pas vu par la découverte : ses adresses locales connues, en même temps que sa présence chez le relais
        // (docs/comptes.md, « Sur le réseau ou « Hors de chez vous » »).
        var lan = kn.accounts.lan(h)
        val byRelay = if (lan == null) async { reachableByRelay(h) } else null
        if (lan == null) lan = kn.accounts.reach(h)
        val reply = if (lan != null) kn.accounts.console(h)?.use { it.info() } else null
        if (lan != null) if (reply is Reply.Ok) kn.accounts.noteLan(h, lan) else kn.accounts.lostLan(h)
        if (reply is Reply.Failed && reply.accountSignedOut) {
            h.account?.let { kn.accounts.signedOut(it.key, reply.message) }
            return@coroutineScope HostStatus(false)
        }
        if (reply is Reply.Failed && reply.accountComputerGone) {
            kn.accounts.computerGone(h, reply.message)
            return@coroutineScope HostStatus(false)
        }
        val st = when {
            reply is Reply.Ok -> HostStatus(true, reply.value)
            byRelay?.await() ?: reachableByRelay(h) -> seenAway(h.id)
            else -> HostStatus(online = false)
        }
        _status.value = _status.value + (h.id to st)
        refreshOffer(h)
        kn.ps.setAway(h.id, st.away)
        if (st.away) syncTitlesAway(h)
        if (_refusals.value.containsKey(h.id) && h.id !in _connecting.value) _refusals.value = _refusals.value - h.id
        if (reply is Reply.Ok && lan != null) {
            val i = reply.value
            val wake = i.wake.ifEmpty { h.wake }
            val gamepads = Native.gamepadsAvailable(i.raw)
            // Le relais de la carte reste celui du compte : c'est par lui que l'ordinateur est reconnu d'une liste à l'autre.
            if (i.os != h.os || i.gpu != h.gpu || i.av1 != h.av1 || i.virtualDisplay != h.virtualDisplay || wake != h.wake || gamepads != h.gamepads || lan.address != h.address || lan.port != h.port) {
                store.update(h.id) { it.copy(os = i.os, gpu = i.gpu, av1 = i.av1, virtualDisplay = i.virtualDisplay, wake = wake, gamepads = gamepads, address = lan.address, port = lan.port) }
            }
            if (idle && h.settings.keepPicture && !store.imageFile(h.id).exists()) fetchPreview(h, "")
            syncTitles(h)
        } else if (idle && st.away && h.settings.keepPicture && h.id !in previewAsked && !store.imageFile(h.id).exists()) {
            // Hors de chez soi, l'aperçu passe par le relais (un tunnel) : une fois par lancement de l'app, pas à chaque sondage.
            previewAsked += h.id
            fetchPreview(h, "")
        }
        st
    }

    /** Les ordinateurs des comptes dont l'aperçu a déjà été demandé par le relais. */
    private val previewAsked = mutableSetOf<String>()

    // MARK: - Prêt de l'ordinateur : l'hôte

    /**
     * « Reprendre l'ordinateur » (l'ami a 2 min pour sauvegarder) ou, [now], « Reprendre tout de suite » : la vue rendue
     * remplace l'ancienne ; un refus s'écrit sous l'état.
     */
    fun takeBack(id: String, now: Boolean) {
        val h = hosts.value.firstOrNull { it.id == id } ?: return
        _lendErrors.value = _lendErrors.value - id
        viewModelScope.launch {
            when (val r = client(h).use { it.lendTakeBack(now) }) {
                // Rendu : l'accueil, ses droits et sa Station sont relus tout de suite, pas au prochain sondage.
                is Reply.Ok -> { setLend(id, r.value); if (r.value?.lent != true) poll(h) }
                is Reply.Failed -> { _lendErrors.value = _lendErrors.value + (id to r.message); kn.sounds.play(UiSound.SNAG) }
            }
        }
    }

    // MARK: - Prêt de l'ordinateur : l'ami

    /** Le mot de passe d'un compte d'ami : retenu (Keystore), sinon tapé pendant cette session de l'app. */
    fun friendPassword(id: String): String? = store.password(id) ?: typed[id]

    /** L'état de la carte « Ordinateur de {hôte} » (sans mot de passe connu : rien à demander). */
    private suspend fun checkFriend(b: BorrowedComputer) {
        // Jamais comparé : « Emprunter » commence par là, et rien ne part d'ici là.
        if (!b.proven) return
        val password = friendPassword(b.id) ?: return
        val target = ShareTarget(b.address, b.port, b.fingerprint)
        val st = when (val r = Lend.status(target, b.route, b.login, password)) {
            is Reply.Ok -> {
                // Le prénom de l'hôte ou le nom de l'ordinateur ont changé : la carte suit.
                if (r.value.host.isNotBlank() && (r.value.host != b.host || r.value.computer != b.computer)) {
                    store.updateBorrowed(b.id) { it.copy(host = r.value.host, computer = r.value.computer.ifBlank { it.computer }) }
                }
                FriendStatus(r.value)
            }
            is Reply.Failed -> if (r.code == Lend.BAD_CREDENTIALS) FriendStatus(refused = r.message) else FriendStatus(offline = true)
        }
        _friends.value = _friends.value + (b.id to st)
    }

    /**
     * « Emprunter » (ou « Demander à {hôte} ») : la demande avec le compte d'ami ; la Station prépare l'ordinateur
     * (« Préparation de l'ordinateur », 30 s au plus), ou l'hôte doit accepter (« En attente de {hôte}… »). [password] :
     * tapé sur l'accueil (le mot de passe n'est pas retenu), sinon celui que l'app connaît. [open] ouvre la session.
     */
    fun borrow(id: String, password: String?, title: String? = null, open: (Loan, BorrowAsk) -> Unit) {
        val b = borrowed.value.firstOrNull { it.id == id } ?: return
        if (id in _borrowing.value || !b.proven) return
        val pw = password?.takeIf { it.isNotEmpty() } ?: friendPassword(id) ?: return
        // Un mot de passe retapé (l'ancien refusé) remplace celui qui était retenu ; sinon, il reste en mémoire seulement.
        if (password != null) {
            if (store.password(id) != null) store.setPassword(id, pw) else typed[id] = pw
        }
        _borrowErrors.value = _borrowErrors.value - id
        _borrowing.value = _borrowing.value + (id to BorrowStep.Preparing)
        val ask = Borrowing.ask(getApplication(), ShareTarget(b.address, b.port, b.fingerprint), b.route, kn.guestName, login = b.login, password = pw,
            title = title, titleName = title?.let { x -> titles.shelves.value[id]?.titles?.firstOrNull { it.id == x }?.name })
        lateinit var job: kotlinx.coroutines.Job
        job = viewModelScope.launch(start = kotlinx.coroutines.CoroutineStart.LAZY) {
            try {
                val first = Lend.borrow(ask)
                val reply = if (first is BorrowReply.Pending) {
                    _borrowing.value = _borrowing.value + (id to BorrowStep.Waiting(first.pending.host.ifBlank { b.host }))
                    Lend.waitForHost(first.pending)
                } else first
                when (reply) {
                    is BorrowReply.Ready -> open(reply.loan, ask)
                    is BorrowReply.Refused -> {
                        _borrowErrors.value = _borrowErrors.value + (id to reply.message)
                        kn.sounds.play(UiSound.SNAG)
                        // Un mot de passe refusé n'est plus gardé en mémoire : il faudra le retaper.
                        if (reply.badCredentials) typed.remove(id)
                    }
                    is BorrowReply.Pending -> {}
                }
            } finally {
                // `Lend.borrow` ne s'annule pas : ce `finally` peut venir jusqu'à 30 s après « Annuler ». Une nouvelle demande
                // du même ordinateur a pu partir entre-temps : elle garde son état (AND-17).
                if (borrowJobs[id] === job) {
                    _borrowing.value = _borrowing.value - id
                    borrowJobs.remove(id)
                }
                checkFriend(b)
            }
        }
        borrowJobs[id] = job
        job.start()
    }

    /** « Annuler » l'attente de l'hôte (ou la préparation) : la demande est retirée chez l'hôte. */
    fun cancelBorrow(id: String) {
        borrowJobs.remove(id)?.cancel()
        _borrowing.value = _borrowing.value - id
    }

    /** « Retirer cet ordinateur » : la carte et son mot de passe quittent l'appareil. */
    fun removeBorrowed(id: String) {
        cancelBorrow(id)
        typed.remove(id)
        store.removeBorrowed(id)
        _friends.value = _friends.value - id
        _selected.value = store.selectedId
    }

    // MARK: - Hors de chez vous (relais)

    /** Ce que le relais a dit de ses Stations, à quelle heure (ms, horloge de l'appareil). */
    private class Presence(val at: Long, val present: Map<String, Boolean>)

    private val presence = mutableMapOf<String, Presence>()
    private val presenceLock = Mutex()

    /**
     * L'ordinateur est-il connecté à son relais ? Le relais est interrogé pour tous les ordinateurs qui s'y trouvent à
     * la fois, au plus toutes les 30 s (une connexion brève à chaque fois). Faux sans relais connu ni empreinte d'Admin
     * épinglée, et avec `KYBERNOW_RELAY=off`.
     */
    private suspend fun reachableByRelay(h: Host): Boolean {
        val relay = h.relay ?: return false
        if (h.relayRoute == null || Relays.off) return false
        // Deux relais sont le même si leurs formes normales sont égales (`share.kybernow.app` et `share.kybernow.app:443`).
        val server = Relays.normalize(relay.server)
        return presenceLock.withLock {
            val now = SystemClock.elapsedRealtime()
            val known = presence[server]
            if (known == null || now - known.at >= PRESENCE_EVERY_MS) {
                val ids = hosts.value.mapNotNull { it.relay }.filter { Relays.normalize(it.server) == server }.map { it.station }.distinct()
                val present = mutableMapOf<String, Boolean>()
                for (chunk in ids.chunked(Relays.MAX_STATIONS)) {
                    val answer = Relays.presence(server, chunk) ?: break
                    chunk.forEachIndexed { i, id -> present[id] = answer.getOrElse(i) { false } }
                }
                presence[server] = Presence(now, present)
            }
            presence[server]?.present?.get(relay.station) == true
        }
    }

    /**
     * « Se connecter » à un ordinateur « Hors de chez vous » : l'ordinateur est vérifié par le relais d'abord (son
     * `info`, par le tunnel, Admin épinglé), pour dire pourquoi si ce n'est pas possible : « {nom} n'est pas joignable
     * : l'ordinateur est éteint ou en veille. », « … hors de chez vous (accès coupé dans Admin). », « Le relais ne
     * répond pas. » ([refusals]). [open] ouvre la session quand tout va bien (ou quand l'ordinateur est sur le réseau).
     */
    fun connect(id: String, open: (Host) -> Unit) {
        val h = hosts.value.firstOrNull { it.id == id } ?: return
        if (h.fromAccount) return connectAccount(h, open)
        val route = h.relayRoute
        if (_status.value[id]?.away != true || route == null) return open(h)
        if (id in _connecting.value) return
        _connecting.value = _connecting.value + id
        _refusals.value = _refusals.value - id
        viewModelScope.launch {
            val reply = ConsoleClient(h.address, h.port, h.user, store.password(h.id) ?: "", h.fingerprint, route).use { it.info() }
            _connecting.value = _connecting.value - id
            when (reply) {
                is Reply.Ok -> open(h)
                is Reply.Failed -> when {
                    // Par le code du cœur (30, 31, 32), jamais par le texte du message.
                    reply.relayFailure != null -> refuse(id, RelayRefusal.of(reply.relayFailure, reply.message)!!)
                    reply.unauthorized -> _status.value = _status.value + (id to HostStatus(online = true, accountRefused = true, away = true))
                    reply.certificateChanged -> _status.value = _status.value + (id to HostStatus(online = true, certificateChanged = true, away = true))
                    else -> refuse(id, RelayRefusal.Message(reply.message))
                }
            }
        }
    }

    /**
     * « Se connecter » à un ordinateur venu d'un compte : sans appairage, sur le réseau s'il y est vu, sinon par le relais,
     * vérifié d'abord (jeton d'accès, puis Admin par le tunnel) pour dire pourquoi si ce n'est pas possible : les refus du
     * relais, ceux d'Admin (comptes coupés, appareil bloqué, droit manquant : son texte), 70 (le compte est oublié), 71
     * (« Cet ordinateur n'est plus sur votre compte. », il quitte l'accueil).
     */
    private fun connectAccount(h: Host, open: (Host) -> Unit) {
        val id = h.id
        if (kn.accounts.lan(h) != null) return open(h)
        if (id in _connecting.value) return
        val console = kn.accounts.console(h, viaRelay = true) ?: return refuse(id, RelayRefusal.StationOffline)
        _connecting.value = _connecting.value + id
        _refusals.value = _refusals.value - id
        viewModelScope.launch {
            val reply = console.use { it.info() }
            _connecting.value = _connecting.value - id
            when (reply) {
                is Reply.Ok -> open(h)
                is Reply.Failed -> when {
                    reply.accountSignedOut -> h.account?.let { kn.accounts.signedOut(it.key, reply.message) }
                    reply.accountComputerGone -> kn.accounts.computerGone(h, reply.message)
                    reply.relayFailure != null -> refuse(id, RelayRefusal.of(reply.relayFailure, reply.message)!!)
                    else -> refuse(id, RelayRefusal.Message(reply.message))
                }
            }
        }
    }

    /**
     * Les ordinateurs venus d'un compte avec le droit « Regarder » (docs/link-ui.md, « Comptes KyberNow ») : vrai quand
     * c'est le seul (« Regarder » à la place de « Se connecter »), faux avec « Ouvrir le bureau » aussi (dans le menu).
     */
    val watch: StateFlow<Map<String, Boolean>> = combine(store.hosts, kn.accounts.accounts, kn.accounts.computers) { h, _, _ -> kn.accounts.watchRights(h) }
        .flowOn(Dispatchers.Default)
        .stateIn(viewModelScope, SharingStarted.Eagerly, emptyMap())

    /**
     * « Regarder » un ordinateur venu d'un compte (docs/kybernow-share.md, « Regarder avec un compte ») : la personne entre
     * dans le partage de l'ordinateur comme un invité spectateur ([open] ouvre sa session, celle d'un invité), sur le
     * réseau s'il y est vu, sinon par le relais. « Connexion… » sur le bouton pendant l'appel ; un refus s'écrit sur
     * l'accueil, le texte du cœur tel quel (« {nom} est prêté en ce moment. », « Cette Station ne permet pas encore de
     * regarder : mettez-la à jour. »…) ; 70, 71 et ceux du relais comme pour « Se connecter » ([watchRefusal]).
     */
    fun watch(id: String, screen: ScreenMode, open: (ShareFound) -> Unit) {
        val h = hosts.value.firstOrNull { it.id == id } ?: return
        if (!h.fromAccount || id in _connecting.value) return
        _connecting.value = _connecting.value + id
        _refusals.value = _refusals.value - id
        viewModelScope.launch {
            val quality = kn.guestQuality
            val auto = withContext(Dispatchers.Default) { Share.autoQuality(screen, kn.decoders) }
            val reply = kn.accounts.watch(h, kn.decoders, quality, auto)
            _connecting.value = _connecting.value - id
            when (reply) {
                null -> refuse(id, RelayRefusal.StationOffline)
                is WatchReply.Joined -> open(reply.found)
                // Comme « Se connecter » : 70 le compte est oublié, 71 l'ordinateur quitte l'accueil, 31 et 32 les phrases du
                // relais avec le nom de l'ordinateur ; le reste (34 à 36, Admin, 30) : le texte du cœur tel quel.
                is WatchReply.Refused -> when (val o = watchRefusal(reply)) {
                    WatchRefusal.SignedOut -> h.account?.let { kn.accounts.signedOut(it.key, reply.message) }
                    WatchRefusal.ComputerGone -> kn.accounts.computerGone(h, reply.message)
                    is WatchRefusal.Show -> refuse(id, o.why)
                }
            }
        }
    }

    private fun refuse(id: String, why: RelayRefusal) {
        _refusals.value = _refusals.value + (id to why)
        kn.sounds.play(UiSound.SNAG)
        // L'ordinateur a pu couper son accès depuis le dernier sondage : le relais est redemandé au prochain.
        presence.clear()
    }

    // MARK: - Réveil par le réseau

    private val _waking = MutableStateFlow<Set<String>>(emptySet())
    /** Ordinateurs qu'on réveille en ce moment (« Réveil de l'ordinateur… »). */
    val waking: StateFlow<Set<String>> = _waking.asStateFlow()

    private val _woken = MutableSharedFlow<String>(extraBufferCapacity = 2)
    /** Un ordinateur réveillé d'ici vient de répondre : son nom. Le temps d'un réveil, on regarde ailleurs. */
    val woken: SharedFlow<String> = _woken.asSharedFlow()

    private val _wakeNotes = MutableStateFlow<Map<String, WakeNote>>(emptyMap())
    private val wakes = mutableMapOf<String, kotlinx.coroutines.Job>()
    /** Qui a envoyé la demande, puis ce qu'il faut vérifier si l'ordinateur ne revient pas. */
    val wakeNotes: StateFlow<Map<String, WakeNote>> = _wakeNotes.asStateFlow()

    /** « Ne plus attendre » : la demande est partie, l'accueil ne la suit plus. */
    fun stopWaking(id: String) {
        wakes.remove(id)?.cancel()
        _waking.value = _waking.value - id
        _wakeNotes.value = _wakeNotes.value - id
        titles.dropPlan(id)
    }

    /**
     * « Réveiller l'ordinateur » : la demande part d'un autre ordinateur allumé de son réseau, sinon
     * de cet appareil (le cœur, docs/reveil.md), puis Admin interrogé toutes les
     * 2 s, 2 min au plus, jusqu'à ce que l'ordinateur soit en ligne. Sans cible : « Réessayer ».
     */
    fun wake(id: String) {
        val h = hosts.value.firstOrNull { it.id == id } ?: return
        val targets = h.wakeTargets
        if (targets.isEmpty()) return retry(id)
        if (id in _waking.value) return
        _waking.value = _waking.value + id
        wakes[id] = viewModelScope.launch {
            _wakeNotes.value = _wakeNotes.value - id
            // Hors de chez soi, les autres ordinateurs ne se joignent que par le relais.
            val away = hosts.value.filter { it.id != id && _status.value[it.id]?.away == true }.mapNotNull { testConsole(it, away = true) }
            val outcome = ConsoleClient.wake(targets, h.name, away)
            val by = outcome?.optString("by")?.takeIf { it.isNotEmpty() && !outcome.isNull("by") }
            if (outcome?.optBoolean("sent") != true) {
                // Rien n'est parti : pas deux minutes de « Réveil de l'ordinateur… » pour rien, on réessaie tout de suite (AND-21).
                android.util.Log.w("KyberNow", "réveil : aucune demande partie")
                _waking.value = _waking.value - id
                retry(id)
                return@launch
            }
            _wakeNotes.value = _wakeNotes.value + (id to WakeNote.Asked(by))
            val start = System.currentTimeMillis()
            var back = false
            while (!back && System.currentTimeMillis() - start < 120_000) {
                delay(2000)
                val current = hosts.value.firstOrNull { it.id == id } ?: break
                back = check(current).online == true
            }
            if (back) _woken.tryEmit(h.name) else titles.dropPlan(id)
            // Retiré pendant son réveil : rien n'a échoué.
            if (back) kn.sounds.play(UiSound.LAMP) else if (hosts.value.any { it.id == id }) kn.sounds.play(UiSound.SNAG)
            _wakeNotes.value = if (back) _wakeNotes.value - id else _wakeNotes.value + (id to WakeNote.Silent(by, outcome.optString("silent")))
            _waking.value = _waking.value - id
            // Le temps d'un réveil, on regarde ailleurs : un avis bref dit que l'ordinateur est là.
        }
    }

    // Après `_waking` : lus dès la première session.
    init {
        kn.home = this
        kn.peers = fr.leslignesclaires.kybernow.Peers(
            combine(store.hosts, _status, _waking, kn.accounts.accounts, kn.accounts.computers) { hosts, status, waking, _, _ ->
                val watchOnly = kn.accounts.watchRights(hosts)
                hosts.filter { watchOnly[it.id] != true }.map { h -> fr.leslignesclaires.kybernow.Peer(h.id, h.name, h.tint(), status[h.id]?.online == true, h.id in waking, h.wakeTargets.isNotEmpty()) }
            },
            ::wake, { but -> hosts.value.filter { it.id != but }.forEach { poll(it) } },
        )
    }

    private suspend fun fetchPreview(h: Host, password: String) {
        val width = getApplication<Application>().resources.displayMetrics.widthPixels.coerceIn(640, 1920)
        val console = if (h.fromAccount) kn.accounts.console(h) ?: return else ConsoleClient(h.address, h.port, h.user, password, h.fingerprint)
        val bytes = console.use { it.preview(width) } ?: return
        if (bytes.isEmpty()) return
        withContext(Dispatchers.IO) { store.imageFile(h.id).writeBytes(bytes) }
        loadImage(h.id, force = true)
    }

    fun loadImage(id: String, force: Boolean = false) {
        if (!force && _images.value.containsKey(id)) return
        viewModelScope.launch {
            val bmp = withContext(Dispatchers.IO) {
                val f = store.imageFile(id)
                if (f.exists()) runCatching { BitmapFactory.decodeFile(f.path)?.asImageBitmap() }.getOrNull() else null
            } ?: return@launch
            _images.value = _images.value + (id to bmp)
        }
    }

    /** Les dernières images des ordinateurs et des consoles ; celles qu'on ne garde plus quittent l'accueil. */
    private fun loadImages(force: Boolean = false) {
        val kept = hosts.value.filter { it.settings.keepPicture }.map { it.id } + kn.ps.store.consoles.value.filter { it.keepPicture }.map { it.id }
        _images.value = _images.value.filterKeys { it in kept }
        kept.forEach { loadImage(it, force) }
    }

    /** « Garder la dernière image » vient de changer, ou un ordinateur est parti. */
    fun picturesChanged() = loadImages()

    /** Après une session : la dernière image a changé. */
    fun refreshAfterSession() {
        loadImages(force = true)
        current()?.let { poll(it) }
    }

    // MARK: - Station

    /**
     * Redémarre ou met à jour la Station ([force] : même si un appareil est en session, coupée),
     * puis la suit jusqu'à son retour. Un appareil en session donne [StationTask.Confirm].
     */
    fun station(id: String, action: StationAction, force: Boolean = false) {
        val h = hosts.value.firstOrNull { it.id == id } ?: return
        if (_station.value[id] is StationTask.Working) return
        val st = _status.value[id]
        val kept = store.stationAway(id)
        val may = StationMay.of(st?.known?.rights, st?.known?.station, st?.away == true, kept)
        // Jamais une action sans suite : un droit qui manque se dit.
        if (!(if (action == StationAction.RESTART) may.restart else may.update)) {
            val why = if (st?.away == true) getApplication<Application>().getString(R.string.station_via_relay) else st?.known?.rights?.text.orEmpty()
            setStation(id, if (why.isEmpty()) StationTask.Failed(StationFailure.TOO_OLD) else StationTask.Failed(StationFailure.OTHER, why))
            return
        }
        val console = console(id) ?: return
        val target = (st?.known?.station ?: kept?.station)?.update?.version
        setStation(id, StationTask.Working(action, target.takeIf { action == StationAction.UPDATE }))
        viewModelScope.launch {
            val reply: Reply<String?> = console.use { c ->
                when (action) {
                    StationAction.RESTART -> when (val r = c.stationRestart(kn.device.id, force)) {
                        is Reply.Ok -> Reply.Ok(null)
                        is Reply.Failed -> r
                    }
                    StationAction.UPDATE -> c.stationUpdate(kn.device.id, force)
                }
            }
            when (reply) {
                is Reply.Ok -> follow(id, action, reply.value?.takeIf { it.isNotEmpty() } ?: target)
                is Reply.Failed -> setStation(
                    id,
                    when {
                        reply.inSession -> StationTask.Confirm(action, reply.device)
                        reply.tooSoon -> StationTask.Failed(StationFailure.TOO_SOON)
                        reply.stationTooOld -> StationTask.Failed(StationFailure.TOO_OLD)
                        reply.requiresSetup -> StationTask.Failed(StationFailure.REQUIRES_SETUP, version = target)
                        // Admin a refusé ou raté le téléchargement (erreur HTTP) : il en dit plus.
                        action == StationAction.UPDATE && reply.code <= -400 && !reply.unauthorized -> StationTask.Failed(StationFailure.UPDATE_FAILED)
                        else -> StationTask.Failed(StationFailure.OTHER, reply.message)
                    },
                )
            }
        }
    }

    /** Ferme une confirmation, un échec ou un résultat. */
    fun stationDismiss(id: String) {
        if (_station.value[id] !is StationTask.Working) _station.value = _station.value - id
    }

    private fun setStation(id: String, task: StationTask) {
        _station.value = _station.value + (id to task)
        if (task is StationTask.Done && task.action == StationAction.UPDATE) {
            val n = _notice.value
            if (n != null && n.entries.any { it.id == id }) {
                // Dans l'avis, la ligne passe à « À jour ».
                _notice.value = n.copy(updated = n.updated + id)
            } else if (id in _fromOffer.value) {
                // Lancée par le bandeau : l'avis bref, et le bandeau s'en va.
                val version = task.version?.takeIf { it.isNotEmpty() }
                if (version != null) _notices.tryEmit(getApplication<Application>().getString(R.string.station_updated, version))
            }
            _fromOffer.value = _fromOffer.value - id
        }
    }

    // MARK: - Mise à jour des Stations proposée par l'app (docs/link-ui.md, « Mise à jour des Stations »)

    /**
     * Cet appareil peut mettre la Station à jour : un ordinateur ajouté avec son compte Kyber (appairé, ou un compte
     * saisi), ou un ordinateur d'un compte KyberNow avec le droit « Administrer » (`admin`).
     */
    private fun mayUpdate(h: Host): Boolean =
        // L'ordinateur le dit lui-même quand il répond sur le réseau.
        _status.value[h.id]?.info?.rights?.update ?: (!h.fromAccount || kn.accounts.computerOf(h)?.can("admin") == true)

    private fun offer(h: Host, st: HostStatus?): StationOffer {
        val away = st?.away == true
        // Par le relais, l'annonce lue une fois par jour ([lookAway]), sinon la dernière lue sur le réseau.
        val kept = if (away) store.stationAway(h.id) else null
        val station = st?.info?.station ?: kept?.station ?: if (away) lastStation[h.id] else null
        return StationOffer.evaluate(station, mayUpdate(h), st?.online == true, away, !homeShown, store.stationMemory(h.id), appVersion, awayUpdate = kept?.canUpdate == true)
    }

    /** Recalcule le bandeau, la puce et l'avis de [h] ; demande à la Station de vérifier quand il le faut. */
    private fun refreshOffer(h: Host) {
        val st = _status.value[h.id]
        st?.info?.station?.let { s ->
            lastStation[h.id] = s
            // Mise à jour chez soi : l'annonce gardée pour dehors ne la propose plus.
            store.stationAway(h.id)?.let { store.keepStationAway(h.id, it.copy(station = s)) }
        }
        val o = offer(h, st)
        _offers.value = _offers.value + (h.id to o)
        if (st?.away == true) lookAway(h) else if (o.shouldCheck) stationCheck(h)
    }

    /** « Hors de chez vous » : l'annonce de la Station, lue par le relais ; le cœur ne la lit qu'une fois par jour, jamais en session. */
    private fun lookAway(h: Host) {
        if (!homeShown || h.id in checking.value) return
        val console = console(h.id) ?: return
        checking.value = checking.value + h.id
        viewModelScope.launch {
            try {
                val r = console.use { it.stationAway(store.stationMemory(h.id), appVersion) }
                val now = hosts.value.firstOrNull { it.id == h.id } ?: return@launch
                store.setStationMemory(h.id, r.memory)
                r.station?.let {
                    store.keepStationAway(h.id, StationKept(it, r.canUpdate))
                    _offers.value = _offers.value + (h.id to offer(now, _status.value[h.id]))
                }
            } finally {
                checking.value = checking.value - h.id
            }
        }
    }

    /**
     * `Console::station_check` en arrière-plan : la vérification est gardée (version de l'app, date) même sans réponse,
     * pour ne pas la redemander à chaque sondage ; la nouvelle annonce de la Station remplace l'ancienne.
     */
    private fun stationCheck(h: Host) {
        if (h.id in checking.value) return
        checking.value = checking.value + h.id
        viewModelScope.launch {
            try {
                val reply = client(h).use { it.stationCheck() }
                store.setStationMemory(h.id, StationOffer.checked(store.stationMemory(h.id), appVersion))
                val station = (reply as? Reply.Ok)?.value
                val st = _status.value[h.id]
                val info = st?.info
                if (station != null && st != null && info != null) _status.value = _status.value + (h.id to st.copy(info = info.copy(station = station)))
                hosts.value.firstOrNull { it.id == h.id }?.let { refreshOffer(it) }
            } finally {
                checking.value = checking.value - h.id
            }
        }
    }

    /** « Mettre à jour » du bandeau ou de l'avis : le flux des réglages ([station]) ; [force] : « Mettre à jour quand même ». */
    fun offerUpdate(id: String, force: Boolean = false) {
        _fromOffer.value = _fromOffer.value + id
        station(id, StationAction.UPDATE, force)
    }

    /** « Plus tard » : le bandeau de cet ordinateur se cache pour [version] (7 jours, ou jusqu'à une version plus récente). */
    fun offerLater(id: String, version: String) {
        store.setStationMemory(id, StationOffer.snooze(store.stationMemory(id), version))
        _fromOffer.value = _fromOffer.value - id
        stationDismiss(id)
        hosts.value.firstOrNull { it.id == id }?.let { refreshOffer(it) }
    }

    /** « Annuler » la confirmation (un appareil en session) : le bandeau revient à la proposition. */
    fun offerCancel(id: String) {
        _fromOffer.value = _fromOffer.value - id
        stationDismiss(id)
    }

    /**
     * Premier lancement après une mise à jour de l'app, accueil à l'écran : les ordinateurs en ligne sur le réseau
     * vérifient (10 s au plus), puis l'avis s'ouvre s'il reste au moins une Station à mettre à jour depuis l'app. Une
     * session ouverte entre-temps : l'avis attend le retour à l'accueil.
     */
    private fun prepareNotice() {
        if (!noticePending || noticeJob?.isActive == true) return
        noticeJob = viewModelScope.launch {
            withTimeoutOrNull(Core.values().stationNoticeWaitMs) {
                hosts.value.filter { mayUpdate(it) }.map { h ->
                    async {
                        val st = check(h)
                        if (st.online == true && !st.away) checking.first { h.id !in it }
                    }
                }.awaitAll()
            }
            if (!homeShown) return@launch
            noticePending = false
            val entries = hosts.value.mapNotNull { h ->
                offer(h, _status.value[h.id]).noticeVersion?.let { NoticeEntry(h.id, h.name, it) }
            }
            if (entries.isNotEmpty()) _notice.value = StationNotice(appVersion, entries)
        }
    }

    /** « Mettre à jour » d'une ligne de l'avis (ou « Mettre à jour la Station » avec une seule). */
    fun noticeUpdate(id: String, force: Boolean = false) = offerUpdate(id, force)

    /** « Tout mettre à jour » : l'une après l'autre ; un refus (session en cours) garde sa ligne et passe à la suivante. */
    fun noticeUpdateAll() {
        val n = _notice.value ?: return
        if (updateAllJob?.isActive == true) return
        updateAllJob = viewModelScope.launch {
            for (e in n.entries) {
                if (_notice.value == null) break
                if (e.id in (_notice.value?.updated ?: emptySet())) continue
                val task = _station.value[e.id]
                if (task is StationTask.Confirm) continue
                if (task !is StationTask.Working) offerUpdate(e.id)
                _station.first { it[e.id] !is StationTask.Working }
            }
        }
    }

    /** « Plus tard » de l'avis : « Plus tard » pour chaque Station qui reste ; « Fermer » quand toutes sont à jour. */
    fun noticeClose() {
        val n = _notice.value ?: return
        updateAllJob?.cancel()
        n.entries.filter { it.id !in n.updated && _station.value[it.id] !is StationTask.Working }.forEach { offerLater(it.id, it.version) }
        _notice.value = null
    }

    /**
     * Admin s'arrête puis revient (environ 30 s pour un redémarrage, une minute pour une mise à
     * jour) : interrogé toutes les 2 s, 4 min au plus. Revenu après une absence (ou un
     * redémarrage annoncé par `restarting`) : fait ; pour une mise à jour, dans la [version] attendue.
     */
    private suspend fun follow(id: String, action: StationAction, version: String?) {
        val start = System.currentTimeMillis()
        var away = false
        // Admin ne répondait plus : la Station a vraiment redémarré.
        var down = false
        delay(3000)
        while (System.currentTimeMillis() - start < 240_000) {
            val h = hosts.value.firstOrNull { it.id == id } ?: return
            // Par le chemin du moment : de loin aussi, la Station est suivie jusqu'à son retour.
            val far = _status.value[id]?.away == true
            when (val reply = (console(id) ?: client(h)).use { it.info() }) {
                is Reply.Ok -> {
                    if (far) heardAway(id, reply.value) else { _status.value = _status.value + (id to HostStatus(true, reply.value)); refreshOffer(h) }
                    val st = reply.value.station
                    val busy = st?.restarting == true || st?.update?.installing == true
                    val back = when {
                        busy -> false
                        action == StationAction.UPDATE && version != null -> st?.version == version
                        else -> away
                    }
                    // Revenue sans la nouvelle version : la mise à jour n'a pas abouti.
                    if (!busy && !back && down && action == StationAction.UPDATE && version != null) {
                        setStation(id, StationTask.Failed(StationFailure.UPDATE_FAILED))
                        return
                    }
                    if (busy) away = true
                    if (back) {
                        setStation(id, StationTask.Done(action, st?.version))
                        delay(20_000)
                        if (_station.value[id] is StationTask.Done) _station.value = _station.value - id
                        return
                    }
                }
                is Reply.Failed -> { away = true; down = true }
            }
            delay(2000)
        }
        setStation(id, StationTask.Failed(StationFailure.NOT_BACK))
    }

    /** [password] est-il accepté maintenant ? Essayé auprès d'Admin, sans rien garder. */
    suspend fun tryPassword(id: String, password: String): Reply<HostInfo>? {
        val h = hosts.value.firstOrNull { it.id == id } ?: return null
        return ConsoleClient(h.address, h.port, h.user, password, h.fingerprint).use { it.info() }
    }

    // MARK: - Empreinte

    /**
     * L'empreinte du certificat que présente Admin maintenant (la Station a été réinstallée) :
     * premier contact sans épingle, comme à l'ajout. Nul si Admin ne répond pas.
     */
    suspend fun seenFingerprint(id: String): String? {
        val h = hosts.value.firstOrNull { it.id == id } ?: return null
        return client(h, pinned = null).use { c -> c.probe(); c.fingerprintSeen }
    }

    /** L'empreinte comparée à celle d'Admin : épinglée à la place de l'ancienne. */
    fun trustFingerprint(id: String, fingerprint: String) {
        store.update(id) { it.copy(fingerprint = fingerprint) }
        hosts.value.firstOrNull { it.id == id }?.let { poll(it) }
    }
}
