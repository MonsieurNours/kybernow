package fr.leslignesclaires.kybernow

import android.app.Application
import androidx.test.core.app.ApplicationProvider
import fr.leslignesclaires.kybernow.model.Host
import fr.leslignesclaires.kybernow.model.HostStore
import fr.leslignesclaires.kybernow.model.LastSession
import fr.leslignesclaires.kybernow.model.Profile
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** Ce que la session écrit d'un ordinateur n'efface pas ce que les réglages y ont changé pendant qu'elle durait. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = Application::class)
class HostStoreTest {
    @Test
    fun nom_couleur_et_profil_changes_pendant_une_session_restent() {
        val app = ApplicationProvider.getApplicationContext<Application>()
        val store = HostStore(app)
        store.put(Host(id = "a", name = "Atelier", address = "192.0.2.10", port = 9443, fingerprint = null, user = "m"))
        // La session garde sa copie de l'ordinateur, celle de son ouverture.
        val session = store.get("a")!!
        // Dans les réglages, pendant ce temps.
        store.update("a") { it.copy(name = "Salon") }
        store.update("a") { it.copy(tint = "glacier") }
        store.update("a") { it.copy(settings = it.settings.apply(Profile.MAX)) }
        // La session retient un choix de sa barre, puis sa latence à la fin (`saveSettings`, `saveLast`).
        store.update(session.id) { it.copy(settings = it.settings.copy(microphone = true)) }
        store.update(session.id) { it.copy(last = LastSession(9.0, 12.0, 60, 1)) }
        // Relu comme au prochain lancement.
        val h = HostStore(app).get("a")!!
        assertEquals(listOf("Salon", "glacier", Profile.MAX, true, 9.0), listOf(h.name, h.tint, h.settings.profile, h.settings.microphone, h.last!!.median))
    }
}
