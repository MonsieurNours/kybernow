package fr.leslignesclaires.kybernow.session

import android.content.Context
import android.hardware.input.InputManager
import android.os.Handler
import android.os.Looper
import fr.leslignesclaires.kybernow.core.Core
import fr.leslignesclaires.kybernow.core.ShortcutContext
import fr.leslignesclaires.kybernow.core.ShortcutKeys
import fr.leslignesclaires.kybernow.model.ShortcutsPrefs

/**
 * Les raccourcis d'une session (docs/link-ui.md, « Raccourcis »), pour une session d'ordinateur comme pour une partie
 * PlayStation : ce qui est branché (un clavier, une manette), les textes de l'entrée « Raccourcis », la liste à
 * l'ouverture et l'avis du début de session. [context] dit ce qu'est la session au moment où on la demande.
 */
internal class SessionShortcuts(private val app: Context, private val ui: SessionUi, private val context: () -> ShortcutContext) {
    private val main = Handler(Looper.getMainLooper())
    private val inputs = app.getSystemService(InputManager::class.java)
    /** Une touche d'un clavier est arrivée (un clavier relayé, comme Samsung DeX, ne se voit pas toujours dans la liste). */
    private var keyboardSeen = false
    /** Un clavier relayé ne dit pas non plus qu'il est parti : oublié [KEYBOARD_SEEN_MS] après sa dernière touche. */
    private val forgetKeyboard = Runnable {
        keyboardSeen = false
        refresh()
    }
    private var pads = false
    private var hide: Runnable? = null
    /** L'avis du début de session est passé : pas après une reconnexion ni un changement d'écran. */
    private var reminded = false

    private val listener = object : InputManager.InputDeviceListener {
        override fun onInputDeviceAdded(deviceId: Int) = refresh()
        override fun onInputDeviceRemoved(deviceId: Int) {
            keyboardSeen = false
            refresh()
        }
        override fun onInputDeviceChanged(deviceId: Int) = refresh()
    }

    fun start() {
        runCatching { inputs?.registerInputDeviceListener(listener, main) }
        refresh()
    }

    fun stop() {
        runCatching { inputs?.unregisterInputDeviceListener(listener) }
        hide?.let(main::removeCallbacks)
        main.removeCallbacks(forgetKeyboard)
    }

    /** Les manettes branchées ont changé ([plugged] : au moins une, la manette à l'écran à part). */
    fun setPads(plugged: Boolean) {
        if (pads == plugged) return
        pads = plugged
        refresh()
    }

    /** Une touche d'un vrai clavier vient d'arriver. */
    fun keyboardUsed() {
        main.removeCallbacks(forgetKeyboard)
        main.postDelayed(forgetKeyboard, KEYBOARD_SEEN_MS)
        if (keyboardSeen) return
        keyboardSeen = true
        refresh()
    }

    /** Ce qui est branché, et les textes qui en dépendent (« Raccourcis », le raccourci Ctrl+Alt+Maj+/). */
    private fun refresh() {
        ui.keyboardPlugged = keyboardSeen || ShortcutKeys.keyboardPlugged(app)
        ui.padPlugged = pads
        ui.shortcutTexts = Core.shortcutsTexts(context())
    }

    /** Ouvre la liste telle que le cœur la donne pour cette session ; faux sans réponse du cœur. */
    fun open(): Boolean {
        val sheet = Core.shortcutsSheet(context()) ?: return false
        ui.shortcuts = sheet
        return true
    }

    /**
     * À l'arrivée de la première image (une fois par session) : l'avis bref en bas de l'image, cinq secondes, quand
     * « Rappel à chaque session » est allumé et qu'il y a quelque chose à dire (téléphone sans clavier ni manette : rien).
     */
    fun remind() {
        if (reminded) return
        reminded = true
        if (!ShortcutsPrefs.reminder(app)) return
        val r = Core.shortcutsReminder(context()) ?: return
        ui.reminder = r
        hide?.let(main::removeCallbacks)
        val h = Runnable { if (ui.reminder == r) ui.reminder = null }
        hide = h
        main.postDelayed(h, REMINDER_MS)
    }

    companion object {
        const val REMINDER_MS = 5000L
        const val KEYBOARD_SEEN_MS = 60_000L
    }
}
