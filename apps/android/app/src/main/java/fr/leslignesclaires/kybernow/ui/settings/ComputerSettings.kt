package fr.leslignesclaires.kybernow.ui.settings

import fr.leslignesclaires.kybernow.core.TitlesSettings
import fr.leslignesclaires.kybernow.core.Reply
import fr.leslignesclaires.kybernow.core.HomeTitle
import fr.leslignesclaires.kybernow.ui.cristal.followsFocus
import fr.leslignesclaires.kybernow.model.ReceivedVideo
import android.content.ContentValues
import android.content.Context
import android.provider.MediaStore
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.ComputerReply
import fr.leslignesclaires.kybernow.core.ComputerRights
import fr.leslignesclaires.kybernow.core.ComputerLink
import fr.leslignesclaires.kybernow.core.StationMay
import fr.leslignesclaires.kybernow.core.WakeTarget
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.StationAction
import fr.leslignesclaires.kybernow.ui.StationTask
import fr.leslignesclaires.kybernow.ui.cristal.IconButton
import fr.leslignesclaires.kybernow.ui.cristal.KField
import fr.leslignesclaires.kybernow.ui.cristal.KButton
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.Scale
import fr.leslignesclaires.kybernow.ui.cristal.Texts
import fr.leslignesclaires.kybernow.ui.cristal.texts
import java.io.File
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Locale
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

/** Une question de l'ordinateur avant un changement (« il ne sera plus joignable ») : [go] le fait quand même. */
class Asked(val text: String, val go: () -> Unit)

/** Une vidéo de l'ordinateur ; [part] : ce qui est déjà arrivé ici (nul : pas de téléchargement en cours). */
class Video(val name: String, val at: Long, val seconds: Long, val bytes: Long)

/**
 * Les réglages de l'ordinateur lui-même (docs/droits.md) : tout se lit d'un appel, un changement ne donne que ce qui change,
 * et la réponse fait foi. Un refus s'affiche tel que l'ordinateur l'a écrit.
 */
@Stable
class ComputerModel(private val scope: CoroutineScope, private val refusal: () -> Unit = {}, private val asleep: () -> Boolean = { false }, private val titlesChanged: () -> Unit = {}, private val open: () -> ComputerLink?) {
    private var read by mutableStateOf<JSONObject?>(null)
    /** Les changements partis dont la réponse n'est pas encore là : montrés tout de suite, retirés un à un. */
    private var sent by mutableStateOf<List<Sent>>(emptyList())
    /** `GET /api/computer` avec les changements en route ; nul : pas encore lu. */
    var all: JSONObject?
        get() = read?.let { o -> if (sent.isEmpty()) o else JSONObject(o.toString()).also { n -> sent.forEach { it.on(n) } } }
        set(v) { read = v }
    private var devicesRead by mutableStateOf<JSONArray?>(null)
    var devices: JSONArray?
        get() = devicesRead?.let { a -> if (sent.none { it.device != null }) a else JSONArray(a.toString()).also { n -> sent.forEach { it.onDevice(n) } } }
        set(v) { devicesRead = v }
    var apps by mutableStateOf<JSONArray?>(null)
    /** « Titres trouvés », cachés compris ; nul : pas encore lus, ou une Station d'avant. */
    var titles by mutableStateOf<TitlesSettings?>(null)
    var free by mutableStateOf(0L)
    var videos by mutableStateOf<List<Video>?>(null)
    var error by mutableStateOf<String?>(null)
    /** Pourquoi rien n'a pu être lu ; la page le dit, et réessaie. */
    var unread by mutableStateOf<String?>(null)
    var asked by mutableStateOf<Asked?>(null)
    /** Le droit a été retiré depuis : pourquoi. */
    var locked by mutableStateOf<String?>(null)
    /** « Essayer le réveil » : ce que l'ordinateur a répondu. */
    var wakeSaid by mutableStateOf<String?>(null)
    /** Le téléchargement en cours : la vidéo, sa part de 0 à 1. */
    var loading by mutableStateOf<Pair<String, Float>?>(null)
    @Volatile private var stop = false
    /** Un appel à la fois : deux changements rapprochés arrivent dans l'ordre, et la réponse du premier n'efface pas le second. */
    private val turn = Mutex()

