package fr.leslignesclaires.kybernow.model

import android.app.Activity
import android.app.Application
import android.content.Context
import android.os.Bundle
import android.os.SystemClock
import fr.leslignesclaires.kybernow.KyberNowApp
import fr.leslignesclaires.kybernow.core.ConsoleClient
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.core.HostInfo
import fr.leslignesclaires.kybernow.core.Near
import fr.leslignesclaires.kybernow.core.NearPlace
import fr.leslignesclaires.kybernow.core.NearWhat
import fr.leslignesclaires.kybernow.ui.cristal.Texts
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject

/**
 * Les appareils proches, vus de l'app : quels ordinateurs savent le faire, et l'attente de leurs demandes tant que l'app
 * est au premier plan, session comprise (docs/ecran-en-plus.md, docs/envoyer.md).
 */
class NearDesk(private val app: KyberNowApp) {
    /** Ce que l'app sait d'un ordinateur : [info] nul s'il n'a pas répondu ; [away] : par le relais. */
    class Seen(val host: Host, val info: HostInfo?, val online: Boolean, val away: Boolean, val watchOnly: Boolean)

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val prefs = app.getSharedPreferences("near", Context.MODE_PRIVATE)
    val center = NearCenter(scope, { prefs.getString("consents", "").orEmpty() }, { prefs.edit().putString("consents", it).apply() }, SystemClock::elapsedRealtime, silent = { Texts.of(app).games("send.isntAnsweringAnyMore", "a" to it) },
        decodes = { id -> app.hosts.get(id)?.let { Hdr.capabilities(it, app.decoders) } },
        costs = { app.form != FormFactor.TV && app.mobile.asks() })

    private val _able = MutableStateFlow<Set<String>>(emptySet())
    /** Ceux à qui proposer cet appareil comme écran ; vide, la commande ne se montre pas. */
    val able: StateFlow<Set<String>> = _able.asStateFlow()

    /** « À gauche » ou « À droite », la dernière choisie. */
    var place: NearPlace
        get() = NearPlace.of(prefs.getString("place", null))
        set(v) = prefs.edit().putString("place", v.id).apply()

    private var seen = emptyList<Seen>()
    private val trust = Trust<Seen>(SystemClock::elapsedRealtime)
    private var again: Job? = null
    private var screen: JSONObject? = null
    private var front = false
    private var refreshing: Job? = null
    /** Une console par ordinateur et par chemin : la même tant que rien ne change. */
    private val links = HashMap<String, Pair<String, NearLink>>()

    init {
        app.registerActivityLifecycleCallbacks(Front())
        scope.launch { app.sessions.map { it > 0 }.distinctUntilChanged().collect { soon() } }
        // Parti de l'app, à la main ou avec son compte : il redemandera.
        app.hosts.onGone = { it.fingerprint?.let(center::forget) }
        // Une demande frappe, comme celles d'un partage ou d'un prêt (docs/sons.md).
        scope.launch { center.request.filterNotNull().distinctUntilChanged { a, b -> a.id == b.id }.collect { app.sounds.play(UiSound.KNOCK, "near." + it.id) } }
    }

    /** L'accueil vient de relire ses ordinateurs ; il ne les relit plus pendant une session, et ce qu'il en a dit tient. */
    fun seen(list: List<Seen>) {
        // Une lecture ratée ne dit pas que l'ordinateur est parti : ce qui l'attend tient encore un peu.
        seen = trust.keep(list, { it.host.id }, { it.info == null && !it.watchOnly && (!it.online || it.away) })
        _able.value = list.filter { able(it) }.map { it.host.id }.toSet()
        soon()
        // Deux lectures ratées de suite sont identiques, et l'accueil ne les redit pas : la fin du délai se relit d'elle-même.
        again?.cancel()
        again = trust.left()?.let { scope.launch { delay(it); seen(list) } }
    }

    private fun able(s: Seen, what: NearWhat = NearWhat.SCREEN) = s.online && !s.watchOnly && Near.can(s.info, what)

    /** Plusieurs changements d'affilée n'en font qu'un. */
    private fun soon() {
        refreshing?.cancel()
        refreshing = scope.launch { delay(300); refresh() }
    }

