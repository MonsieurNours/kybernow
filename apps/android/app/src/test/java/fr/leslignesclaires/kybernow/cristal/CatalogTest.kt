package fr.leslignesclaires.kybernow.cristal

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.File

/** Chaque texte que l'app demande aux catalogues communs existe, en français et en anglais, avec les mêmes valeurs à remplir. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = android.app.Application::class)
class CatalogTest {
    private val root = generateSequence(File("").absoluteFile) { it.parentFile }.first { File(it, CATALOGS).isDirectory }

    private fun flat(v: Any, at: String = "", out: MutableMap<String, String> = mutableMapOf()): Map<String, String> {
        fun key(k: Any) = if (at.isEmpty()) "$k" else "$at.$k"
        when (v) {
            is JSONObject -> v.keys().forEach { flat(v.get(it), key(it), out) }
            is JSONArray -> for (i in 0 until v.length()) flat(v.get(i), key(i), out)
            else -> out[at] = v.toString()
        }
        return out
    }

    private fun catalog(domain: String, lang: String) = flat(JSONObject(File(root, "$CATALOGS/$domain.$lang.json").readText()))

    @Test
    fun chaque_texte_demande_existe_dans_les_deux_langues() {
        val domains = mapOf("link" to "link", "session" to "session", "settings" to "settings", "games" to "games", "start" to "linkos")
        val all = domains.values.distinct().associateWith { d -> listOf("fr", "en").associateWith { catalog(d, it) } }
        val missing = sortedSetOf<String>()
        fun need(domain: String, key: String, from: File) {
            for ((lang, texts) in all.getValue(domain)) if (key !in texts) missing += "$domain/$lang › $key (${from.name})"
        }
        File(root, "apps/android/app/src/main/java").walkTopDown().filter { it.extension == "kt" }.forEach { f ->
            val code = f.readText()
            Regex("""\b(?:t|texts\(\))\.(link|session|settings|games|start)\("([^"$]+)"""").findAll(code).filter { !it.groupValues[2].endsWith(".") }.forEach { need(domains.getValue(it.groupValues[1]), it.groupValues[2], f) }
            // Les raccourcis d'écriture, « s("…") », « g("…") » : chacun vaut jusqu'au suivant du même nom.
            val short = Regex("""fun (\w)\(k: String(?:, vararg v: Pair<String, String>)?\) = t\.(link|session|settings|games|start)\("([\w.]+)\.[$]k"""").findAll(code).toList()
            for ((i, d) in short.withIndex()) {
                val end = short.drop(i + 1).firstOrNull { it.groupValues[1] == d.groupValues[1] }?.range?.first ?: code.length
                Regex("""(?<![\w.])${d.groupValues[1]}\("([\w.]+)"""").findAll(code.substring(d.range.last, end)).filter { it.groupValues[1].last() != '.' }.forEach { need(domains.getValue(d.groupValues[2]), d.groupValues[3] + "." + it.groupValues[1], f) }
            }
        }
        assertEquals("Textes absents", emptySet<String>(), missing)
    }

    @Test
    fun les_deux_langues_ont_les_memes_valeurs_a_remplir() {
        val wrong = sortedSetOf<String>()
        for (d in listOf("link", "session", "settings", "games", "linkos")) {
            val fr = catalog(d, "fr")
            val en = catalog(d, "en")
            for ((k, v) in fr) if (values(v) != values(en[k] ?: continue)) wrong += "$d › $k"
        }
        assertEquals("Valeurs différentes", emptySet<String>(), wrong)
    }

    private fun values(s: String) = Regex("""\{(\w+)\}""").findAll(s).map { it.groupValues[1] }.toSortedSet()

    private companion object { const val CATALOGS = "apps/core/src/i18n/ecrans" }
}
