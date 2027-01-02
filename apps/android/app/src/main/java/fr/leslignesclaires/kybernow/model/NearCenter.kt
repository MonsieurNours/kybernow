package fr.leslignesclaires.kybernow.model

import fr.leslignesclaires.kybernow.core.ConsoleClient
import fr.leslignesclaires.kybernow.core.Near
import fr.leslignesclaires.kybernow.core.NearAsk
import fr.leslignesclaires.kybernow.core.NearCall
import fr.leslignesclaires.kybernow.core.NearConsent
import fr.leslignesclaires.kybernow.core.NearDevice
import fr.leslignesclaires.kybernow.core.NearExtra
import fr.leslignesclaires.kybernow.core.NearLeaving
import fr.leslignesclaires.kybernow.core.NearListener
import fr.leslignesclaires.kybernow.core.NearNative
import fr.leslignesclaires.kybernow.core.NearNews
import fr.leslignesclaires.kybernow.core.NearOpened
import fr.leslignesclaires.kybernow.core.NearPlace
import fr.leslignesclaires.kybernow.core.NearRequest
import fr.leslignesclaires.kybernow.core.NearSession
import fr.leslignesclaires.kybernow.core.NearWhat
import fr.leslignesclaires.kybernow.core.NearWho
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

/** « Reprendre ici » qui attend sa réponse. */
fun brought(asked: Map<String, List<NearAsk>>, computer: String): NearAsk? = asked[computer]?.lastOrNull { it.what == NearWhat.BRING && it.waits }

/** La console d'un ordinateur, prêtée le temps d'un appel : rendue, elle se ferme quand le dernier appel en cours revient. */
class NearLink(private val client: ConsoleClient) {
    private var users = 0
    private var gone = false

    fun <T> use(call: (Long) -> T): T? {
        synchronized(this) { if (gone) return null; users++ }
        try {
            return client.lent(call)
        } finally {
            if (synchronized(this) { --users == 0 && gone }) client.close()
        }
    }

    fun drop() {
        if (synchronized(this) { val last = !gone && users == 0; gone = true; last }) client.close()
    }
}

/** Un ordinateur à qui l'app se présente. [fingerprint] : celle d'Admin, un accord ne vaut que pour elle. */
class NearComputer(val id: String, val name: String, val fingerprint: String, val link: NearLink?)

/** L'attente du cœur ; les essais en donnent une autre. */
interface NearWaiting {
    fun start(computers: List<NearComputer>, hello: String, listener: NearListener): Long
    fun present(watch: Long, hello: String)
    fun look(watch: Long, on: Boolean)
    fun computers(watch: Long, computers: List<NearComputer>)
    fun free(watch: Long)

    companion object {
        val core = object : NearWaiting {
            override fun start(computers: List<NearComputer>, hello: String, listener: NearListener) = lend(computers) { ids, h -> NearNative.watch(ids, h, hello, listener) }
            override fun present(watch: Long, hello: String) = NearNative.present(watch, hello)
            override fun look(watch: Long, on: Boolean) = NearNative.look(watch, on)
            override fun computers(watch: Long, computers: List<NearComputer>) = lend(computers) { ids, h -> NearNative.computers(watch, ids, h) }
            override fun free(watch: Long) = NearNative.free(watch)

            /** Toutes les consoles tenues pendant l'appel ; le cœur garde ensuite la sienne. */
            private fun <T> lend(all: List<NearComputer>, call: (String, LongArray) -> T): T {
                val ids = JSONArray()
                val handles = ArrayList<Long>()
                fun next(i: Int): T {
                    val c = all.getOrNull(i) ?: return call(ids.toString(), handles.toLongArray())
                    return c.link?.use { h -> ids.put(c.id); handles += h; Held(next(i + 1)) }?.value ?: next(i + 1)
                }
                return next(0)
            }
        }

        private class Held<T>(val value: T)
    }
}

/**
 * Ce que l'app montre des appareils proches (docs/ecran-en-plus.md) : les demandes reçues, celles qu'elle fait, les accords
 * gardés. Un seul par app, sur le fil principal. Un écran se prépare et s'attend ([opening]) ; une session qui passe d'un
 * appareil à l'autre (docs/envoyer.md), elle, ne se prépare pas : elle arrive ([follow]).
 */
