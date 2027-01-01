package fr.leslignesclaires.kybernow

import android.app.LocaleManager
import android.content.ComponentName
import android.content.Context
import android.content.pm.PackageManager
import android.os.Bundle
import android.os.LocaleList
import android.os.Looper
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
    /** Ce que le lancement fait de la langue, sans le reste de l'app. */
    fun launch() { carryLanguage(); onConfigurationChanged(resources.configuration) }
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

    /** Avant Android 13, rien d'autre ne garde la langue d'un lancement à l'autre. */
    @Test
    fun appcompat_garde_la_langue() = assertEquals(true, app.resources.getBoolean(R.bool.keeps_locale))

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

/** « Langue » à partir d'Android 13 : celle que l'appareil garde pour l'app, sur un appareil en français. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = SpokenApp::class, qualifiers = "fr")
class SystemLanguageTest {
    private val app = ApplicationProvider.getApplicationContext<SpokenApp>()
    private val system = app.getSystemService(LocaleManager::class.java)
    private val kept get() = system.applicationLocales.toLanguageTags()
    private val before = app.getSharedPreferences("langue", Context.MODE_PRIVATE)

    /** AppCompat synchronise hors du fil principal : ses tâches finissent avant qu'on regarde. */
    private fun firstScreen() {
        Robolectric.buildActivity(SpokenScreen::class.java).setup()
        val service = ComponentName(app, "androidx.appcompat.app.AppLocalesMetadataHolderService")
        val end = System.nanoTime() + 2_000_000_000
        while (System.nanoTime() < end && app.packageManager.getComponentEnabledSetting(service) != PackageManager.COMPONENT_ENABLED_STATE_ENABLED) Thread.yield()
        shadowOf(Looper.getMainLooper()).idle()
    }

    @Test
    fun la_langue_donnee_par_android_reste_au_premier_lancement() {
        system.applicationLocales = LocaleList.forLanguageTags("en")
        app.launch()
        assertEquals("avant tout écran", listOf("en", "en"), listOf(app.chosenLanguage, app.core))
        firstScreen()
        assertEquals(listOf("en", "en", "en"), listOf(kept, app.chosenLanguage, app.core))
    }

    @Test
    fun le_reglage_de_l_app_est_celui_d_android() {
        app.launch()
        assertEquals("", app.chosenLanguage)
        for (tag in listOf("en", "fr")) { app.setLanguage(tag); assertEquals(listOf(tag, tag, tag), listOf(kept, app.chosenLanguage, app.core)) }
        app.setLanguage("auto")
        assertEquals(listOf("", ""), listOf(kept, app.chosenLanguage))
        system.applicationLocales = LocaleList.forLanguageTags("en-GB")
        assertEquals("en", app.chosenLanguage)
    }

    @Test
    fun un_appareil_passe_a_android_13_garde_son_choix_une_seule_fois() {
        before.edit().putString("choisie", "en").commit()
        app.launch()
        assertEquals(listOf("en", "en"), listOf(kept, app.core))
        // « Langue du système » choisie ensuite dans les réglages d'Android : l'ancien choix ne revient pas.
        system.applicationLocales = LocaleList.getEmptyLocaleList()
        app.launch()
        assertEquals("", kept)
        // Une langue déjà donnée par Android passe avant.
        before.edit().putString("choisie", "en").commit()
        system.applicationLocales = LocaleList.forLanguageTags("fr")
        app.launch()
        assertEquals("fr", kept)
    }
}
