package fr.leslignesclaires.kybernow.model

/** La famille « Atelier » ; [file] : son fichier (brand/v3/produits/sons) ; [ms] : sa durée. */
enum class UiSound(val file: String, val ms: Long) {
    /** On entre dans l'image, on en sort ; quelqu'un demande ; l'accès est accepté. */
    PASS("pass", 1040), BACK("back", 920), KNOCK("knock", 380), KEY("key", 660),
    /** Le choix change à la télécommande ; l'ordinateur réveillé répond ; l'enregistrement commence ; un échec. */
    NOTCH("notch", 58), LAMP("lamp", 680), CLAP("clap", 300), SNAG("snag", 520),
}

/** Quand un son de l'interface se joue (docs/sons.md) : un à la fois, jamais sur une session ni sur un micro ouvert. */
class SoundRules {
    /** [volume] nul : se taire. [buzz] : la vibration du même geste, qui a son propre réglage dans Android. */
    data class Heard(val volume: Float?, val buzz: Boolean)

    private var playing: UiSound? = null
    private var until = 0L
    private val last = HashMap<UiSound, Long>()
    private val knocked = HashSet<String>()

    /** Le micro s'allume : ce qui sonnait s'arrête. */
    fun hush() { playing = null }

    /** [session] : une image est à l'écran ; [wide] : à la télé, elle joue sur plus de deux voies ; [id] : la demande qui frappe, une seule fois chacune. */
    fun hear(s: UiSound, on: Boolean, session: Boolean, microphone: Boolean, now: Long, id: String? = null, wide: Boolean = false): Heard {
        // Retenue même en silence : elle ne frappera pas plus tard.
        if (id != null && !knocked.add(id)) return NOTHING
        if (session && s != UiSound.KNOCK && s != UiSound.CLAP) return NOTHING
        // Toc toc : trois secondes d'écart ; Cran : 60 ms ; les autres : pas deux fois le même geste.
        val apart = when (s) { UiSound.KNOCK -> 3000; UiSound.NOTCH -> 60; else -> 300 }
        if (last[s]?.let { now - it < apart } == true) return NOTHING
        // Cran ne coupe pas les autres.
        if (s == UiSound.NOTCH && playing.let { it != null && it != UiSound.NOTCH } && now < until) return NOTHING
        last[s] = now
        val buzz = s != UiSound.NOTCH
        if (!on || microphone || session && wide) return Heard(null, buzz)
        playing = s
        until = now + s.ms
        return Heard(if (session) QUIET else 1f, buzz)
    }

    companion object {
        /** 12 dB plus bas pendant une session. */
        const val QUIET = 0.25f
        private val NOTHING = Heard(null, false)
    }
}
