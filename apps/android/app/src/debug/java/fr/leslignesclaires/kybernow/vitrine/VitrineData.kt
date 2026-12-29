package fr.leslignesclaires.kybernow.vitrine

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import fr.leslignesclaires.kybernow.ui.KnTokens
import fr.leslignesclaires.kybernow.ui.home.Title
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/** Les données des maquettes (tests/maquettes/vitrine/donnees.json) et leurs images, posées par le banc. */
class VitrineData(private val root: JSONObject, private val images: File) {
    private val made = HashMap<String, Lang>()
    private val bitmaps = HashMap<String, Bitmap?>()
    fun of(lang: String) = made.getOrPut(lang) { Lang(root.getJSONObject(lang)) }

    fun bitmap(name: String): Bitmap? = bitmaps.getOrPut(name) { File(images, name).takeIf { it.exists() }?.let { BitmapFactory.decodeFile(it.path) } }

    @androidx.compose.runtime.Stable
    inner class Lang(val json: JSONObject) {
        val computers = json.getJSONArray("ordinateurs").objects()
        fun computer(id: String) = when (id) {
            "sam" -> json.getJSONObject("pret")
            "sam2" -> json.getJSONObject("invite")
            else -> computers.first { it.getString("id") == id }
        }
        fun name(id: String): String = computer(id).getString("nom")
        fun tint(id: String) = if (computer(id).getString("teinte") == "glacier") KnTokens.Tint.Glacier else KnTokens.Tint.Spectre
        fun picture(id: String) = bitmap(computer(id).getString("image"))

        fun thumb(id: String) = bitmap("v-" + computer(id).getString("image"))
        fun title(id: String) = bitmap(json.getJSONObject("titres").getJSONObject(id).getString("image"))

        /** Le dernier titre joué, puis les favoris, puis le reste. */
        fun titles(id: String, more: String? = null): List<Title> {
            val c = computer(id)
            val favorites = c.getJSONArray("favoris").strings() + listOfNotNull(more)
            val order = c.getJSONArray("titres").strings()
            val rest = order.drop(1)
            return (order.take(1) + rest.filter { it in favorites } + rest.filter { it !in favorites }).map { k ->
                val o = json.getJSONObject("titres").getJSONObject(k)
                Title(k, o.getString("nom"), o.getBoolean("app"), cover(o.getString("jaquette")), o.getString("origine"), o.getString("origineNom"), k in favorites, c.optJSONObject("quand")?.optString(k).orEmpty(), if (o.getBoolean("app")) null else if (k == order.first()) picture(id)?.asImageBitmap() else cover(o.getString("image")))
            }
        }
    }

    private val covers = HashMap<String, ImageBitmap?>()
    private fun cover(name: String) = covers.getOrPut(name) { bitmap(name)?.asImageBitmap() }
}

fun JSONArray.objects() = (0 until length()).map(::getJSONObject)
fun JSONArray.strings() = (0 until length()).map(::getString)
