package fr.leslignesclaires.kybernow.cristal

import fr.leslignesclaires.kybernow.ui.cristal.Area
import fr.leslignesclaires.kybernow.ui.cristal.Front
import fr.leslignesclaires.kybernow.ui.cristal.Resume
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.File

/** Le calcul des gestes suit la maquette au centième de point : les relevés que suivent aussi le cœur et les pages. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = android.app.Application::class)
class FrontTest {
    private val all = JSONObject(File("../../../brand/v3/source/mouvement-vecteurs.json").readText())
    private fun JSONArray.area() = Area(getDouble(0), getDouble(1), getDouble(2), getDouble(3))
    private fun JSONObject.list(k: String) = getJSONArray(k).let { a -> (0 until a.length()).map(a::getJSONObject) }
    private fun JSONObject.command() = if (isNull("commande")) null else getJSONArray("commande").area()

    @Test fun ouvrir() {
        val cases = all.list("ouvre")
        assertTrue(cases.size > 3)
        for (c in cases) {
            val size = c.getJSONArray("taille")
            val f = Front.open(size.getDouble(0), size.getDouble(1), c.getDouble("coin"), c.command())
            assertEquals(c.getBoolean("bas"), f.fromEnd)
            assertEquals(c.getDouble("duree"), f.duration, 0.01)
            for (i in c.list("instants")) {
                assertEquals("$c", i.getDouble("d"), f.distance(i.getDouble("ms")), 0.05)
                assertEquals(i.getDouble("trait"), f.fade(i.getDouble("ms")), 0.002)
            }
            if (c.has("elements")) for (e in c.list("elements")) {
                val a = f.item(e.getJSONArray("rect").area())
                assertEquals(e.getDouble("retard"), a.delay, 0.01)
                assertEquals(e.getJSONArray("decalage").getDouble(0), a.dx, 0.001)
            }
        }
    }

    @Test fun fermer() {
        for (c in all.list("ferme")) {
            val size = c.getJSONArray("taille")
            val f = Front.close(size.getDouble(0), size.getDouble(1), c.getDouble("coin"), c.command())
            for (i in c.list("instants")) assertEquals("$c", i.getDouble("d"), f.distance(i.getDouble("ms")), 0.05)
        }
    }

    @Test fun reprendre() {
        val open = Front.open(392.0, 300.0)
        val close = Front.close(392.0, 300.0, resume = open.resume(80.0))
        assertEquals(open.distance(80.0), close.distance(0.0), 0.001)
        val back = Front.open(392.0, 300.0, command = Area(380.0, 290.0, 20.0, 20.0), resume = Resume(200.0, false))
        assertEquals(false, back.fromEnd)
        assertEquals(200.0, back.distance(0.0), 0.0)
    }
}