    fun load() = scope.launch {
        val c = open() ?: return@launch
        turn.withLock { c.use {
            when (val r = it.computer()) { is ComputerReply.Ok -> { all = r.value as? JSONObject; locked = null; unread = null }; is ComputerReply.Refused -> if (r.locked) locked = r.text else unread = r.text }
            if (read == null) return@use
            ((it.computer(path = "apps/devices") as? ComputerReply.Ok)?.value as? JSONObject)?.let { o -> devices = o.optJSONArray("devices") }
            ((it.computer(path = "apps") as? ComputerReply.Ok)?.value as? JSONObject)?.let { o -> apps = o.optJSONArray("suggestions") }
            if (read?.has("titles") == true) (it.foundTitles() as? Reply.Ok)?.let { r -> titles = r.value }
            readVideos(it)
        } }
    }

    /** Montrer un titre à l'accueil ou non, ou ses favoris : se voit tout de suite, et la réponse fait foi. */
    fun showTitle(id: String, on: Boolean) = title(id, { it.copy(shown = on) }) { it.foundTitles(id, on) }
    fun starTitle(computer: String, id: String, on: Boolean) = title(id, { it.copy(favourite = on) }) { it.starTitle(computer, id, on) }

    private fun title(id: String, now: (HomeTitle) -> HomeTitle, send: suspend (ComputerLink) -> Reply<TitlesSettings>) {
        error = null
        fun change(f: (HomeTitle) -> HomeTitle) { titles = titles?.let { l -> l.copy(titles = l.titles.map { if (it.id == id) f(it) else it }) } }
        val before = titles?.titles?.firstOrNull { it.id == id } ?: return
        change(now)
        scope.launch { turn.withLock {
            val c = open() ?: return@withLock change { before }
            c.use {
                when (val r = send(it)) {
                    is Reply.Ok -> { titles = r.value; titlesChanged() }
                    // Refusé : la liste telle que l'ordinateur la donne. Muet : ce titre redevient ce qu'il était.
                    is Reply.Failed -> { error = r.message.ifBlank { null }; (it.foundTitles() as? Reply.Ok)?.let { l -> titles = l.value } ?: change { before } }
                }
            }
        } }
    }

    private suspend fun readVideos(c: ComputerLink) {
        val o = (c.computer(path = "recordings") as? ComputerReply.Ok)?.value as? JSONObject ?: return
        free = o.optLong("free")
        // Celle qui s'enregistre n'est pas encore lisible.
        videos = o.optJSONArray("files")?.let { a -> List(a.length()) { a.getJSONObject(it) }.filter { f -> !f.optBoolean("in_progress") }.map { f -> Video(f.optString("name"), f.optLong("modified"), f.optLong("duration_ms") / 1000, f.optLong("size")) } }
    }

    /** Le droit a pu changer : l'ordinateur est relu, et le verrou se lève dès qu'il l'est de nouveau. */
    private fun refused(r: ComputerReply.Refused) { if (r.locked) locked = r.text else error = r.text; refusal() }

    /** Change [body] dans la rubrique [path] ; [key] : où ranger la réponse dans [all]. */
    fun put(path: String, body: JSONObject, method: String = "PUT", after: suspend (ComputerLink) -> Unit = {}) {
        error = null; asked = null
        val mine = Sent(path, body)
        if (method == "PUT") sent = sent + mine
        scope.launch {
            try {
                turn.withLock {
                    val c = open() ?: return@withLock
                    c.use {
                        when (val r = it.computer(method, path, body.takeIf { b -> method != "DELETE" || b.length() > 0 })) {
                            is ComputerReply.Ok -> {
                                // La réponse porte la rubrique à jour ; sinon, tout est relu.
                                val o = r.value as? JSONObject
                                val now = read
                                if (o != null && now != null && o.keys().asSequence().any { k -> now.has(k) }) read = JSONObject(now.toString()).also { n -> for (k in o.keys()) n.put(k, o.get(k)) }
                                else (it.computer() as? ComputerReply.Ok)?.let { a -> read = a.value as? JSONObject }
                                after(it)
                            }
                            // Refusé : lui seul revient à ce qu'il était.
                            is ComputerReply.Refused -> if (r.kind == "confirm") asked = Asked(r.text) { put(path, JSONObject(body.toString()).put("confirm", true), method, after) } else refused(r)
                        }
                    }
                }
            } finally {
                sent = sent - mine
            }
        }
    }