    private fun refresh() {
        if (!front) return
        val list = seen.filter { s -> NearWhat.offered.any { able(s, it) } }.mapNotNull { s ->
            val fp = s.host.fingerprint?.takeIf { it.isNotEmpty() } ?: return@mapNotNull null
            NearComputer(s.host.id, s.host.name, fp, link(s) ?: return@mapNotNull null)
        }
        links.keys.filter { id -> list.none { it.id == id } }.forEach { links.remove(it)?.second?.drop() }
        if (list.isEmpty()) return center.alone()
        center.start(list, hello())
    }

    /** En session, l'appareil ne reçoit rien : il répond seulement pour la sienne. */
    private fun hello(): String = JSONObject().put("device", JSONObject(app.device.json())).putOpt("screen", screen)
        .put("can", JSONArray(if (app.sessions.value == 0 && screen != null) NearWhat.offered.map { it.id } else emptyList<String>())).toString()

    private fun link(s: Seen): NearLink? {
        val h = s.host
        val path = "${h.address}:${h.port}:${h.user}:${h.fingerprint}:${s.away}:${h.account?.key}"
        links[h.id]?.takeIf { it.first == path }?.let { return it.second }
        val password = app.hosts.password(h.id) ?: ""
        val made = when {
            h.fromAccount -> app.accounts.console(h)
            s.away -> h.relayRoute?.let { ConsoleClient(h.address, h.port, h.user, password, h.fingerprint, it) }
            else -> ConsoleClient(h.address, h.port, h.user, password, h.fingerprint)
        } ?: return null
        links.put(h.id, path to NearLink(made))?.second?.drop()
        return links[h.id]?.second
    }

    /** L'écran où l'app se montre, couché, à sa plus haute cadence, et que ses décodeurs tiennent. */
    private fun measure(activity: Activity) {
        val now = Screen.of(activity.screenDisplay ?: return)
        val codec = if (app.decoders.hevc != null) "hevc" else "h264"
        val (w, h, r) = SessionMode.fitDecoder(SessionMode.screenMode(now, HostSettings()), codec, app.decoders)
        screen = JSONObject().put("width", w).put("height", h).put("refresh", r).put("hdr", false)
    }

    /** L'app devant : une activité s'arrête quand la suivante est déjà là, sauf recréée. Cachée, ou l'appareil verrouillé, plus rien ne s'annonce. */
    private inner class Front : Application.ActivityLifecycleCallbacks {
        private var started = 0
        override fun onActivityStarted(a: Activity) {
            started++
            runCatching { measure(a) }
            front = true
            soon()
        }
        override fun onActivityStopped(a: Activity) {
            if (--started > 0 || a.isChangingConfigurations) return
            front = false
            refreshing?.cancel()
            // L'écran était fait, ou la session arrivait, mais Android n'ouvre plus rien à une app que l'on quitte : l'ordinateur la reprend tout de suite.
            app.takeDisplay()?.let { center.end(it.computerId, it.id) }
            center.leave()
        }
        override fun onActivityCreated(a: Activity, b: Bundle?) {}
        override fun onActivityResumed(a: Activity) {}
        override fun onActivityPaused(a: Activity) {}
        override fun onActivitySaveInstanceState(a: Activity, b: Bundle) {}
        override fun onActivityDestroyed(a: Activity) {}
    }
}

/**
 * Ce qu'on savait d'un ordinateur tient [patience] après sa dernière réponse, le temps que la lecture suivante dise s'il est
 * vraiment parti. Une réponse, même un refus, compte aussitôt ; retiré de la liste, il ne reste pas.
 */
internal class Trust<T>(private val now: () -> Long, private val patience: Long = 20_000) {
    private val last = HashMap<String, Pair<T, Long>>()
    private var until: Long? = null

    /** Dans combien de temps le premier de ceux qui manquent aura fini d'attendre ; nul : personne ne manque. */
    fun left(): Long? = until?.let { (it - now()).coerceAtLeast(0) }

    fun keep(list: List<T>, id: (T) -> String, missed: (T) -> Boolean): List<T> {
        last.keys.retainAll(list.map(id).toSet())
        until = null
        return list.map { s ->
            if (!missed(s)) s.also { last[id(s)] = s to now() }
            else last[id(s)]?.takeIf { now() - it.second < patience }?.let { (known, at) -> until = minOf(until ?: Long.MAX_VALUE, at + patience); known } ?: s
        }
    }
}
