package fr.leslignesclaires.kybernow.model

/** Les touches du clavier de l'écran, selon le champ de l'ordinateur (`rules::keyboard::Keys` du cœur). */
enum class KeyboardKeys(val code: String) {
    /** Le clavier de toujours, aussi celui qu'on ouvre à la main. */
    TEXT("text"),
    /** Des lettres, sans rien proposer ni retenir. */
    PASSWORD("password"),
    NUMBER("number"),
    /** Entrée dit « Rechercher ». */
    SEARCH("search"),
    /** Des chiffres, avec « ABC » pour revenir aux lettres. */
    PIN("pin");

    companion object {
        /** Nul : refermer le clavier. Un mot inconnu vaut le clavier de toujours. */
        fun parse(code: String): KeyboardKeys? = if (code.isEmpty()) null else entries.firstOrNull { it.code == code } ?: TEXT
    }
}
