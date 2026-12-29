package fr.leslignesclaires.kybernow

import fr.leslignesclaires.kybernow.model.SoundRules
import fr.leslignesclaires.kybernow.model.UiSound
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Quand un son de l'interface se joue (docs/sons.md). */
class SoundRulesTest {
    private val r = SoundRules()
    private fun hear(s: UiSound, at: Long, on: Boolean = true, session: Boolean = false, mic: Boolean = false, id: String? = null) = r.hear(s, on, session, mic, at, id)

    @Test fun pendant_une_session_seulement_une_demande_et_l_enregistrement() {
        for (s in UiSound.entries) {
            val v = SoundRules().hear(s, true, true, false, 0).volume
            assertEquals(s.name, if (s == UiSound.KNOCK || s == UiSound.CLAP) SoundRules.QUIET else null, v)
        }
    }

    @Test fun micro_allume_aucun_son_mais_la_demande_vibre() {
        assertEquals(SoundRules.Heard(null, true), hear(UiSound.KNOCK, 0, session = true, mic = true, id = "a"))
        assertEquals(null, hear(UiSound.CLAP, 0, session = true, mic = true).volume)
    }

    @Test fun a_la_tele_un_son_a_plusieurs_voies_garde_la_sortie() {
        for (s in listOf(UiSound.KNOCK, UiSound.CLAP)) {
            assertEquals(null, SoundRules().hear(s, true, true, false, 0, wide = true).volume)
            assertEquals(SoundRules.QUIET, SoundRules().hear(s, true, true, false, 0, wide = false).volume)
        }
        assertEquals("hors de l'image", 1f, SoundRules().hear(UiSound.PASS, true, false, false, 0, wide = true).volume)
    }

    @Test fun coupes_la_vibration_reste() = assertEquals(SoundRules.Heard(null, true), hear(UiSound.KEY, 0, on = false))

    @Test fun une_demande_frappe_une_fois_et_pas_deux_en_trois_secondes() {
        assertEquals(1f, hear(UiSound.KNOCK, 0, id = "a").volume)
        assertEquals(null, hear(UiSound.KNOCK, 1000, id = "b").volume)
        assertEquals("retenue en silence", null, hear(UiSound.KNOCK, 9000, id = "b").volume)
        assertEquals(null, hear(UiSound.KNOCK, 9000, id = "a").volume)
        assertEquals(1f, hear(UiSound.KNOCK, 9000, id = "c").volume)
    }

    @Test fun cran_ne_coupe_rien_et_ne_se_repete_pas_trop_vite() {
        assertEquals(1f, hear(UiSound.PASS, 0).volume)
        assertEquals(null, hear(UiSound.NOTCH, 500).volume)
        assertEquals(1f, hear(UiSound.NOTCH, 1100).volume)
        assertEquals(null, hear(UiSound.NOTCH, 1140).volume)
        assertEquals(1f, hear(UiSound.NOTCH, 1170).volume)
        assertTrue(!hear(UiSound.NOTCH, 1300).buzz)
    }

    @Test fun les_autres_coupent_celui_qui_joue() {
        hear(UiSound.PASS, 0)
        assertEquals(1f, hear(UiSound.SNAG, 100).volume)
        assertEquals("pas deux fois le même geste", null, hear(UiSound.SNAG, 200).volume)
    }

    @Test fun chaque_son_a_son_fichier() {
        val dir = generateSequence(java.io.File("").absoluteFile) { it.parentFile }.map { java.io.File(it, "brand/v3/produits/sons") }.first { it.isDirectory }
        for (s in UiSound.entries) assertTrue(s.file, java.io.File(dir, "${s.file}.flac").isFile)
    }
}
