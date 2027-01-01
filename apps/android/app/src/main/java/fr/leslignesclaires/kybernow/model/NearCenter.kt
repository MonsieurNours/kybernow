package fr.leslignesclaires.kybernow.model

import fr.leslignesclaires.kybernow.core.ConsoleClient
import fr.leslignesclaires.kybernow.core.Near
import fr.leslignesclaires.kybernow.core.NearAsk
import fr.leslignesclaires.kybernow.core.NearCall
import fr.leslignesclaires.kybernow.core.NearConsent
import fr.leslignesclaires.kybernow.core.NearDevice
import fr.leslignesclaires.kybernow.core.NearExtra
import fr.leslignesclaires.kybernow.core.NearListener
import fr.leslignesclaires.kybernow.core.NearNative
import fr.leslignesclaires.kybernow.core.NearNews
import fr.leslignesclaires.kybernow.core.NearOpened
import fr.leslignesclaires.kybernow.core.NearPlace
import fr.leslignesclaires.kybernow.core.NearRequest
import fr.leslignesclaires.kybernow.core.NearWhat
import fr.leslignesclaires.kybernow.core.NearWho
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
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
 * gardés. Un seul par app, sur le fil principal. Rien ici ne dépend de ce qui est demandé (un écran aujourd'hui) :
 * « Continuer sur… » s'en servira tel quel.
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
) {
    enum class Answer(val id: String) { ALWAYS("always"), ONCE("once"), NO("no"), NEVER("never") }

    sealed interface Event {
        /** L'écran est fait : la session à ouvrir. */
        class Open(val opened: NearOpened) : Event
        /** Cet ordinateur a mis fin à ce que l'appareil recevait. */
        class End(val computer: String) : Event
        /** Une session commence sur cet ordinateur : l'app le dit, puis se referme d'elle-même. */
        class Leaving(val computer: String) : Event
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
    private val _opening = MutableStateFlow<String?>(null)
    /** L'écran de cet ordinateur se prépare. */
    val opening: StateFlow<String?> = _opening.asStateFlow()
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
    private val receiving = HashMap<String, Set<String>>()
    private val warned = HashSet<String>()
    /** Ce que chaque Station garde, une fois lu ([loadAgreements]). */
    private val agreements = HashMap<String, List<NearConsent>>()

    init { refreshAccepted() }

    // Au premier plan

    /** À chaque retour au premier plan, et quand les ordinateurs ou l'appareil changent. */
    fun start(list: List<NearComputer>, hello: String) {
        val known = computers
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

    /** L'app n'est plus au premier plan. Ce que l'appareil reçoit continue. */
    fun stop() {
        turn++
        if (watch != 0L) waiting.free(watch)
        watch = 0L
        _request.value = null
        _devices.value = emptyMap()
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
            _asked.value += id to news.asked
            if (_extras.value[id] != news.extra) _extras.value = if (news.extra == null) _extras.value - id else _extras.value + (id to news.extra)
            val was = receiving[id].orEmpty()
            if (was.isNotEmpty() && was.none { it in news.receiving }) _events.tryEmit(Event.End(id))
            receiving[id] = news.receiving
            val leaving = news.leaving intersect news.receiving
            if (!warned.containsAll(leaving)) { warned += leaving; _events.tryEmit(Event.Leaving(id)) }
        }
        val ask = NearRequest.of(news?.ask, id, computer.name, now(), call)
        if (ask != null && ask.id !in answered) {
            if (covers(computer, ask)) {
                answered += ask.id
                reply(ask, computer, Answer.ALWAYS)
            } else if (_request.value.let { it == null || it.computerId == id && it.id != ask.id }) _request.value = ask
        } else if (_request.value?.computerId == id) _request.value = null
        // « Reprendre ici » accepté là-bas : le billet arrive à celui qui demande.
        news?.asked?.firstOrNull { it.stage == NearAsk.Stage.ACCEPTED && it.ticket != null && it.id !in answered }?.let { ready ->
            answered += ready.id
            scope.launch { open(ready, computer) }
        }
    }

    // Répondre

    fun answer(answer: Answer) {
        val r = _request.value ?: return
        val computer = computers[r.computerId] ?: return
        _request.value = null
        answered += r.id
        if (answer == Answer.ALWAYS) remember(call(0, "give", subject(computer, r)))
        reply(r, computer, answer)
    }

    private fun reply(r: NearRequest, computer: NearComputer, answer: Answer) = scope.launch {
        val yes = answer == Answer.ALWAYS || answer == Answer.ONCE
        if (yes && r.what == NearWhat.SCREEN && !r.adds) _opening.value = computer.id
        val said = ask(computer, "answer", "ask" to r.id, "reply" to answer.id)
        val mine = said.getOrNull() as? JSONObject
        // Rendre sa session, ou laisser un autre appareil s'ajouter, n'ouvre rien ici.
        val ready = mine?.let(NearAsk::of)?.takeIf { yes && it.ticket != null }
        if (ready != null) open(ready, computer)
        else { _opening.value = null; if (yes) said.exceptionOrNull()?.let(::said) }
    }

    // Demander

    /** Demande à un appareil ; [window] : la fenêtre à envoyer. */
    fun ask(computer: String, to: String, what: NearWhat, place: NearPlace = NearPlace.RIGHT, window: String? = null) =
        send(computer, what, "to" to to, "what" to what.id, "place" to place.id, "window" to window)

    /** « Utiliser cet appareil comme écran » : rien à accepter ici. */
    fun offer(computer: String, place: NearPlace) {
        _opening.value = computer
        send(computer, NearWhat.SCREEN, "what" to NearWhat.SCREEN.id, "place" to place.id)
    }

    private fun send(id: String, what: NearWhat, vararg fields: Pair<String, Any?>) {
        val computer = computers[id] ?: run { _opening.value = null; return }
        scope.launch {
            val said = ask(computer, "ask", *fields)
            val mine = (said.getOrNull() as? JSONObject)?.let(NearAsk::of)
            if (mine?.ticket != null && answered.add(mine.id)) open(mine, computer)
            else {
                // Un autre appareil est en session : c'est lui qui accepte, l'attente continue.
                if (mine == null || mine.stage == NearAsk.Stage.ENDED) _opening.value = null
                said.exceptionOrNull()?.let(::said)
            }
        }
    }

    /** Ce qu'on dit d'une demande finie, par son mot (`refused`, `gone`…) ; nul si c'était voulu. */
    fun ending(end: String, device: String): String? = call(0, "end", mapOf("end" to end, "device" to device)).getOrNull() as? String

    /** Annuler sa demande, retirer l'écran, ou s'arrêter. */
    fun end(computer: String, ask: String) {
        val c = computers[computer] ?: return
        receiving[computer] = receiving[computer].orEmpty() - ask
        if (_opening.value == computer) _opening.value = null
        scope.launch { ask(c, "stop", "ask" to ask) }
    }

    private suspend fun open(mine: NearAsk, computer: NearComputer) {
        _opening.value = computer.id
        val said = ask(computer, "open", "ticket" to mine.ticket)
        _opening.value = null
        val opened = (said.getOrNull() as? JSONObject)?.let { NearOpened(it, computer.id, computer.name) }
        if (opened == null || opened.width <= 0) return said.exceptionOrNull()?.let(::said) ?: Unit
        receiving[computer.id] = receiving[computer.id].orEmpty() + opened.id
        _events.tryEmit(Event.Open(opened))
    }

    private fun said(e: Throwable) {
        _opening.value = null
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
    fun forget(fingerprint: String) = remember(call(0, "forget", mapOf("consents" to kept(), "computer" to fingerprint)))
}
