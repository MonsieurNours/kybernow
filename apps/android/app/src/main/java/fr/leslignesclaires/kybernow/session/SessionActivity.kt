package fr.leslignesclaires.kybernow.session

import android.os.SystemClock
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.withTimeoutOrNull
import fr.leslignesclaires.kybernow.model.HostStore
import fr.leslignesclaires.kybernow.session.bar.Panel
import android.Manifest
import androidx.activity.viewModels
import android.content.Intent
import android.content.pm.ActivityInfo
import android.graphics.Bitmap
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.HandlerThread
import android.os.Looper
import android.view.Gravity
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.PixelCopy
import android.view.PointerIcon
import android.view.Surface
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.View
import android.view.WindowManager
import android.widget.FrameLayout
import androidx.appcompat.app.AppCompatActivity
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.platform.ComposeView
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import fr.leslignesclaires.kybernow.KyberNowApp
import fr.leslignesclaires.kybernow.block.CrystalSteps
import fr.leslignesclaires.kybernow.session.bar.HandleView
import fr.leslignesclaires.kybernow.ui.home.tint
import fr.leslignesclaires.kybernow.ui.cristal.Texts
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.IdleNotice
import fr.leslignesclaires.kybernow.core.BorrowAsk
import fr.leslignesclaires.kybernow.core.BorrowReply
import fr.leslignesclaires.kybernow.core.ConsoleClient
import fr.leslignesclaires.kybernow.core.Core
import fr.leslignesclaires.kybernow.core.Lend
import fr.leslignesclaires.kybernow.core.LendAvailable
import fr.leslignesclaires.kybernow.core.LendEnd
import fr.leslignesclaires.kybernow.core.LendRequest
import fr.leslignesclaires.kybernow.core.LendDuration
import fr.leslignesclaires.kybernow.core.LendView
import fr.leslignesclaires.kybernow.core.Loan
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.core.HostInfo
import fr.leslignesclaires.kybernow.core.Native
import fr.leslignesclaires.kybernow.core.Near
import fr.leslignesclaires.kybernow.core.NearNative
import fr.leslignesclaires.kybernow.core.NearWhat
import fr.leslignesclaires.kybernow.model.NearCenter
import fr.leslignesclaires.kybernow.ui.near.NearPages
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import fr.leslignesclaires.kybernow.core.Relays
import fr.leslignesclaires.kybernow.core.Reply
import fr.leslignesclaires.kybernow.core.Share
import fr.leslignesclaires.kybernow.core.ShareFound
import fr.leslignesclaires.kybernow.core.ShareGuest
import fr.leslignesclaires.kybernow.core.ShareQuality
import fr.leslignesclaires.kybernow.core.ShareRole
import fr.leslignesclaires.kybernow.core.ShortcutContext
import fr.leslignesclaires.kybernow.core.ShortcutKeys
import fr.leslignesclaires.kybernow.model.Mic
import fr.leslignesclaires.kybernow.model.MicPrefs
import fr.leslignesclaires.kybernow.model.PadExtras
import fr.leslignesclaires.kybernow.model.AudioOutput
import fr.leslignesclaires.kybernow.model.AutoProfile
import fr.leslignesclaires.kybernow.model.AutoSummary
import fr.leslignesclaires.kybernow.model.Gamepads
import fr.leslignesclaires.kybernow.model.Hdr
import fr.leslignesclaires.kybernow.model.HdrScreen
import fr.leslignesclaires.kybernow.model.HdrState
import fr.leslignesclaires.kybernow.model.Host
import fr.leslignesclaires.kybernow.model.Journal
import fr.leslignesclaires.kybernow.model.KeyboardKeys
import fr.leslignesclaires.kybernow.model.LastSession
import fr.leslignesclaires.kybernow.model.PenChoice
import fr.leslignesclaires.kybernow.model.PenMode
import fr.leslignesclaires.kybernow.model.Profile
import fr.leslignesclaires.kybernow.model.PyroWave
import fr.leslignesclaires.kybernow.model.PyroWaveLink
import fr.leslignesclaires.kybernow.model.Screen
import fr.leslignesclaires.kybernow.model.ScreenMode
import fr.leslignesclaires.kybernow.model.SessionMode
import fr.leslignesclaires.kybernow.model.screenDisplay
import fr.leslignesclaires.kybernow.model.UiSound
import fr.leslignesclaires.kybernow.model.Upscaling
import fr.leslignesclaires.kybernow.ui.KnTheme
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import org.json.JSONObject
import java.io.FileOutputStream
import kotlin.math.min

/**
 * La session : l'image plein cadre sur une `SurfaceView` (décodée et rendue
 * par le cœur, MediaCodec), le son par AAudio (le cœur aussi), les entrées
 * captées ici et envoyées au cœur. Rien ne reste au-dessus de l'image quand
 * aucun menu n'est ouvert et que la manette à l'écran est cachée : la vue
 * d'interface est retirée (GONE).
 */
class SessionActivity : AppCompatActivity(), SurfaceHolder.Callback, SessionActions {
    companion object {
        private const val IDLE_NOTE = 7
        private const val IDLE_CHANNEL = "session"
        /** Les quatre boutons du menu de session, tenus ensemble. */
        internal val MENU_COMBO = setOf(KeyEvent.KEYCODE_BUTTON_L1, KeyEvent.KEYCODE_BUTTON_R1, KeyEvent.KEYCODE_BUTTON_START, KeyEvent.KEYCODE_BUTTON_SELECT)
        /** Volume, alimentation : au système, toujours. */
        val SYSTEM_KEYS = setOf(KeyEvent.KEYCODE_VOLUME_UP, KeyEvent.KEYCODE_VOLUME_DOWN, KeyEvent.KEYCODE_VOLUME_MUTE, KeyEvent.KEYCODE_POWER)
        const val EXTRA_HOST = "host"
        /** Le titre choisi à l'accueil (docs/titres.md) : son identifiant, et son nom pour le dire. */
        const val EXTRA_TITLE = "title"
        const val EXTRA_TITLE_NAME = "title_name"
        /** Session d'invité (KyberNow Share) : la Station et ses jetons sont remis en mémoire par `KyberNowApp.handOverGuest`. */
        const val EXTRA_GUEST = "guest"
        /** Session d'emprunt (prêt de l'ordinateur) : le prêt et sa demande sont remis en mémoire par `KyberNowApp.handOverLoan`. */
        const val EXTRA_BORROW = "borrow"
        /** La session d'un autre appareil vient ici (docs/envoyer.md) : ce que la Station a ouvert est remis par `KyberNowApp.handOverDisplay`. */
        const val EXTRA_PASSAGE = "passage"
        /** « Caméra… » sans réponse de l'ordinateur : elle s'éteint au bout de ce temps (docs/link-ui.md, « Caméra de l'appareil »). */
        /** Les avis du cœur que l'app montre elle-même (`camera::DeviceNotice::code`). */
        const val CAMERA_START_REFUSED = 4
        const val CAMERA_NO_ANSWER = 5

        /** Un emprunt : la Station du prêt prépare l'écran en HDR à la demande (le cœur fait de même), sans info à lire. */
        private val LENT_HDR by lazy { HostInfo.parse(JSONObject().put("hdr", JSONObject().put("available", true))) }
    }

    private val app get() = KyberNowApp.instance
    private lateinit var host: Host
    /** KyberNow Share : la Station qui a accepté cet invité ; nul pour la session d'un ordinateur de l'appareil. */
    private var guest: ShareFound? = null
    /** Prêt de l'ordinateur : le prêt accordé à cet ami, et la demande qui l'a obtenu (« Revenir ») ; nuls hors d'un emprunt. */
    private var loan: Loan? = null
    private var borrowAsk: BorrowAsk? = null
    /** « Revenir » en cours (l'emprunt refait, l'attente de l'hôte). */
    private var comeBackJob: Job? = null
    /** La session de l'appareil sur un de ses ordinateurs : ni invité, ni emprunt. Elle seule partage et prête. */
    private val hostSession get() = guest == null && loan == null
    private lateinit var state: SessionState

    // Caméra de l'appareil (docs/webcam.md).
    private val camera by lazy { CameraSender(this) { handle } }
    private val cameraPoll = android.os.Handler(android.os.Looper.getMainLooper())
    private var cameraWanted: String? = null
    private val cameraPermission = registerForActivityResult(androidx.activity.result.contract.ActivityResultContracts.RequestPermission()) { granted ->
        if (granted) cameraOn(cameraWanted) else cameraNotice(Native.cameraDeviceNotice(0, ""))
    }
    private lateinit var ui: SessionUi
    private lateinit var surfaceView: SurfaceView
    private lateinit var pointerView: PointerView
    private lateinit var overlay: ComposeView
    private lateinit var pads: PadRouter
    private lateinit var remote: RemoteRouter
    private lateinit var touch: TouchInput
    private lateinit var stylus: StylusInput
    private lateinit var stage: SessionStage
    private lateinit var grip: HandleView
    private lateinit var haptics: Haptics
    private val main = Handler(Looper.getMainLooper())

    @Volatile private var handle = 0L
    private var refresh = 60
    private var sessionMode = Triple(1920, 1080, 60)
    private var tv = false
    private var relative = false
    private val relativeMotion = RelativeMotion()
    private var mouseSeen = false
    /** Le dernier appui venait d'une souris (et pas d'un doigt ni d'une touche) : voir [share]. */
    private var mouseClick = false
    /**
     * La manette à l'écran vers l'ordinateur, à sa place de joueur (−1 : une cinquième manette,
     * en attente, rien ne part). Barre pilotée à la manette : les appuis ne partent pas (les
     * relâchements, si), comme pour les vraies manettes.
     */
    private val onScreenOut = object : PadOut {
        private fun slot() = app.gamepads.pads.value.firstOrNull { it.onScreen }?.slot ?: -1
        override fun button(button: Int, pressed: Boolean) {
            val s = slot()
            if (s >= 0 && !(pressed && pads.captured)) Native.padButton(handle, s, button, pressed)
        }
        override fun axis(axis: Int, value: Int) {
            val s = slot()
            if (s >= 0 && !(value != 0 && pads.captured)) Native.padAxis(handle, s, axis, value)
        }
        override fun feel(f: Feel) = haptics.feel(f)
    }

    /**
     * L'avis « Manettes indisponibles sur cet ordinateur. » (Station Mac sans le droit d'Apple), une fois par session ;
     * jamais pour un invité ni un ami qui emprunte, qui ne lisent pas l'info de l'ordinateur.
     */
    private lateinit var padsNotice: PadsNotice

    /** Les raccourcis (docs/link-ui.md, « Raccourcis ») : ce qui est branché, la liste, l'avis du début de session. */
    private lateinit var shortcuts: SessionShortcuts

    /**
     * HDR (docs/hdr.md) : l'écran de l'appareil (suivi pendant la session), l'info de l'ordinateur qui décide de la
     * puce de la barre (relue à l'ouverture de la barre), et le suivi de l'écran.
     */
    private var hdrScreen = HdrScreen.SDR
    private var hdrInfo: HostInfo? = null
    private var hdrWatch: AutoCloseable? = null
    /** L'écran où se trouve la fenêtre (AND-12) : déplacée sur un autre, mode, fréquence et HDR sont refaits pour lui. */
    private var displayId = -1
    private var displayWatch: android.hardware.display.DisplayManager.DisplayListener? = null

    /**
     * Micro (docs/micro.md) : la capture (tant que le cœur dit `waiting` ou `on`) et la demande d'autorisation
     * (première fois qu'on l'allume). L'état, ses textes et l'avis « Micro envoyé à {nom}. » viennent du cœur (`MicUi`).
     */
    private val micCapture by lazy { MicCapture(this) { buf, n, rate -> val h = handle; if (h != 0L) Native.sessionPushMicrophone(h, buf, n, rate) } }
    private val micAsk = registerForActivityResult(androidx.activity.result.contract.ActivityResultContracts.RequestPermission()) { granted ->
        if (granted) applyMic(true)
        else {
            // Refusée : « Micro » reste coupé (et retenu coupé), avis de link-ui.
            applyMic(false)
            state.show(Capsule.MicNoAccess, 6000)
        }
    }

    /** Boutons de manette enfoncés depuis l'ouverture d'un menu : le relâché des autres (le combo) est ignoré. */
    private val padDowns = mutableSetOf<Int>()
    private val uiKeys = UiKeys()
    private var quitting = false
    private val wifi by lazy { LowLatencyWifi(this) }
    private val vsync by lazy { VsyncClock(app.form == fr.leslignesclaires.kybernow.core.FormFactor.TV) { screenDisplay } }
    private var trial = PadTrial.start(fr.leslignesclaires.kybernow.BuildConfig.TRIAL)

    private fun applyTrial(t: PadTrial) {
        // Ce que donnait le réglage quitté, avant de repartir de zéro.
        state.padTimes.last()?.let { android.util.Log.i("KyberNow", "manette : ${padLine(it)}${state.padContext()}") }
        trial = t
        wifi.allowed = t.wifiLock
        app.gamepads.rumbleOn = t.rumble
        state.padTimes.clear()
        state.trial.value = t
        android.util.Log.i("KyberNow", "manette : essai $t (vibrations ${if (t.rumble) "permises" else "coupées"}, Wi-Fi faible latence ${if (t.wifiLock) "permis" else "coupé"})")
    }

    override fun setSilent(on: Boolean) {
        ui.silent = on
        if (handle != 0L) Native.sessionSetSilent(handle, on)
    }

    override fun lighten() {
        state.dismiss()
        if (!ui.canLighten() || handle == 0L) return
        ui.lightened = true
        // Un réglage changé ensuite se calcule pour cette image-là.
        sessionMode = Triple(1920, 1080, 60)
        Native.sessionSetMode(handle, 1920, 1080, 60)
        state.show(Capsule.PictureLightened, 5000)
        // À la télé, l'avis choisi s'en va : on revient à l'image, pas à une barre sans rien de choisi.
        if (tv) resume()
    }

    override fun setVibrates(on: Boolean) = app.gamepads.setVibrates(on)

    override fun wakeOther(id: String) { app.peers?.wake?.invoke(id) }

    /** Les autres ordinateurs, tels que l'accueil les connaît ; relus à l'ouverture de leur panneau. */
    private suspend fun followPeers() = coroutineScope {
        val peers = app.peers ?: return@coroutineScope
        launch { peers.list.collect { l -> ui.others = l.filter { it.id != host.id }.map { Other(it.name, it.online, it.tint, it.id, it.waking, it.wakes) } } }
        launch { snapshotFlow { ui.panel == Panel.COMPUTER }.collect { if (it) peers.refresh(host.id) } }
    }

