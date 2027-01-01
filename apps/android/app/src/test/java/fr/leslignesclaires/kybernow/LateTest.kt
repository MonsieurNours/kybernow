package fr.leslignesclaires.kybernow

import fr.leslignesclaires.kybernow.core.Late
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** « Annuler » ou « Retour » pendant une recherche : la réponse tardive n'ouvre plus rien, et l'hôte ne garde personne. */
class LateTest {
    @Test
    fun une_reponse_tardive_est_defaite() = runBlocking {
        val asked = CompletableDeferred<Unit>()
        val answer = CompletableDeferred<String>()
        var opened: String? = null
        var undone: String? = null
        val work = launch(Dispatchers.Default) { opened = Late.finish({ asked.complete(Unit); answer.await() }) { undone = it } }
        asked.await()
        val left = launch(Dispatchers.Default) { work.cancelAndJoin() }
        while (!work.isCancelled) Thread.sleep(5)
        answer.complete("invité")
        left.join()
        assertNull(opened)
        assertEquals("invité", undone)
    }

    @Test
    fun une_reponse_a_l_heure_reste() = runBlocking {
        assertEquals("oui", Late.finish({ "oui" }) { error("rien à défaire") })
    }

    @Test
    fun ailleurs_ou_devant_un_autre_ordinateur_rien_ne_s_ouvre() {
        var place = "accueil" to "a"
        val here = Late.here { place }
        assertTrue(here())
        place = "accueil" to "b"
        assertFalse(here())
        place = "réglages" to "a"
        assertFalse(here())
    }

    /** « Demander à Léa », puis les réglages ; elle accepte une minute après : la session ne s'ouvre pas par-dessus. */
    @Test
    fun un_emprunt_accepte_tard_n_ouvre_rien_ailleurs() {
        var place = "accueil" to "a"
        val opened = mutableListOf<String>()
        val said = mutableListOf<String>()
        val answer = Late.onlyHere<String, String>({ place }, { loan, ask -> opened += "$loan $ask" }, { loan, _ -> said += loan })
        for (elsewhere in listOf("réglages" to "a", "accueil" to "b")) { place = elsewhere; answer("prêt", "demande") }
        assertEquals(emptyList<String>(), opened)
        assertEquals("elle le sait", listOf("prêt", "prêt"), said)
        place = "accueil" to "a"
        answer("prêt", "demande")
        assertEquals(listOf("prêt demande"), opened)
    }
}
