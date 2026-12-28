package fr.leslignesclaires.kybernow.session

import fr.leslignesclaires.kybernow.R

/**
 * « Essai » du menu de session, dans un APK d'essai seulement (`release-apk.sh --essai`, jamais livré) : couper en pleine
 * partie ce qui peut gêner une manette sans fil. Une session part toujours telle que l'app est livrée ([NORMAL]) ; rien
 * n'est coupé sans avoir été choisi, et l'écran dit ce qui l'est.
 */
enum class PadTrial(val wifiLock: Boolean, val rumble: Boolean, val label: Int) {
    NORMAL(true, true, R.string.trial_normal),
    A(true, false, R.string.trial_a),
    B(false, true, R.string.trial_b),
    C(false, false, R.string.trial_c),
    ;

    fun next() = entries[(ordinal + 1) % entries.size]

    companion object {
        /** Au départ d'une session ; `null` hors d'un APK d'essai ([build] : `BuildConfig.TRIAL`). */
        fun start(build: String): PadTrial? = if (build.isBlank()) null else NORMAL
    }
}
