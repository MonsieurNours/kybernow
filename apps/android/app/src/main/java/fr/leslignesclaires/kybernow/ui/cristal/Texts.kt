package fr.leslignesclaires.kybernow.ui.cristal

import android.content.res.AssetManager
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import org.json.JSONObject
import java.text.Normalizer
import java.util.concurrent.ConcurrentHashMap

/**
 * Les textes des écrans de la 0.90 : les catalogues communs à toutes les apps (apps/core/src/i18n/ecrans, docs/i18n.md),
 * lus tels quels dans l'app.
 *
 *     val t = texts()
 *     t.link("home.connect")
 *     t.link("titles.ouvre", "t" to titre)
 *
 * Une clé absente se voit : `CatalogTest` refuse une clé écrite dans le code et inconnue d'un catalogue.
 */
@Immutable
class Texts(private val assets: AssetManager, val lang: String) {
    val french get() = lang == "fr"
    fun link(key: String, vararg values: Pair<String, String>) = text("link", key, values)
    fun session(key: String, vararg values: Pair<String, String>) = text("session", key, values)
    fun settings(key: String, vararg values: Pair<String, String>) = text("settings", key, values)
    fun games(key: String, vararg values: Pair<String, String>) = text("games", key, values)
    fun start(key: String, vararg values: Pair<String, String>) = text("linkos", key, values)

    /** Une clé qui peut manquer : nul, sans bruit. */
    fun maybe(domain: String, key: String): String? { val name = "$domain.$lang"; return (loaded[name] ?: read(name).also { loaded[name] = it })[key] }

    /** Une clé donnée par le cœur : « domaine:chemin ». */
    fun of(key: String, vararg values: Pair<String, String>) = if (key.isEmpty()) "" else text(key.substringBefore(':'), key.substringAfter(':'), values)

    private fun text(domain: String, key: String, values: Array<out Pair<String, String>>): String {
        val name = "$domain.$lang"
        var s = (loaded[name] ?: read(name).also { loaded[name] = it })[key] ?: run {
            android.util.Log.e("KyberNow", "texte absent : $name › $key")
            return key
        }
        for ((k, v) in values) {
            // « de {ordinateur} » devient « d’Atelier » (docs/link-ui.md, Principes).
            if (french && elides(v)) s = s.replace("de {$k}", "d’{$k}").replace("que {$k}", "qu’{$k}")
            s = s.replace("{$k}", v)
        }
        return s
    }

    private fun read(name: String): Map<String, String> {
        val out = HashMap<String, String>()
        fun walk(o: JSONObject, at: String) {
            for (k in o.keys()) when (val v = o.get(k)) { is JSONObject -> walk(v, "$at$k."); is String -> out[at + k] = v }
        }
        walk(JSONObject(assets.open("ecrans/$name.json").use { it.readBytes().decodeToString() }), "")
        return out
    }

    companion object {
        /** Hors d'un écran de Compose : une vue, une activité. */
        fun of(context: android.content.Context) = Texts(context.applicationContext.assets, if (context.resources.configuration.locales[0].language == "fr") "fr" else "en")

        private val loaded = ConcurrentHashMap<String, Map<String, String>>()

        /** Le nom commence par une voyelle, accentuée ou non, ou par un h. */
        fun elides(name: String): Boolean {
            val first = name.trim().firstOrNull() ?: return false
            return Normalizer.normalize(first.toString(), Normalizer.Form.NFD).first().lowercaseChar() in "aeiouyh"
        }
    }
}

/** Les textes dans la langue de l'app. */
@Composable
fun texts(): Texts {
    val assets = LocalContext.current.applicationContext.assets
    val lang = if (LocalConfiguration.current.locales[0].language == "fr") "fr" else "en"
    return remember(lang) { Texts(assets, lang) }
}
