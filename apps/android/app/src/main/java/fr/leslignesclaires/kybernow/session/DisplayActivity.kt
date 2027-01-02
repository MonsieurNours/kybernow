package fr.leslignesclaires.kybernow.session

import android.content.pm.ActivityInfo
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.Gravity
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.PointerIcon
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.View
import android.view.WindowManager
import android.widget.FrameLayout
import androidx.activity.addCallback
import androidx.appcompat.app.AppCompatActivity
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.ComposeView
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import fr.leslignesclaires.kybernow.KyberNowApp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.block.CrystalSteps
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.core.Native
import fr.leslignesclaires.kybernow.core.NearOpened
import fr.leslignesclaires.kybernow.core.Relays
import fr.leslignesclaires.kybernow.model.Gamepads
import fr.leslignesclaires.kybernow.model.Host
import fr.leslignesclaires.kybernow.model.Journal
import fr.leslignesclaires.kybernow.model.NearCenter
import fr.leslignesclaires.kybernow.model.Profile
import fr.leslignesclaires.kybernow.model.SessionMode
import fr.leslignesclaires.kybernow.model.screenDisplay
import fr.leslignesclaires.kybernow.ui.AppFrame
import fr.leslignesclaires.kybernow.ui.KnTheme
import fr.leslignesclaires.kybernow.ui.connection.Problems
import fr.leslignesclaires.kybernow.ui.cristal.texts
import fr.leslignesclaires.kybernow.ui.home.tint
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import org.json.JSONObject

/**
 * Cet appareil est un écran de plus d'un ordinateur (docs/ecran-en-plus.md) : l'image seule, et les gestes sur elle. Ni
 * son, ni manettes, ni barre de session ; un mot et « Arrêter » au début, puis d'un geste. Une activité à part : la session
 * ordinaire n'en sait rien.
 *
 * Aucun déplacement relatif ne part jamais, la Station les refuse : le doigt touche là où il est, la souris pointe là où
 * elle est.
 */
class DisplayActivity : AppCompatActivity(), SurfaceHolder.Callback {
    private val app get() = KyberNowApp.instance
    private val main = Handler(Looper.getMainLooper())
    private lateinit var opened: NearOpened
    private lateinit var host: Host
    private lateinit var state: SessionState
    private lateinit var surfaceView: SurfaceView
    private lateinit var pointerView: PointerView
    private lateinit var overlay: ComposeView
    private lateinit var touch: TouchInput
    private lateinit var stylus: StylusInput
    private lateinit var stage: SessionStage
    private val board = DisplayBoard()
    private val topSwipe = TopSwipe(::stir)
    private val keys = UiKeys()
    private var tv = false
    private var refresh = 60
    private var quitting = false
    private var left = false
    private var mouseSeen = false
    @Volatile private var handle = 0L
    private val wifi by lazy { LowLatencyWifi(this) }
    private val vsync by lazy { VsyncClock(app.form == FormFactor.TV) { screenDisplay } }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        app.sessions.update { it + 1 }
        // Remise perdue (activité ou processus recréés) : pas d'écran, la Station le retire faute de signe de vie.
        opened = app.takeDisplay() ?: run { finish(); return }
        host = app.hosts.get(opened.computerId) ?: run { finish(); return }
        tv = app.form == FormFactor.TV
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        WindowCompat.setDecorFitsSystemWindows(window, false)
        WindowInsetsControllerCompat(window, window.decorView).systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        state = SessionState(this, app.gamepads).apply { computerName = host.name }
        touch = TouchInput(PointerOut.native { handle }, ::toHost) { 1.0 }.apply { direct = true }
        stylus = StylusInput(PenOut.native { handle }, PointerOut.native { handle }, ::toHost)