    override fun nextTrial() {
        trial?.let { applyTrial(it.next()) }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        KyberNowApp.instance.sessions.update { it + 1 }
        if (intent.getBooleanExtra(EXTRA_GUEST, false)) {
            // Un invité n'est jamais ajouté aux ordinateurs de l'appareil : un ordinateur d'attente, en mémoire,
            // pour l'adresse et le nom ; rien ne s'en écrit (`saveLast`, `saveSettings`, `quit` testent `guest`). Remise perdue (le processus a été
            // recréé) : pas de session, les jetons ne se gardent pas.
            val found = app.takeGuest() ?: run { finish(); return }
            guest = found
            host = Host(
                id = "invite", name = found.computer, address = found.target.host, port = found.target.port,
                fingerprint = found.target.fingerprint, user = "", virtualDisplay = false,
            )
        } else if (intent.getBooleanExtra(EXTRA_BORROW, false)) {
            // Un emprunt, comme un invité : rien n'est ajouté aux ordinateurs de l'appareil ni écrit ; réglages par défaut
            // (profil Jeu). Remise perdue : pas de session (le prêt reste 15 min à la Station, l'ami peut y revenir).
            val (l, ask) = app.takeLoan() ?: run { finish(); return }
            loan = l
            borrowAsk = ask
            host = Host(
                id = "pret", name = l.computer.ifBlank { l.host }, address = l.target.host, port = l.target.port,
                fingerprint = l.target.fingerprint, user = "", virtualDisplay = false,
            )
        } else {
            host = intent.getStringExtra(EXTRA_HOST)?.let { app.hosts.get(it) } ?: run { finish(); return }
            // La session d'un autre appareil vient ici. Remise perdue (activité recréée) : l'ordinateur la garde où elle est.
            if (intent.getBooleanExtra(EXTRA_PASSAGE, false)) passage = app.takeDisplay() ?: run { finish(); return }
        }
        tv = app.form == FormFactor.TV
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        WindowCompat.setDecorFitsSystemWindows(window, false)
        WindowInsetsControllerCompat(window, window.decorView).apply {
            // Les barres du système restent jusqu'à l'image (SessionStage) : l'accueil et la session ont le même contour.
            systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        }

        state = SessionState(this, app.gamepads)
        state.arriving = passage != null
        state.onRequest = { id -> app.sounds.play(UiSound.KNOCK, id) }
        app.gamepads.onRumbleWritten = state.padTimes::rumbleWritten
        app.gamepads.onScreenRumble = { o -> if (ui.padShown) haptics.rumble(o) }
        trial?.let(::applyTrial)
        state.statsShown = { ::ui.isInitialized && ui.statsOpen }
        state.padContext = {
            val pad = app.gamepads.pads.value.firstOrNull { it.slot >= 0 && !it.onScreen }
            state.padLink.value = pad?.link
            val pads = app.gamepads.pads.value.count { it.slot >= 0 && !it.onScreen }
            ", ${pad?.link?.name ?: "aucune"} (${pad?.motors ?: 0} vibreur(s), $pads manette(s)), boîtier : ${PadTimes.network(this)}, " +
                "verrou Wi-Fi ${if (wifi.held) "tenu" else "non"}, app ${PadTimes.load()} % d'un cœur" + (trial?.let { ", essai $it" } ?: "")
        }
        // Les refus du relais disent l'ordinateur par son nom (pour un invité, l'ordinateur du partage).
        state.computerName = host.name
        state.titleName = intent.getStringExtra(EXTRA_TITLE_NAME) ?: borrowAsk?.title
        guest?.let {
            state.shareRole.value = it.role
            // La « Qualité de l'image » de « Rejoindre » (retenue) ; la Station dit l'image reçue (`onShareImage`).
            state.shareQuality.value = app.guestQuality
        }
        pads = PadRouter({ handle }, app.gamepads).apply { guide = host.settings.guide }
        state.padExtras = PadExtras(pads::sensor, pads::power).also { pads.extras = it }
        remote = RemoteRouter { handle }
        // Un invité : « Invité sur {nom} » (la connexion, le menu), la barre réduite ; qui regarde avec son compte : « Regarder
        // {nom} » (le cœur). Un emprunt : « Ordinateur de {hôte} ».
        val watching = guest?.watch
        val title = guest?.let { g -> if (g.watch != null) Share.watchTitle(g.computer) else getString(R.string.share_guest_on, g.computer) }
            ?: loan?.let { getString(R.string.lend_card_title, it.host) } ?: host.name
        // « Arrêter de regarder », et « Écran » avec ses lignes quand la Station permet d'en changer (plusieurs écrans).
        val watchUi = watching?.let { w ->
            state.watchDisplay.value = w.display
            WatchUi(Share.watchWord("stop"), Share.watchWord("screen"), if (w.menu) w.screens.map { it.id to Share.watchScreenLabel(it) } else emptyList())
        }
        // Face à une Station Mac, ses touches (menu, rangée du clavier) ; un invité ou un ami qui emprunte ne connaît pas
        // le système de l'ordinateur : celles d'un PC.
        val mac = hostSession && Native.stationIsMac(host.os ?: "")
        padsNotice = PadsNotice(hostSession && !host.gamepads)
        state.saysWeak = hostSession
        // Manette en souris face à un Mac : ⌘ pour L1 / R1, ⌘ Espace pour Start.
        pads.mouse.mac = mac
        ui = SessionUi(
            title, tv, state, this, OnScreenPad(onScreenOut), guest = guest != null, computerName = host.name, tint = host.tint(),
            borrower = loan != null, lender = loan?.host ?: "", lendUntil = loan?.until, mac = mac, lendWarningText = Core.lendWarning(host.os), watch = watchUi,
        ).apply {
            lendWarning = !app.lendWarned
            if (hostSession) near = fr.leslignesclaires.kybernow.session.bar.SessionNear(app.near.center, host.id)
            profile = host.settings.profile
            // PyroWave choisi à la main hors câble : le bandeau du début et la puce de la barre (docs/link-ui.md).
            pyroChosen = hostSession && host.settings.codec == "pyrowave"
            pyroLink = if (PyroWave.wired(this@SessionActivity)) PyroWaveLink.CABLE else PyroWaveLink.WIFI
            // Profil Auto : le test gardé et le réseau du moment, pour le bandeau « Autre réseau que celui du test ».
            autoResult = host.settings.takeIf { hostSession && it.profile == Profile.AUTO && !it.custom }?.autoResult
            autoNetwork = AutoProfile.networkName(this@SessionActivity)
            hdrChoice = host.settings.hdr
            // Micro : téléphone et tablette qui en ont un ; le choix de cet ordinateur (coupé pour un invité ou un emprunt).
            micShown = app.hasMicrophone && !tv
            micChoice = micShown && hostSession && host.settings.microphone
            mouseMode = host.settings.mouse
            directTouch = host.settings.directTouch
            backOpensMenu = host.settings.backOpensMenu
            combo = host.settings.combo
            padShown = !tv && host.settings.onScreenPad
            padSize = host.settings.padSize
            padOpacity = host.settings.padOpacity
            pad.setLayout(host.settings.padSimple)
            pad.onSwitch = { setPadLayout(!pad.simple) }
            // Un toucher hors des commandes replie le clavier, comme sur l'image sans manette.
            pad.onTapOutside = { if (keyboardOpen) openKeyboard(false) }
            autoKeyboard = !tv && host.settings.autoKeyboard
            settings = host.settings.takeIf { hostSession }
            if (hostSession) settingsPage = { SettingsPage() }
            pyroOffered = hostSession && fr.leslignesclaires.kybernow.model.PyroWaveChoice.of(host, PyroWave.decodes, PyroWave.wired(this@SessionActivity), false).usable
            av1Offered = host.av1
            hevc = app.decoders.hevc != null
            av1 = app.decoders.av1 != null
        }
        touch = TouchInput(PointerOut.native { handle }, ::viewToHost, ::hostPerViewPixel).apply {
            direct = host.settings.directTouch
            // Ouvert par l'ordinateur : le toucher lui revient, il dira s'il a quitté le champ (docs/clavier-automatique.md).
            keyboardOpen = { ui.keyboardOpen && !(ui.keyboardAuto && Native.sessionKeyboardTapGoesThrough(handle)) }
            onFold = { openKeyboard(false) }
        }
        stylus = StylusInput(PenOut.native { handle }, PointerOut.native { handle }, ::viewToHost)

        val root = FrameLayout(this)
        surfaceView = SurfaceView(this).apply {
            holder.addCallback(this@SessionActivity)
            isFocusable = true
            isFocusableInTouchMode = true
            // La manette à l'écran prend les doigts au-dessus (vue d'interface) : l'image ne sert plus de souris.
            // Un invité sans le clavier et la souris : l'image ne sert pas de souris (rien ne partirait).
            // Le stylet passe avant le doigt : il écrit là où il touche, quel que soit le mode du toucher (link-ui, « Stylet »).
            setOnTouchListener { v, e ->
                // Compté depuis l'image ; le calcul ([viewToHost]) le veut depuis la fenêtre, comme la souris. Entre deux bandes noires, le doigt visait à côté.
                e.offsetLocation(v.left.toFloat(), v.top.toFloat())
                if (stylus.claims(e)) {
                    if (ui.keyboardMouseAllowed()) stylus.onTouch(e) else true
                } else if (!e.isFromSource(InputDevice.SOURCE_TOUCHSCREEN)) false
                else if (ui.padShown || !ui.keyboardMouseAllowed()) true else touch.onTouch(e)
            }
            setOnCapturedPointerListener { _, e -> capturedMouse(e) }
        }
        root.addView(surfaceView, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT, Gravity.CENTER))
        pointerView = PointerView(this, if (tv) 2f else 1f)
        root.addView(pointerView, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT))
        overlay = ComposeView(this).apply { visibility = View.GONE; setContent { KnTheme(app.form) { SessionOverlay(ui) { grip.takeIf { it.isShown || ui.barOpen }?.frame() } } } }
        root.addView(overlay, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT))
        // La poignée (téléphone, tablette) : sa petite vue à elle, au-dessus de l'interface pour rester sous le doigt avec la
        // manette à l'écran. Rien d'autre ne reste sur l'image quand tout est fermé.
        val t = Texts.of(this)
        grip = HandleView(this, t.session("common.openTheSessionBar"), t.session("common.keyboard"), t.session("common.onScreenController")).apply {
            visibility = View.GONE
            onMenu = { ui.barOpen = true }
            onLower = { if (ui.padShown) setOnScreenPad(false) else openKeyboard(!ui.keyboardOpen) }
        }
        root.addView(grip, FrameLayout.LayoutParams(FrameLayout.LayoutParams.WRAP_CONTENT, FrameLayout.LayoutParams.WRAP_CONTENT, Gravity.END or Gravity.CENTER_VERTICAL))
        setContentView(root)
        // Rotation d'une tablette, fenêtre redimensionnée (ni l'un ni l'autre ne recrée l'activité) : l'image reprend sa place
        // dans le nouveau cadre ; `fitSurface` ne tournait qu'à l'arrivée d'une nouvelle taille d'image.
        root.addOnLayoutChangeListener { _, l, t, r, b, ol, ot, or, ob ->
            if (r - l != or - ol || b - t != ob - ot) root.post { state.videoSize.value?.let { (w, h) -> fitSurface(w, h) }; grip.place(ui.padShown || ui.keyboardOpen) }
        }
        // L'avant et l'après de l'image : les étapes, l'entrée, un échec, le retour (SessionStage).
        stage = SessionStage(
            this, root, state.titleName ?: host.name, state.titleName?.let { titleOn(host.name) } ?: if (title == host.name) "" else title, if (loan != null) getString(R.string.lend_preparing) else "", CrystalSteps.Route.Computer,
            cancel = ::quit, journal = { if (tv) leave(then = Handovers.Then.JOURNAL) else lifecycleScope.launch { Journal.share(this@SessionActivity, getString(R.string.journal_send)) } },
        )
        // Un trou dans une fenêtre transparente se voit : la surface de l'image n'arrive qu'avec le bloc.
        surfaceView.visibility = View.INVISIBLE
        stage.onShown { surfaceView.visibility = View.VISIBLE }
        haptics = Haptics(overlay).apply { level = host.settings.padHaptics }
        // Affichée : elle prend sa place de joueur avant la première annonce des manettes.
        if (ui.padShown) app.gamepads.setOnScreen(true)

        state.onLeaving = ::copyMoved
        state.onIdleNotice = { n -> main.post { idle(n) } }
        state.onCombo = { if (host.settings.combo) toggleMenu(fromPad = true) }
        pads.mouse.onCombo = { if (host.settings.combo) toggleMenu(fromPad = true) }
        shortcuts = SessionShortcuts(this, ui, ::shortcutContext).apply { start() }
        state.onInputConnected = { pads.reconnected() }
        state.onKeyboard = ::autoKeyboard
        // L'image refusée par l'encodeur de l'ordinateur : son plafond, gardé avec lui (docs/profil-auto.md).
        state.onAdapted = ::adapted
        state.onEncoderCeiling = { mbps -> saveSettings { it.copy(encoderMax = mbps) } }
        start()
        observe()
    }

    // MARK: - Mode de la session et écran

    /** Caler l'écran (HDMI) sur la session, et le mode jeu du téléviseur (ALLM). */
    private fun applyDisplay() {
        val screen = Screen.of(screenDisplay ?: return)
        val (w, h, r) = sessionMode
        val set = host.settings
        val attrs = window.attributes
        val target: ScreenMode? = when {
            set.matchDisplay && tv -> screen.modeFor(w, h, r) ?: screen.modes.filter { it.refresh == r && it.width >= w && it.height >= h }.minByOrNull { it.width * it.height }
            // Téléphone, tablette : même définition, la fréquence de la session (120 Hz).
            else -> screen.modes.firstOrNull { it.width == screen.current.width && it.height == screen.current.height && it.refresh == r }
        }
        if (target != null) attrs.preferredDisplayModeId = target.id
        attrs.preferredRefreshRate = r.toFloat()
        window.attributes = attrs
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R && set.gameMode && screen.minimalPostProcessing) window.setPreferMinimalPostProcessing(true)
        refresh = target?.refresh ?: r
    }

    /**
     * Les réglages de la session : le plan du cœur (`plan::plan` : profil, format, débit, transport, résultat du test
     * d'Auto, « Débit adaptatif », plafond de l'encodeur, « Passer en HEVC ») pour l'écran de la session, puis le choix
     * « HDR » de cet ordinateur (le cœur ne s'en sert que sur un écran HDR, quand la Station le propose) et le câble
     * (« Auto » de Max prend PyroWave quand l'ordinateur le propose, le profil Auto quand son test l'a choisi :
     * `profile::pyrowave_format` ; jamais après « Passer en HEVC »).
     */
    private fun settingsJson(profile: Profile): JSONObject =
        SessionMode.plan(host, app.decoders, sessionMode, profile, hevcInstead).settings
            .put("hdr", Hdr.wanted(host))
            .put("wired", PyroWave.wired(this) && !hevcInstead)

    /** Ce que le cœur doit savoir du HDR de cet écran : `screen_hdr`, ses valeurs, ce que le décodeur lit. */
    private fun JSONObject.putHdr(): JSONObject {
        put("screen_hdr", hdrScreen.hdr)
        if (hdrScreen.hdr) hdrScreen.luminance?.let { put("screen_luminance", it.json()) }
        return put("capabilities", Hdr.capabilities(host, app.decoders))
    }

    /**
     * « HDR » de la barre et du menu : rien pour un invité (son HDR suit son écran) ; l'ami d'un prêt l'a comme un hôte
     * (la Station a préparé l'écran du prêt) ; l'hôte d'après l'info de l'ordinateur, dès qu'elle est lue.
     */
    private fun updateHdrState() {
        ui.hdrState = when {
            guest != null -> HdrState.HIDDEN
            loan != null -> Hdr.state(host, LENT_HDR, app.decoders, hdrScreen)
            else -> hdrInfo?.let { Hdr.state(host, it, app.decoders, hdrScreen) } ?: HdrState.HIDDEN
        }
    }

    /** Session d'hôte sur un écran HDR : l'info de l'ordinateur, pour la puce de la barre. */
    private fun refreshHdr() {
        if (!hostSession || !hdrScreen.hdr) return
        lifecycleScope.launch {
            val info = (console().use { it.info() } as? Reply.Ok)?.value ?: return@launch
            hdrInfo = info
            updateHdrState()
        }
    }

    /**
     * L'écran de l'appareil gagne ou perd le HDR en session (téléviseur qui coupe le HDR, autre sortie HDMI) : le cœur
     * fait repasser l'image en SDR, puis en HDR, sans message ; la barre suit.
     */
    private fun watchHdr() {
        val d = screenDisplay ?: return
        hdrWatch?.close()
        hdrWatch = HdrScreen.watch(this, d.displayId, hdrScreen) { now ->
            val was = hdrScreen
            hdrScreen = now
            android.util.Log.i("KyberNow", "HDR : écran de l'appareil ${if (now.hdr) "HDR" else "SDR"}")
            if (handle != 0L) Native.sessionScreenHdrChanged(handle, now.hdr, now.luminance?.json()?.toString())
            if (now.hdr && !was.hdr && hdrInfo == null) refreshHdr()
            updateHdrState()
        }
    }

    /**
     * Mode bureau : la fenêtre passe sur un autre écran sans recréer l'activité (`density`, `screenSize` déclarés). Le
     * mode préféré visait l'ancien écran, la fréquence et le suivi du HDR aussi : tout est refait pour le nouveau, et la
     * surface redonnée au cœur avec sa fréquence (AND-12).
     */
    private fun watchDisplay() {
        displayId = screenDisplay?.displayId ?: -1
        val dm = getSystemService(android.hardware.display.DisplayManager::class.java) ?: return
        val l = object : android.hardware.display.DisplayManager.DisplayListener {
            override fun onDisplayAdded(id: Int) = checkDisplay()
            override fun onDisplayRemoved(id: Int) = checkDisplay()
            override fun onDisplayChanged(id: Int) = checkDisplay()
        }
        dm.registerDisplayListener(l, main)
        displayWatch = l
    }

    override fun onConfigurationChanged(newConfig: android.content.res.Configuration) {
        super.onConfigurationChanged(newConfig)
        checkDisplay()
    }

    private fun checkDisplay() {
        if (!::state.isInitialized || handle == 0L) return
        val d = screenDisplay ?: return
        // La sortie d'un boîtier a pu changer de définition : l'image y couvre d'autres pixels.
        state.videoSize.value?.let { (w, h) -> fitSurface(w, h) }
        if (d.displayId == displayId) return
        displayId = d.displayId
        android.util.Log.i("KyberNow", "écran : fenêtre passée sur l'écran ${d.displayId}")
        applyDisplay()
        val now = HdrScreen.of(d)
        if (now != hdrScreen) {
            hdrScreen = now
            Native.sessionScreenHdrChanged(handle, now.hdr, now.luminance?.json()?.toString())
            updateHdrState()
        }
        watchHdr()
        val holder = surfaceView.holder
        if (holder.surface?.isValid == true) surfaceCreated(holder)
    }

    private fun audioChannels(): Int = when (host.settings.audio) {
        "computer" -> 0
        "stereo" -> 2
        "5.1" -> 6
        "7.1" -> 8
        else -> AudioOutput.current(this).let { if (it.hdmi && it.maxChannels >= 8) 8 else if (it.hdmi && it.maxChannels >= 6) 6 else 2 }
    }

    private fun start() {
        // Sans écran (fenêtre pas encore posée) : pas d'écran noir sans issue, on revient à l'accueil (AND-24).
        val screen = Screen.of(screenDisplay ?: run { finishSession(); return })
        hdrScreen = HdrScreen.of(screenDisplay)
        val g = guest
        // Le même calcul que l'accueil (« Écran de … »). Un invité reçoit l'écran du partage, tel que la Station le donne.
        val l = loan
        sessionMode = if (g != null && g.width > 0 && g.height > 0) Triple(g.width, g.height, if (g.refresh > 0) g.refresh.coerceIn(24, 240) else 60)
        // Un emprunt reçoit l'écran virtuel que la Station a fait à la taille de l'appareil.
        else if (l != null && l.width > 0 && l.height > 0) Triple(l.width, l.height, if (l.refresh > 0) l.refresh.coerceIn(24, 240) else 60)
        else SessionMode.plan(host, app.decoders, screen, ui.profile).mode
        val settings = settingsJson(ui.profile)
        applyDisplay()
        val (w, h, r) = sessionMode
        val device = JSONObject(app.device.json())
        val params = if (g != null) {
            // Pas de compte, pas de mode ni d'écran virtuel : le cœur ouvre la session avec la réponse de « Rejoindre »
            // (jeton, empreinte de Kyber, écran, rôle, image) et, d'après ce que l'appareil décode, demande à Kyber le
            // format de l'hôte s'il est lu, sinon un format lu (une image à part) : le format ne refuse plus personne.
            val d = app.decoders
            JSONObject()
                .put("console_host", g.target.host)
                .put("console_port", g.target.port)
                .put("console_fingerprint", g.target.fingerprint ?: JSONObject.NULL)
                .put("device", device)
                .put("audio_channels", audioChannels())
                .put("virtual_display", false)
                .put("settings", settings)
                .put("auto_reconnect", host.settings.reconnect)
                .put("gamepad_xbox360", host.settings.xbox360).put("pad_view", host.settings.padView)
                .put("clipboard", false)
                .put("combo", host.settings.combo)
                .put("warns_idle", true)
                .put("recovery", JSONObject().put("watch_image", true))
                .put("guest", JSONObject().put("joined", g.joined).put("capabilities", JSONObject().put("hevc", d.hevc != null).put("hevc444", d.hevc444).put("av1", d.av1 != null).put("hdr", Hdr.decodes(host, d)).put("pyrowave", PyroWave.decodes)))
                // Un invité à écran HDR reçoit le HDR quand l'hôte est en HDR (sinon une image à part en SDR).
                .putHdr()
        } else if (l != null) {
            // Pas de compte, pas de mode ni d'écran virtuel à demander : le cœur ouvre la session avec la réponse de
            // « Emprunter » (jeton de Kyber renouvelé par le signe de vie du prêt, écran, route par le relais s'il y est
            // passé). Jamais le presse-papiers, jamais de redémarrage de la Station.
            JSONObject()
                .put("console_host", l.target.host)
                .put("console_port", l.target.port)
                .put("console_fingerprint", l.target.fingerprint ?: JSONObject.NULL)
                .put("device", device)
                .put("audio_channels", audioChannels())
                .put("virtual_display", false)
                .put("settings", settings)
                .put("auto_reconnect", host.settings.reconnect)
                .put("gamepad_xbox360", host.settings.xbox360).put("pad_view", host.settings.padView)
                .put("clipboard", false)
                .put("combo", host.settings.combo)
                .put("warns_idle", true)
                .put("recovery", JSONObject().put("watch_image", true).put("restart_station", false))
                .put("borrower", JSONObject().put("borrowed", l.borrowed))
                .putHdr()
        } else JSONObject()
            .put("console_host", host.address)
            .put("console_port", host.port)
            .put("user", host.user)
            .put("password", app.hosts.password(host.id) ?: "")
            .put("console_fingerprint", host.fingerprint ?: JSONObject.NULL)
            .put("device", device)
            .put("mode", JSONObject().put("width", w).put("height", h).put("refresh", r))
            .put("audio_channels", audioChannels())
            .put("virtual_display", host.virtualDisplay && host.settings.virtualDisplay)
            .put("settings", settings)
            .put("auto_reconnect", host.settings.reconnect)
            .put("gamepad_xbox360", host.settings.xbox360).put("pad_view", host.settings.padView)
            .put("clipboard", host.settings.clipboard && !tv)
            .put("direct", host.settings.direct)
            .put("combo", host.settings.combo)
                .put("warns_idle", true)
            // Face à une Station Mac : « Ctrl agit comme ⌘ » (allumé tant qu'on ne l'a pas éteint ; la règle est au cœur).
            .put("control_as_command", Native.controlAsCommand(host.settings.ctrlCommandCode, host.os ?: ""))
            // La caméra de l'appareil (docs/webcam.md) : demandée à l'ordinateur si l'appareil en a une (pas un téléviseur).
            .put("sends_camera", !tv && CameraSender.available(this))
            // Le clavier de l'écran sur un champ de texte de l'ordinateur (docs/clavier-automatique.md) : pas au téléviseur.
            .put("opens_keyboard", ui.autoKeyboard)
            // Micro (`MicUi` du cœur) : le choix retenu au départ (sans avis à l'arrivée), le nom de l'ordinateur de l'avis
            // « Micro envoyé à {nom}. » et le raccourci de l'infobulle.
            .put("microphone", ui.micChoice)
            .put("computer_name", state.computerName)
            .put("mic_shortcut", getString(R.string.mic_shortcut))
            // Le titre choisi à l'accueil s'ouvre à la place de l'app du début ; une reprise ne le rouvre pas (le cœur).
            .putOpt("title", intent.getStringExtra(EXTRA_TITLE))
            // « Continuer sur… », « Reprendre ici » : la même session d'hôte, qui commence par l'image de l'autre appareil (le cœur).
            .putOpt("near", passage?.json)
            .put("recovery", JSONObject().put("watch_image", true).put("fallback_bitrate", 150_000_000))
            .putHdr()
        // Hors de chez soi : « Auto », le réseau d'abord (Admin répond en 1,5 s), le relais de l'ordinateur sinon, Admin
        // épinglé sur l'empreinte connue (docs/relais.md). Sans relais connu, ou avec `KYBERNOW_RELAY=off` : sur le réseau.
        if (hostSession && !host.fromAccount && !Relays.off) host.relayRoute?.let { params.put("route", "auto").put("relay", JSONObject(it)) }
        // Un ordinateur venu d'un compte KyberNow (docs/comptes.md) : sans identifiant ni mot de passe, le compte entier et la
        // Station (le cœur demande le jeton d'accès au relais), Admin épinglé ; « Auto » s'il est vu sur le réseau, sinon par
        // le relais. Ni l'un ni l'autre (compte oublié entre-temps, aucune route) : pas de session.
        if (hostSession && host.fromAccount && !app.accounts.putSession(host, params)) {
            finish()
            return
        }
        handle = Native.sessionStart(params.toString(), null, state, refresh)
        if (handle != 0L) { watchLink(); watchPower() }
        // Un clavier physique : rien à ouvrir, tant qu'il est là.
        if (handle != 0L && ui.autoKeyboard) lifecycleScope.launch {
            snapshotFlow { ui.keyboardPlugged }.collect { Native.sessionSetAutoKeyboard(handle, !it) }
        }
        // La caméra proposée : son réglage apparaît dans les réglages de l'ordinateur (pas pour un emprunt ni un invité).
        if (handle != 0L && hostSession) lifecycleScope.launch { state.cameraOffered.collect { if (it) cameraSeen() } }
        if (handle == 0L) {
            // Un invité que la Station a déjà accepté repart tout de suite (sinon elle l'attend 20 s sans signe de vie).
            g?.let(Share::leave)
            finish()
            return
        }
        updateColours()
        updateHdrState()
        refreshHdr()
        watchHdr()
        watchDisplay()
        // « Stylet : Pression / Souris » de cet ordinateur (« Pression » pour un invité ou un emprunt) : dit au cœur juste
        // après le départ, qui le garde pour chaque chaîne d'entrées de la session.
        Native.sessionSetPenMode(handle, host.settings.pen)
        // Micro retenu allumé pour cet ordinateur : dit au cœur juste après le départ ; l'autorisation perdue entre-temps
        // (« Seulement cette fois ») est redemandée, sans avis à l'arrivée.
        if (ui.micChoice) {
            if (MicPrefs.granted(this)) Native.sessionSetMicrophone(handle, true) else micAsk.launch(Manifest.permission.RECORD_AUDIO)
        }
    }

    // MARK: - Micro (docs/micro.md)

    override fun setMicrophone(on: Boolean) {
        if (!ui.micShown) return
        // L'ordinateur ne le prend pas : au toucher, la raison en avis.
        ui.mic.reason?.let { state.show(Capsule.MicNotice(it), 6000); return }
        if (on && !MicPrefs.granted(this)) {
            micAsk.launch(Manifest.permission.RECORD_AUDIO)
            return
        }
        applyMic(on)
    }

    /** Le choix gardé pour cet ordinateur (pour la session chez un invité ou un emprunt) et dit au cœur. */
    private fun applyMic(on: Boolean) {
        ui.micChoice = on
        saveSettings { it.copy(microphone = on) }
        if (handle != 0L) Native.sessionSetMicrophone(handle, on)
    }

    // MARK: - Stylet (docs/link-ui.md, « Stylet »)

    /** La tuile « Stylet » : bascule, sans avis (le sous-titre le dit). */
    override fun togglePen() = setPen(PenMode.toggled(host.settings.pen), notice = false)

    /**
     * « Stylet : Pression / Souris » choisi (tuile, raccourci Ctrl+Alt+Maj+P) : gardé pour cet ordinateur (pour la
     * session chez un invité ou un emprunt), dit au cœur ; le raccourci a son avis bref, écrit par le cœur.
     */
    private fun setPen(mode: String, notice: Boolean) {
        saveSettings { it.copy(pen = mode) }
        if (handle != 0L) Native.sessionSetPenMode(handle, mode)
        refreshPen()
        if (notice) Core.penNotice(mode).takeIf { it.isNotEmpty() }?.let { state.show(Capsule.PenNotice(it)) }
    }

    /** La tuile « Stylet » telle que le cœur la donne maintenant (un stylet a pu servir, l'ordinateur l'annoncer). */
    private fun refreshPen() {
        val h = handle
        if (h != 0L) ui.pen = PenChoice.parse(Native.sessionPenChoice(h, PenMode.deviceHasPen()))
    }

    /** Ce que dit le cœur : capter ou non. */
    private fun onMic(m: Mic) {
        ui.mic = m
        if (m.capturing && MicPrefs.granted(this)) micCapture.start() else micCapture.stop()
    }

    private fun observe() {
        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.CREATED) {
                launch { state.videoSize.collect { it?.let { (w, h) -> fitSurface(w, h) } } }
                launch {
                    state.phase.combine(state.stationRestarting) { p, r -> p to r }.collect { (p, restarting) ->
                        if (restarting) problems.restarted = true
                        when {
                            p == Phase.STREAMING -> stage.enter {
                                ui.passageDone = true
                                WindowInsetsControllerCompat(window, window.decorView).hide(WindowInsetsCompat.Type.systemBars())
                                // Le téléphone tourne avec la main, verrou de rotation ou pas : une image d'ordinateur se regarde couchée.
                                if (app.form == FormFactor.PHONE) requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_FULL_SENSOR
                                surfaceView.requestFocus()
                            }
                            restarting -> stage.at(CrystalSteps.Stage.Restarting)
                            p == Phase.PREPARING -> stage.at(CrystalSteps.Stage.Preparing)
                            p == Phase.CONNECTING -> stage.at(CrystalSteps.Stage.Connecting)
                            p == Phase.FIRST_IMAGES -> stage.at(CrystalSteps.Stage.FirstImages)
                        }
                    }
                }
                if (!tv) launch { grip.follow(ui) }
                ui.near?.let { near -> launch { followNear(near) } }
                if (hostSession) launch { followPeers() }
                launch { app.gamepads.vibrates.collect { ui.vibrates = it } }
                if (ui.micShown) launch { state.mic.collect { onMic(it) } }
                launch { state.mic.collect { app.sounds.microphone(state, it.lit) } }
                // Avant que la sortie ne s'ouvre, ce qui est demandé.
                if (tv) launch { state.audioOutput.collect { app.sounds.wide(state, (it?.first ?: audioChannels()) > 2) } }
                launch { state.recording.collect { if (it?.active == true && clapping > android.os.SystemClock.uptimeMillis()) { clapping = 0; app.sounds.play(UiSound.CLAP) } } }
                launch {
                    state.ended.collect { e ->
                        if (e == null) return@collect
                        saveLast()
                        // L'ordinateur rendu (« Rendre l'ordinateur », ou depuis le lanceur) : « Vous avez rendu
                        // l'ordinateur. » et « Fermer » sur la carte de fin, plutôt qu'une fermeture sans un mot.
                        if (gaveBack()) {
                            ui.leaving = false
                            failed(e)
                            return@collect
                        }
                        when {
                            quitting -> leave()
                            state.moved != null -> moved(e)
                            // Finie sans un mot, sans qu'on l'ait quittée d'ici : jamais un retour muet à l'accueil.
                            e.error == null && loan != null && state.firstImageAt.get() != 0L && state.lendEnd == null -> failed(e)
                            e.error == null && hostSession && state.firstImageAt.get() != 0L && state.idleEnd == null -> endedElsewhere(e)
                            e.error == null -> leave()
                            else -> failed(e)
                        }
                    }
                }
                launch {
                    combine(state.pointer, state.display) { p, _ -> p }.collect { p ->
                        placePointer(p)
                        updateMouseMode()
                    }
                }
                launch { state.pointerShape.collect { it?.let { (b, hot) -> pointerView.setShape(b, hot.first, hot.second) } } }
                launch { state.gameFullscreen.collect { updateMouseMode() } }
                launch { state.display.collect { d -> d?.let { pads.mouse.hostWidth = it.width.toDouble(); remote.hostWidth = it.width.toDouble() } } }
                launch {
                    app.gamepads.pads.collectLatest {
                        // Une manette branchée en cours de session : annoncée à l'ordinateur et dans une capsule
                        // (pas la manette à l'écran : on vient de l'afficher soi-même).
                        val added = pads.sync()
                        // « Raccourcis » dans la barre au toucher : avec une manette branchée (pas celle de l'écran).
                        shortcuts.setPads(it.any { p -> !p.onScreen })
                        // L'ordinateur ne crée pas de manettes : l'avis, une fois (la première branchée), à la place de « branchée ».
                        if (padsNotice.due(state.firstImageAt.get() > 0, it.size)) state.show(Capsule.PadsUnavailable)
                        // Un invité sans les manettes n'en envoie pas : sa manette n'est annoncée à personne, pas de capsule.
                        else if (state.firstImageAt.get() > 0 && padsAllowed() && host.gamepads) added.firstOrNull { !it.onScreen }?.let { p -> state.show(Capsule.GamepadConnected(p.name, p.slot, p.motors)) }
                    }
                }
                launch {
                    // L'image arrive avec une manette déjà branchée : l'avis des manettes indisponibles.
                    state.phase.collect { p ->
                        if (p == Phase.STREAMING && padsNotice.due(true, app.gamepads.pads.value.size)) state.show(Capsule.PadsUnavailable)
                    }
                }
                if (hostSession) launch {
                    // « Stylet » changé ailleurs pendant la session (réglages synchronisés reçus) : tout de suite.
                    app.hosts.hosts.map { l -> l.firstOrNull { it.id == host.id }?.settings?.pen }.distinctUntilChanged().collect { pen ->
                        if (pen != null && pen != host.settings.pen) {
                            host = host.copy(settings = host.settings.copy(pen = pen))
                            if (handle != 0L) Native.sessionSetPenMode(handle, pen)
                            refreshPen()
                        }
                    }
                }
                if (hostSession) launch {
                    // « Ctrl agit comme ⌘ » changé dans les réglages pendant la session : tout de suite.
                    app.hosts.hosts.map { l -> l.firstOrNull { it.id == host.id }?.settings?.ctrlCommandCode }.distinctUntilChanged().collect { code ->
                        if (code != null && handle != 0L) Native.inputSetControlAsCommand(handle, Native.controlAsCommand(code, host.os ?: ""))
                    }
                }
                launch {
                    ui.followOverlay { visible -> overlay.visibility = if (visible && !left && !gone) View.VISIBLE else View.GONE }
                }
                if (ui.watch?.screens?.isNotEmpty() == true) launch {
                    // Qui regarde : l'écran regardé, relu chaque seconde (il suit aussi le choix d'un autre spectateur).
                    state.second.collect { val h = handle; if (h != 0L) Native.sessionWatchDisplay(h).toInt().takeIf { it != 0 }?.let { state.watchDisplay.value = it } }
                }
                launch {
                    // Invité : ce que son rôle permet change en cours de partage. Un droit retiré relâche ce qui était tenu
                    // (le cœur le fait de son côté ; ici, ce que l'interface montre).
                    state.shareRole.collect { role -> if (guest != null) applyShareRole(role) }
                }
                launch {
                    // Hôte : ce que « Partager » et « Prêter l'ordinateur… » peuvent faire avec cet ordinateur, relu à chaque
                    // ouverture de la barre ou du menu.
                    snapshotFlow { ui.barOpen || ui.menuOpen }.collect { open -> if (open && hostSession) refreshShareAvailability(); if (open) ui.mousePlugged = !tv && InputDevice.getDeviceIds().any { InputDevice.getDevice(it)?.let { d -> !d.isVirtual && d.supportsSource(InputDevice.SOURCE_MOUSE) } == true } }
                }
                launch {
                    // « Partager » ouvert : ce qui est en cours sur l'ordinateur, relu (un partage ou un code créé ailleurs).
                    snapshotFlow { ui.panel == Panel.SHARE }.collect { open -> if (open && hostSession) { if (ui.shareUsable) refreshShare(); if (ui.lendUsable) refreshLend() } }
                }
                launch {
                    // La tuile « Stylet » : relue à chaque ouverture de la barre ou du menu (un stylet a pu servir depuis).
                    snapshotFlow { ui.barOpen || ui.menuOpen }.collect { open -> if (open) refreshPen() }
                }
                launch {
                    // L'image est là (fin de l'écran de connexion) : l'avis des raccourcis, une fois par session.
                    snapshotFlow { ui.passageDone }.collect { done -> if (done && state.ended.value == null) arrival() }
                }
                launch {
                    // Un panneau, une question ou une coupure prend les touches : ce qui était tenu est relâché chez
                    // l'ordinateur (son relâchement ne partirait plus), et la manette revient une fois tout refermé.
                    snapshotFlow { ui.anythingModal() }.combine(combine(state.capsule, state.idle) { c, i -> c is Capsule.Reconnecting && ui.passageDone || tv && i?.visible == true }) { open, asked -> open || asked }.distinctUntilChanged().collect { open ->
                        if (open) {
                            if (handle != 0L) Native.inputReleaseAll(handle)
                            if (!pads.captured) { padDowns.clear(); pads.capture(); panelCaptured = true }
                        } else if (panelCaptured) {
                            panelCaptured = false
                            if (!quitting && !ui.padBar) { padDowns.clear(); pads.release(); focusPicture() }
                        }
                    }
                }
                launch {
                    // Une coupure, « Vous êtes toujours là ? » : la question passe devant les réglages.
                    combine(state.capsule, state.idle) { c, i -> c is Capsule.Reconnecting || i?.visible == true }.collect { if (it) closeSettings() }
                }
                launch {
                    // Un avis lu par-dessus les réglages ouvre son panneau (« Voir pourquoi ») : il prend leur place.
                    snapshotFlow { ui.settingsOpen && (ui.menuOpen || ui.barOpen) }.collect { if (it) closeSettings() }
                }
                launch {
                    // La liste des raccourcis se ferme, quelle que soit la façon : la manette qu'elle avait prise revient
                    // à l'ordinateur (ouverte par-dessus la barre ou le menu, elle leur revient).
                    snapshotFlow { ui.shortcutsOpen }.collect { open ->
                        if (!open && shortcutsCaptured) {
                            shortcutsCaptured = false
                            if (!quitting && !ui.anythingModal() && !ui.padBar) {
                                padDowns.clear()
                                pads.release()
                                if (!ui.keyboardOpen) surfaceView.requestFocus()
                            }
                        }
                    }
                }
                launch {
                    // La barre se ferme, quelle que soit la façon (B, la croix, le clavier de l'écran) :
                    // la manette qui la pilotait revient à l'ordinateur.
                    snapshotFlow { ui.barOpen }.collect { open ->
                        if (!open && ui.padBar) {
                            ui.padBar = false
                            // « Tous les réglages » ouverts de la barre : la manette les pilote à son tour.
                            if (!quitting && !ui.settingsOpen) {
                                padDowns.clear()
                                pads.release()
                                // Le clavier de l'écran (ouvert depuis la barre) garde son champ.
                                if (!ui.keyboardOpen) surfaceView.requestFocus()
                            }
                        }
                    }
                }
            }
        }
        app.gamepads.start()
    }

    /**
     * À l'arrivée de l'image (docs/link-ui.md, « Les trois premières sessions d'un ordinateur ») : où est le menu, les trois
     * premières fois de cet ordinateur, au toucher ; ensuite, et pour un invité, un ami, une manette ou une télé, le rappel des
     * raccourcis. Jamais les deux. Par le relais, l'avis du relais passe d'abord.
     */
    private fun arrival() {
        val relay = state.route.value?.viaRelay == true
        if (relay) state.show(Capsule.ByRelay, 6000)
        val p = getSharedPreferences("session", MODE_PRIVATE)
        val key = HostStore.MENU_SHOWN + host.id
        val n = p.getInt(key, 0)
        if (tv || !hostSession || ui.padPlugged || n >= 3) return shortcuts.remind()
        p.edit().putInt(key, n + 1).apply()
        main.postDelayed({ if (state.capsule.value == null && state.ended.value == null && !ui.barOpen) state.show(Capsule.WhereMenu, 5000) }, if (relay) 6200L else 0L)
    }

    /** Les appareils proches : la demande d'un autre appareil en avis, et le pointeur qui passe sur l'écran ajouté. */
    private suspend fun followNear(near: fr.leslignesclaires.kybernow.session.bar.SessionNear) = coroutineScope {
        launch { near.center.request.collect { ui.nearAsks = near.request(it) != null || near.center.leaving.value[host.id] != null } }
        launch { near.center.leaving.collect { ui.nearAsks = near.request(near.center.request.value) != null || it[host.id] != null } }
        launch {
            near.center.events.collect { e ->
                when (e) {
                    is NearCenter.Event.Problem -> { near.problem = e.text; if (gone && !left) toast(e.text) }
                    is NearCenter.Event.Ending -> if (gone) { if (!left) toast(e.text) } else if (near.adding) near.problem = e.text else if (e.computer == host.id && ui.passageDone && state.ended.value == null) state.show(Capsule.NearNotice(e.text), 6000)
                    is NearCenter.Event.Kept -> Texts.of(this@SessionActivity).link("titles.request.acquis", "n" to e.who).let { if (gone) toast(it) else if (ui.passageDone && state.ended.value == null) state.show(Capsule.NearNotice(it), 6000) }
                    // Seule la page d'un départ reçoit encore (refermée, c'est à l'accueil) ; en session, l'ordinateur reprend tout de suite ce qui arrive trop tard.
                    is NearCenter.Event.Open -> if (!(gone && left) && e.claim()) { if (gone) { app.handOverDisplay(e.opened); leave(then = Handovers.Then.NEAR) } else near.center.end(e.opened.computerId, e.opened.id) }
                    else -> {}
                }
            }
        }
        launch { near.center.extras.map { it[host.id]?.display ?: 0 }.distinctUntilChanged().collect { if (handle != 0L) NearNative.sessionExtra(handle, it) } }
    }

    /** L'image garde son format, centrée (bandes d'encre). */
    private fun fitSurface(vw: Int, vh: Int) {
        SessionSurface.fit(surfaceView, vw, vh)?.let { r ->
            stage.video(r.left, r.top, r.width(), r.height())
            val (w, h) = Upscaling.pixels(r.width(), r.height(), screenDisplay)
            if (handle != 0L) Native.sessionSetPicture(handle, w, h)
        }
        // L'image a bougé (rotation, fenêtre) : le pointeur la suit sans attendre un geste.
        surfaceView.post { if (!left) placePointer(state.pointer.value) }
    }

    // MARK: - Agrandir l'image (docs/agrandissement.md)

    /** Un invité, un ami, ou un téléviseur, qui agrandit lui-même : éteint, et rien ne s'en montre. */
    private val upscales by lazy { hostSession && !Upscaling.television(this, screenDisplay) }
    private var power: Upscaling.Power? = null

    /** Le réglage de l'ordinateur, au départ et à chaque changement ; [again] : la personne vient de l'allumer. */
    private fun applyUpscale(again: Boolean = false) {
        if (handle == 0L || !upscales) return
        val set = host.settings
        Native.sessionSetUpscale(handle, Upscaling.choice(set.upscale), ui.profile.id, set.sharpness, power?.onBattery == true, again)
        state.upscale.value = state.readUpscale?.invoke()
    }

    /** Branché ou débranché en pleine session. */
    private fun watchPower() {
        if (!upscales) return
        state.readUpscale = { handle.takeIf { it != 0L }?.let { Upscaling.View.parse(Native.sessionUpscale(it)) } }
        power = Upscaling.Power(this) { applyUpscale() }
        applyUpscale()
        Upscaling.live = Upscaling.Live(host.id, state.upscale) { applyUpscale(again = true) }
    }

    // MARK: - Surface

    override fun surfaceCreated(holder: SurfaceHolder) {
        val s = holder.surface
        SessionSurface.frameRate(s, refresh)
        Native.sessionSetSurface(handle, s, refresh)
        PadTimes.readAtOnce(surfaceView, mouse = relative)
        focusPicture()
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {}

    /** Le focus va à l'image quand elle est seule à l'écran ; les étapes, une page ou un menu gardent le leur. */
    private fun focusPicture() {
        if (stage.done && !ui.covering) surfaceView.requestFocus()
    }

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        Native.sessionSetSurface(handle, null, 0)
    }

    // MARK: - Cycle de vie

    override fun onPause() {
        super.onPause()
        // En arrière-plan, Android coupe la caméra : l'ordinateur garde la dernière image.
        if (state.cameraState.value != 0 && handle != 0L) {
            Native.cameraPause(handle)
            camera.close()
            state.cameraState.value = 3
        }
        // Les relâchements qui suivent ne nous parviendraient pas : tout est relâché.
        ui.pad.releaseAll()
        haptics.stop()
        state.rumbleGate.close()
        vsync.stop()
        pads.setAway(true)
        if (handle != 0L) Native.sessionSetBackground(handle, true)
        pads.mouse.stop()
        wifi.release()
        KeyCapture.set(this, false)
    }

    /**
     * Mode bureau (fenêtres libres) : une fenêtre qui perd le focus reste « resumed », `onPause` n'est pas appelé
     * (AND-05). Les relâchements qui suivent iront à l'autre fenêtre : tout est relâché ici, et Android a retiré la
     * capture du pointeur, qu'on oublie aussi (sinon elle n'était jamais redemandée). Au retour du focus, la souris
     * reprend son mode (capturée si le jeu le veut).
     */
    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (!::ui.isInitialized || !::haptics.isInitialized || !::stylus.isInitialized) return
        // La touche ⊞ et Alt+Tab pour l'ordinateur tant que la session a le focus, rendues au système sinon (KeyCapture).
        KeyCapture.set(this, hasFocus)
        if (!hasFocus) {
            ui.pad.releaseAll()
            haptics.stop()
            state.rumbleGate.close()
            touch.cancel()
            stylus.cancel()
            pads.mouse.stop()
            pads.setAway(true)
            if (handle != 0L) Native.inputReleaseAll(handle)
            pointerCaptureLost()
        } else {
            state.rumbleGate.open()
            pads.setAway(false)
            focusPicture()
            updateMouseMode()
        }
    }

    /** Android a retiré la capture (focus perdu, autre app, geste du système) : la souris repasse en absolu. */
    override fun onPointerCaptureChanged(hasCapture: Boolean) {
        super.onPointerCaptureChanged(hasCapture)
        if (!hasCapture && ::ui.isInitialized) pointerCaptureLost()
    }

    private fun pointerCaptureLost() {
        if (!relative) return
        relative = false
        if (handle != 0L) Native.inputSetRelative(handle, false)
    }

    override fun onResume() {
        super.onResume()
        // Au retour : la caméra repart (une image clé), sans geste.
        if (::state.isInitialized && state.cameraState.value == 3) {
            camera.open(cameraChoice(), host.settings.camera1080)
            state.cameraState.value = 2
        }
        if (handle != 0L) Native.sessionSetBackground(handle, false)
        if (!::state.isInitialized) return
        wifi.acquire()
        vsync.start()
        if (hasWindowFocus()) {
            state.rumbleGate.open()
            pads.setAway(false)
        }
    }

    /** L'app cachée ou l'appareil verrouillé avant que la session ne soit ici : rien ne s'ouvre, et elle reste où elle est. */
    override fun onStop() {
        super.onStop()
        if (::state.isInitialized && state.arriving && !isFinishing && !isChangingConfigurations) quit(atOnce = true)
    }

    override fun onDestroy() {
        super.onDestroy()
        // Rien n'a commencé : l'ordinateur reprend ce qu'il avait ouvert pour cet appareil.
        if (handle == 0L) passage?.let { app.near.center.end(it.computerId, it.id) }
        if (::state.isInitialized) { app.sounds.microphone(state, false); app.sounds.wide(state, false) }
        over()
        wifi.release()
        // `onCreate` s'arrête avant de construire quoi que ce soit quand la remise d'un invité est perdue (processus ou
        // activité recréés : les jetons ne se gardent pas) ou que l'ordinateur n'existe plus : `onDestroy` suit aussitôt.
        if (!::state.isInitialized) return
        if (::haptics.isInitialized) haptics.stop()
        if (::shortcuts.isInitialized) shortcuts.stop()
        hdrWatch?.close()
        hdrWatch = null
        displayWatch?.let { getSystemService(android.hardware.display.DisplayManager::class.java)?.unregisterDisplayListener(it) }
        displayWatch = null
        if (::ui.isInitialized && ui.micShown) micCapture.stop()
        power?.let {
            it.close()
            if (Upscaling.live?.view === state.upscale) Upscaling.live = null
        }
        power = null
        linkWatch?.let { runCatching { getSystemService(android.net.ConnectivityManager::class.java).unregisterNetworkCallback(it) } }
        linkWatch = null
        // La manette à l'écran n'existe qu'en session : sa place se libère.
        app.gamepads.setOnScreen(false)
        state.padExtras?.close()
        state.padExtras = null
        pads.extras = null
        state.rumbleGate.close()
        vsync.stop()
        app.gamepads.rumbleOn = true
        app.gamepads.onRumbleWritten = {}
        app.gamepads.onScreenRumble = null
        app.gamepads.stop()
        cameraPoll.removeCallbacksAndMessages(null)
        camera.release()
        state.close()
        if (::stage.isInitialized) stage.release()
        val h = handle
        handle = 0L
        if (h != 0L) Thread({ Native.sessionFree(h) }, "kybernow-fin").start()
    }

    // MARK: - Fin

    override fun quit() = quit(state.arriving)

    /** [atOnce] : la session d'un autre appareil n'est pas encore ici ; lu une fois, avant tout le reste. */
    private fun quit(atOnce: Boolean) {
        // « Fermer » sur la carte de l'ordinateur rendu (la session a déjà fini).
        if (quitting) {
            if (state.ended.value != null) leave()
            return
        }
        quitting = true
        going = ui.next
        ui.menuOpen = false
        ui.barOpen = false
        ui.shortcuts = null
        ui.shareOpen = false
        ui.lendOpen = false
        ui.giveBackConfirm = false
        ui.qualityOpen = false
        ui.typing = false
        ui.statsOpen = false
        ui.pad.releaseAll()
        pads.capture()
        val h = handle
        if (h == 0L || state.ended.value != null) {
            leave()
            return
        }
        ui.leaving = true
        // Jamais entré dans l'image, ou pas encore chez soi : rien à garder ni à attendre.
        val now = atOnce || state.firstImageAt.get() == 0L
        if (!now) saveLast()
        // Un invité (ou un emprunt) ne garde pas d'image : elle n'appartient à aucun ordinateur de l'appareil. Fermer un
        // emprunt ne rend pas l'ordinateur : l'ami peut y revenir pendant 15 min.
        // L'image se referme aussitôt dans le bloc ; l'ordinateur remet son écran et son son pendant ce temps, et la session
        // finit en arrière-plan (onDestroy).
        endSession(now, { Native.sessionStop(h) }, ::captureLastImage) { b -> leave(b) }
    }

    /** Le retour à l'accueil : la dernière image se referme dans le bloc. [then] : ce que l'accueil fera ensuite. */
    /** « Sur {ordinateur} », sous le titre qui s'ouvre. */
    private fun titleOn(name: String) = fr.leslignesclaires.kybernow.ui.cristal.Texts.of(this).link("titles.sur", "n" to name)

    private fun leave(picture: Bitmap? = null, then: Handovers.Then = Handovers.Then.NOTHING) {
        if (isFinishing || left) return
        left = true
        overlay.visibility = View.GONE
        Handovers.back(Handovers.Return(host.id, picture.takeIf { keepsPicture }, if (going != null) Handovers.Then.OPEN else then, intent.getStringExtra(EXTRA_TITLE).takeIf { !ui.passageDone }, next = going))
        stage.leave(picture) { finishSession() }
    }
    private var left = false

    /** La session d'un autre appareil, qui vient ici (docs/envoyer.md) : puis c'est une session comme une autre. */
    private var passage: fr.leslignesclaires.kybernow.core.NearOpened? = null
    private var counted = true
    /** Plus de session ici : l'appareil peut de nouveau recevoir. */
    private fun over() { if (counted) { counted = false; KyberNowApp.instance.sessions.update { it - 1 } } }

    /** Retour sur une page : ce qui se pose dessus d'abord (la demande d'un ordinateur : refusée), la page ensuite. */
    private fun closePage() {
        val center = app.near.center
        val asked = center.request.value
        if (gone && asked != null) center.answer(asked.id, NearCenter.Answer.NO) else if (gone && center.opening.value != null) center.cancel() else quit()
    }

    private fun toast(text: String) = android.widget.Toast.makeText(this, text, android.widget.Toast.LENGTH_LONG).show()

    /** La session est partie : il ne reste que sa page. */
    private var gone = false
    /** Elle continue sur un autre appareil : l'image se referme dans le bloc, et se reprend d'ici. Une demande s'y voit comme à l'accueil. */
    private fun moved(e: Ended) {
        gone = true
        letsSleep()
        // Plus rien de la session ne se pose ici : ses avis diraient deux fois la même demande.
        overlay.visibility = View.GONE
        stage.over = {
            val center = app.near.center
            val request by center.request.collectAsState()
            val opening by center.opening.collectAsState()
            NearPages(request, false, emptyList(), null, app.near.place, answer = center::answer, go = { _, _ -> }, cancel = {}, opening = opening, stop = center::cancel)
        }
        // L'image que l'on quitte, pas celle d'une session d'avant.
        copyMoved()
        val show = { failed(e, movedPicture); over() }
        if (copying) copied = show else show()
    }
    private var movedPicture: Bitmap? = null
    private var copyAsked = false
    private var copying = false
    /** Ce qui attend la copie, huit dixièmes de seconde au plus. */
    private var copied: (() -> Unit)? = null
    /** Une fois : dès que le départ se sait, l'image encore là. */
    private fun copyMoved() {
        if (copyAsked || left) return
        copyAsked = true
        copying = true
        captureLastImage { b -> copying = false; movedPicture = b; copied?.also { copied = null }?.invoke() }
    }
    /** « Ouvrir » un autre ordinateur : il suit cette session. */
    private var going: String? = null

    private val problems = ProblemState()

    /**
     * L'ordinateur a fermé la session sans dire pourquoi. Un prêt qui commence ? On le lui demande : l'accueil dit alors à qui
     * il est prêté. Sinon, un autre appareil a pris la main, ou Admin y a mis fin. Attendu (accepté ici, un code donné, un
     * créneau), on lui laisse trois secondes pour le dire ; sinon une question suffit.
     */
    private fun endedElsewhere(e: Ended) {
        ui.closeAll()
        pads.capture()
        val v = state.lend.value
        val expected = lendAccepted || v != null && (v.lent || v.code != null || v.notice != null || v.requests.isNotEmpty())
        lifecycleScope.launch {
            val end = SystemClock.elapsedRealtime() + 3000
            while (ui.lendUsable) {
                // Un appel au réseau ne se coupe pas : on cesse de l'attendre. Trois secondes en tout, même devant un ordinateur muet.
                val asked = async { console().use { it.lendState() } }
                if ((withTimeoutOrNull((end - SystemClock.elapsedRealtime()).coerceIn(1, 1500)) { asked.await() } as? Reply.Ok)?.value?.lent == true) return@launch leave()
                if (!expected || SystemClock.elapsedRealtime() + 400 >= end) break
                delay(400)
            }
            problems.elsewhere = true
            failed(e)
        }
    }

    /** « Accepter » une demande de prêt, d'ici : la session va se fermer pour cela. */
    private var lendAccepted = false

    /** L'emprunt s'est coupé : « Revenir » tant que le prêt tient, quinze minutes au plus. Une réponse manquée ne finit rien. */
    private fun watchLoan() {
        if (loanWatch != null) return
        val ask = borrowAsk ?: return
        val login = ask.request.optString("login"); val password = ask.request.optString("password")
        val end = SystemClock.elapsedRealtime() + LOAN_STAYS_MS
        ui.comeBackUntil = end
        loanWatch = lifecycleScope.launch {
            while (SystemClock.elapsedRealtime() < end) {
                // Un code ne permet pas de le demander : seul le temps compte alors.
                val mine = if (login.isBlank() || password.isBlank()) null else (Lend.status(ask.target, ask.route, login, password) as? Reply.Ok)?.value?.mine
                // « Revenir » en cours : sa réponse dira ce qu'il en est.
                if (mine == false && comeBackJob?.isActive != true) break
                delay(20_000)
            }
            ui.comeBackOver = true
        }
    }
    private var loanWatch: Job? = null

    /** La session n'a pas abouti, ou s'est arrêtée : la page qui dit quoi faire, affinée par ce que répond l'ordinateur. */
    private fun failed(e: Ended, picture: Bitmap? = null) {
        val a = ProblemActions(
            home = { leave() }, again = { leave(then = Handovers.Then.AGAIN) }, join = { leave(then = Handovers.Then.JOIN) }, password = { leave(then = Handovers.Then.PASSWORD) },
            compare = { leave(then = Handovers.Then.REINSTALLED) }, wake = { leave(then = Handovers.Then.WAKE) },
            account = { leave(then = Handovers.Then.ACCOUNT) }, bring = { leave(then = Handovers.Then.BRING) },
        )
        ui.closeAll()
        pads.capture()
        if (left) return
        val last = picture ?: if (hostSession && state.firstImageAt.get() != 0L) runCatching { android.graphics.BitmapFactory.decodeFile(app.hosts.imageFile(host.id).path) }.getOrNull() else null
        if (loan != null && state.lendEnd == null && state.idleEnd == null && state.firstImageAt.get() != 0L) watchLoan()
        // Une fin voulue par quelqu'un n'est pas une panne : le bloc se referme, sans Accroc.
        val calm = problems.elsewhere || state.idleEnd != null || state.shareEndText != null || state.lendEnd != null || state.moved != null || state.notPassed != null
        val show = { stage.fail(last, calm) { sessionProblem(ui, e, problems, a) } }
        // Jamais eu d'image : l'ordinateur dit pourquoi avant que la page ne s'affiche (deux secondes et demie au plus, les
        // étapes restent) ; sa réponse, plus lente, change la page en place.
        if (!hostSession || state.notPassed != null || state.moved != null || state.firstImageAt.get() != 0L || problems.restarted || state.awaitingImage && !e.error.isNullOrBlank()) return show()
        val later = Runnable { show() }
        main.postDelayed(later, 2500)
        lifecycleScope.launch {
            problems.diagnosis = diagnose(console().use { it.info() }, host.wakeTargets.isNotEmpty(), online(), !host.fromAccount && host.relayRoute == null && app.accounts.accounts.value.isEmpty() && elsewhere())
            main.removeCallbacks(later)
            if (!left) show()
        }
    }

    // Sessions inactives (docs/sessions-inactives.md)

    /** « Rester », et tout geste que l'ordinateur ne voit pas : barre, menus, et qui regarde sans jouer. Toutes les cinq secondes au plus. */
    override fun stay() {
        val now = android.os.SystemClock.elapsedRealtime()
        if (state.idle.value == null && now - stayed < 5000) return
        stayed = now
        if (handle != 0L) Native.sessionStay(handle)
        idleNotes.cancel(IDLE_NOTE)
    }
    private var stayed = 0L
    private val idleNotes by lazy { getSystemService(android.app.NotificationManager::class.java) }

    /** Un avis, ou sa fin : montré sur l'image, sinon par une notification si elles sont permises. Prévenue, la personne l'est pour de bon : le décompte peut avancer. */
    private fun idle(n: IdleNotice?) {
        val h = handle
        if (h == 0L || left) return
        if (n == null) { idleNotes.cancel(IDLE_NOTE); return }
        if (n.visible && lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)) {
            if (!ui.passageDone) return
            // Barre et menus se ferment : l'avis se voit.
            ui.menuOpen = false; ui.barOpen = false; ui.shortcuts = null
            overlay.post { if (state.idle.value?.id == n.id) Native.sessionIdleWarned(h, n.id) }
        } else if (idleNotes.areNotificationsEnabled()) {
            idleNotes.createNotificationChannel(android.app.NotificationChannel(IDLE_CHANNEL, getString(R.string.app_name), android.app.NotificationManager.IMPORTANCE_HIGH))
            val back = android.app.PendingIntent.getActivity(this, 0, Intent(this, SessionActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP), android.app.PendingIntent.FLAG_IMMUTABLE)
            idleNotes.notify(IDLE_NOTE, android.app.Notification.Builder(this, IDLE_CHANNEL).setSmallIcon(R.drawable.ic_launcher_monochrome).setContentTitle(n.away).setContentText(n.text).setStyle(android.app.Notification.BigTextStyle().bigText(n.text)).setContentIntent(back).setAutoCancel(true).setOnlyAlertOnce(true).build())
            Native.sessionIdleWarned(h, n.id)
        }
    }

    /** Cet appareil est sûrement sur un autre réseau que l'ordinateur. */
    private fun elsewhere(): Boolean {
        val c = getSystemService(android.net.ConnectivityManager::class.java) ?: return false
        val n = c.activeNetwork ?: return false
        val vpn = c.getNetworkCapabilities(n)?.hasTransport(android.net.NetworkCapabilities.TRANSPORT_VPN) != false
        return otherNetwork(host.address, c.getLinkProperties(n)?.linkAddresses.orEmpty().mapNotNull { l -> l.address.hostAddress?.let { it to l.prefixLength } }, vpn)
    }

    /** L'appareil est relié à un réseau, même sans Internet. */
    private fun online() = getSystemService(android.net.ConnectivityManager::class.java)?.activeNetwork != null

    /** La dernière image de la session, pour l'accueil et la rangée d'Android TV. Celle d'un invité ou d'un emprunt ne se garde pas. */
    private fun captureLastImage(next: (Bitmap?) -> Unit) {
        if (state.firstImageAt.get() == 0L) return next(null)
        LastPicture.take(surfaceView, if (keepsPicture) app.hosts.imageFile(host.id) else null, next)
    }

    /** Lu au moment de finir : « Garder la dernière image » a pu changer pendant la session. */
    private val keepsPicture get() = hostSession && app.hosts.get(host.id)?.settings?.keepPicture == true

    /**
     * La dernière session de l'ordinateur (Statistiques), à partir de 3 s d'image : latence
     * médiane et 95e centile, durée, quand, et ce qui a été transmis (mode, format, débit).
     */
    private fun saveLast() {
        // Un invité (ou un emprunt) n'écrit rien dans les ordinateurs de l'appareil.
        if (!hostSession) return
        val h = handle
        if (h == 0L) return
        val started = state.firstImageAt.get()
        if (started == 0L) return
        val seconds = (System.currentTimeMillis() - started) / 1000
        if (seconds < 3) return
        val lat = Native.sessionLatency(h) ?: return
        val (w, hh, r) = state.mode.value ?: sessionMode
        val settings = settingsJson(ui.profile)
        val mbps = (state.profileBitrate / 1_000_000).toInt()
        val last = LastSession(
            lat[0], lat[1], seconds, System.currentTimeMillis(), w, hh, r, settings.optString("codec").ifEmpty { null }, mbps, state.route.value?.transport?.id,
            hdr = Native.sessionHdrUsed(h),
        )
        app.hosts.update(host.id) { it.copy(last = last) }
    }

    private fun finishSession() {
        if (isFinishing) return
        finish()
        noTransition()
    }

    // MARK: - Menu et barre

    /**
     * Le menu (téléviseur) ou la barre. Hors téléviseur, la combinaison de la manette ouvre la
     * barre pilotée à la manette (consoles portables) : la manette est prise par l'app comme sous
     * le menu du téléviseur, jusqu'à ce que la barre se ferme (voir `observe`).
     */
    private fun toggleMenu(fromPad: Boolean = false) {
        if (reconnecting()) return
        if (tv) {
            if (ui.menuOpen) resume() else {
                padDowns.clear()
                ui.menuOpen = true
                pads.capture()
            }
        } else if (fromPad) {
            if (ui.padBar) ui.barOpen = false else {
                padDowns.clear()
                pads.capture()
                // Hors du mode tactile : sans cela, les éléments de Compose ne prennent pas le focus.
                surfaceView.requestFocusFromTouch()
                ui.padBar = true
                ui.barOpen = true
            }
        } else {
            ui.barOpen = !ui.barOpen
        }
    }

    /** La manette a été prise pour la liste des raccourcis (rien d'autre ne la tenait) : elle revient à sa fermeture. */
    private var shortcutsCaptured = false
    /** De même pour un panneau, une question ou une coupure. */
    private var panelCaptured = false
    /** Une coupure : sa question est par-dessus l'image. */
    private fun reconnecting() = ui.passageDone && state.capsule.value is Capsule.Reconnecting

    /**
     * Ce qu'est la session pour la liste des raccourcis : l'appareil, un clavier ou une manette branchés, face à une Station
     * Mac, et ce qui ouvre le menu (Retour : toujours pour un invité sans le clavier, qui n'envoie pas Échap ; la
     * combinaison : pas pour un invité sans les manettes, qui ne la forme pas).
     */
    private fun shortcutContext() = ShortcutContext(
        tv = tv, session = true, keyboard = ui.keyboardPlugged, pad = ui.padPlugged, macStation = ui.mac,
        backMenu = host.settings.backOpensMenu || !ui.keyboardMouseAllowed(), combo = host.settings.combo && padsAllowed(),
    )

    /** « Raccourcis » (barre, tuile, Ctrl+Alt+Maj+/) : la liste, qui garde le clavier et la manette tant qu'elle est ouverte. */
    override fun openShortcuts() {
        if (ui.shortcutsOpen || !shortcuts.open()) return
        if (handle != 0L) Native.inputReleaseAll(handle)
        if (!pads.captured) {
            padDowns.clear()
            pads.capture()
            shortcutsCaptured = true
        }
    }

    /** Ctrl+Alt+Maj+/ : ouvre ou ferme la liste. */
    private fun toggleShortcuts() {
        if (ui.shortcutsOpen) ui.shortcuts = null else openShortcuts()
    }

    /** Ferme ce qui est ouvert, du dessus vers le dessous ; `false` s'il n'y avait rien. */
    private fun closeTop(): Boolean = when {
        // Rien à fermer pendant une coupure : sa question reste, sans menu dessous.
        reconnecting() -> true
        state.idle.value?.visible == true -> { stay(); true }
        ui.shortcutsOpen -> { ui.shortcuts = null; true }
        ui.typing -> { ui.typing = false; true }
        // La page remonte d'un niveau ; à sa racine, elle rend l'image.
        ui.settingsOpen -> { onBackPressedDispatcher.onBackPressed(); true }
        ui.leaveAsk -> { ui.leaveAsk = false; true }
        ui.giveBackConfirm -> { ui.giveBackConfirm = false; true }
        // Un niveau à la fois : du panneau à la barre, puis de la barre à l'image.
        // À la télé, le panneau suit le focus de la barre : le quitter, c'est revenir à son groupe.
        tv && ui.inPanel -> { ui.recenter++; true }
        !tv && ui.panel != null -> { ui.panel = null; true }
        ui.keyboardOpen -> { openKeyboard(false); true }
        ui.menuOpen -> { resume(); true }
        ui.barOpen -> { ui.barOpen = false; true }
        else -> false
    }

    override fun resume() {
        closeSettings()
        ui.menuOpen = false
        ui.shortcuts = null
        ui.shareOpen = false
        ui.lendOpen = false
        ui.giveBackConfirm = false
        ui.qualityOpen = false
        ui.typing = false
        padDowns.clear()
        pads.release()
        surfaceView.requestFocus()
    }

    override fun setProfile(p: Profile) {
        // Auto sans test pour cet ordinateur : le test ne se fait pas pendant la session ; son panneau s'ouvre après.
        if (p == Profile.AUTO && hostSession && AutoSummary.parse(host.settings.autoResult) == null) {
            app.autoTestAfterSession(host.id)
            state.show(Capsule.AutoTestLater)
            if (tv) resume()
            return
        }
        // Comme à l'accueil : gardé, et les retouches (format, débit, texte net, transport) s'en vont. Chez un ami, pour cette session.
        if (hostSession) change { it.apply(p) } else {
            ui.profile = p
            Native.sessionSetSettings(handle, settingsJson(p).toString())
        }
        if (tv) resume()
    }

    /**
     * PyroWave : le débit du lien de l'appareil (Wi-Fi négocié ; Ethernet inconnu) donné au cœur, qui en tire la
     * définition ramenée ; redonné quand le réseau change pendant la session.
     */
    private var linkWatch: android.net.ConnectivityManager.NetworkCallback? = null
    @Volatile private var linkSent = -1

    private fun sendLink() {
        val h = handle
        val mbps = PyroWave.linkMbps(this)
        if (h == 0L || mbps == linkSent) return
        linkSent = mbps
        Native.sessionSetLinkMbps(h, mbps)
    }

    private fun watchLink() {
        sendLink()
        val cb = object : android.net.ConnectivityManager.NetworkCallback() {
            override fun onCapabilitiesChanged(network: android.net.Network, caps: android.net.NetworkCapabilities) = sendLink()
            override fun onLost(network: android.net.Network) = sendLink()
        }
        if (runCatching { getSystemService(android.net.ConnectivityManager::class.java).registerDefaultNetworkCallback(cb) }.isSuccess) linkWatch = cb
    }

    override fun padChoice(): String? = if (handle != 0L) runCatching { Native.padChoice(handle) }.getOrNull() else null

    override fun retestAuto() {
        if (!hostSession) return
        app.autoTestAfterSession(host.id)
        state.show(Capsule.AutoTestLater)
    }

    /** « Passer en HEVC » du bandeau PyroWave : l'image repart en HEVC, pour cette session seulement. */
    private var hevcInstead = false

    /** Coupé tout seul puis rallumé, le choix gardé n'a pas changé : c'est le geste qui lui redonne sa chance. */
    override fun setUpscale(on: Boolean) {
        change { it.copy(upscale = on) }
        if (on) applyUpscale(again = true)
    }

    override fun change(f: (fr.leslignesclaires.kybernow.model.HostSettings) -> fr.leslignesclaires.kybernow.model.HostSettings) {
        if (!hostSession) return
        val was = host.settings
        saveSettings(f)
        applied(was)
    }

    /** Ce qui vient de changer depuis [was], donné tout de suite à la session ; le reste vaut à la prochaine connexion. */
    private fun applied(was: fr.leslignesclaires.kybernow.model.HostSettings) {
        val now = host.settings
        ui.settings = now
        if (now.profile != was.profile) ui.profile = now.profile
        // Un format pris à la main : ce que l'appareil avait retenu de ses décodeurs ne s'impose plus.
        if (now.codec != was.codec) { runCatching { Native.decoderForget() }; hevcInstead = false; ui.pyroChosen = now.codec == "pyrowave" }
        haptics.level = now.padHaptics
        if (now.autoKeyboard != was.autoKeyboard) Native.sessionSetAutoKeyboard(handle, now.autoKeyboard)
        // L'image ne s'arrête pas ; `onDirect` dit la suite.
        if (now.direct != was.direct) Native.sessionSetDirect(handle, now.direct)
        // La manette se reconnecte un instant.
        if (now.padView != was.padView) Native.setPadView(handle, now.padView)
        // Le son, lui, se prépare avec la session : il change à la prochaine connexion.
        // Sans choix de la personne, l'agrandissement suit le profil.
        if (now.upscale != was.upscale || now.sharpness != was.sharpness || now.profile != was.profile) applyUpscale()
        if (now.profile != was.profile || now.codec != was.codec || now.mbps != was.mbps || now.sharp != was.sharp || now.adaptive != was.adaptive || now.transport != was.transport) Native.sessionSetSettings(handle, settingsJson(ui.profile).toString())
        updateColours()
        if (now.resolution != was.resolution) { if (resize()) ui.later -= "def" else ui.keepLater("def") }
    }

    /**
     * Une autre définition, tout de suite : l'ordinateur refait l'écran de la session et l'image repart. Faux : elle attend la
     * prochaine connexion (les écrans de l'ordinateur tels quels, une cadence que cet écran ne tient pas à cette taille, ou une coupure).
     */
    private fun resize(): Boolean {
        val able = handle != 0L && host.virtualDisplay && host.settings.virtualDisplay && state.virtualDisplay.value
        val mode = SessionMode.plan(host, app.decoders, Screen.of(screenDisplay ?: return false), ui.profile).mode
        when (SessionMode.resize(mode, sessionMode, state.mode.value, able, state.cut)) {
            SessionMode.Resize.LATER -> return false
            SessionMode.Resize.DONE -> return true
            SessionMode.Resize.ASK -> {}
        }
        sessionMode = mode
        resizing = true
        Native.sessionSetMode(handle, mode.first, mode.second, mode.third)
        return true
    }

    /** Une définition choisie en session attend la réponse de l'ordinateur. */
    private var resizing = false

    /** L'ordinateur a refait l'écran, ou refusé : la définition choisie vaut alors à la prochaine connexion, et sa ligne le dit. */
    private fun adapted(done: Boolean) {
        if (!done) {
            state.mode.value?.let { sessionMode = it }
            if (resizing) ui.keepLater("def")
        }
        resizing = false
    }

    override fun tryAgain() {
        if (!hostSession) return
        ui.next = host.id
        quit()
    }

    /** « Texte net » tel que la session le demande maintenant. */
    private fun updateColours() {
        if (hostSession) ui.colours = SessionMode.colours(host, app.decoders, sessionMode, ui.profile)
    }

    override fun setSharp(on: Boolean) {
        val c = ui.colours ?: return
        val hdr = ui.hdrState.on(ui.hdrChoice)
        // Dans cet ordre, l'image ne repart qu'une fois : tant que le HDR est là, le cœur reste en 4:2:0 et ne change que le débit ;
        // le HDR éteint, il relance l'image, qui prend le texte net du même coup.
        if (on != c.sharp) change { it.withSharp(on, c.byProfile) }
        if (hdr) setHdr(false)
    }

    // MARK: - « Tous les réglages »

    /** Le modèle de l'accueil ; le sien si l'accueil n'est plus là (Android l'a fermé). */
    private val ownModel: fr.leslignesclaires.kybernow.ui.AppModel by viewModels()

    @androidx.compose.runtime.Composable
    private fun SettingsPage() {
        val model = androidx.compose.runtime.remember { app.home ?: ownModel }
        fr.leslignesclaires.kybernow.ui.AppFrame(app.form, fr.leslignesclaires.kybernow.ui.cristal.Appearance.DARK, alwaysDark = true) {
            // Posé d'abord : la page, dessous, répond avant lui tant qu'elle a un niveau à remonter.
            androidx.activity.compose.BackHandler { closeSettings() }
            fr.leslignesclaires.kybernow.ui.settings.HostSettingsScreen(model, host.id, onBack = ::closeSettings, onRemoved = { closeSettings(); quit() }, testLater = { closeSettings(); retestAuto() })
        }
    }

    override fun openSettings() {
        if (!hostSession || ui.settingsOpen) return
        if (ui.keyboardOpen) openKeyboard(false)
        ui.settingsOpen = true
        ui.menuOpen = false
        ui.barOpen = false
        // Ses champs de texte restent au-dessus du clavier ; l'image, elle, ne bouge jamais pour lui.
        @Suppress("DEPRECATION")
        window.setSoftInputMode(android.view.WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE)
        overlay.requestFocus()
    }

    /** La session reprend l'ordinateur tel que les réglages l'ont laissé. */
    private fun closeSettings() {
        if (!::ui.isInitialized || !ui.settingsOpen) return
        ui.settingsOpen = false
        window.setSoftInputMode(android.view.WindowManager.LayoutParams.SOFT_INPUT_ADJUST_NOTHING)
        // Ouverts du menu, c'est lui qui avait pris la manette : elle revient au jeu d'ici, sauf si une question la garde.
        if (!quitting && !ui.anythingModal()) {
            if (reconnecting() || tv && state.idle.value?.visible == true) panelCaptured = true
            else { panelCaptured = false; padDowns.clear(); pads.release(); focusPicture() }
        } else panelCaptured = true
        val saved = app.hosts.get(host.id)?.settings ?: return
        val was = host.settings
        if (saved == was || handle == 0L) return
        // Le HDR et le micro ont chacun leur chemin, qui les garde lui-même (le micro peut être refusé).
        host = host.copy(settings = saved.copy(hdr = was.hdr, microphone = was.microphone))
        applied(was)
        if (saved.mouse != was.mouse) setMouseMode(saved.mouse)
        if (saved.directTouch != was.directTouch) setDirectTouch(saved.directTouch)
        if (saved.pen != was.pen) setPen(saved.pen, notice = false)
        if (saved.backOpensMenu != was.backOpensMenu) ui.backOpensMenu = saved.backOpensMenu
        if (saved.combo != was.combo) ui.combo = saved.combo
        if (saved.guide != was.guide) pads.guide = saved.guide
        if (saved.padLayout != was.padLayout) ui.pad.setLayout(saved.padSimple)
        ui.padSize = saved.padSize
        ui.padOpacity = saved.padOpacity
        if (saved.onScreenPad != was.onScreenPad) setOnScreenPad(saved.onScreenPad)
        if (saved.hdr != was.hdr) setHdr(saved.hdr)
        if (saved.microphone != was.microphone) { saveSettings { it.copy(microphone = was.microphone) }; setMicrophone(saved.microphone) }
        // Ce qui se prépare avec la session.
        if (saved.audio != was.audio) ui.audioChanged = true
        if (saved.refresh != was.refresh && "hz" !in ui.later) ui.later += "hz"
        fun next(s: fr.leslignesclaires.kybernow.model.HostSettings) = listOf(s.audio, s.refresh, s.virtualDisplay, s.matchDisplay, s.gameMode, s.clipboard, s.combo, s.ctrlCommand, s.reconnect)
        if (next(saved) != next(was) || saved.resolution != was.resolution && "def" in ui.later) state.show(Capsule.NextTime)
    }

    override fun switchToHevc() {
        if (hevcInstead) return
        hevcInstead = true
        ui.pyroBanner = false
        Native.sessionSetSettings(handle, settingsJson(ui.profile).toString())
    }

    // MARK: - Caméra de l'appareil (docs/link-ui.md, « Caméra de l'appareil »)

    private fun cameraChoice(): String? = getSharedPreferences("camera", MODE_PRIVATE).getString("id", null)
        ?.takeIf { id -> CameraSender.cameras(this).any { it.first == id } }

    override fun cameras(): List<Pair<String, String>> = CameraSender.cameras(this)

    override fun currentCamera(): String? = cameraChoice() ?: CameraSender.defaultCamera(this)

    override fun cameraStatsLine(): String? = if (handle != 0L) Native.cameraStatsLine(handle) else null

    /** L'ordinateur a proposé la caméra : son réglage apparaît dans les réglages de l'ordinateur. */
    private fun cameraSeen() {
        if (!host.settings.cameraSeen) saveSettings { it.copy(cameraSeen = true) }
    }

    override fun toggleCamera() {
        if (handle == 0L || !state.cameraOffered.value) return
        if (state.cameraState.value == 0) cameraOn(cameraChoice()) else cameraOff()
    }

    override fun pickCamera(id: String) {
        getSharedPreferences("camera", MODE_PRIVATE).edit().putString("id", id).apply()
        if (state.cameraState.value != 0) cameraOn(id)
    }

    private fun cameraOn(id: String?) {
        if (!CameraSender.permitted(this)) {
            cameraWanted = id
            cameraPermission.launch(android.Manifest.permission.CAMERA)
            return
        }
        state.cameraState.value = 1
        camera.displayDegrees = {
            @Suppress("DEPRECATION")
            when (windowManager.defaultDisplay.rotation) { android.view.Surface.ROTATION_90 -> 90; android.view.Surface.ROTATION_180 -> 180; android.view.Surface.ROTATION_270 -> 270; else -> 0 }
        }
        camera.onProblem = { which, name -> runOnUiThread { cameraProblem(which, name) } }
        camera.onOpened = { w, h ->
            val res1080 = host.settings.camera1080
            val ok = handle != 0L && Native.cameraStart(handle, false, w, h, res1080, fr.leslignesclaires.kybernow.core.DeviceIdentity.of(this).name)
            runOnUiThread {
                if (ok) startCameraPoll()
                else {
                    // La session ne la prend pas : « La caméra n'a pas pu démarrer sur l'ordinateur. »
                    cameraNotice(Native.cameraDeviceNotice(CAMERA_START_REFUSED, ""))
                    cameraOff()
                }
            }
        }
        camera.open(id, host.settings.camera1080)
    }

    private fun cameraOff() {
        camera.close()
        cameraPoll.removeCallbacksAndMessages(null)
        if (handle != 0L) Native.cameraStop(handle)
        state.cameraState.value = 0
    }

    private fun cameraNotice(text: String) = state.show(Capsule.CameraNotice(text))

    /** Débranchée : la suivante de la liste prend la relève ; sinon la caméra s'éteint, avec l'avis. */
    private fun cameraProblem(which: Int, name: String) {
        val next = CameraSender.cameras(this).firstOrNull { it.second != name }
        cameraNotice(Native.cameraDeviceNotice(which, name))
        if (which == 2 && state.cameraState.value != 0 && next != null) cameraOn(next.first) else cameraOff()
    }

    /**
     * Les réponses de l'ordinateur, quatre fois par seconde tant qu'elle est allumée. Sans réponse en
     * `camera_answer_wait_secs` du cœur (« Caméra… » qui ne finit pas), elle s'éteint : « L'ordinateur ne répond pas : la
     * caméra est éteinte. »
     */
    private fun startCameraPoll() {
        cameraPoll.removeCallbacksAndMessages(null)
        val since = android.os.SystemClock.elapsedRealtime()
        val answerWaitMs = Core.values().cameraAnswerWaitMs
        val tick = object : Runnable {
            override fun run() {
                if (handle == 0L || state.cameraState.value == 0) return
                if (state.cameraState.value == 1 && android.os.SystemClock.elapsedRealtime() - since >= answerWaitMs) {
                    cameraNotice(Native.cameraDeviceNotice(CAMERA_NO_ANSWER, ""))
                    cameraOff()
                    return
                }
                val events = runCatching { org.json.JSONArray(Native.cameraPoll(handle, ui.computerName)) }.getOrNull()
                for (i in 0 until (events?.length() ?: 0)) {
                    val e = events!!.getJSONObject(i)
                    when (e.optString("event")) {
                        "started" -> if (state.cameraState.value == 1) state.cameraState.value = 2
                        "busy", "failed" -> {
                            e.optString("notice").takeIf { it.isNotEmpty() && it != "null" }?.let { cameraNotice(it) }
                            cameraOff()
                            return
                        }
                        "keyframe" -> camera.forceKeyframe()
                        "offer" -> if (!e.optBoolean("offered")) { /* le flux revient : le cœur la relance */ }
                    }
                }
                cameraPoll.postDelayed(this, 250)
            }
        }
        cameraPoll.post(tick)
    }

    override fun setHdr(on: Boolean) {
        if (guest != null || on == ui.hdrChoice) return
        ui.hdrChoice = on
        // Gardé pour cet ordinateur (un emprunt : pour cette session) ; un profil choisi ensuite le garde aussi.
        saveSettings { it.copy(hdr = on) }
        Native.sessionSetHdr(handle, on)
        if (tv) resume()
    }

    override fun setMouseMode(m: Int) {
        ui.mouseMode = m
        updateMouseMode()
    }

    override fun setDirectTouch(on: Boolean) {
        ui.directTouch = on
        touch.direct = on
    }

    override fun setRemoteMouse(on: Boolean) {
        ui.remoteMouse = on
        remote.asMouse = on
        if (on) Native.pointerMoveBy(handle, 0.0, 0.0)
        placePointer(state.pointer.value)
        resume()
    }

    override fun setPadMouse(on: Boolean) {
        ui.padMouse = on
        if (!on) pads.mouse.stop()
        pads.asMouse = on
        if (on) Native.pointerMoveBy(handle, 0.0, 0.0)
        placePointer(state.pointer.value)
        resume()
    }

    override fun shortcut(s: Shortcut) {
        Sc.press(handle, *s.keys)
        if (tv) resume()
    }

    /** Une touche de la rangée, avec les modificateurs collants tenus. */
    override fun key(scancode: Int) {
        val mods = ui.sticky.toIntArray()
        Sc.press(handle, *(mods + scancode))
        ui.sticky = emptySet()
    }

    override fun text(s: String) {
        if (s.isEmpty()) return
        if (ui.sticky.isNotEmpty() && s.length == 1) {
            // Ctrl + lettre : la touche de la lettre (QWERTY de kynput), pas le caractère.
            val code = KeyEvent.keyCodeFromString("KEYCODE_" + s.uppercase())
            val sc = Native.scancode(androidKeyToEvdev(code))
            if (sc >= 0) { key(sc); return }
        }
        Native.inputText(handle, s)
    }

    override fun restoreMode() = Native.sessionRestoreMode(handle)

    override fun pickDisplay(id: Int) = Native.sessionPickDisplay(handle, id)

    /** Un clavier demandé pendant l'arrivée de l'image : il attend qu'elle soit là. */
    private val keyboardLater = Runnable { keyboardWanted?.let(::autoKeyboard) }
    private var keyboardWanted: KeyboardKeys? = null

    /**
     * L'ordinateur a un champ de texte que la personne vient de toucher, ou l'a quitté ([keys] nul) : le clavier de
     * l'écran suit (docs/clavier-automatique.md). Pas par-dessus la manette à l'écran, un menu ou un panneau, ni sans
     * le droit de taper.
     */
    private fun autoKeyboard(keys: KeyboardKeys?) {
        main.removeCallbacks(keyboardLater)
        keyboardWanted = keys
        if (keys == null) {
            if (ui.keyboardOpen && ui.keyboardAuto) showKeyboard(false)
            return
        }
        if (!ui.passageDone && !ui.leaving) {
            main.postDelayed(keyboardLater, 200)
            return
        }
        if (!ui.keyboardOpen && (ui.covering || ui.padShown || !ui.keyboardMouseAllowed())) {
            Native.sessionKeyboardByHand(handle, false)
            return
        }
        ui.keyboardKeys = keys
        ui.keyboardAuto = true
        if (!ui.keyboardOpen) showKeyboard(true)
    }

    override fun keyboardLetters() {
        if (Native.sessionKeyboardLetters(handle)) ui.keyboardKeys = KeyboardKeys.PASSWORD
    }

    override fun openKeyboard(open: Boolean) {
        main.removeCallbacks(keyboardLater)
        ui.keyboardAuto = false
        ui.keyboardKeys = KeyboardKeys.TEXT
        Native.sessionKeyboardByHand(handle, open)
        showKeyboard(open)
    }

    private fun showKeyboard(open: Boolean) {
        ui.keyboardOpen = open
        if (open) ui.barOpen = false
        if (!open) {
            val imm = getSystemService(android.view.inputmethod.InputMethodManager::class.java)
            imm?.hideSoftInputFromWindow(surfaceView.windowToken, 0)
            surfaceView.requestFocus()
        }
    }

    override fun setOnScreenPad(on: Boolean) {
        if (tv || ui.padShown == on) return
        if (on) {
            ui.barOpen = false
        } else {
            // Tout relâché tant qu'elle a sa place, puis débranchée (PadRouter.sync).
            ui.pad.releaseAll()
            haptics.stop()
        }
        ui.padShown = on
        app.gamepads.setOnScreen(on)
        saveSettings { it.copy(onScreenPad = on) }
    }

    override fun setPadLayout(simple: Boolean) {
        ui.pad.setLayout(simple)
        saveSettings { it.copy(padLayout = if (simple) "simple" else "full") }
    }

    // MARK: - KyberNow Share

    /**
     * Invité : le rôle a changé (au départ, ou par l'hôte). Ce que l'interface montrait et que le rôle ne
     * permet plus est retiré : la manette à l'écran sans les manettes, le clavier, la souris et les
     * commandes à distance sans le clavier et la souris (chaque droit à part : reprendre l'un ne touche
     * pas à l'autre). Le cœur, lui, applique déjà les droits.
     */
    private fun applyShareRole(role: ShareRole) {
        if (!role.pads && ui.padShown) {
            ui.pad.releaseAll()
            haptics.stop()
            ui.padShown = false
            app.gamepads.setOnScreen(false)
        }
        if (!role.keyboardMouse) {
            // Le clavier de l'écran se replie aussi côté Android (sinon le clavier logiciel reste affiché sans champ).
            if (ui.keyboardOpen) openKeyboard(false)
            ui.typing = false
            ui.sticky = emptySet()
            if (ui.padMouse) { ui.padMouse = false; pads.asMouse = false }
            if (ui.remoteMouse) { ui.remoteMouse = false; remote.asMouse = false }
            pads.mouse.stop()
            // Un geste au doigt en cours (maintien pour glisser, toucher direct) ne doit rien envoyer après coup.
            touch.cancel()
            stylus.cancel()
            if (relative) { relative = false; surfaceView.releasePointerCapture() }
            if (handle != 0L) Native.inputReleaseAll(handle)
            pointerView.place(0f, 0f, false)
        }
    }

    /**
     * Invité : la « Qualité de l'image » change en cours de session. Le cœur la dit à la Station (sur un fil, sans rien
     * relancer ici) : elle relance l'image de l'invité seulement, jamais celle de l'hôte, et l'image reçue revient par
     * `onShareImage`. Retenue pour la fois suivante.
     */
    /**
     * Qui regarde : « Écran » choisi. Le cœur le dit à la Station sur un fil, puis l'image repart sur cet écran ; refusé
     * (écran débranché, plus d'un changement par seconde), rien ne change et la coche revient à l'écran regardé.
     */
    override fun watchScreen(id: Int) {
        val h = handle
        if (guest?.watch == null || h == 0L) return
        state.watchDisplay.value = id
        Native.sessionWatchScreen(h, id.toLong())
    }

    override fun setShareQuality(quality: ShareQuality) {
        if (guest == null || quality == state.shareQuality.value) return
        state.shareQuality.value = quality
        app.guestQuality = quality
        val h = handle
        if (h != 0L && !Native.sessionSetShareQuality(h, quality.code)) android.util.Log.w("KyberNow", "partage : qualité ${quality.id} refusée par le cœur")
    }

    /**
     * Un compte de l'appareil pour les appels de l'hôte au partage (jamais pour un invité). Une session venue par le
     * relais y reste, et ces appels aussi (Admin laisse à l'appareil appairé les routes du partage quand « Accès hors de
     * chez vous » est actif) : sans cela, ils iraient chercher l'ordinateur sur un réseau qui n'est pas le sien.
     */
    private fun console(): ConsoleClient {
        // Un ordinateur venu d'un compte : le jeton d'accès du relais, par le même chemin que la session.
        if (host.fromAccount) app.accounts.console(host, viaRelay = state.route.value?.viaRelay == true)?.let { return it }
        val route = if (state.route.value?.viaRelay == true) host.relayRoute else null
        return ConsoleClient(host.address, host.port, host.user, app.hosts.password(host.id) ?: "", host.fingerprint, route)
    }

    /**
     * Hôte : ce que « Partager » peut faire avec cet ordinateur d'après son info (Station 0.8.0 ou plus,
     * partage coupé ou non), les textes étant ceux du cœur.
     */
    private fun refreshShareAvailability() {
        lifecycleScope.launch {
            val reply = console().use { it.info() }
            val info = (reply as? Reply.Ok)?.value ?: return@launch
            val a = Share.availability(info.raw)
            ui.shareAvailability = a
            ui.shareUnavailable = Share.availabilityText(a)
            ui.lendAvailable = info.lend
            ui.near?.canAdd = Near.can(info, NearWhat.SCREEN, during = true)
            ui.near?.canContinue = Near.can(info, NearWhat.SESSION, during = true)
            hdrInfo = info
            updateHdrState()
            // Le prêt possible : sa vue (les demandes, le code), que le signe de vie tient ensuite à jour.
            if (info.lend == LendAvailable.ON && state.lend.value == null) refreshLend()
        }
    }

    /**
     * « Partager » : le partage ouvert est montré tel quel, sinon Admin ouvre celui de l'écran principal de la
     * session (code, lien). Un refus d'Admin (409 : pas en session, partage coupé ; 404 : Station trop
     * ancienne) s'affiche dans le panneau avec son texte.
     */
    override fun share() {
        if (!hostSession) return
        if (!ui.shareUsable) {
            // « Partager » impossible (Station trop ancienne, partage coupé) : à la souris il est inactif, son infobulle
            // donne la raison ; au toucher et à la télécommande il reste sélectionnable et ouvre le panneau réduit à la raison.
            if (!mouseClick) ui.shareOpen = true
            return
        }
        if (ui.shareBusy) return
        ui.shareOpen = true
        ui.shareError = null
        ui.shareCopy = null
        ui.shareBusy = true
        lifecycleScope.launch {
            val failure = console().use { c ->
                // Le partage ouvert d'abord : « Partager » ne le remplace pas (ses invités resteraient sans lien).
                val current = (c.shareState() as? Reply.Ok)?.value
                if (current != null) {
                    state.share.value = current
                    null
                } else when (val r = c.shareOpen()) {
                    is Reply.Ok -> { state.share.value = r.value; null }
                    is Reply.Failed -> r.message.ifBlank { getString(R.string.add_unreachable) }
                }
            }
            ui.shareError = failure
            ui.shareBusy = false
            // Les invités déjà là (et leurs rôles) : relus pour qu'ils soient à jour dans le panneau.
            if (failure == null) refreshShare()
        }
    }

    /** Relit le partage ouvert (les rôles et les invités arrivent aussi avec le signe de vie de la session). */
    private fun refreshShare() {
        lifecycleScope.launch {
            (console().use { it.shareState() } as? Reply.Ok)?.let { state.share.value = it.value }
        }
    }

    /** Un appel au partage : les boutons attendent sa fin, un refus d'Admin s'affiche, le partage est relu. */
    private fun shareCall(call: suspend (ConsoleClient) -> Reply<*>) {
        if (!hostSession || ui.shareBusy) return
        ui.shareBusy = true
        ui.shareError = null
        lifecycleScope.launch {
            val reply = console().use { call(it) }
            ui.shareError = (reply as? Reply.Failed)?.message?.ifBlank { getString(R.string.add_unreachable) }
            ui.shareBusy = false
            refreshShare()
        }
    }

    override fun shareNewCode() = shareCall { it.shareCode() }

    override fun shareSetSpeak(on: Boolean) = shareCall { it.shareSpeak(on) }

    override fun shareSetPads(guest: ShareGuest, on: Boolean) = shareRights(guest) { it.withPads(on) }

    override fun shareSetKeyboardMouse(guest: ShareGuest, on: Boolean) = shareRights(guest) { it.withKeyboardMouse(on) }

    /**
     * Un droit donné ou repris : calculé sur le rôle de l'invité tel que la Station le dit maintenant (pas sur
     * celui que le panneau montrait : l'autre droit a pu changer depuis, par Admin), pour ne pas toucher à l'autre.
     */
    private fun shareRights(guest: ShareGuest, change: (ShareRole) -> ShareRole) = shareCall { c ->
        val now = (c.shareState() as? Reply.Ok)?.value?.guest(guest.id)?.role ?: state.share.value?.guest(guest.id)?.role ?: guest.role
        c.shareGuest(guest.id, change(now))
    }

    /** « Accepter » / « Refuser » la demande d'un invité venu par le relais ; Admin refuse d'accepter quand les quatre places sont prises. */
    override fun shareAccept(guest: ShareGuest) = shareCall { it.shareAccept(guest.id) }

    override fun shareRefuse(guest: ShareGuest) = shareCall { it.shareRefuse(guest.id) }

    override fun shareRemove(guest: ShareGuest) = shareCall { it.shareKick(guest.id) }

    /** « Arrêter le partage » : tout le monde sort ; le panneau se ferme. */
    override fun shareStop() {
        if (!hostSession || ui.shareBusy) return
        ui.shareBusy = true
        ui.shareError = null
        lifecycleScope.launch {
            val reply = console().use { it.shareClose() }
            ui.shareBusy = false
            if (reply is Reply.Failed) {
                ui.shareError = reply.message.ifBlank { getString(R.string.add_unreachable) }
                refreshShare()
            } else {
                state.share.value = null
                ui.shareOpen = false
            }
        }
    }

    /**
     * « Copier le lien » : l'adresse du client web du partage (`web`) ; sans elle, le lien des apps. Android
     * peut refuser : le panneau le dit et montre l'adresse à sélectionner.
     */
    override fun shareCopyLink() {
        val s = state.share.value ?: return
        val ok = state.copyText(s.web.ifBlank { s.link })
        ui.shareCopy = if (ok) ShareCopy.COPIED else ShareCopy.FAILED
        val shown = ui.shareCopy
        main.postDelayed({ if (ui.shareCopy == shown) ui.shareCopy = null }, if (ok) 2500 else 8000)
    }

    // MARK: - Prêt de l'ordinateur, côté hôte

    /**
     * « Prêter l'ordinateur… » : le panneau s'ouvre ; la vue du prêt est relue (le code de séance, les demandes).
     * Impossible (Station trop ancienne, prêt coupé dans Admin) : le panneau se réduit à la raison.
     */
    override fun lend() {
        if (!hostSession) return
        ui.lendOpen = true
        ui.lendError = null
        ui.lendCopy = null
        if (ui.lendUsable) refreshLend()
    }

    /** Relit la vue du prêt (elle arrive aussi avec le signe de vie de la session). */
    private fun refreshLend() {
        lifecycleScope.launch {
            when (val r = console().use { it.lendState() }) {
                is Reply.Ok -> state.lend.value = r.value
                // Station antérieure à la 0.9.0 : l'appel n'existe pas.
                is Reply.Failed -> if (r.unknownCall) ui.lendAvailable = LendAvailable.TOO_OLD
            }
        }
    }

    /** Un appel au prêt : les boutons attendent sa fin, un refus d'Admin s'affiche, la vue rendue remplace l'ancienne. */
    private fun lendCall(refused: () -> Unit = {}, call: suspend (ConsoleClient) -> Reply<LendView?>) {
        if (!hostSession || ui.lendBusy) return
        ui.lendBusy = true
        ui.lendError = null
        lifecycleScope.launch {
            when (val reply = console().use { call(it) }) {
                is Reply.Ok -> state.lendSeen(reply.value)
                is Reply.Failed -> { refused(); ui.lendError = reply.message.ifBlank { getString(R.string.add_unreachable) } }
            }
            ui.lendBusy = false
        }
    }

    /** « Créer un code » : l'avertissement, montré jusque-là, ne revient plus. */
    override fun lendCreateCode() {
        if (!hostSession || ui.lendBusy) return
        app.lendWarned = true
        ui.lendWarning = false
        lendCall { it.lendCode(ui.lendDuration ?: state.lend.value?.proposed ?: LendDuration.DEFAULT, ui.lendSteam) }
    }

    override fun lendCancelCode() = lendCall { it.lendCancelCode() }

    /** « Accepter » avec le compte Steam proposé par la demande, ou « Refuser ». Accepter ferme la session. */
    override fun lendAnswer(request: LendRequest, accept: Boolean) {
        if (!ui.lendBusy) lendAccepted = accept
        // Pas prise : la session qui finirait ensuite ne finirait pas pour ce prêt.
        lendCall({ lendAccepted = false }) { it.lendAnswer(request.id, accept, request.steam) }
    }

    /** « Copier le lien » du code de prêt : l'adresse du client web (`web`), sinon le lien des apps. */
    override fun lendCopyLink() {
        val code = state.lend.value?.code ?: return
        val ok = state.copyText(code.web.ifBlank { code.link })
        ui.lendCopy = if (ok) ShareCopy.COPIED else ShareCopy.FAILED
        val shown = ui.lendCopy
        main.postDelayed({ if (ui.lendCopy == shown) ui.lendCopy = null }, if (ok) 2500 else 8000)
    }

    // MARK: - Enregistrement de la session, côté hôte

    /** Un appel à Admin pour l'enregistrement est en cours (un second toucher n'en lance pas un autre). */
    private var recordingBusy = false
    /** Jusqu'à quand l'enregistrement demandé d'ici peut encore commencer (Clap, une fois) : passé ce délai, un autre l'a lancé. */
    private var clapping = 0L

    /**
     * « Enregistrer » ou « Arrêter l'enregistrement » (docs/link-ui.md, « Enregistrement de la session ») : Admin lance ou
     * arrête, hors du fil principal ; l'état rendu remplace l'ancien, l'avis « Enregistrement lancé… » vient ensuite du
     * signe de vie. Coupé dans Admin : la raison en avis ; un refus : son avis bref, tel que le cœur l'écrit.
     */
    override fun record() {
        if (!hostSession || recordingBusy) return
        val r = state.recording.value?.takeIf { it.available } ?: return
        if (!r.allowed && !r.active) {
            state.show(Capsule.RecordingNotice(r.texts.disabled), 6000)
            return
        }
        recordingBusy = true
        clapping = if (r.active) 0 else android.os.SystemClock.uptimeMillis() + 10_000
        lifecycleScope.launch {
            when (val reply = console().use { it.recording(app.device.id, !r.active) }) {
                is Reply.Ok -> reply.value?.let { state.recording.value = it }
                is Reply.Failed -> { clapping = 0; state.show(Capsule.RecordingNotice(reply.message.ifBlank { getString(R.string.add_unreachable) }), 6000) }
            }
            recordingBusy = false
        }
    }

    // MARK: - Prêt de l'ordinateur, côté ami

    /**
     * « Rendre l'ordinateur », confirmé : le cœur le rend à la Station (`leave`) puis finit la session sans erreur. Au-delà
     * de 6 s, on part quand même.
     */
    override fun giveBack() {
        ui.giveBackConfirm = false
        val l = loan ?: return
        if (quitting) return
        quitting = true
        ui.menuOpen = false
        ui.barOpen = false
        ui.pad.releaseAll()
        pads.capture()
        val h = handle
        if (h == 0L || state.ended.value != null) {
            Lend.leave(l)
            leave()
            return
        }
        ui.leaving = true
        // Au-delà de 6 s sans la page « Vous avez rendu l'ordinateur. », on part quand même.
        main.postDelayed({ if (!gaveBack()) leave() }, 6000)
        Native.sessionGiveBack(h)
    }

    /** Un emprunt fini parce que l'ami a rendu l'ordinateur : la carte de fin le dit (« Vous avez rendu l'ordinateur. »). */
    private fun gaveBack() = loan != null && state.lendEnd == LendEnd.LEFT && state.ended.value?.error != null

    /**
     * « Revenir » (la session a fini sans que le prêt finisse : réseau perdu, Kyber coupé) : la même demande d'emprunt,
     * puis une nouvelle session. L'hôte peut avoir à accepter (« En attente de {hôte}… ») ; un refus s'écrit dans la carte.
     */
    override fun comeBack() {
        val ask = borrowAsk ?: return
        if (comeBackJob?.isActive == true) return
        ui.comeBack = ComeBack(ComeBack.Step.WORKING)
        comeBackJob = lifecycleScope.launch {
            val first = Lend.borrow(ask)
            val reply = if (first is BorrowReply.Pending) {
                ui.comeBack = ComeBack(ComeBack.Step.WAITING)
                Lend.waitForHost(first.pending)
            } else first
            when (reply) {
                is BorrowReply.Ready -> {
                    // Partie en arrière-plan : Android n'ouvrirait pas la session ; le prêt reste 15 min à la Station.
                    if (!lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)) {
                        ui.comeBack = null
                        return@launch
                    }
                    app.handOverLoan(reply.loan, ask)
                    // `singleTask` : la demande arrive à cette activité même (`onNewIntent`), qui se refait avec le nouveau
                    // prêt. Avant, `finishSession()` la fermait aussitôt et rien ne s'ouvrait (AND-11).
                    startActivity(Intent(this@SessionActivity, SessionActivity::class.java).putExtra(EXTRA_BORROW, true))
                }
                is BorrowReply.Refused -> ui.comeBack = ComeBack(ComeBack.Step.FAILED, reply.message.ifBlank { getString(R.string.add_unreachable) })
                is BorrowReply.Pending -> ui.comeBack = ComeBack(ComeBack.Step.FAILED, getString(R.string.add_unreachable))
            }
        }
    }

    /** « Revenir » : la nouvelle session d'emprunt, dans cette activité refaite (l'ancienne session a fini). */
    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        if (intent.getBooleanExtra(EXTRA_BORROW, false)) {
            setIntent(intent)
            recreate()
        }
    }

    /** « Annuler » l'attente de l'hôte pendant « Revenir » : la demande est retirée chez l'hôte. */
    override fun comeBackCancel() {
        comeBackJob?.cancel()
        comeBackJob = null
        ui.comeBack = null
    }

    /** Un réglage de l'ordinateur changé depuis la session, retenu pour la suivante. */
    private fun saveSettings(f: (fr.leslignesclaires.kybernow.model.HostSettings) -> fr.leslignesclaires.kybernow.model.HostSettings) {
        host = host.copy(settings = f(host.settings))
        // Un invité n'écrit rien dans les ordinateurs de l'appareil : ses choix valent pour cette session.
        if (hostSession) app.hosts.update(host.id) { it.copy(settings = f(it.settings)) }
    }

    /** Lettres A à Z et chiffres : code Linux, pour le scancode de kynput. */
    private fun androidKeyToEvdev(code: Int): Int {
        val letters = intArrayOf(30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50, 49, 24, 25, 16, 19, 31, 20, 22, 47, 17, 45, 21, 44)
        return when (code) {
            in KeyEvent.KEYCODE_A..KeyEvent.KEYCODE_Z -> letters[code - KeyEvent.KEYCODE_A]
            KeyEvent.KEYCODE_0 -> 11
            in KeyEvent.KEYCODE_1..KeyEvent.KEYCODE_9 -> 2 + code - KeyEvent.KEYCODE_1
            else -> -1
        }
    }

    // MARK: - Souris

    /** Souris Auto / Bureau / Jeu : capture du pointeur (déplacements bruts) quand un jeu le veut. */
    private fun updateMouseMode() {
        if (!mouseSeen || !ui.keyboardMouseAllowed()) return
        val p = state.pointer.value
        val visibleFor = if (p.shownAt > 0 && !p.remoteHidden) (System.currentTimeMillis() - p.shownAt).toDouble() else 0.0
        val want = Native.mouseWantsRelative(ui.mouseMode, state.gameFullscreen.value, p.remoteHidden, visibleFor, relative)
        if (want == relative) return
        relative = want
        Native.inputSetRelative(handle, want)
        relativeMotion.reset()
        if (want) {
            surfaceView.requestPointerCapture()
            // Chaque déplacement brut tout de suite, sans attendre l'image suivante d'Android (Android 11 et après).
            PadTimes.readAtOnce(surfaceView, mouse = true)
        } else surfaceView.releasePointerCapture()
        surfaceView.pointerIcon = PointerIcon.getSystemIcon(this, PointerIcon.TYPE_NULL)
    }

    private fun capturedMouse(e: MotionEvent): Boolean {
        // Un invité à qui l'hôte retire la souris pendant que le pointeur est capturé : rien ne part.
        if (!ui.keyboardMouseAllowed()) return true
        val h = handle
        when (e.actionMasked) {
            // Android regroupe les déplacements bruts : l'historique compte aussi, et les fractions sont gardées pour le
            // suivant (AND-13 : avant, seul le dernier échantillon partait, arrondi).
            MotionEvent.ACTION_MOVE -> {
                for (i in 0 until e.historySize) relativeMotion.add(e.getHistoricalX(i), e.getHistoricalY(i))
                relativeMotion.add(e.x, e.y)
                relativeMotion.take { dx, dy -> Native.inputMouseMove(h, dx, dy) }
            }
            MotionEvent.ACTION_BUTTON_PRESS -> {
                Native.inputModifiers(h, e.metaState)
                Native.inputMouseButton(h, button(e.actionButton), true)
            }
            MotionEvent.ACTION_BUTTON_RELEASE -> Native.inputMouseButton(h, button(e.actionButton), false)
            MotionEvent.ACTION_SCROLL -> {
                Native.inputModifiers(h, e.metaState)
                Native.inputWheel(h, e.getAxisValue(MotionEvent.AXIS_HSCROLL), -e.getAxisValue(MotionEvent.AXIS_VSCROLL))
            }
        }
        return true
    }

    private fun button(b: Int) = when (b) {
        MotionEvent.BUTTON_SECONDARY -> 1
        MotionEvent.BUTTON_TERTIARY -> 2
        MotionEvent.BUTTON_BACK -> 3
        MotionEvent.BUTTON_FORWARD -> 4
        else -> 0
    }

    /** Coordonnées de la vue → pixels de l'écran de l'ordinateur. */
    private fun viewToHost(x: Float, y: Float): Pair<Double, Double>? {
        val d = state.display.value ?: return null
        val v = surfaceView
        if (v.width == 0 || v.height == 0) return null
        val lx = (x - v.left) / v.width
        val ly = (y - v.top) / v.height
        return (lx.coerceIn(0f, 1f) * d.width).toDouble() to (ly.coerceIn(0f, 1f) * d.height).toDouble()
    }

    /** La souris (non capturée) à cet endroit de la vue : le calcul de [viewToHost], sans objet par mouvement (AND-26). */
    private fun mouseMoveTo(h: Long, x: Float, y: Float) {
        val d = state.display.value ?: return
        val v = surfaceView
        if (v.width == 0 || v.height == 0) return
        val lx = ((x - v.left) / v.width).coerceIn(0f, 1f)
        val ly = ((y - v.top) / v.height).coerceIn(0f, 1f)
        Native.pointerMoveTo(h, (lx * d.width).toDouble(), (ly * d.height).toDouble())
    }

    /** Pixels de l'ordinateur par pixel de l'image à l'écran (gain du pavé tactile). */
    private fun hostPerViewPixel(): Double {
        val d = state.display.value ?: return 1.0
        return if (surfaceView.width > 0) d.width.toDouble() / surfaceView.width else 1.0
    }

    private fun placePointer(p: PointerState) {
        val d = state.display.value
        // Manette ou télécommande en souris : toujours dessiné (Windows cache le sien sans souris branchée).
        val forced = ui.padMouse || ui.remoteMouse
        if (d == null || !p.visible || (p.remoteHidden && !forced) || relative || d.width == 0) {
            pointerView.place(0f, 0f, false)
            return
        }
        val v = surfaceView
        pointerView.place((v.left + p.x / d.width * v.width).toFloat(), (v.top + p.y / d.height * v.height).toFloat(), true, v.width.toFloat() / d.width)
    }

    // MARK: - Clavier, télécommande, manettes

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        val down = event.action == KeyEvent.ACTION_DOWN
        val code = event.keyCode
        uiKeys.pressed(event)
        // Une touche n'est pas un clic de souris (voir `share`).
        if (down) mouseClick = false
        // Avant l'image, après elle, sur une page d'échec : rien ne part à l'ordinateur, tout va à la page (les étapes, « Annuler »).
        if (!stage.done && code !in SYSTEM_KEYS) return pageKey(event, uiKeys, ::closePage) { super.dispatchKeyEvent(it) }
        // Volume, alimentation : au système.
        if (down && (ui.anythingModal() || pads.captured || !ui.keyboardMouseAllowed())) stay()
        if (code in SYSTEM_KEYS) {
            return super.dispatchKeyEvent(event)
        }
        // Bouton Retour (ou Suivant) de la souris : Android en fait aussi la touche Retour, qui ouvrait la barre en plus du
        // bouton envoyé à l'ordinateur (AND-24). Sur l'image, seul le bouton part ; barre ou menu ouverts, il les ferme.
        if ((code == KeyEvent.KEYCODE_BACK || code == KeyEvent.KEYCODE_FORWARD) && event.isFromSource(InputDevice.SOURCE_MOUSE) && !ui.covering) {
            return true
        }
        // Manettes (Retour et Menu d'une manette, comme sa touche Select ou Start, partent au jeu).
        val fromPad = event.device?.let(Gamepads::isGamepad) == true
        if (Gamepads.isGamepadEvent(event) || (fromPad && (code == KeyEvent.KEYCODE_BACK || code == KeyEvent.KEYCODE_MENU))) {
            if (pads.captured || ui.anythingModal() || reconnecting()) {
                // Menu ouvert : la manette pilote l'app ; A valide, B ou Retour ferme.
                // Le relâché d'un bouton enfoncé avant (L1 + R1 + Start + Select) ne compte pas,
                // et les autres boutons sont avalés : Android en ferait OK ou Menu.
                // Tenu depuis le jeu, il se répète : pas un appui.
                if (down) { if (event.repeatCount > 0 && code !in padDowns) return true; padDowns += code } else if (!padDowns.remove(code)) return true
                // L1 + R1 + Start + Select ferme comme elle a ouvert : le cœur ne voit plus les boutons.
                if (down && host.settings.combo && MENU_COMBO.all { it in padDowns } && !reconnecting()) {
                    padDowns.clear()
                    ui.leaveAsk = false
                    if (tv) resume() else { closeSettings(); ui.typing = false; ui.giveBackConfirm = false; ui.shortcuts = null; ui.barOpen = false }
                    return true
                }
                if (code == KeyEvent.KEYCODE_BUTTON_B || code == KeyEvent.KEYCODE_BACK) { if (!down) closeTop(); return true }
                return when (code) {
                    KeyEvent.KEYCODE_BUTTON_A -> super.dispatchKeyEvent(KeyEvent(event.action, KeyEvent.KEYCODE_DPAD_CENTER))
                    KeyEvent.KEYCODE_DPAD_UP, KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.KEYCODE_DPAD_LEFT, KeyEvent.KEYCODE_DPAD_RIGHT, KeyEvent.KEYCODE_DPAD_CENTER -> super.dispatchKeyEvent(event)
                    else -> true
                }
            }
            if (!padsRouted()) {
                // Un invité sans les manettes : elles n'envoient rien (le cœur ne lui laisse pas ses touches de manette, même
                // avec le clavier et la souris). Faute de la combinaison, que ces touches forment, Retour, Select et Start
                // ouvrent le menu : une manette seule peut quitter.
                val menuKey = code == KeyEvent.KEYCODE_BACK || code == KeyEvent.KEYCODE_MENU || code == KeyEvent.KEYCODE_BUTTON_SELECT || code == KeyEvent.KEYCODE_BUTTON_START
                if (!down && menuKey && event.repeatCount == 0) toggleMenu(fromPad = true)
                return true
            }
            if (state.padTimes.measure(event.eventTime) { pads.key(event) }) return true
            return super.dispatchKeyEvent(event)
        }
        // Retour (télécommande, geste du téléphone) : menu ou barre.
        if (code == KeyEvent.KEYCODE_BACK || code == KeyEvent.KEYCODE_ESCAPE && !isKeyboard(event)) {
            if (!down) {
                if (!closeTop()) {
                    // Retour part à l'ordinateur comme Échap si le réglage le veut ; jamais pour un invité sans le clavier.
                    if (tv && !host.settings.backOpensMenu && ui.keyboardMouseAllowed()) Sc.press(handle, Sc.ESC) else toggleMenu()
                }
            }
            return true
        }
        if (isKeyboard(event)) {
            shortcuts.keyboardUsed()
            // Ctrl+Alt+Maj+/ (la touche qui écrit « / », avec ou sans Maj) : la liste des raccourcis, ouverte ou fermée,
            // même par-dessus un menu ; Échap la ferme.
            if (event.isCtrlPressed && event.isAltPressed && event.isShiftPressed && ShortcutKeys.isListKey(event)) {
                if (down && event.repeatCount == 0 && !ui.settingsOpen) toggleShortcuts()
                return true
            }
            if (ui.shortcutsOpen && code == KeyEvent.KEYCODE_ESCAPE) {
                if (!down) ui.shortcuts = null
                return true
            }
            if (ui.settingsOpen && code == KeyEvent.KEYCODE_ESCAPE) {
                if (!down) closeTop()
                return true
            }
        }
        // Ce qu'un raccourci a ouvert, le même le ferme.
        if (down && event.repeatCount == 0 && isKeyboard(event) && event.isCtrlPressed && event.isAltPressed && event.isShiftPressed && !reconnecting()) {
            if (code == KeyEvent.KEYCODE_S && ui.statsOpen || code == KeyEvent.KEYCODE_M && (ui.menuOpen || ui.barOpen)) { if (tv) resume() else ui.barOpen = false; return true }
        }
        if (ui.anythingModal() || reconnecting()) return !uiKeys.takes(event) || super.dispatchKeyEvent(event)
        // Clavier physique : scancode Linux → scancode Windows.
        if (isKeyboard(event)) {
            if (down && event.isCtrlPressed && event.isAltPressed && event.isShiftPressed) {
                when (code) {
                    KeyEvent.KEYCODE_M -> { Native.inputReleaseAll(handle); toggleMenu(); return true }
                    KeyEvent.KEYCODE_Q -> { Native.inputReleaseAll(handle); ui.leave(); return true }
                    KeyEvent.KEYCODE_V -> { setMicrophone(!ui.micChoice); return true }
                    // P : « Stylet : Pression / Souris », avec l'avis bref « Stylet : souris » / « Stylet : pression ».
                    KeyEvent.KEYCODE_P -> { setPen(PenMode.toggled(host.settings.pen), notice = true); return true }
                    // Les autres raccourcis de docs/link-ui.md : C caméra, D se déconnecter, R enregistrer, S statistiques.
                    KeyEvent.KEYCODE_C -> { toggleCamera(); return true }
                    KeyEvent.KEYCODE_D -> { Native.inputReleaseAll(handle); ui.leave(); return true }
                    KeyEvent.KEYCODE_R -> { record(); return true }
                    KeyEvent.KEYCODE_S -> { Native.inputReleaseAll(handle); ui.statsOpen = true; return true }
                }
            }
            // Un invité sans le clavier : ses touches ne partent pas.
            if (!ui.keyboardMouseAllowed()) return true
            val sc = Native.scancode(event.scanCode)
            if (sc >= 0) {
                // Face à un Mac, Ctrl et ⊞ échangés avec « Ctrl agit comme ⌘ » (le cœur).
                if (event.repeatCount == 0) Native.inputKeyTyped(handle, sc, down)
                return true
            }
            // Touche sans code matériel (clavier logiciel, certains claviers Bluetooth) : le texte.
            if (down) event.unicodeChar.takeIf { it > 0 }?.let { Native.inputText(handle, String(Character.toChars(it))); return true }
            return super.dispatchKeyEvent(event)
        }
        // Télécommande (flèches et Entrée vers l'ordinateur : pas pour un invité sans le clavier et la souris).
        if (!ui.keyboardMouseAllowed()) return true
        if (remote.key(event)) return true
        return super.dispatchKeyEvent(event)
    }

    /** Les manettes de l'appareil partent à l'ordinateur : toujours pour l'hôte, pour un invité qui a les manettes. */
    private fun padsAllowed() = guest == null || state.shareRole.value.pads

    /**
     * Les manettes de l'appareil sont lues par l'app : elles partent à l'ordinateur ([padsAllowed]), ou elles
     * pilotent la souris (« Manette en souris », que seul un invité qui a le clavier et la souris peut mettre).
     */
    private fun padsRouted() = padsAllowed() || pads.asMouse

    /**
     * Ce qui prend les touches (clavier, manette). La barre pilotée à la manette passe par `pads.captured`. La souris, elle,
     * s'arrête dès que quelque chose recouvre l'image (`SessionUi.covering`).
     */
    private fun SessionUi.anythingModal() = tv && this@SessionActivity.state.idle.value?.visible == true || menuOpen || panel != null || typing || leaveAsk || giveBackConfirm || shortcutsOpen || settingsOpen

    /**
     * Une touche d'un vrai clavier : un clavier alphabétique qui donne le code matériel de la touche. Un appareil virtuel
     * compte aussi quand il donne ce code (clavier d'un PC relayé, comme Samsung DeX sur ordinateur) ; le clavier de
     * l'écran, lui, n'en donne pas (`scanCode` à 0) et passe par le texte.
     */
    private fun isKeyboard(e: KeyEvent): Boolean {
        val d = e.device ?: return false
        return d.keyboardType == InputDevice.KEYBOARD_TYPE_ALPHABETIC && e.scanCode > 0
    }

    override fun dispatchGenericMotionEvent(event: MotionEvent): Boolean {
        if (event.isFromSource(InputDevice.SOURCE_JOYSTICK) && event.action == MotionEvent.ACTION_MOVE) {
            if (!pads.captured) state.padTimes.read(event)
            if (!pads.captured && !ui.anythingModal() && padsRouted() && state.padTimes.measure(PadTimes.eventTime(event)) { pads.motion(event) }) return true
            return super.dispatchGenericMotionEvent(event)
        }
        // Survol du stylet (tout près de l'écran, sans le toucher) : sur l'image seulement, pas sous la barre ou un menu.
        // Barre ou menu ouverts : le stylet qui survolait l'image s'en va (les menus prennent le survol).
        if (event.isFromSource(InputDevice.SOURCE_CLASS_POINTER) && StylusInput.isPen(event)) {
            if (!ui.covering && ui.keyboardMouseAllowed()) {
                if (stylus.onHover(event)) return true
            } else {
                stylus.away()
            }
        }
        // Un bouton relâché pendant que la barre s'ouvre : le relâché part quand même, rien ne reste enfoncé sur l'ordinateur.
        if (event.isFromSource(InputDevice.SOURCE_MOUSE) && ui.covering && event.actionMasked == MotionEvent.ACTION_BUTTON_RELEASE && ui.keyboardMouseAllowed()) {
            Native.inputMouseButton(handle, button(event.actionButton), false)
        }
        // Barre, statistiques ou feuille ouvertes (`covering`, AND-14) : clics et molette vont à l'interface, pas aussi à
        // l'ordinateur.
        if (event.isFromSource(InputDevice.SOURCE_MOUSE) && !ui.covering && ui.keyboardMouseAllowed()) {
            if (!mouseSeen) {
                mouseSeen = true
                surfaceView.pointerIcon = PointerIcon.getSystemIcon(this, PointerIcon.TYPE_NULL)
                updateMouseMode()
            }
            val h = handle
            when (event.actionMasked) {
                MotionEvent.ACTION_HOVER_MOVE, MotionEvent.ACTION_MOVE -> mouseMoveTo(h, event.x, event.y)
                MotionEvent.ACTION_BUTTON_PRESS -> {
                    Native.inputModifiers(h, event.metaState)
                    Native.inputMouseButton(h, button(event.actionButton), true)
                }
                MotionEvent.ACTION_BUTTON_RELEASE -> Native.inputMouseButton(h, button(event.actionButton), false)
                MotionEvent.ACTION_SCROLL -> {
                    Native.inputModifiers(h, event.metaState)
                    Native.inputWheel(h, event.getAxisValue(MotionEvent.AXIS_HSCROLL), -event.getAxisValue(MotionEvent.AXIS_VSCROLL))
                }
                else -> return super.dispatchGenericMotionEvent(event)
            }
            return true
        }
        return super.dispatchGenericMotionEvent(event)
    }

    override fun dispatchTouchEvent(ev: MotionEvent): Boolean {
        if (ev.actionMasked == MotionEvent.ACTION_DOWN && (ui.covering || state.idle.value != null || !ui.keyboardMouseAllowed())) stay()
        if (ev.actionMasked == MotionEvent.ACTION_DOWN) mouseClick = ev.isFromSource(InputDevice.SOURCE_MOUSE)
        // Une souris (pas un doigt) qui clique hors capture : boutons gérés par dispatchGenericMotionEvent.
        // La manette à l'écran ne prend que les doigts : la souris reste une souris.
        if (ev.isFromSource(InputDevice.SOURCE_MOUSE) && !ui.covering) {
            val h = handle
            when (ev.actionMasked) {
                MotionEvent.ACTION_MOVE -> if (ui.keyboardMouseAllowed()) mouseMoveTo(h, ev.x, ev.y)
            }
            return true
        }
        return super.dispatchTouchEvent(ev)
    }
}

/** Le prêt d'un ami qui n'est plus connecté l'attend un quart d'heure. */
private const val LOAN_STAYS_MS = 900_000L
