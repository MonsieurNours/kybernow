package fr.leslignesclaires.kybernow

import android.app.Application
import androidx.test.core.app.ApplicationProvider
import fr.leslignesclaires.kybernow.core.ComputerLink
import fr.leslignesclaires.kybernow.core.ComputerReply
import fr.leslignesclaires.kybernow.core.DownloadProgress
import fr.leslignesclaires.kybernow.model.ReceivedVideo
import fr.leslignesclaires.kybernow.ui.settings.ComputerModel
import fr.leslignesclaires.kybernow.ui.settings.Video
import java.io.File
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** Une vidéo reçue : son nom et son contenu viennent de l'ordinateur, et sont contrôlés avant l'enregistrement. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = Application::class, qualifiers = "fr")
class ReceivedVideoTest {
    private val context = ApplicationProvider.getApplicationContext<Application>()
    private val mp4 = byteArrayOf(0, 0, 0, 24) + "ftypisom".toByteArray()

    @Test
    fun un_nom_seul_en_mp4() {
        for (n in listOf("Partie du 29.mp4", "a.MP4")) assertTrue(n, ReceivedVideo.name(n))
        for (n in listOf("", ".mp4", ".cache.mp4", "a.apk", "a.mp4.apk", "../a.mp4", "b/a.mp4", "b\\a.mp4", "a\n.mp4", "a\u202E4pm.mp4", "c:a.mp4")) assertFalse(n, ReceivedVideo.name(n))
    }

    /** Ce que la page en dit, et si la vidéo est passée jusqu'aux Films de l'appareil. */
    private fun receive(name: String, bytes: ByteArray): Pair<String?, Int> {
        var asked = 0
        val link = object : ComputerLink by java.lang.reflect.Proxy.newProxyInstance(javaClass.classLoader, arrayOf(ComputerLink::class.java), { _, _, _ -> null }) as ComputerLink {
            override suspend fun downloadRecording(name: String, to: File, progress: DownloadProgress): ComputerReply { asked++; to.writeBytes(bytes); return ComputerReply.Ok(null) }
            override fun close() {}
        }
        val said = runBlocking {
            val m = ComputerModel(this, open = { link })
            m.download(context, Video(name, 0, 0, 1)).join()
            m.error
        }
        return said to asked
    }

    @Test
    fun rien_d_autre_qu_une_video_n_est_garde() {
        val no = "Ce fichier n'est pas une vidéo\u00A0: il n'a pas été gardé."
        fun plain(s: String?) = s?.replace('\u202F', '\u00A0')?.replace('’', '\'')
        val (bad, asked) = receive("a.apk", mp4)
        assertEquals(no, plain(bad))
        assertEquals("pas même demandée", 0, asked)
        assertEquals(no, plain(receive("a.mp4", "PK\u0003\u0004 un autre fichier".toByteArray()).first))
        assertEquals(no, plain(receive("a.mp4", ByteArray(3)).first))
        assertEquals(emptyList<String>(), context.cacheDir.list().orEmpty().filter { it.startsWith("video-") })
    }
}
