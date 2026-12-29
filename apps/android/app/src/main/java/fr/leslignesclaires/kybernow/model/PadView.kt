package fr.leslignesclaires.kybernow.model

import org.json.JSONObject

/** « Manette vue par les jeux » (docs/dualsense.md) : les clés du cœur (`PadView`). */
object PadView {
    const val AUTO = "auto"
    const val DUALSENSE = "dualsense"
    const val XBOX = "xbox"
    /** « Fidèle » d'avant la 0.90, repris tel quel jusqu'à ce que la personne choisisse. */
    const val ASIS = "asis"
    /** Ceux que l'on propose, dans l'ordre. */
    val CHOICES = listOf(AUTO, DUALSENSE, XBOX)

    fun parse(key: String?): String? = key?.takeIf { it in CHOICES || it == ASIS }
    /** « Xbox 360 », qui était d'office, devient « Auto » ; « Fidèle » était un choix : il reste. */
    fun fromFormer(xbox360: Boolean) = if (xbox360) AUTO else ASIS
    /** Celui qui se coche. */
    fun shown(view: String) = if (view == ASIS) DUALSENSE else view
}

/** Ce que les jeux voient de chaque manette et ce qui marche ainsi, d'après le cœur (`PadChoice::ui_json`) : jamais une liste écrite dans l'app. */
data class PadChoice(val pads: Map<Int, Seen>) {
    /** [model] : `xbox`, `dualshock4`, `dualsense` ; nul : une Station d'avant ne le dit pas, l'app non plus. */
    data class Seen(val model: String?, val features: List<Feature>)
    /** [why] : `xbox` (vue comme une Xbox) ou `computer` (il ne sait pas), quand cela ne marche pas. */
    data class Feature(val key: String, val works: Boolean, val why: String?)

    companion object {
        fun parse(json: String?): PadChoice? = runCatching {
            val a = JSONObject(json ?: return null).getJSONArray("pads")
            PadChoice((0 until a.length()).map(a::getJSONObject).associate { p ->
                val f = p.getJSONArray("features")
                p.getInt("id") to Seen(p.text("seen"), (0 until f.length()).map(f::getJSONObject).map { Feature(it.getString("key"), it.getBoolean("works"), it.text("why")) })
            })
        }.getOrNull()

        private fun JSONObject.text(k: String) = if (isNull(k)) null else optString(k).takeIf { it.isNotEmpty() }
    }
}
