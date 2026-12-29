package fr.leslignesclaires.kybernow

import android.os.Bundle
import androidx.appcompat.app.AppCompatActivity
import androidx.appcompat.app.AppCompatDelegate
import androidx.core.os.LocaleListCompat
import androidx.test.core.app.ApplicationProvider
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/** La vraie app, sans le cœur (`libkybernow.so` manque aux essais) : elle retient la langue qu'on lui donne. */
class SpokenApp : KyberNowApp() {
    var core = ""
    override fun onCreate() {}
    override fun tellCore(language: String) { core = language }
}

/** Un écran d'AppCompat ; [last] : le dernier créé, donc celui qu'un changement de langue a refait. */
class SpokenScreen : AppCompatActivity() {
    override fun onCreate(b: Bundle?) { setTheme(R.style.Theme_KyberNow); super.onCreate(b); last = this }
    companion object { var last: SpokenScreen? = null }
}

/** « Langue » d'Android 10 à 12, sur un appareil en français. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [29, 31], application = SpokenApp::class, qualifiers = "fr")
class LanguageChoiceTest {
    private val app = ApplicationProvider.getApplicationContext<SpokenApp>()

    @After fun reset() { AppCompatDelegate.setApplicationLocales(LocaleListCompat.getEmptyLocaleList()); SpokenScreen.last = null }

    private fun close() = listOf(app.getString(R.string.session_close), SpokenScreen.last!!.getString(R.string.session_close), app.core)
    private fun choose(tag: String) { app.setLanguage(tag); shadowOf(android.os.Looper.getMainLooper()).idle() }

    @Test
    fun anglais_puis_auto_rend_la_langue_du_systeme() {
        Robolectric.buildActivity(SpokenScreen::class.java).setup()
        choose("en")
        assertEquals(listOf("Close", "Close", "en"), close())
        choose("auto")
        assertEquals(listOf("Fermer", "Fermer", "fr"), close())
        choose("en")
        choose("fr")
        assertEquals(listOf("Fermer", "Fermer", "fr"), close())
    }
}
