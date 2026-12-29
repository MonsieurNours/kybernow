package fr.leslignesclaires.kybernow

import android.app.Application
import android.media.SoundPool
import androidx.test.core.app.ApplicationProvider
import fr.leslignesclaires.kybernow.model.UiSound
import fr.leslignesclaires.kybernow.model.UiSounds
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowLooper
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** Une sortie absente, muette ou lente : l'app se tait, sans attendre ni tomber (docs/sons.md, règle 8). */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = Application::class)
class UiSoundsTest {
    private val app = ApplicationProvider.getApplicationContext<Application>()

    private fun everything(s: UiSounds) {
        Robolectric.buildActivity(android.app.Activity::class.java).setup()
        for (u in UiSound.entries) s.play(u, u.name)
        s.remote(); s.moved()
        s.picture(this, true); s.wide(this, true); s.play(UiSound.KNOCK, "b"); s.microphone(this, true); s.microphone(this, false); s.picture(this, false)
        s.set(false); s.set(true)
        ShadowLooper.idleMainLooper()
        ShadowLooper.shadowMainLooper()
        for (l in ShadowLooper.getAllLoopers()) org.robolectric.Shadows.shadowOf(l).idle()
        assertTrue(s.on.value)
    }

    @Test fun sortie_refusee() = everything(UiSounds(app) { throw UnsupportedOperationException("aucune sortie") })

    @Test fun sortie_perdue() = everything(UiSounds(app) { SoundPool.Builder().build().also { it.release() } })

    /** L'ouverture dure : personne ne l'attend. */
    @Test fun sortie_lente_ne_retient_personne() {
        val gate = CountDownLatch(1)
        val s = UiSounds(app) { gate.await(20, TimeUnit.SECONDS); throw IllegalStateException() }
        val t = System.nanoTime()
        Thread { ShadowLooper.getAllLoopers().filter { it.thread.name == "kybernow-sons" }.forEach { org.robolectric.Shadows.shadowOf(it).idle() } }.apply { isDaemon = true; start() }
        for (u in UiSound.entries) s.play(u)
        s.microphone(this, true)
        assertTrue((System.nanoTime() - t) / 1_000_000 < 1000)
        gate.countDown()
        assertEquals(true, s.on.value)
    }
}
