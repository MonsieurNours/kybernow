package fr.leslignesclaires.kybernow.core

import android.content.Context
import android.hardware.input.InputManager
import android.view.InputDevice
import android.view.KeyEvent
import org.json.JSONObject

/*
 * La liste des raccourcis (docs/link-ui.md, « Raccourcis ») : écrite une fois dans le cœur (`kybernow_rules::shortcuts`,
 * textes `shortcuts.*` du catalogue du cœur), demandée par l'app avec ce qu'elle est ([ShortcutContext]) et dessinée
 * avec ses composants (`ui/ShortcutsUi.kt`). L'app n'en garde aucune ligne.
 */

/**
 * Ce que l'app est quand elle demande la liste : téléphone ou tablette (`android`), téléviseur (`androidtv`) ; en
 * session, un clavier ou une manette branchés, une partie PlayStation, face à une Station Mac, Retour et la combinaison
 * qui ouvrent le menu (réglages de l'ordinateur). Hors session (réglages de l'app) : l'appareil seul, toute la liste.
 */
data class ShortcutContext(
    val tv: Boolean,
    val session: Boolean = false,
    val keyboard: Boolean = false,
    val pad: Boolean = false,
    val console: Boolean = false,
    val macStation: Boolean = false,
    val backMenu: Boolean = true,
    val combo: Boolean = true,
) {
    val device get() = if (tv) "androidtv" else "android"

    /** Le contexte en JSON du cœur ; depuis les réglages, `{"device": …}` seul (le cœur y met tout ce que l'app sait faire). */
    fun json(): String {
        val o = JSONObject().put("device", device)
        if (!session) return o.toString()
        return o.put("session", true).put("keyboard", keyboard).put("pad", pad).put("console", console)
            .put("mac_station", macStation).put("back_menu", backMenu).put("combo", combo).toString()
    }

    companion object {
        /** Depuis les réglages de l'app : la liste d'une session face à un PC, puis « Partie PlayStation ». */
        fun settings(tv: Boolean) = ShortcutContext(tv)
    }
}

/** Une ligne : les touches, ce qu'elles font, et en petit quand ça marche. */
data class ShortcutRow(val keys: String, val action: String, val whenText: String?)

/** Une rubrique (`keyboard`, `controller`, `pad_mouse`, `remote`, `playstation`…), son en-tête éventuel et ses lignes. */
data class ShortcutSection(val id: String, val title: String, val note: String?, val rows: List<ShortcutRow>)

/** La liste : « Raccourcis », « Fermer les raccourcis » et les rubriques (jamais vides). */
data class ShortcutSheet(val title: String, val close: String, val sections: List<ShortcutSection>) {
    companion object {
        fun parse(json: String?): ShortcutSheet? = runCatching {
            val o = JSONObject(json ?: return null)
            val sections = o.getJSONArray("sections")
            ShortcutSheet(
                o.getString("title"), o.getString("close"),
                (0 until sections.length()).map { i ->
                    val s = sections.getJSONObject(i)
                    val rows = s.getJSONArray("rows")
                    ShortcutSection(
                        s.getString("id"), s.getString("title"), s.optString("note").takeIf { s.has("note") && it.isNotEmpty() },
                        (0 until rows.length()).map { j ->
                            val r = rows.getJSONObject(j)
                            ShortcutRow(r.getString("keys"), r.getString("action"), r.optString("when").takeIf { r.has("when") && it.isNotEmpty() })
                        },
                    )
                }.filter { it.rows.isNotEmpty() },
            )
        }.getOrNull()
    }
}

/** L'avis bref du début de session : son texte et son icône (clavier, manette ou télécommande). */
data class ShortcutReminder(val text: String, val icon: Icon) {
    enum class Icon { KEYBOARD, GAMEPAD, REMOTE }

    companion object {
        fun parse(json: String?): ShortcutReminder? = runCatching {
            val o = JSONObject(json ?: return null)
            val icon = when (o.optString("icon")) {
                "gamepad" -> Icon.GAMEPAD
                "remote" -> Icon.REMOTE
                else -> Icon.KEYBOARD
            }
            ShortcutReminder(o.getString("text").takeIf { it.isNotEmpty() } ?: return null, icon)
        }.getOrNull()
    }
}

/**
 * Les textes autour de la liste : [entry] « Raccourcis » (barre, tuile, rubrique des réglages), [shortcut]
 * « Ctrl+Alt+Maj+/ » (vide sans clavier), [see] « Voir les raccourcis », [reminder] « Rappel à chaque session » et son
 * aide, [title] et [close] du panneau.
 */
data class ShortcutTexts(
    val entry: String, val tooltip: String, val shortcut: String, val see: String,
    val reminder: String, val reminderHelp: String, val title: String, val close: String,
) {
    companion object {
        fun parse(json: String?): ShortcutTexts? = runCatching {
            val o = JSONObject(json ?: return null)
            ShortcutTexts(
                o.getString("entry"), o.getString("tooltip"), o.getString("shortcut"), o.getString("see"),
                o.getString("reminder"), o.getString("reminder_help"), o.getString("title"), o.getString("close"),
            )
        }.getOrNull()
    }
}

/** Les touches de la liste et ce qui les rend possibles (un clavier branché). */
object ShortcutKeys {
    /**
     * La touche « / » de Ctrl+Alt+Maj+/ : celle qui écrit « / » dans la disposition du clavier, sans Maj ([base]) ou avec
     * ([shifted]) : « / ? » en QWERTY, « : / » en AZERTY, « 7 / » en QWERTZ (Maj est tenue de toute façon). Les caractères
     * sont ceux de `KeyEvent.getUnicodeChar` (0 : aucun).
     */
    fun isListKey(base: Int, shifted: Int): Boolean = base == '/'.code || shifted == '/'.code

    /**
     * [isListKey] pour une touche d'un clavier : les caractères de la disposition choisie pour ce clavier ; sans
     * disposition (aucun caractère), la touche « / » à sa place de QWERTY.
     */
    fun isListKey(e: KeyEvent): Boolean {
        val base = e.getUnicodeChar(0)
        val shifted = e.getUnicodeChar(KeyEvent.META_SHIFT_ON)
        if (base == 0 && shifted == 0) return e.keyCode == KeyEvent.KEYCODE_SLASH
        return isListKey(base, shifted)
    }

    /**
     * Un vrai clavier est branché (USB, Bluetooth, housse d'une tablette) : un appareil d'entrée alphabétique qui n'est
     * pas le clavier de l'écran. Les manettes ne comptent pas (certaines se disent claviers).
     */
    fun keyboardPlugged(context: Context): Boolean {
        val im = context.getSystemService(InputManager::class.java) ?: return false
        return im.inputDeviceIds.any { id ->
            val d = im.getInputDevice(id) ?: return@any false
            !d.isVirtual && d.keyboardType == InputDevice.KEYBOARD_TYPE_ALPHABETIC &&
                d.supportsSource(InputDevice.SOURCE_KEYBOARD) && !d.supportsSource(InputDevice.SOURCE_GAMEPAD)
        }
    }
}