class NearCenter(
    private val scope: CoroutineScope,
    /** Les accords donnés, tels que le cœur les écrit : lus, gardés. */
    private val kept: () -> String,
    private val keep: (String) -> Unit,
    private val now: () -> Long,
    private val call: NearCall = Near.call,
    private val waiting: NearWaiting = NearWaiting.core,
    private val io: CoroutineDispatcher = Dispatchers.IO,
    /** Une attente ne dure pas plus, même si l'ordinateur disparaît. */
    private val patience: Long = 60_000,
    /** « Atelier ne répond plus. », dans la langue de l'app. */
    private val silent: (String) -> String = { "" },
    /** Ce que cet appareil décode, face à cet ordinateur (`{hevc, hevc444, av1, hdr, pyrowave}`) ; nul : tout s'essaie. */
    private val decodes: (String) -> JSONObject? = { null },
    /** Le forfait paierait une session, et la personne n'a pas dit « Toujours autoriser » ([MobileData.asks]). */
    private val costs: () -> Boolean = { false },
) {
    enum class Answer(val id: String) { ALWAYS("always"), ONCE("once"), NO("no"), NEVER("never") }

    sealed interface Event {
        /** L'écran est fait, ou la session d'un autre appareil vient ici : à ouvrir par le premier qui la prend ([claim]). */
        class Open(val opened: NearOpened) : Event {
            private var taken = false
            fun claim(): Boolean = !taken.also { taken = true }
        }
        /** Une session demandée d'ici n'a pas changé d'appareil : pourquoi. */
        class Ending(val computer: String, val text: String) : Event
        /** Cet ordinateur a mis fin à ce que l'appareil recevait. */
        class End(val computer: String) : Event
        /** Une session commence sur cet ordinateur : l'app le dit, puis se referme d'elle-même. */
        class Leaving(val computer: String) : Event
        /** « Toujours accepter » est gardé, pour [who]. */
        class Kept(val who: String) : Event
        /** Pourquoi rien ne s'est ouvert, dans la langue de l'app. */
        class Problem(val text: String) : Event
    }

    private val _request = MutableStateFlow<NearRequest?>(null)
    /** La demande à montrer ; une à la fois. */
    val request: StateFlow<NearRequest?> = _request.asStateFlow()
    private val _devices = MutableStateFlow<Map<String, List<NearDevice>>>(emptyMap())
    /** Les appareils prêts, par ordinateur ; à jour tant que [look] est vrai. */
    val devices: StateFlow<Map<String, List<NearDevice>>> = _devices.asStateFlow()
    private val _asked = MutableStateFlow<Map<String, List<NearAsk>>>(emptyMap())
    /** Les demandes de cet appareil, par ordinateur, la dernière à la fin. */
    val asked: StateFlow<Map<String, List<NearAsk>>> = _asked.asStateFlow()
    private val _extras = MutableStateFlow<Map<String, NearExtra>>(emptyMap())
    /** L'écran en plus de chaque ordinateur, de qui qu'il vienne : une session y fait passer le pointeur. */
    val extras: StateFlow<Map<String, NearExtra>> = _extras.asStateFlow()
    private val _sessions = MutableStateFlow<Map<String, NearSession>>(emptyMap())
    /** L'appareil en session sur chaque ordinateur ; absent : personne, ou rien à lui demander. */
    val sessions: StateFlow<Map<String, NearSession>> = _sessions.asStateFlow()
    private val _leaving = MutableStateFlow<Map<String, NearLeaving>>(emptyMap())
    /** L'appareil qui prend la suite de la session d'ici : elle y reste jusqu'à sa première image. */
    val leaving: StateFlow<Map<String, NearLeaving>> = _leaving.asStateFlow()
    private val _opening = MutableStateFlow<Opening?>(null)
    /** L'écran de cet appareil se prépare : l'attente se montre, avec « Annuler ». */
    val opening: StateFlow<Opening?> = _opening.asStateFlow()
    private val _accepted = MutableStateFlow<List<NearConsent>>(emptyList())
    /** « Appareils acceptés » : ce que garde chaque Station qui répond, et ce que l'app garde pour les autres. */
    val accepted: StateFlow<List<NearConsent>> = _accepted.asStateFlow()
    private val _events = MutableSharedFlow<Event>(extraBufferCapacity = 16)
    val events: SharedFlow<Event> = _events.asSharedFlow()

    private var watch = 0L
    /** Une attente lâchée parle encore un instant : seule la dernière compte. */
    private var turn = 0
    private var computers = emptyMap<String, NearComputer>()
    private var looking = false
    /** Chaque demande a sa réponse une fois, même si l'ordinateur la redit. */
    private val answered = HashSet<String>()
    /** Chaque billet sert une fois : ouvert, ou rendu. À part des réponses : celle d'« Accepter » peut se perdre, et le billet arriver par les nouvelles. */
    private val spent = HashSet<String>()
    /** Une session acceptée ici : les départs comptés à ce geste, même si sa réponse s'est perdue. */
    private val agreed = HashMap<String, Int>()
    /** Finies avant que l'on sache leur numéro : l'attente en cours y cherche la sienne quand il arrive. */
    private val over = HashMap<String, NearAsk>()
    private val receiving = HashMap<String, Set<String>>()
    private val warned = HashSet<String>()
    /** Les sessions venues ici : elles finissent d'elles-mêmes, ce ne sont pas des écrans que l'ordinateur retire. */
    private val passages = HashSet<String>()
    /** Les demandes de session vues en cours, dont la fin se dira ; et celles dont elle est dite. */
    private val pending = HashSet<String>()
    private val told = HashSet<String>()
    /** Les demandes rendues ou annulées d'ici. */
    private val returned = HashSet<String>()
    /** « Reprendre ici » parti, sans réponse encore : un second appui ne demande rien. */
    private val bringing = HashSet<String>()
    /** Combien de fois l'app est partie : ce qui s'ouvrait pendant ce temps est rendu. */
    private var departures = 0
    /** Ce que chaque Station garde, une fois lu ([loadAgreements]). */
    private val agreements = HashMap<String, List<NearConsent>>()

    init { refreshAccepted() }

    // Au premier plan

    /** À chaque retour au premier plan, et quand les ordinateurs ou l'appareil changent. */
    fun start(list: List<NearComputer>, hello: String) {
        val known = computers
        leaveGone(list.map { it.id }.toSet())
        computers = list.associateBy { it.id }
        if (watch == 0L) {
            val mine = ++turn
            watch = waiting.start(list, hello) { computer, news ->
                // Lu sur le fil du cœur ; les règles, sur celui de l'interface.
                val read = news?.let { runCatching { NearNews(JSONObject(it)) }.getOrNull() }
                scope.launch { if (mine == turn && watch != 0L) heard(computer, read) }
            }
            if (looking && watch != 0L) waiting.look(watch, true)
            return
        }
        if (known.mapValues { it.value.link } != computers.mapValues { it.value.link }) waiting.computers(watch, list)
        waiting.present(watch, hello)
    }

    /** Ce qui attendait un ordinateur qui n'est plus là n'aura pas de réponse : la question s'efface, et l'attente dit pourquoi elle finit. */
    private fun leaveGone(here: Set<String>) {
        if (_request.value?.let { it.computerId !in here } == true) _request.value = null
        _devices.value = _devices.value.filterKeys { it in here }
        _sessions.value = _sessions.value.filterKeys { it in here }
        val o = _opening.value?.takeIf { it.computer !in here } ?: return
        cancel()
        silent(o.name).takeIf { it.isNotEmpty() }?.let { _events.tryEmit(Event.Problem(it)) }
    }

    /** Plus aucun ordinateur ne répond, l'app toujours devant. */
    fun alone() { leaveGone(emptySet()); stop() }

    /** L'app n'est plus au premier plan, ou l'appareil est verrouillé : « Reprendre ici » est retiré, et rien de ce qui arrive ensuite ne s'ouvre. */
    fun leave() {
        departures++
        for ((computer, list) in _asked.value) list.filter { it.what == NearWhat.BRING && it.waits }.forEach { end(computer, it.id) }
        stop()
    }

    /** Plus personne à écouter : plus rien ne s'annonce. Ce que l'appareil reçoit continue. */
    fun stop() {
        cancel()
        turn++
        if (watch != 0L) waiting.free(watch)
        watch = 0L
        _request.value = null
        _devices.value = emptyMap()
        _sessions.value = emptyMap()
        _leaving.value = emptyMap()
    }

    /** La liste des appareils est à l'écran, ou ne l'est plus. */
    fun look(on: Boolean) {
        if (looking == on) return
        looking = on
        if (watch != 0L) waiting.look(watch, on)
        if (!on) _devices.value = emptyMap()
    }

    private fun heard(id: String, news: NearNews?) {
        val computer = computers[id] ?: return
        if (news == null) _devices.value -= id else news.devices?.let { _devices.value += id to it }
        // Un ordinateur qui se tait un instant ne fait pas disparaître ce qui est en cours.
        if (news != null) {
            // Rendue d'ici, une demande n'attend plus, même si l'ordinateur la redit un instant.
            _asked.value += id to news.asked.filter { !(it.waits && it.id in returned) }
            if (_extras.value[id] != news.extra) _extras.value = if (news.extra == null) _extras.value - id else _extras.value + (id to news.extra)
            _sessions.value = if (news.session == null) _sessions.value - id else _sessions.value + (id to news.session)
            _leaving.value = if (news.next == null) _leaving.value - id else _leaving.value + (id to news.next)
            val was = receiving[id].orEmpty()
            if (was.isNotEmpty() && was.none { it in news.receiving }) _events.tryEmit(Event.End(id))
            receiving[id] = news.receiving - passages
            val leaving = news.leaving intersect news.receiving
            if (!warned.containsAll(leaving)) { warned += leaving; _events.tryEmit(Event.Leaving(id)) }
        }
        val ask = NearRequest.of(news?.ask, id, computer.name, now(), call)?.let { if (it.what == NearWhat.SESSION && costs()) it.copy(costs = true) else it }
        if (ask != null && ask.id !in answered) {
            // Le forfait paierait : un accord gardé ne répond pas pour la personne.
            if (!ask.costs && covers(computer, ask)) {
                answered += ask.id
                reply(ask, computer, Answer.ALWAYS)
            } else if (_request.value.let { it == null || it.computerId == id && it.id != ask.id }) _request.value = ask
        } else if (_request.value?.computerId == id) _request.value = null
        // Accepté ailleurs (l'appareil en session) : le billet arrive à celui qui demande. Abandonnée, la demande est retirée.
        val opening = _opening.value?.takeIf { it.computer == id }
        for (a in news?.asked.orEmpty()) {
            if (a.what.moves) moving(a, computer)
            else if (a.stage == NearAsk.Stage.ACCEPTED && a.ticket != null && a.id !in spent) {
                spent += a.id
                if (opening != null && (opening.ask == null || opening.ask == a.id)) scope.launch { open(a, computer, opening) } else end(id, a.id)
            } else if (a.stage == NearAsk.Stage.ENDED && opening != null) {
                if (opening.ask == a.id) finished(opening, a, computer) else if (opening.ask == null) over[a.id] = a
            }
        }
    }

    // Ce qui s'ouvre ici

    /** L'écran de cet ordinateur se prépare, ou attend l'accord d'un autre appareil. [ask] : la demande, dès qu'elle a un numéro. */
    class Opening internal constructor(val computer: String, val name: String) { @Volatile internal var ask: String? = null }

    /** Une seule ouverture à la fois ; la réponse d'une ouverture abandonnée n'ouvre plus rien. */
    private fun begin(c: NearComputer): Opening {
        cancel()
        over.clear()
        val o = Opening(c.id, c.name)
        _opening.value = o
        scope.launch { delay(patience); if (_opening.value === o) { cancel(); ending("expired", c.name)?.let { _events.tryEmit(Event.Problem(it)) } } }
        return o
    }

    /** Une session demandée d'ici, telle que l'ordinateur la dit. « Reprendre ici » accepté là-bas arrive seul, sans écran qui se prépare. */
    private fun moving(a: NearAsk, computer: NearComputer) {
        if (a.stage == NearAsk.Stage.ENDED) { if (a.id in pending) tell(a, computer); return }
        if (a.id !in answered && a.id !in spent) pending += a.id
        if (a.stage != NearAsk.Stage.ACCEPTED || a.ticket == null || !spent.add(a.id)) return
        val since = agreed[a.id] ?: departures
        scope.launch { follow(a, computer, since) }
    }

    /** Sa fin se dit une fois ; rien si c'était voulu. */
    private fun tell(a: NearAsk, computer: NearComputer) {
        pending -= a.id
        if (told.add(a.id)) why(a, computer.name)?.let { _events.tryEmit(Event.Ending(computer.id, it)) }
    }

    /**
     * La session d'un autre appareil vient ici : rien ne se prépare, l'image arrive. Un écran attendu n'a plus de place.
     * [since] : les départs comptés au geste de la personne ; l'app partie depuis, elle est rendue.
     */
    private suspend fun follow(a: NearAsk, computer: NearComputer, since: Int) {
        // Dès qu'elle s'ouvre, c'est sa page qui dit comment elle finit.
        pending -= a.id
        told += a.id
        if (departures != since) return end(computer.id, a.id)
        val mine = a.image?.let { JSONObject().put("id", a.id).put("what", a.what.id).put("state", "accepted").put("image", JSONObject(it)) }
        val caps = decodes(computer.id)
        if (mine != null && caps != null && call(0, "reads", mapOf("mine" to mine, "capabilities" to caps)).getOrNull() == false) {
            _events.tryEmit(Event.Ending(computer.id, Near.word("take_format", call = call)))
            ask(computer, "unreadable", "ask" to a.id)
            return
        }
        val said = ask(computer, "open", "ticket" to a.ticket)
        val opened = (said.getOrNull() as? JSONObject)?.let { NearOpened(it, computer.id, computer.name) }?.takeIf { it.id.isNotEmpty() }
        if (departures != since) return end(computer.id, opened?.id ?: a.id)
        if (opened == null) return said.exceptionOrNull()?.let(::said) ?: Unit
        cancel()
        passages += opened.id
        opens(opened)
    }

    /** À ouvrir ; si personne ne le prend (une autre session s'est ouverte entre-temps), l'ordinateur le reprend. */
    private fun opens(o: NearOpened) {
        val e = Event.Open(o)
        _events.tryEmit(e)
        scope.launch { delay(2000); if (e.claim()) end(o.computerId, o.id) }
    }

    /** La demande de cette attente est finie, sans rien ouvrir. */
    private fun finished(o: Opening, a: NearAsk, computer: NearComputer) {
        done(o)
        a.end?.let { ending(it, a.name.ifEmpty { computer.name }) }?.let { _events.tryEmit(Event.Problem(it)) }
    }

    private fun done(o: Opening) { if (_opening.value === o) _opening.value = null }

    /** « Annuler », l'app en arrière-plan, l'appareil verrouillé : la demande est retirée, sa réponse tardive aussi. */
    fun cancel() {
        val o = _opening.value ?: return
        _opening.value = null
        o.ask?.let { end(o.computer, it) }
    }

    // Répondre

    /** La réponse à la demande [id], et à elle seule : une autre a pu prendre sa place pendant l'appui. */
    fun answer(id: String, answer: Answer) {
        val r = _request.value?.takeIf { it.id == id } ?: return
        val computer = computers[r.computerId] ?: return
        _request.value = null
        answered += r.id
        reply(r, computer, answer, shown = true)
    }

    private fun reply(r: NearRequest, computer: NearComputer, answer: Answer, shown: Boolean = false) {
        val yes = answer == Answer.ALWAYS || answer == Answer.ONCE
        // Rendre sa session, ou laisser un autre appareil s'ajouter, n'ouvre rien ici.
        val opening = if (yes && r.what == NearWhat.SCREEN && !r.adds) begin(computer).also { it.ask = r.id } else null
        val since = departures
        if (yes && r.what == NearWhat.SESSION) agreed[r.id] = since
        scope.launch {
            val said = ask(computer, "answer", "ask" to r.id, "reply" to answer.id)
            // « Toujours » ne se garde, et ne se dit, qu'une fois l'ordinateur d'accord.
            if (shown && answer == Answer.ALWAYS && said.isSuccess) {
                remember(call(0, "give", subject(computer, r)))
                _events.tryEmit(Event.Kept(r.who))
            }
            val ready = (said.getOrNull() as? JSONObject)?.let(NearAsk::of)?.takeIf { it.ticket != null }
            // Son billet est déjà arrivé par les nouvelles : elle s'ouvre, il n'y a rien à dire.
            if (r.id in spent) return@launch
            if (opening == null) { if (yes) { said.exceptionOrNull()?.let(::said); if (ready != null && r.what == NearWhat.SESSION && spent.add(r.id)) follow(ready, computer, since) } }
            else if (ready != null) { spent += r.id; open(ready, computer, opening) }
            else if (_opening.value === opening) { done(opening); said.exceptionOrNull()?.let(::said) }
        }
    }

    // Demander

    /** Demande à un appareil ; [window] : la fenêtre à envoyer. */
    fun ask(computer: String, to: String, what: NearWhat, place: NearPlace = NearPlace.RIGHT, window: String? = null) {
        val c = computers[computer] ?: return
        val since = departures
        scope.launch { asked(ask(c, "ask", "to" to to, "what" to what.id, "place" to place.id, "window" to window), c, since) }
    }

    /** « Reprendre ici » : à l'appareil en session, quel qu'il soit. Ce n'est pas un écran que l'on prépare. */
    fun bring(computer: String) {
        val c = computers[computer] ?: return
        if (brought(_asked.value, computer) != null || !bringing.add(computer)) return
        val since = departures
        scope.launch {
            val said = ask(c, "ask", "what" to NearWhat.BRING.id)
            bringing -= computer
            asked(said, c, since)
        }
    }

    /** La réponse à une demande d'ici. Elle compte dès maintenant : un refus arrivé avant toute nouvelle, ou avant elle, se dit aussi. */
    private suspend fun asked(said: Result<Any?>, c: NearComputer, since: Int) {
        said.exceptionOrNull()?.let(::said)
        val mine = (said.getOrNull() as? JSONObject)?.let(NearAsk::of)?.takeIf { it.what.moves } ?: return
        val seen = _asked.value[c.id]?.firstOrNull { it.id == mine.id }
        val a = seen ?: mine
        if (a.stage == NearAsk.Stage.ENDED) return tell(a, c)
        if (mine.what == NearWhat.BRING && departures != since) return end(c.id, mine.id)
        if (seen == null) _asked.value += c.id to (_asked.value[c.id].orEmpty() + mine)
        if (mine.id !in spent) pending += mine.id
        if (mine.stage == NearAsk.Stage.ACCEPTED && mine.ticket != null && spent.add(mine.id)) follow(mine, c, since)
    }

    /** « Utiliser cet appareil comme écran » : rien à accepter ici ; si un autre appareil est en session, c'est lui qui accepte. */
    fun offer(computer: String, place: NearPlace) {
        val c = computers[computer] ?: return
        val opening = begin(c)
        scope.launch {
            val said = ask(c, "ask", "what" to NearWhat.SCREEN.id, "place" to place.id)
            val mine = (said.getOrNull() as? JSONObject)?.let(NearAsk::of)
            opening.ask = mine?.id
            if (_opening.value !== opening) { mine?.let { end(c.id, it.id) }; return@launch }
            mine?.let { over[it.id] }?.let { return@launch finished(opening, it, c) }
            if (mine?.ticket != null) { if (spent.add(mine.id)) open(mine, c, opening) }
            else if (mine == null || mine.stage == NearAsk.Stage.ENDED) { done(opening); said.exceptionOrNull()?.let(::said) }
        }
    }

    /** Ce qu'on dit d'une demande finie, par son mot (`refused`, `gone`…) ; nul si c'était voulu. */
    fun ending(end: String, device: String): String? = call(0, "end", mapOf("end" to end, "device" to device)).getOrNull() as? String

    /** De même d'une demande entière : une session ne finit pas avec les mots d'un écran, et son appareil n'a pas toujours de nom. */
    fun why(a: NearAsk, computer: String): String? = a.whole?.let { call(0, "end", mapOf("mine" to JSONObject(it), "computer" to computer)).getOrNull() as? String }

    /** Annuler sa demande, retirer l'écran, ou s'arrêter. */
    fun end(computer: String, ask: String) {
        val c = computers[computer] ?: return
        answered += ask
        spent += ask
        pending -= ask
        returned += ask
        _asked.value[computer]?.let { l -> if (l.any { it.id == ask && it.waits }) _asked.value += computer to l.filter { it.id != ask } }
        receiving[computer] = receiving[computer].orEmpty() - ask
        scope.launch { ask(c, "stop", "ask" to ask) }
    }

    private suspend fun open(mine: NearAsk, computer: NearComputer, opening: Opening) {
        if (_opening.value !== opening) return end(computer.id, mine.id)
        opening.ask = mine.id
        val said = ask(computer, "open", "ticket" to mine.ticket)
        val opened = (said.getOrNull() as? JSONObject)?.let { NearOpened(it, computer.id, computer.name) }?.takeIf { it.width > 0 }
        // Abandonnée pendant ce temps : l'ordinateur reprend son écran.
        if (_opening.value !== opening) return end(computer.id, opened?.id ?: mine.id)
        done(opening)
        if (opened == null) return said.exceptionOrNull()?.let(::said) ?: Unit
        receiving[computer.id] = receiving[computer.id].orEmpty() + opened.id
        opens(opened)
    }

    private fun said(e: Throwable) {
        e.message?.takeIf { it.isNotBlank() }?.let { _events.tryEmit(Event.Problem(it)) }
    }

    private suspend fun ask(computer: NearComputer, name: String, vararg fields: Pair<String, Any?>): Result<Any?> = withContext(io) {
        val body = fields.toMap()
        val link = computer.link
        if (link == null) call(0, name, body) else link.use { h -> call(h, name, body) } ?: Result.failure(Exception())
    }

    // Accords

    private fun subject(c: NearComputer, r: NearRequest): Map<String, Any?> = mapOf("consents" to kept(), "computer" to c.fingerprint, "computer_name" to c.name, "ask" to r.json())

    private fun covers(c: NearComputer, r: NearRequest) = call(0, "covers", subject(c, r)).getOrNull() == true

    private fun remember(r: Result<Any?>) {
        (r.getOrNull() as? String)?.let(keep)
        refreshAccepted()
    }

    private fun refreshAccepted() {
        val read = agreements.keys.mapNotNull { computers[it]?.fingerprint }.toSet()
        val given = runCatching { JSONObject(kept()).optJSONArray("given") }.getOrNull()
        val mine = (0 until (given?.length() ?: 0)).mapNotNull { i ->
            val c = given!!.optJSONObject(i) ?: return@mapNotNull null
            NearConsent(c.optString("computer"), c.optString("computer_name"), NearWho.of(c.optJSONObject("from")), c.optString("use").ifEmpty { "display" })
        }
        _accepted.value = agreements.toSortedMap().values.flatten() + mine.filter { it.computer !in read }
    }

    /** Les réglages s'ouvrent : relire ce que gardent les Stations. */
    fun loadAgreements() = computers.values.forEach { scope.launch { load(it) } }

    private suspend fun load(c: NearComputer) {
        val list = ask(c, "agreements").getOrNull() as? JSONArray ?: return
        agreements[c.id] = (0 until list.length()).mapNotNull { i ->
            val a = list.optJSONObject(i)?.takeIf { it.optBoolean("given") } ?: return@mapNotNull null
            NearConsent(c.fingerprint, c.name, NearWho.of(a.optJSONObject("other")), a.optString("use"), a.optBoolean("never"), a.optString("id"))
        }
        refreshAccepted()
    }

    /** Des deux côtés : l'app l'oublie, la Station arrête ce qu'il permettait. */
    fun revoke(c: NearConsent) {
        remember(call(0, "revoke", mapOf("consents" to kept(), "computer" to c.computer, "from" to c.from?.json(), "use" to c.use)))
        val computer = computers.values.firstOrNull { it.fingerprint == c.computer } ?: return
        val agreement = c.agreement ?: return
        agreements[computer.id] = agreements[computer.id].orEmpty().filter { it.id != c.id }
        refreshAccepted()
        scope.launch {
            ask(computer, "drop", "agreement" to agreement).exceptionOrNull()?.let(::said)
            load(computer)
        }
    }

    /** L'ordinateur est retiré de l'app. */
    fun forget(fingerprint: String) {
        agreements.values.removeIf { l -> l.any { it.computer == fingerprint } }
        remember(call(0, "forget", mapOf("consents" to kept(), "computer" to fingerprint)))
    }
}