    fun launch(device: String, app: JSONObject?) = put("apps/devices/$device", JSONObject().put("launch", app ?: JSONObject.NULL)) { c -> ((c.computer(path = "apps/devices") as? ComputerReply.Ok)?.value as? JSONObject)?.let { devices = it.optJSONArray("devices") } }

    fun delete(v: Video) = put("recordings/files/" + android.net.Uri.encode(v.name), JSONObject(), "DELETE") { readVideos(it) }

    fun tryWake(targets: List<WakeTarget>, name: String) = scope.launch { wakeSaid = null; wakeSaid = open()?.use { it.wakeFromHere(targets, name)?.optString("text") } }

    fun cancelDownload() { stop = true }

    /** La vidéo arrive entière dans Films › KyberNow de l'appareil ; une coupure reprend où elle en était. */
    fun download(context: Context, v: Video) = scope.launch {
        if (loading != null) return@launch
        if (!ReceivedVideo.name(v.name)) { error = context.getString(R.string.video_not_a_video); return@launch }
        stop = false; error = null; loading = v.name to 0f
        val part = File(context.cacheDir, "video-${v.name.hashCode()}.mp4")
        val r = open()?.use { c -> c.downloadRecording(v.name, part) { done, total ->
            scope.launch { if (loading != null) loading = v.name to if (total > 0) done.toFloat() / total else 0f }
            // Une session est ouverte : tout le réseau est pour elle. Le morceau attend ; coupé entre-temps, il se redemande.
            while (asleep() && !stop) Thread.sleep(250)
            !stop
        } }
        when (r) {
            is ComputerReply.Ok -> if (part.exists()) withContext(Dispatchers.IO) {
                if (!ReceivedVideo.content(part)) error = context.getString(R.string.video_not_a_video)
                else runCatching {
                    val into = context.contentResolver
                    val uri = into.insert(MediaStore.Video.Media.EXTERNAL_CONTENT_URI, ContentValues().apply { put(MediaStore.Video.Media.DISPLAY_NAME, v.name); put(MediaStore.Video.Media.MIME_TYPE, "video/mp4"); put(MediaStore.Video.Media.RELATIVE_PATH, "Movies/KyberNow") })!!
                    into.openOutputStream(uri)!!.use { o -> part.inputStream().use { it.copyTo(o) } }
                }.onFailure { error = it.localizedMessage }
                part.delete()
            }
            is ComputerReply.Refused -> error = r.text
            null -> {}
        }
        loading = null
    }
}

/** Un changement en route : [path] et [body] de la route, posés d'avance sur ce qui a été lu. */
private class Sent(path: String, private val body: JSONObject) {
    private val place = when (path) { "wake/others" -> "waking" to ("enabled" to "others"); "wake/by" -> "waking" to ("computer" to "by"); else -> path to null }
    val device = path.takeIf { it.startsWith("apps/devices/") }?.substringAfterLast('/')

    fun on(all: JSONObject) {
        val o = all.optJSONObject(place.first) ?: return
        for (k in body.keys()) if (k != "confirm") o.put(place.second?.takeIf { it.first == k }?.second ?: k, body.get(k))
    }

    fun onDevice(all: JSONArray) {
        for (i in 0 until all.length()) all.getJSONObject(i).let { d ->
            if (d.optString("id") != device) return@let
            // Le nom de l'app vient du catalogue : l'ancien ne vaut plus.
            d.put("launch", body.opt("launch"))
        }
    }
}

private fun JSONObject.text(key: String) = if (isNull(key)) null else optString(key).takeIf { it.isNotEmpty() }
private fun of(vararg p: Pair<String, Any?>) = JSONObject().apply { for ((k, v) in p) put(k, v ?: JSONObject.NULL) }

