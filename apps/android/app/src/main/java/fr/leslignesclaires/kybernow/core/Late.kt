package fr.leslignesclaires.kybernow.core

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.isActive
import kotlinx.coroutines.withContext

/** Les réponses qui arrivent après « Annuler » ou « Retour » : elles n'ouvrent plus rien. */
object Late {
    /**
     * Un appel qu'on ne peut pas couper, mené jusqu'au bout même si l'appelant renonce : sa réponse tardive est défaite par
     * [undo] (l'invité repart, la demande quitte la liste de l'hôte) au lieu d'être perdue.
     */
    suspend fun <T> finish(call: suspend () -> T, undo: (T) -> Unit): T {
        val r = withContext(NonCancellable) { call() }
        if (currentCoroutineContext().isActive) return r
        undo(r)
        throw CancellationException("réponse tardive")
    }

    /** La personne est-elle encore où elle était en demandant ? [place] : la page et l'ordinateur choisis. */
    fun here(place: () -> Any?): () -> Boolean {
        val at = place()
        return { place() == at }
    }

    /** [go], seulement si la personne est encore où elle était en demandant ; sinon [elsewhere], et rien ne s'ouvre par-dessus ce qu'elle fait. */
    fun <A, B> onlyHere(place: () -> Any?, go: (A, B) -> Unit, elsewhere: (A, B) -> Unit): (A, B) -> Unit {
        val here = here(place)
        return { a, b -> if (here()) go(a, b) else elsewhere(a, b) }
    }
}
