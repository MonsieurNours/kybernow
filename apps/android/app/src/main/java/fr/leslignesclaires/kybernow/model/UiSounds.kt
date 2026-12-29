package fr.leslignesclaires.kybernow.model

import android.app.Activity
import android.app.Application
import android.content.Context
import android.media.AudioAttributes
import android.media.SoundPool
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.HandlerThread
import android.os.Process
import android.os.SystemClock
import android.os.VibrationAttributes
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * Les sons de l'interface (docs/sons.md) : sur une sortie à eux, jamais dans le moteur audio d'une session. Tout se passe sur
 * leur fil : rien ne les attend, et un échec se tait. L'usage « interface » suit la sonnerie coupée d'Android.
 */
class UiSounds(private val app: Application, private val open: () -> SoundPool = ::output) {
    private val prefs = app.getSharedPreferences("sons", Context.MODE_PRIVATE)
    private val _on = MutableStateFlow(prefs.getBoolean("on", true))
    /** « Sons de l'interface » : pour cet appareil seulement, allumés d'office. */
    val on: StateFlow<Boolean> = _on.asStateFlow()

    private val rules = SoundRules()
    private val worker = Handler(HandlerThread("kybernow-sons", Process.THREAD_PRIORITY_AUDIO).apply { start() }.looper)
    private var pool: SoundPool? = null
    private val loaded = HashMap<UiSound, Int>()
    private var stream = 0
    private var level = 0f
    private var fade: Runnable? = null
    // Lus et écrits sur leur fil seulement.
    private val pictures = HashSet<Any>()
    private val microphones = HashSet<Any>()
    private val wides = HashSet<Any>()
    @Volatile private var shown = 0
    @Volatile private var moved = 0L

    init {
        app.registerActivityLifecycleCallbacks(object : Application.ActivityLifecycleCallbacks {
            override fun onActivityStarted(a: Activity) { shown++ }
            override fun onActivityStopped(a: Activity) { shown-- }
            override fun onActivityCreated(a: Activity, b: Bundle?) {}
            override fun onActivityResumed(a: Activity) {}
            override fun onActivityPaused(a: Activity) {}
            override fun onActivitySaveInstanceState(a: Activity, b: Bundle) {}
            override fun onActivityDestroyed(a: Activity) {}
        })
        worker.post { load() }
    }

    fun set(on: Boolean) {
        _on.value = on
        prefs.edit().putBoolean("on", on).apply()
        if (!on) worker.post { stop() }
    }

    /** Une image de session à l'écran ([owner] : laquelle) : silence, sauf une demande et l'enregistrement. */
    fun picture(owner: Any, shown: Boolean) { worker.post { if (shown) pictures += owner else pictures -= owner } }

    /** Le micro d'une session s'allume : un son déjà parti s'arrête aussi. */
    fun microphone(owner: Any, open: Boolean) { worker.post { if (open) { microphones += owner; rules.hush(); stop() } else microphones -= owner } }

    /**
     * À la télé, le son de la session part en 5.1, 7.1 ou Dolby : pas de second son par-dessus. Certains amplis et téléviseurs
     * coupent ou renégocient alors la sortie.
     */
    fun wide(owner: Any, on: Boolean) { worker.post { if (on) wides += owner else wides -= owner } }

    /** [id] : la demande qui frappe, une seule fois chacune. L'app cachée se tait. */
    fun play(s: UiSound, id: String? = null) {
        val visible = shown > 0
        worker.post {
            val h = rules.hear(s, _on.value && visible, pictures.isNotEmpty(), microphones.isNotEmpty(), SystemClock.uptimeMillis(), id, wides.isNotEmpty())
            if (h.volume != null) start(s, h.volume)
            if (h.buzz && visible) buzz(s)
        }
    }

    /** Une flèche de la télécommande ou de la manette vient d'être pressée : un choix qui change dans la foulée fait Cran. */
    fun remote() { moved = SystemClock.uptimeMillis() }

    /** Le focus a changé de commande. Au toucher, au clavier ou à l'ouverture d'une page : rien. */
    fun moved() {
        if (moved == 0L || SystemClock.uptimeMillis() - moved > 150) return
        moved = 0L
        play(UiSound.NOTCH)
    }

    private fun load() {
        runCatching {
            val p = open()
            for (s in UiSound.entries) runCatching { app.assets.openFd("sons/${s.file}.flac").use { loaded[s] = p.load(it, 1) } }
            pool = p
        }
    }

    private fun start(s: UiSound, volume: Float) {
        val id = loaded[s] ?: return
        stop()
        stream = runCatching { pool?.play(id, volume, volume, 1, 0, 1f) }.getOrNull() ?: 0
        level = volume
    }

    /** Un fondu de 8 ms, puis l'arrêt : jamais de clic. */
    private fun stop() {
        fade?.let { worker.removeCallbacks(it); it.run() }
        val was = stream
        if (was == 0) return
        stream = 0
        runCatching { pool?.setVolume(was, level / 3, level / 3) }
        fade = Runnable { fade = null; runCatching { pool?.stop(was) } }.also { worker.postDelayed(it, 8) }
    }

    // MARK: - Vibration

    private val vibrator: Vibrator? by lazy {
        (if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) app.getSystemService(VibratorManager::class.java)?.defaultVibrator else @Suppress("DEPRECATION") app.getSystemService(Vibrator::class.java))?.takeIf { it.hasVibrator() }
    }

    /** L'appareil, jamais la manette ; le réglage du toucher d'Android décide. */
    private fun buzz(s: UiSound) {
        val v = vibrator ?: return
        runCatching {
            val e = when (s) {
                UiSound.PASS, UiSound.BACK -> primitives(v, VibrationEffect.Composition.PRIMITIVE_LOW_TICK, Build.VERSION_CODES.S, 1) ?: return
                UiSound.KNOCK -> primitives(v, VibrationEffect.Composition.PRIMITIVE_CLICK, Build.VERSION_CODES.R, 2) ?: VibrationEffect.createPredefined(VibrationEffect.EFFECT_DOUBLE_CLICK)
                UiSound.SNAG -> VibrationEffect.createPredefined(VibrationEffect.EFFECT_DOUBLE_CLICK)
                UiSound.NOTCH -> return
                else -> VibrationEffect.createPredefined(VibrationEffect.EFFECT_CLICK)
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) v.vibrate(e, VibrationAttributes.createForUsage(VibrationAttributes.USAGE_TOUCH))
            else @Suppress("DEPRECATION") v.vibrate(e, AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION).build())
        }
    }

    private fun primitives(v: Vibrator, which: Int, since: Int, times: Int): VibrationEffect? {
        if (Build.VERSION.SDK_INT < since || Build.VERSION.SDK_INT < Build.VERSION_CODES.R || !v.areAllPrimitivesSupported(which)) return null
        return VibrationEffect.startComposition().apply { repeat(times) { addPrimitive(which, 1f, if (it == 0) 0 else 150) } }.compose()
    }
}

/** La sortie de l'interface, à part de celle des sessions. */
private fun output(): SoundPool = SoundPool.Builder().setMaxStreams(2)
    .setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION).setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION).build()).build()