/**
 * Les rubriques de l'ordinateur, d'après ses droits (docs/droits.md). Sans le droit, prêté ou éteint : elles restent dans la
 * liste, verrouillées, avec la raison. Une rubrique que la Station ne connaît pas n'est pas montrée.
 */
@Composable
internal fun computerSections(state: HostSettingsState, actions: HostSettingsActions, model: ComputerModel?, rights: ComputerRights?): List<Section> {
    val t = texts()
    val name = state.host.name
    val on = state.status.online == true
    val me = thisDevice(true)
    val tv = LocalTv.current
    val o = model?.all
    val lock = when {
        !on -> Lock(t.settings("trust.hors", "n" to name), t.settings("trust.horsT", "lemoi" to me), actions.wake?.let { t.settings("wake.bouton") to it })
        rights != null && !rights.readable -> Lock(t.settings(if (tv) "tv.theseSettingsNeedATrusted" else "trust.manque"), rights.text.ifEmpty { t.settings(if (tv) "tv.youCanChooseYourPicture" else "trust.manqueT", "lemoi" to me) })
        model?.locked != null -> Lock(t.settings("trust.manque"), model.locked!!)
        // Pas encore lu ; ou pas lisible par ce chemin, et pourquoi.
        o == null -> Lock(name, state.status.farError?.takeIf { state.status.far == null } ?: model?.unread?.takeIf { it.isNotEmpty() } ?: stringResource(R.string.home_searching))
        else -> null
    }
    // Prêté : à lire seulement, et la page dit pourquoi.
    val able = rights?.open != false
    fun section(id: String, icon: String, vararg g: SettingGroup) = Section(id, icon, t.settings("section.$id.title"), t.settings("section.$id.help"), Side.COMPUTER, g.toList(), lock, frozen = if (able) "" else rights?.text.orEmpty())
    if (o == null || lock != null) return listOf("ecrans" to Icons.ecran, "veille" to Icons.power, "apps" to Icons.apps, "invites" to Icons.guests, "pret" to Icons.lend, "videos" to Icons.recordings).map { (id, icon) -> section(id, icon) } + update(t, state, actions, model, rights)
    val list = ArrayList<Section>()
    fun switch(id: String, on: Boolean, later: Boolean = false, go: (Boolean) -> Unit) = Setting(id, t.settings("setting.$id.label"), t.settings("setting.$id.help", "n" to name).noKeys(), Control.Switch(on, go), later, enabled = able)
    fun choice(id: String, keys: List<Any?>, at: Any?, later: Boolean = false, names: List<String> = keys.indices.map { t.settings("value.$id.$it") }, go: (Any?) -> Unit) =
        Setting(id, t.settings("setting.$id.label"), t.settings("setting.$id.help", "n" to name), Control.Choice(names.map { Option(it) }, keys.indexOf(at).coerceAtLeast(0)) { go(keys[it]) }, later, enabled = able)

    // Écrans et son
    val screen = o.optJSONObject("screen")
    val sound = o.optJSONObject("sound")
    val triggers = listOf("apps", "all", "off")
    if (screen != null || sound != null) list += section("ecrans", Icons.ecran, SettingGroup(null, buildList {
        screen?.let { s ->
            add(choice("virtuel", triggers, s.text("trigger"), later = true) { model.put("screen", of("trigger" to it)) })
            add(choice("jeudef", listOf("follow", "restore"), s.text("on_mode_change")) { model.put("screen", of("on_mode_change" to it)) })
            add(switch("hdrpc", s.text("hdr") != "never") { model.put("screen", of("hdr" to if (it) "auto" else "never")) })
            s.text("hdr_desktop_gamma")?.let { g -> add(choice("gamma", listOf("2.2", "srgb"), g) { model.put("screen", of("hdr_desktop_gamma" to it)) }) }
        }
        sound?.let { s ->
            add(choice("sonpc", triggers, s.text("trigger"), later = true) { model.put("sound", of("trigger" to it)) })
            add(choice("qualite", listOf("standard", "hd", "studio"), s.text("quality")) { model.put("sound", of("quality" to it)) })
        }
        if (screen != null) add(Setting("essai", t.settings("setting.essai.label"), t.settings("setting.essai.help"), Control.Button(t.settings("button.essai.label"), more = t.settings("button.essai.done") to { model.put("screen/restore", JSONObject(), "POST") }) { model.put("screen/try", JSONObject(), "POST") }, enabled = able))
    }))

    // Veille et réveil
    val waking = o.optJSONObject("waking")
    val computers = waking?.optJSONArray("computers")?.let { a -> List(a.length()) { a.getJSONObject(it) } }.orEmpty()
    list += section("veille", Icons.power, SettingGroup(null, buildList {
        if (waking != null && computers.isNotEmpty()) {
            val ids = listOf<Any?>(null) + computers.map { it.optString("id") }
            add(choice("reveilpar", ids, waking.text("by"), names = listOf(t.settings("value.reveilpar.0")) + computers.map { it.optString("name") }) { model.put("wake/by", of("computer" to it)) })
        }
        if (waking != null) add(switch("reveille", waking.optBoolean("others")) { model.put("wake/others", of("enabled" to it)) })
        val asleep = actions.asleep.firstOrNull()
        if (waking != null && asleep != null) add(Setting("essaireveil", t.settings("setting.essaireveil.label"), t.settings("setting.essaireveil.help", "c" to asleep.name, "n" to name), Control.Button(t.settings("button.essaireveil.label", "c" to asleep.name)) { model.tryWake(asleep.wakeTargets, asleep.name) }, said = model.wakeSaid.orEmpty()))
        o.optJSONObject("awake")?.let { a -> add(switch("eveille", a.optBoolean("session")) { model.put("awake", of("session" to it)) }) }
        o.optJSONObject("idle")?.let { a ->
            val minutes = a.optJSONArray("choices")?.let { c -> List(c.length()) { c.optInt(it) } } ?: listOf(0, 15, 30, 60)
            add(choice("inactives", minutes, a.optInt("minutes"), names = minutes.map { m -> listOf(0, 15, 30, 60).indexOf(m).let { if (it < 0) "$m\u00a0min" else t.settings("value.inactives.$it") } }) { model.put("idle", of("minutes" to it)) })
        }
        o.optJSONObject("startup")?.let { a -> add(switch("demarrer", a.optBoolean("with_computer")) { model.put("startup", of("with_computer" to it)) }) }
    }))

    // Applications
    val titles = o.optJSONObject("titles")
    val devices = model.devices?.let { a -> List(a.length()) { a.getJSONObject(it) } }.orEmpty()
    val apps = model.apps?.let { a -> List(a.length()) { a.getJSONObject(it) } }.orEmpty()
    list += section("apps", Icons.apps,
        SettingGroup(t.settings("setting.ouvrir.label").takeIf { devices.isNotEmpty() }, devices.flatMap { d ->
            val launch = d.optJSONObject("launch")
            fun key(a: JSONObject?) = a?.let { it.optString("kind") + it.optString("target") }
            val offered = (apps + listOfNotNull(launch)).distinctBy { key(it) }
            val names = listOf(t.settings("apps.liste.0")) + offered.map { it.optString("name") }
            fun put(app: JSONObject?, close: Boolean = app?.optBoolean("close_at_end", true) ?: true, skip: Boolean = app?.optBoolean("skip_desktop", false) ?: false) = model.launch(d.optString("id"), app?.let { of("kind" to it.optString("kind"), "target" to it.optString("target"), "close_at_end" to close, "skip_desktop" to skip) })
            // Les lignes de la télé n'ont que leur titre : l'aide dit de quel appareil il s'agit.
            fun sub(id: String, on: Boolean, can: Boolean, go: (Boolean) -> Unit) = Setting("$id:" + d.optString("id"), t.settings("setting.$id.label"), (if (tv) d.optString("name") + ". " else "") + t.settings("setting.$id.help"), Control.Switch(on, go), enabled = able && can)
            // Chaque appareil a le sien : la télé se repère à l'identifiant.
            listOfNotNull(Setting("ouvrir:" + d.optString("id"), d.optString("name"), "", Control.Choice(names.map { Option(it) }, if (launch == null) 0 else 1 + offered.indexOfFirst { key(it) == key(launch) }, list = true) { i -> put(if (i == 0) null else offered[i - 1]) }, enabled = able),
                launch?.let { l -> sub("fermer", l.optBoolean("close_at_end"), l.optBoolean("can_close", true)) { put(l, close = it) } },
                launch?.let { l -> sub("saufbureau", l.optBoolean("skip_desktop"), true) { put(l, skip = it) } })
        }),
        SettingGroup(null, buildList {
            titles?.let { s ->
                add(switch("titres", s.optBoolean("show")) { model.put("titles", of("show" to it)) })
                // La liste ne se montre pas à la télé, comme sur l'Apple TV : elle se règle d'un téléphone ou d'un ordinateur.
                if (!tv) model.titles?.takeIf { it.titles.isNotEmpty() }?.let { l -> add(Setting("catalogue", t.settings("setting.catalogue.label"), t.settings("setting.catalogue.help"), Control.Own("${l.titles.size}") { FoundTitles(l, able && s.optBoolean("show"), { id, on -> model.starTitle(state.host.id, id, on) }, model::showTitle) })) }
                add(choice("titresinv", listOf("none", "favourites", "home"), s.text("guests")) { model.put("titles", of("guests" to it)) })
                // Ce qu'un ami voit se règle dans Prêt.
                val lent = o.optJSONObject("lend")?.optJSONArray("apps")?.let { a -> List(a.length()) { a.getJSONObject(it).optString("name") } }.orEmpty()
                if (o.has("lend")) add(Setting("titrespret", t.settings("setting.titrespret.label"), t.settings("setting.titrespret.help", "a" to lent.joinToString(", ").ifEmpty { t.settings("apps.liste.0") }), Control.Fact("${lent.size}")))
            }
        }),
    )

    // Invités, prêt
    o.optJSONObject("share")?.let { s -> list += section("invites", Icons.guests, SettingGroup(null, listOf(switch("partage", s.optBoolean("enabled")) { model.put("share", of("enabled" to it)) },
        // Pour le partage en cours seulement.
        Setting("parler", t.settings("setting.parler.label"), t.settings("setting.parler.help"), Control.Switch(s.optBoolean("guests_speak")) { model.put("share", of("guests_speak" to it)) }, enabled = able && s.optBoolean("open"))))) }
    o.optJSONObject("lend")?.let { s ->
        list += section("pret", Icons.lend, SettingGroup(null, buildList {
            add(switch("pretok", s.optBoolean("enabled")) { model.put("lend", of("enabled" to it)) })
            if (s.has("duration")) add(choice("duree", listOf<Any?>(3600L, 7200L, 14400L, null), if (s.isNull("duration")) null else s.optLong("duration")) { model.put("lend", of("duration" to it)) })
            add(choice("steam", listOf(false, true), s.optBoolean("steam")) { model.put("lend", of("steam" to it)) })
            val allowed = s.optJSONArray("apps")?.let { a -> List(a.length()) { a.getJSONObject(it) } }.orEmpty()
            add(Setting("permises", t.settings("setting.permises.label"), t.settings("setting.permises.help"), Control.Fact(allowed.joinToString(", ") { it.optString("name") }.ifEmpty { t.settings("apps.liste.0") })))
            if (!tv) add(Setting("prenom", t.settings("setting.prenom.label"), t.settings("setting.prenom.help", "personne" to (s.text("host_name") ?: "…")), Control.Own(s.text("host_name").orEmpty()) { FirstName(s.text("host_name").orEmpty(), able) { model.put("lend", of("host_name" to it)) } }))
        }))
    }

    // Enregistrements
    o.optJSONObject("recordings")?.let { s ->
        val free = model.free
        list += section("videos", Icons.recordings, SettingGroup(null, buildList {
            add(switch("enreg", s.optBoolean("allowed")) { model.put("recordings", of("allowed" to it)) })
            add(choice("gardervid", listOf(7, 30, 90, 0), s.optInt("keep_days")) { model.put("recordings", of("keep_days" to it)) })
            add(Setting("dossier", t.settings("setting.dossier.label"), if (free > 0) t.settings("setting.dossier.help", "place" to size(t, free)) else "", Control.Fact(s.text("folder") ?: "KyberNow")))
        }), SettingGroup(t.settings("videos.titre").takeIf { !model.videos.isNullOrEmpty() }, model.videos.orEmpty().let { v -> if (v.isEmpty()) emptyList() else listOf(Setting("videos", "", "", Control.Own("${v.size}") { Videos(v, model) })) }))
    }
    list += update(t, state, actions, model, rights)
    return list
}

