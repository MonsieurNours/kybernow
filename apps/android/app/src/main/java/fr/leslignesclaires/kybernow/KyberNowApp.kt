package fr.leslignesclaires.kybernow

import android.app.Application
import android.app.LocaleManager
import android.content.res.Configuration
import android.os.Build
import android.os.LocaleList
import androidx.appcompat.app.AppCompatDelegate
import androidx.core.os.LocaleListCompat
import fr.leslignesclaires.kybernow.core.BorrowAsk
import fr.leslignesclaires.kybernow.core.DeviceIdentity
import fr.leslignesclaires.kybernow.core.Loan
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.core.Native
import fr.leslignesclaires.kybernow.core.ShareFound
import fr.leslignesclaires.kybernow.core.ShareQuality
import fr.leslignesclaires.kybernow.model.Decoders
import fr.leslignesclaires.kybernow.model.Discovery
import fr.leslignesclaires.kybernow.model.Gamepads
import fr.leslignesclaires.kybernow.model.HostStore
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

/** La première langue de l'appareil que l'app connaît, comme Android pour ses textes : un appareil en espagnol puis français parle français. */
internal fun spokenHere(system: LocaleList): String = if (system.getFirstMatch(arrayOf("fr", "en"))?.language == "fr") "fr" else "en"

/** Les textes dans ces langues, quelle que soit celle du système. */
internal fun android.content.Context.spokenIn(locales: LocaleList): android.content.res.Resources =
    createConfigurationContext(Configuration(resources.configuration).apply { setLocales(locales) }).resources

/** Un ordinateur de la personne, vu d'une session ouverte sur un autre. [wakes] : on sait le réveiller. */
data class Peer(val id: String, val name: String, val tint: fr.leslignesclaires.kybernow.ui.KnTokens.Tint, val online: Boolean, val waking: Boolean, val wakes: Boolean)

/** [refresh] relit leur état, sauf celui de la session. */
class Peers(val list: kotlinx.coroutines.flow.Flow<List<Peer>>, val wake: (String) -> Unit, val refresh: (String) -> Unit)

/** Ce que toute l'app partage : ordinateurs, manettes, découverte, décodeurs. */
open class KyberNowApp : Application() {
    lateinit var hosts: HostStore
        private set
    lateinit var gamepads: Gamepads
        private set
    lateinit var discovery: Discovery
        private set
    lateinit var device: DeviceIdentity
        private set
    lateinit var form: FormFactor
        private set
    lateinit var updates: fr.leslignesclaires.kybernow.update.Updates
        private set
    /** Comptes KyberNow : comptes connectés, ordinateurs des comptes à l'accueil (docs/comptes.md). */
    lateinit var accounts: fr.leslignesclaires.kybernow.model.AccountManager
        private set
    /** Accueil au premier lancement et incitation au compte KyberNow (docs/link-ui.md, « Accueil et compte KyberNow »). */
    lateinit var welcome: fr.leslignesclaires.kybernow.model.WelcomeStore
        private set
    /** « Apparence » de l'app. */
    lateinit var appearance: fr.leslignesclaires.kybernow.ui.AppearanceStore
        private set
    /** « Sons de l'interface » (docs/sons.md). */
    lateinit var sounds: fr.leslignesclaires.kybernow.model.UiSounds
        private set
    /** Consoles PlayStation : comptes, associations, recherche (docs/playstation.md). */
    lateinit var ps: fr.leslignesclaires.kybernow.playstation.PlayStations
        private set

    /** Les ordinateurs tels que l'accueil les connaît, pour passer de l'un à l'autre en session ; nul sans accueil (essais). */
    @Volatile var peers: Peers? = null

    /** Le modèle de l'accueil : les réglages de l'ordinateur ouverts en session s'en servent, et ce qu'ils ont lancé continue après elle. */
    @Volatile var home: fr.leslignesclaires.kybernow.ui.AppModel? = null

    /** Les appareils proches : demandes, accords, « Utiliser cet appareil comme écran » (docs/ecran-en-plus.md). */
    lateinit var near: fr.leslignesclaires.kybernow.model.NearDesk
        private set