        val full = FrameLayout.LayoutParams.MATCH_PARENT
        val root = FrameLayout(this)
        surfaceView = SurfaceView(this).apply {
            holder.addCallback(this@DisplayActivity)
            isFocusable = true
            isFocusableInTouchMode = true
            setOnTouchListener { _, e ->
                if (!live) true
                else if (stylus.claims(e)) stylus.onTouch(e)
                else if (!e.isFromSource(InputDevice.SOURCE_TOUCHSCREEN)) false
                else topSwipe.take(e, resources.displayMetrics.density, touch::onTouch)
            }
        }
        root.addView(surfaceView, FrameLayout.LayoutParams(full, full, Gravity.CENTER))
        pointerView = PointerView(this, if (tv) 2f else 1f)
        root.addView(pointerView, FrameLayout.LayoutParams(full, full))
        overlay = ComposeView(this).apply {
            visibility = View.GONE
            setContent { KnTheme(app.form) { AppFrame(app.form, app.appearance.current.value) { AsDisplay(board, host.name, opened.place, tv, hidden = { board.frame = androidx.compose.ui.geometry.Rect.Zero; this@DisplayActivity.overlay.visibility = View.GONE; surfaceView.requestFocus() }, stop = ::quit) } } }
        }
        root.addView(overlay, FrameLayout.LayoutParams(full, full))
        setContentView(root)
        root.addOnLayoutChangeListener { _, l, t, r, b, ol, ot, or, ob ->
            if (r - l != or - ol || b - t != ob - ot) root.post { state.videoSize.value?.let { (w, h) -> fitSurface(w, h) } }
        }
        stage = SessionStage(
            this, root, host.name, "", "", CrystalSteps.Route.Computer, cancel = ::quit,
            journal = { if (tv) leave(Handovers.Then.JOURNAL) else lifecycleScope.launch { Journal.share(this@DisplayActivity, getString(R.string.journal_send)) } },
            edge = opened.place,
        )
        surfaceView.visibility = View.INVISIBLE
        stage.onShown { surfaceView.visibility = View.VISIBLE }
        // Le geste Retour montre « Arrêter », et le cache : deux Retour de suite n'arrêtent rien.
        onBackPressedDispatcher.addCallback(this) { back() }
        start()
        observe()
    }

    /** Les paramètres d'une session ordinaire de cet ordinateur, avec l'écran déjà fait : le cœur en retire le son, le HDR et PyroWave. */
    private fun start() {
        refresh = opened.refresh.takeIf { it > 0 } ?: 60
        window.attributes = window.attributes.apply { preferredRefreshRate = refresh.toFloat() }
        val mode = Triple(opened.width, opened.height, refresh)
        val params = JSONObject()
            .put("console_host", host.address).put("console_port", host.port)
            .put("user", host.user).put("password", app.hosts.password(host.id) ?: "")
            .put("console_fingerprint", host.fingerprint ?: JSONObject.NULL)
            .put("device", JSONObject(app.device.json()))
            .put("mode", JSONObject().put("width", mode.first).put("height", mode.second).put("refresh", refresh))
            .put("audio_channels", 0).put("virtual_display", false)
            .put("settings", SessionMode.plan(host, app.decoders, mode, host.settings.profile.takeIf { it != Profile.MAX } ?: Profile.DESKTOP).settings)
            .put("auto_reconnect", true).put("gamepad_xbox360", false).put("clipboard", false).put("combo", false)
            .put("recovery", JSONObject().put("watch_image", true).put("restart_station", false))
            .put("near", opened.json)
        if (!host.fromAccount && !Relays.off) host.relayRoute?.let { params.put("route", "auto").put("relay", JSONObject(it)) }
        if (host.fromAccount && !app.accounts.putSession(host, params)) return giveUp()
        handle = Native.sessionStart(params.toString(), null, state, refresh)
        if (handle == 0L) giveUp()
    }

    /** Rien ne s'est ouvert : l'ordinateur reprend son écran tout de suite, sans attendre les 20 s sans signe de vie. */
    private fun giveUp() {
        app.near.center.end(opened.computerId, opened.id)
        finish()
    }

    private fun observe() = lifecycleScope.launch {
        repeatOnLifecycle(Lifecycle.State.CREATED) {
            launch { state.videoSize.collect { it?.let { (w, h) -> fitSurface(w, h) } } }
            launch {
                state.phase.collect { p ->
                    board.lost = p == Phase.RECONNECTING && state.firstImageAt.get() != 0L
                    if (board.lost) { Native.inputReleaseAll(handle); showBoard() }
                    when (p) {
                        Phase.STREAMING -> stage.enter {
                            WindowInsetsControllerCompat(window, window.decorView).hide(WindowInsetsCompat.Type.systemBars())
                            if (app.form == FormFactor.PHONE) requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_FULL_SENSOR
                            surfaceView.requestFocus()
                            stir()
                        }
                        Phase.PREPARING -> stage.at(CrystalSteps.Stage.Preparing)
                        Phase.CONNECTING -> stage.at(CrystalSteps.Stage.Connecting)
                        Phase.FIRST_IMAGES -> stage.at(CrystalSteps.Stage.FirstImages)
                        else -> {}
                    }
                }
            }
            launch {
                state.ended.collect { e ->
                    if (e == null) return@collect
                    // Voulue, d'ici ou de l'ordinateur : l'image se referme. Sinon, la page dit ce qui manque.
                    if (quitting || e.error == null || state.nearEnd != null) leave() else failed(e)
                }
            }
            launch { combine(state.pointer, state.display) { p, _ -> p }.collect(::placePointer) }
            launch { state.pointerShape.collect { it?.let { (b, hot) -> pointerView.setShape(b, hot.first, hot.second) } } }
            launch {
                app.near.center.events.collect { e ->
                    when (e) {
                        is NearCenter.Event.End -> if (e.computer == opened.computerId) quit()
                        // Une session commence sur l'ordinateur : le mot se lit, puis l'image se referme (la Station attend 1,5 s).
                        is NearCenter.Event.Leaving -> if (e.computer == opened.computerId && !board.leaving) {
                            releaseAll()
                            board.leaving = true
                            showBoard()
                            main.postDelayed(::quit, LEAVING_MS)
                        }
                        else -> {}
                    }
                }
            }
        }
    }

    /** L'image est là, et rien ne la quitte : les gestes vont à l'ordinateur. Avant, pendant « Une session commence » et sans liaison, rien ne part. */
    private val live get() = handle != 0L && stage.done && !quitting && !board.leaving && !board.lost

    // « Arrêter »

    private var stirredAt = 0L

    /** Un geste de la personne : le mot et « Arrêter » reviennent, au plus deux fois par seconde. */
    private fun stir() {
        if (!stage.done || left) return
        val now = android.os.SystemClock.uptimeMillis()
        if (now - stirredAt < 500) return
        stirredAt = now
        if (overlay.visibility != View.VISIBLE) board.came++
        board.stirred++
        showBoard()
    }

    private fun showBoard() {
        if (left || !stage.done) return
        overlay.visibility = View.VISIBLE
        // Les touches vont à la vue qui a le focus d'Android : sans cela, OK allait à l'image et n'arrêtait rien.
        if (tv || board.lost) overlay.requestFocus()
    }

    private fun back() {
        if (!stage.done) quit()
        else if (overlay.visibility == View.VISIBLE) { if (!board.lost) board.shown = false }
        else { stirredAt = 0; stir() }
    }

    private fun quit() {
        if (quitting) { if (state.ended.value != null) leave(); return }
        quitting = true
        main.removeCallbacksAndMessages(null)
        app.near.center.end(opened.computerId, opened.id)
        if (handle != 0L) Native.sessionStop(handle)
        leave()
    }

    private fun leave(then: Handovers.Then = Handovers.Then.NOTHING) {
        if (isFinishing || left) return
        left = true
        overlay.visibility = View.GONE
        // Aucune image gardée : c'est celle d'un autre écran que celui de l'ordinateur.
        Handovers.back(Handovers.Return(host.id, null, then, display = state.firstImageAt.get() != 0L))
        stage.leave(null) { if (!isFinishing) { finish(); noTransition() } }
    }

    private fun failed(e: Ended) {
        if (left) return
        overlay.visibility = View.GONE
        // Plus d'image : l'appareil peut s'endormir sur cette page.
        window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        app.near.center.end(opened.computerId, opened.id)
        stage.fail {
            val t = texts()
            val p = Problems(t, host.name, ::leaveHome)
            val why = e.error.orEmpty()
            // Redemander un écran se fait depuis l'accueil : l'accord, la place et l'ordinateur peuvent avoir changé.
            if (state.firstImageAt.get() != 0L) p.ended(why, "", null) else p.failed(getString(R.string.session_failed), why, null)
        }
    }
    private fun leaveHome() = leave()

    // Image

    private fun fitSurface(vw: Int, vh: Int) {
        SessionSurface.fit(surfaceView, vw, vh)?.let { r -> stage.video(r.left, r.top, r.width(), r.height()) }
        // L'image a bougé (rotation, fenêtre) : le pointeur la suit sans attendre un geste.
        surfaceView.post { if (!left) placePointer(state.pointer.value) }
    }

    override fun surfaceCreated(holder: SurfaceHolder) {
        val s = holder.surface
        SessionSurface.frameRate(s, refresh)
        if (handle != 0L) Native.sessionSetSurface(handle, s, refresh)
        PadTimes.readAtOnce(surfaceView)
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {}

    override fun surfaceDestroyed(holder: SurfaceHolder) { if (handle != 0L) Native.sessionSetSurface(handle, null, 0) }

    // Gestes

    private fun toHost(x: Float, y: Float): Pair<Double, Double>? {
        val d = state.display.value ?: return null
        val v = surfaceView
        if (v.width == 0 || v.height == 0) return null
        return (((x / v.width).coerceIn(0f, 1f)) * d.width).toDouble() to (((y / v.height).coerceIn(0f, 1f)) * d.height).toDouble()
    }

    private fun placePointer(p: PointerState) {
        val d = state.display.value
        if (d == null || !p.visible || p.remoteHidden || d.width == 0) return pointerView.place(0f, 0f, false)
        val v = surfaceView
        pointerView.place((v.left + p.x / d.width * v.width).toFloat(), (v.top + p.y / d.height * v.height).toFloat(), true, v.width.toFloat() / d.width)
    }

    /** La souris passe sous « Arrêter » : elle est à la barre, pas à l'ordinateur. */
    private fun onBoard(e: MotionEvent) = overlay.visibility == View.VISIBLE && board.frame.let { !it.isEmpty && it.contains(androidx.compose.ui.geometry.Offset(e.x, e.y)) }

    override fun dispatchGenericMotionEvent(event: MotionEvent): Boolean {
        if (!live) return super.dispatchGenericMotionEvent(event)
        if (event.isFromSource(InputDevice.SOURCE_CLASS_POINTER) && StylusInput.isPen(event)) {
            if (onBoard(event)) stylus.away() else return stylus.onHover(shifted(event))
        } else if (event.isFromSource(InputDevice.SOURCE_MOUSE)) {
            if (!mouseSeen) { mouseSeen = true; surfaceView.pointerIcon = PointerIcon.getSystemIcon(this, PointerIcon.TYPE_NULL) }
            if (event.actionMasked == MotionEvent.ACTION_BUTTON_RELEASE) Native.inputMouseButton(handle, button(event.actionButton), false)
            else if (!onBoard(event)) {
                mouse(event)
                return true
            } else stir()
        }
        return super.dispatchGenericMotionEvent(event)
    }

    /** Un bouton tenu, la souris bouge comme un toucher. */
    override fun dispatchTouchEvent(event: MotionEvent): Boolean {
        if (live && event.isFromSource(InputDevice.SOURCE_MOUSE) && !onBoard(event)) { mouse(event); return true }
        return super.dispatchTouchEvent(event)
    }

    private fun mouse(e: MotionEvent) {
        val at = toHost(e.x - surfaceView.left, e.y - surfaceView.top) ?: return
        when (e.actionMasked) {
            MotionEvent.ACTION_HOVER_MOVE, MotionEvent.ACTION_MOVE, MotionEvent.ACTION_HOVER_ENTER -> { Native.pointerMoveTo(handle, at.first, at.second); stir() }
            MotionEvent.ACTION_BUTTON_PRESS -> {
                // La Station veut une position de cet appareil avant chaque appui.
                Native.pointerMoveTo(handle, at.first, at.second)
                Native.inputModifiers(handle, e.metaState)
                Native.inputMouseButton(handle, button(e.actionButton), true)
            }
            MotionEvent.ACTION_SCROLL -> {
                Native.inputModifiers(handle, e.metaState)
                Native.inputWheel(handle, e.getAxisValue(MotionEvent.AXIS_HSCROLL), -e.getAxisValue(MotionEvent.AXIS_VSCROLL))
            }
        }
    }

    /** L'événement, compté depuis l'image. */
    private fun shifted(e: MotionEvent): MotionEvent = e.apply { offsetLocation(-surfaceView.left.toFloat(), -surfaceView.top.toFloat()) }

    private fun button(b: Int) = when (b) {
        MotionEvent.BUTTON_SECONDARY -> 1
        MotionEvent.BUTTON_TERTIARY -> 2
        MotionEvent.BUTTON_BACK -> 3
        MotionEvent.BUTTON_FORWARD -> 4
        else -> 0
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        val down = event.action == KeyEvent.ACTION_DOWN
        val code = event.keyCode
        keys.pressed(event)
        if (!stage.done && code !in SessionActivity.SYSTEM_KEYS) return pageKey(event, keys, ::quit) { super.dispatchKeyEvent(it) }
        if (code in SessionActivity.SYSTEM_KEYS) return super.dispatchKeyEvent(event)
        if (event.device?.keyboardType == InputDevice.KEYBOARD_TYPE_ALPHABETIC && event.scanCode > 0 && code != KeyEvent.KEYCODE_BACK) {
            if (!live) return super.dispatchKeyEvent(event)
            val sc = Native.scancode(event.scanCode)
            if (sc >= 0) { if (event.repeatCount == 0) Native.inputKeyTyped(handle, sc, down) }
            else if (down) event.unicodeChar.takeIf { it > 0 }?.let { Native.inputText(handle, String(Character.toChars(it))) }
            return true
        }
        // Le bouton Retour d'une souris part à l'ordinateur, comme bouton.
        if (code == KeyEvent.KEYCODE_BACK && event.isFromSource(InputDevice.SOURCE_MOUSE)) return true
        if (code == KeyEvent.KEYCODE_BACK || code == KeyEvent.KEYCODE_BUTTON_B) { if (!down) back(); return true }
        // Télécommande, manette : elles ne pilotent pas l'ordinateur d'ici, elles montrent « Arrêter » et le choisissent.
        if (overlay.visibility != View.VISIBLE) { if (down) { stirredAt = 0; stir() }; return true }
        if (!keys.takes(event)) return true
        stir()
        return super.dispatchKeyEvent(if (code == KeyEvent.KEYCODE_BUTTON_A) KeyEvent(event.action, KeyEvent.KEYCODE_DPAD_CENTER) else if (Gamepads.isGamepadEvent(event)) return true else event)
    }

    // Cycle de vie

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (!::stage.isInitialized) return
        KeyCapture.set(this, hasFocus)
        if (!hasFocus) releaseAll()
    }

    private fun releaseAll() {
        touch.cancel()
        stylus.cancel()
        if (handle != 0L) Native.inputReleaseAll(handle)
    }

    override fun onPause() {
        super.onPause()
        if (!::stage.isInitialized) return
        releaseAll()
        vsync.stop()
        wifi.release()
        KeyCapture.set(this, false)
        if (handle != 0L) Native.sessionSetBackground(handle, true)
    }

    /** L'app cachée, ou l'appareil verrouillé : il n'est plus un écran. L'image ne verrouille jamais l'appareil d'elle-même (`FLAG_KEEP_SCREEN_ON`). */
    override fun onStop() {
        super.onStop()
        if (::stage.isInitialized && !isFinishing && !isChangingConfigurations) quit()
    }

    override fun onResume() {
        super.onResume()
        if (!::stage.isInitialized) return
        if (handle != 0L) Native.sessionSetBackground(handle, false)
        wifi.acquire()
        vsync.start()
    }

    override fun onDestroy() {
        super.onDestroy()
        app.sessions.update { it - 1 }
        main.removeCallbacksAndMessages(null)
        if (!::stage.isInitialized) { if (::opened.isInitialized) app.near.center.end(opened.computerId, opened.id); return }
        vsync.stop()
        wifi.release()
        state.close()
        stage.release()
        val h = handle
        handle = 0L
        if (h != 0L) Thread({ Native.sessionFree(h) }, "kybernow-fin").start()
        // Fermée par Android (app balayée) : l'écran se retire sans attendre.
        if (!quitting) app.near.center.end(opened.computerId, opened.id)
    }

    private companion object { const val LEAVING_MS = 1100L }
}