/** « 1,4 Go », « 820 Mo » ; « 1.4 GB », « 820 MB ». */
internal fun size(t: Texts, bytes: Long): String {
    val big = bytes >= 1_000_000_000
    return if (big) String.format(if (t.french) Locale.FRENCH else Locale.ENGLISH, "%.1f", bytes / 1e9) + (if (t.french) "\u00a0Go" else "\u00a0GB") else "${bytes / 1_000_000}" + if (t.french) "\u00a0Mo" else "\u00a0MB"
}

@Composable
private fun FirstName(name: String, able: Boolean, save: (String) -> Unit) {
    var v by remember(name) { mutableStateOf(name) }
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
        KField(v, { v = it.take(40) }, Modifier.weight(1f), prompt = texts().settings("setting.prenom.label"), enabled = able)
        KButton(stringResource(R.string.add_save), { save(v.trim()) }, scale = Scale.Small, enabled = able && v.isNotBlank() && v.trim() != name)
    }
}

/** Les vidéos de l'ordinateur : la date, la durée, la taille ; télécharger ici, supprimer là-bas après confirmation. */
@Composable
private fun Videos(list: List<Video>, model: ComputerModel) {
    val p = LocalCristal.current
    val t = texts()
    val context = androidx.compose.ui.platform.LocalContext.current
    val day = DateTimeFormatter.ofLocalizedDateTime(FormatStyle.MEDIUM, FormatStyle.SHORT).withLocale(LocalConfiguration.current.locales[0])
    var asking by remember { mutableStateOf<String?>(null) }
    var back by remember { mutableStateOf("") }
    Column(Modifier.fillMaxWidth()) {
        list.take(20).forEachIndexed { i, v ->
            val here = model.loading?.takeIf { it.first == v.name }
            Row(Modifier.fillMaxWidth().drawBehind { if (i > 0) drawRect(p.line, size = Size(size.width, 1.dp.toPx())) }.heightIn(min = 64.dp).padding(vertical = 8.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    KText(if (v.at > 0) day.format(Instant.ofEpochSecond(v.at).atZone(ZoneId.systemDefault())) else v.name, KnStyle.body(15.5f, 600))
                    KText(if (asking == v.name) t.settings("videos.confirme") else if (here != null) "${(here.second * 100).toInt()} %" else listOfNotNull(v.seconds.takeIf { it > 0 }?.let { lasted(it) }, size(t, v.bytes)).joinToString(" · "), KnStyle.body(14.5f), color = p.muted)
                }
                if (asking == v.name) {
                    KButton(t.settings("videos.supprimer"), { back = (list.getOrNull(i + 1) ?: list.getOrNull(i - 1))?.name.orEmpty(); asking = null; model.delete(v) }, scale = Scale.Small, ink = p.bad)
                    KButton(t.settings("videos.annuler"), { back = v.name; asking = null }, Modifier.followsFocus(), scale = Scale.Small)
                } else {
                    if (here != null) IconButton(Icons.non, t.settings("computerCard.non"), { model.cancelDownload() })
                    else if (!LocalTv.current) IconButton(Icons.telecharger, t.settings("videos.telecharger"), { model.download(context, v) }, enabled = model.loading == null)
                    IconButton(Icons.corbeille, t.settings("videos.supprimer"), { asking = v.name }, Modifier.followsFocus(back == v.name))
                }
            }
        }
    }
}