    /** L'écran que la Station vient de faire pour cet appareil, remis à `DisplayActivity`, ou la session qui vient ici, à `SessionActivity`. Porte un secret : en mémoire seulement. */
    @Volatile private var pendingDisplay: fr.leslignesclaires.kybernow.core.NearOpened? = null

    fun handOverDisplay(opened: fr.leslignesclaires.kybernow.core.NearOpened) { pendingDisplay = opened }

    fun takeDisplay(): fr.leslignesclaires.kybernow.core.NearOpened? = pendingDisplay.also { pendingDisplay = null }

    /** « Sessions en données mobiles ». */
    val mobile by lazy { fr.leslignesclaires.kybernow.model.MobileData(this) }

    /** Les sessions ouvertes (ordinateur, PlayStation) : ce qui peut attendre leur fin leur laisse le réseau. */
    val sessions = kotlinx.coroutines.flow.MutableStateFlow(0)

    /** Tant qu'une session est ouverte, aucune liste ni jaquette ne se télécharge ; d'après leur nombre : la suivante s'ouvre avant que la précédente ne soit partie. */
    private fun restTitles() = kotlinx.coroutines.CoroutineScope(kotlinx.coroutines.Dispatchers.IO).launch {
        sessions.map { it > 0 }.distinctUntilChanged().collect { fr.leslignesclaires.kybernow.core.Titles.pause(it) }
    }

    /** Décodeurs matériels, vérifiés une fois au lancement. */
    val decoders: Decoders by lazy { Decoders.detect() }

    /**
     * KyberNow Share : la Station qui vient d'accepter l'invité (jetons compris), remise à
     * `SessionActivity` qui ouvre sa session. Seulement en mémoire : un invité n'écrit rien dans
     * l'appareil (ni liste d'ordinateurs, ni Intent, ni disque), et la session ne reprend pas
     * après la mort du processus.
     */
    @Volatile private var pendingGuest: ShareFound? = null

    fun handOverGuest(found: ShareFound) {
        pendingGuest = found
    }

    /** Prend l'invité remis par [handOverGuest] (une seule fois). */
    fun takeGuest(): ShareFound? = pendingGuest.also { pendingGuest = null }

    /**
     * Prêt de l'ordinateur : le prêt accordé (secret et jeton compris) et la demande qui l'a obtenu (pour « Revenir »
     * pendant 15 min), remis à `SessionActivity` qui ouvre la session d'emprunt. Seulement en mémoire, comme un invité.
     */
    @Volatile private var pendingLoan: Pair<Loan, BorrowAsk>? = null

    fun handOverLoan(loan: Loan, ask: BorrowAsk) {
        pendingLoan = loan to ask
    }

    /** Prend le prêt remis par [handOverLoan] (une seule fois). */
    fun takeLoan(): Pair<Loan, BorrowAsk>? = pendingLoan.also { pendingLoan = null }

    /** Hors de chez soi : la console jointe par une Station, remise à la partie (qui la ferme à la fin). En mémoire seulement. */
    @Volatile private var pendingRemote: fr.leslignesclaires.kybernow.playstation.PsRemote? = null

    fun handOverRemote(remote: fr.leslignesclaires.kybernow.playstation.PsRemote) {
        pendingRemote?.close()
        pendingRemote = remote
    }

    fun takeRemote(): fr.leslignesclaires.kybernow.playstation.PsRemote? = pendingRemote.also { pendingRemote = null }

    /**
     * Profil Auto (docs/link-ui.md, « Profil Auto et débit adaptatif ») : « Refaire le test » demandé pendant une
     * session (bandeau « Autre réseau que celui du test », Auto choisi sans test) ; le panneau du test s'ouvre au retour
     * à l'accueil. En mémoire seulement.
     */
    @Volatile private var pendingAutoTest: String? = null

    fun autoTestAfterSession(hostId: String) {
        pendingAutoTest = hostId
    }

    /** Prend l'ordinateur remis par [autoTestAfterSession] (une seule fois). */
    fun takeAutoTest(): String? = pendingAutoTest.also { pendingAutoTest = null }

