package fr.leslignesclaires.kybernow.core

import org.json.JSONObject

/** « Vous êtes toujours là ? » (`SessionListener.onIdle`, docs/sessions-inactives.md), textes du cœur dans la langue de l'app. */
data class IdleNotice(
    /** Le même tant que c'est le même avis. */
    val id: Long,
    /** Secondes avant la fin ; `null` : elle attend l'enregistrement en cours. */
    val endsIn: Int?,
    /** La session est à l'écran ; sinon, une notification, titrée [away]. */
    val visible: Boolean,
    val title: String,
    /** « {ordinateur} : vous êtes toujours là ? » */
    val away: String,
    val text: String,
    /** « Rester » : [Native.sessionStay]. */
    val stay: String,
    /** « Il reste {time} » : l'app y met le temps qu'elle compte. */
    val left: String,
) {
    companion object {
        fun parse(json: String?): IdleNotice? = runCatching {
            json?.let(::JSONObject)?.run {
                IdleNotice(getLong("id"), if (isNull("ends_in")) null else getInt("ends_in"), getBoolean("visible"), getString("title"), getString("away"), getString("text"), getString("stay"), getString("left"))
            }
        }.getOrNull()
    }
}

/** La session s'est fermée faute d'activité : ni une panne, ni l'hôte. */
data class IdleEnd(
    /** « Session fermée après 30 minutes sans activité. » */
    val text: String,
    /** « Revenir », ou `null` : l'ordinateur prêté a été rendu. */
    val comeBack: String?,
) {
    companion object {
        fun parse(json: String): IdleEnd? = runCatching {
            JSONObject(json).run { IdleEnd(getString("text"), if (isNull("come_back")) null else getString("come_back")) }
        }.getOrNull()
    }
}
