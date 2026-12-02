package fr.leslignesclaires.kybernow.model

import android.content.Context

/**
 * Réglage de l'app pour les raccourcis (docs/link-ui.md, « Raccourcis », Réglages de l'app) : « Rappel à chaque
 * session », allumé par défaut. Vaut pour tous les ordinateurs ; gardé sur l'appareil.
 */
object ShortcutsPrefs {
    private fun prefs(context: Context) = context.getSharedPreferences("raccourcis", Context.MODE_PRIVATE)

    fun reminder(context: Context): Boolean = prefs(context).getBoolean("reminder", true)
    fun setReminder(context: Context, on: Boolean) = prefs(context).edit().putBoolean("reminder", on).apply()
}
