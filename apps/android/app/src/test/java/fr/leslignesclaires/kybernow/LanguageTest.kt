package fr.leslignesclaires.kybernow

import android.app.Application
import androidx.test.core.app.ApplicationProvider
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** La langue choisie dans l'app vaut aussi hors des écrans, avant Android 13. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [29, 30], application = Application::class, qualifiers = "fr")
class LanguageTest {
    private val app = ApplicationProvider.getApplicationContext<Application>()

    @Test
    fun la_langue_choisie_gagne_sur_celle_du_systeme() {
        assertEquals("Fermer", app.getString(R.string.session_close))
        assertEquals("Close", app.spokenIn(android.os.LocaleList.forLanguageTags("en")).getString(R.string.session_close))
        assertEquals("Fermer", app.spokenIn(android.os.LocaleList.forLanguageTags("fr")).getString(R.string.session_close))
    }

    @Test
    fun le_reste_de_la_configuration_est_garde() {
        val here = app.resources.configuration
        val there = app.spokenIn(android.os.LocaleList.forLanguageTags("en")).configuration
        assertEquals(here.densityDpi, there.densityDpi)
        assertEquals(here.screenWidthDp, there.screenWidthDp)
        assertEquals(here.uiMode, there.uiMode)
    }

    @Test
    fun la_premiere_langue_que_l_app_connait() {
        for ((device, spoken) in listOf("es,fr" to "fr", "es,en-GB,fr" to "en", "fr-CA" to "fr", "de" to "en", "en,fr" to "en")) assertEquals(device, spoken, spokenHere(android.os.LocaleList.forLanguageTags(device)))
    }
}