// Mise à jour

/** La Station : sa version, ce qui arrive, redémarrer. Se lit sans le droit ; le canal, lui, le demande. */
@Composable
private fun update(t: Texts, state: HostSettingsState, actions: HostSettingsActions, model: ComputerModel?, rights: ComputerRights?): Section {
    val st = state.status
    val info = st.known
    val station = info?.station
    val up = station?.update
    val task = state.station
    val working = task as? StationTask.Working
    val version = station?.version?.takeIf { it.isNotEmpty() } ?: info?.adminVersion
    val busy = working != null || station?.restarting == true || up?.installing == true || task is StationTask.Confirm
    val said = when {
        task is StationTask.Working -> t.settings(if (task.action == StationAction.RESTART) "stationUpdate.redemarre" else "stationUpdate.cours")
        station?.restarting == true -> t.settings("stationUpdate.redemarre")
        up?.installing == true -> t.settings("stationUpdate.cours")
        task is StationTask.Done -> if (task.action == StationAction.RESTART) stringResource(R.string.station_restarted) else stringResource(R.string.station_updated, task.version ?: version ?: "")
        task is StationTask.Failed -> fr.leslignesclaires.kybernow.ui.stationFailureText(task, up?.version)
        st.online == null -> stringResource(R.string.home_searching)
        st.away && info == null -> st.farError ?: stringResource(R.string.home_searching)
        info == null -> t.settings("trust.hors", "n" to state.host.name)
        station == null -> stringResource(R.string.station_too_old)
        up?.available == true && up.version != null && up.requiresSetup -> stringResource(R.string.station_requires_setup, up.version)
        up?.available == true && up.version != null -> t.settings("stationUpdate.dispo", "version" to up.version)
        else -> t.settings("stationUpdate.ajour")
    }
    // Ce que la Station permet à cet appareil, par ce chemin : jamais un bouton sans effet, et la raison à sa place.
    val on = station != null && st.online == true
    val may = StationMay.of(rights, station, st.away, null)
    val why = if (!on || may.restart && may.update) "" else if (st.away) stringResource(R.string.station_via_relay) else rights?.text.orEmpty()
    val list = buildList {
        val install = on && may.update && up?.available == true && up.installable
        val waits = on && !may.update && up?.available == true && up.installable
        add(Setting(
            "version", if (version != null) t.settings("setting.version.label", "version" to version) else "KyberNow Station", if (install) t.settings("setting.version.help") + (if (st.away) " " + stringResource(R.string.station_away_note) else "") else if (waits) why else "",
            if (install) Control.Button(t.settings("button.version.done"), primary = true) { actions.station(StationAction.UPDATE, false) } else Control.Fact(""), said = said, warn = task is StationTask.Failed, enabled = !busy,
        ))
        if (task is StationTask.Confirm) add(Setting(
            "confirme", task.device?.let { stringResource(R.string.station_in_session, it) } ?: stringResource(R.string.station_in_session_unknown),
            stringResource(if (task.action == StationAction.RESTART) R.string.station_in_session_restart else R.string.station_in_session_update),
            Control.Button(stringResource(if (task.action == StationAction.RESTART) R.string.station_restart_anyway else R.string.station_update_anyway), primary = true, more = t.settings("computerCard.non") to { actions.stationDismiss() }) { actions.station(task.action, true) },
        ))
        model?.all?.optJSONObject("update")?.takeIf { it.has("channel") }?.let { u ->
            add(Setting("canal", t.settings("setting.canal.label"), t.settings("setting.canal.help"), Control.Choice(listOf(Option(t.settings("value.canal.0")), Option(t.settings("value.canal.1"))), if (u.optString("channel") == "beta") 1 else 0) { i -> model.put("update", of("channel" to if (i == 1) "beta" else "stable")) }, enabled = rights?.open != false))
        }
        if (on) add(Setting("relance", t.settings("setting.relance.label"), if (may.restart) t.settings("setting.relance.help") else why, Control.Button(t.settings("button.relance.label")) { actions.station(StationAction.RESTART, false) }, enabled = may.restart && !busy))
    }
    return Section("maj", Icons.update, t.settings("section.maj.title"), t.settings("section.maj.help"), Side.COMPUTER, listOf(SettingGroup(null, list)))
}