/** Ce qui se pose sur l'image, suivi par Compose. */
class DisplayBoard {
    /** Augmente à chaque geste de la personne sur cet appareil. */
    var stirred by mutableIntStateOf(0)
    /** Le mot et « Arrêter » sont là. */
    var shown by mutableStateOf(true)
    /** Combien de fois ils sont venus : un OK déjà parti à ce moment-là n'arrête rien. */
    var came by mutableIntStateOf(0)
    /** Une session commence sur l'ordinateur : l'écran l'annonce, puis se retire. */
    var leaving by mutableStateOf(false)
    /** La liaison est perdue ; l'image est figée. */
    var lost by mutableStateOf(false)
    /** Où se tient « Arrêter », dans la fenêtre : ses clics ne vont pas à l'ordinateur. Vide quand il est effacé. */
    var frame = androidx.compose.ui.geometry.Rect.Zero
}

/**
 * Un doigt qui descend depuis le bord haut montre « Arrêter » au lieu de toucher l'ordinateur. Posé là, le doigt est retenu
 * le temps de savoir : il descend (le geste est à l'app), il repart sans bouger ou glisse de côté (tout est rendu).
 */
internal class TopSwipe(private val shown: () -> Unit) {
    private var held: MotionEvent? = null
    private var mine = false

    fun take(e: MotionEvent, density: Float, pass: (MotionEvent) -> Boolean): Boolean {
        val first = held
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                drop()
                mine = false
                if (e.y > BAND * density) return pass(e)
                held = MotionEvent.obtain(e)
            }
            MotionEvent.ACTION_MOVE -> when {
                mine -> {}
                first == null -> return pass(e)
                e.y - first.y > SLIDE * density -> { mine = true; drop(); shown() }
                kotlin.math.abs(e.x - first.x) > SLIDE * density -> { pass(first); drop(); return pass(e) }
            }
            // Android prend le geste pour montrer ses barres : c'est le même.
            MotionEvent.ACTION_CANCEL -> if (first != null) { drop(); shown() } else if (!mine) return pass(e)
            MotionEvent.ACTION_UP -> if (!mine) { if (first != null) { pass(first); drop() }; return pass(e) }
            else -> { if (mine) return true; if (first != null) { pass(first); drop() }; return pass(e) }
        }
        return true
    }

    private fun drop() { held?.recycle(); held = null }

    private companion object { const val BAND = 14f; const val SLIDE = 22f }
}