    /** L'avertissement du prêt (« Votre ami joue dans votre session Windows… ») a été montré une fois dans le panneau. */
    var lendWarned: Boolean
        get() = getSharedPreferences("share", MODE_PRIVATE).getBoolean("lend_warned", false)
        set(v) = getSharedPreferences("share", MODE_PRIVATE).edit().putBoolean("lend_warned", v).apply()

    /** Le prénom d'invité retenu pour la fois suivante ; au début, le nom de l'appareil. */
    var guestName: String
        get() = getSharedPreferences("share", MODE_PRIVATE).getString("name", null)?.takeIf { it.isNotBlank() } ?: device.name
        set(v) = getSharedPreferences("share", MODE_PRIVATE).edit().putString("name", v.trim()).apply()

    /**
     * La « Qualité de l'image » d'invité retenue pour la fois suivante (« Rejoindre » et la barre d'un invité) ;
     * au début, « Auto ».
     */
    var guestQuality: ShareQuality
        get() = ShareQuality.parse(getSharedPreferences("share", MODE_PRIVATE).getString("quality", null))
        set(v) = getSharedPreferences("share", MODE_PRIVATE).edit().putString("quality", v.id).apply()

    /** L'appareil envoie son micro aux ordinateurs : « Micro » en session, dans les réglages (jamais au téléviseur). */
    var hasMicrophone = false
        private set

    override fun onCreate() {
        super.onCreate()
        instance = this
        // Le journal d'abord (AND-01) : une exception ou une panique dès le lancement y est notée.
        fr.leslignesclaires.kybernow.model.Journal.install(this)
        appearance = fr.leslignesclaires.kybernow.ui.AppearanceStore(this)
        sounds = fr.leslignesclaires.kybernow.model.UiSounds(this)
        hosts = HostStore(this)
        gamepads = Gamepads(this)
        discovery = Discovery(this)
        device = DeviceIdentity.of(this)
        form = DeviceIdentity.formFactor(this)
        carryLanguage()
        speak()
        // Ce qui a marché pour les décodeurs de cet appareil, oublié après une mise à jour du système ou de l'app.
        val installed = runCatching { packageManager.getPackageInfo(packageName, 0).lastUpdateTime }.getOrDefault(0)
        Native.decoderMemory(java.io.File(filesDir, "decodeurs.json").path, "${android.os.Build.FINGERPRINT}|$installed")
        Native.upscaleMemory(java.io.File(filesDir, "agrandissement.txt").path)
        // La raison de la fin précédente (plantage, ANR…), écrite dans le journal et dans logcat.
        Thread({ runCatching { fr.leslignesclaires.kybernow.model.Journal.recordExits(this) } }, "kybernow-journal").start()
        // Micro (docs/micro.md) : téléphone et tablette qui en ont un ; jamais le téléviseur (rien n'en parle).
        hasMicrophone = form != FormFactor.TV && packageManager.hasSystemFeature(android.content.pm.PackageManager.FEATURE_MICROPHONE)
        Native.setDeviceHasMicrophone(hasMicrophone)
        accounts = fr.leslignesclaires.kybernow.model.AccountManager(this)
        // La clé de cet appareil (relais à appareils approuvés), avant tout appel au relais.
        accounts.installDeviceKey()
        welcome = fr.leslignesclaires.kybernow.model.WelcomeStore(this)
        ps = fr.leslignesclaires.kybernow.playstation.PlayStations(this, fr.leslignesclaires.kybernow.playstation.PsStore(this).apply { onPictureGone = { hosts.imageFile(it).delete() } }, hosts)
        restTitles()
        near = fr.leslignesclaires.kybernow.model.NearDesk(this)
        updates = fr.leslignesclaires.kybernow.update.Updates(this).also { it.start() }
        // PyroWave : la sonde du lancement (device Vulkan, image de test), hors du fil principal.
        Thread({ fr.leslignesclaires.kybernow.model.PyroWave.probe() }, "kybernow-pyrowave").start()
    }

    override fun onTrimMemory(level: Int) {
        super.onTrimMemory(level)
        // Cachée, l'app rend les textures du bloc ; elles se relisent en une trentaine de millisecondes.
        if (level >= TRIM_MEMORY_BACKGROUND) fr.leslignesclaires.kybernow.block.CrystalBlockView.trim()
    }

    /** `fr` ou `en` : réglage de l'app (Auto / Français / English), sinon le système. */
    fun language(): String {
        val tag = chosenLanguage.ifEmpty { spokenHere(systemLocales()) }
        return if (tag.startsWith("fr")) "fr" else "en"
    }

    // Avant Android 13, le système ignore la langue choisie dans l'app : AppCompat la donne aux écrans, pas à l'app. Les phrases
    // écrites hors d'un écran (états des ordinateurs, erreurs) et celles du cœur restaient dans la langue du système.
    private val languages by lazy { getSharedPreferences("langue", MODE_PRIVATE) }
    private var spoken: android.content.res.Resources? = null

    /** À partir d'Android 13, la langue de l'app est à Android (Réglages › Applications) : lue et écrite chez lui, sans attendre un écran comme AppCompat. */
    private val system: LocaleManager? get() = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) getSystemService(LocaleManager::class.java) else null

    /** La langue choisie : `fr`, `en`, ou rien (« Auto »). */
    val chosenLanguage: String get() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) return system?.applicationLocales?.takeIf { !it.isEmpty }?.let(::spokenHere).orEmpty()
        val app = AppCompatDelegate.getApplicationLocales()
        return if (!app.isEmpty) app[0]!!.language else languages.getString("choisie", "").orEmpty()
    }

    /** Un appareil passé à Android 13 : la langue choisie dans l'app va une fois à Android, sauf s'il en a déjà une pour elle. */
    protected fun carryLanguage() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return
        val ours = languages.getString("choisie", null) ?: return
        val system = system ?: return
        if (ours.isNotEmpty() && system.applicationLocales.isEmpty) system.applicationLocales = LocaleList.forLanguageTags(ours)
        languages.edit().remove("choisie").apply()
    }

    /** « Langue » : [tag] `fr`, `en`, ou `auto` (celle du système). Tout de suite, partout. */
    fun setLanguage(tag: String) {
        val chosen = if (tag == "auto") "" else tag
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) system?.applicationLocales = LocaleList.forLanguageTags(chosen)
        else {
            languages.edit().putString("choisie", chosen).apply()
            // AppCompat lit la langue du système dans les ressources de l'app : traduites, elles la lui cacheraient (retour à « Auto »).
            spoken = baseContext.spokenIn(systemLocales())
            AppCompatDelegate.setApplicationLocales(LocaleListCompat.forLanguageTags(chosen))
        }
        speak()
    }

    /** Les langues de l'appareil, que rien dans l'app ne change. */
    private fun systemLocales(): LocaleList = android.content.res.Resources.getSystem().configuration.locales

    /** Les textes de l'app et du cœur, dans la langue choisie. */
    private fun speak() {
        val chosen = chosenLanguage
        // Jamais les ressources de base : AppCompat a pu y laisser la langue d'avant.
        spoken = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) null
        else baseContext.spokenIn(if (chosen.isEmpty()) systemLocales() else LocaleList.forLanguageTags(chosen))
        tellCore(language())
    }

    /** La langue des phrases du cœur. */
    protected open fun tellCore(language: String) = Native.init(language, fr.leslignesclaires.kybernow.model.Journal.dir(this).path)

    /** Une langue choisie avant que l'app ne la garde elle-même : AppCompat ne la rend qu'au premier écran. */
    fun languageSeen() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) return
        val app = AppCompatDelegate.getApplicationLocales()
        if (app.isEmpty || languages.getString("choisie", "") == app[0]!!.language) return
        languages.edit().putString("choisie", app[0]!!.language).apply()
        speak()
    }

    override fun getResources(): android.content.res.Resources = spoken ?: super.getResources()

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        speak()
    }

    companion object {
        lateinit var instance: KyberNowApp
            private set
        /** Nul sans l'app (essais). */
        val soundsOrNull get() = if (::instance.isInitialized) instance.sounds else null
    }
}
