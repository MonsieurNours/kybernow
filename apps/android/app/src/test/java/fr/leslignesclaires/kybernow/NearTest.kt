package fr.leslignesclaires.kybernow

import android.view.MotionEvent
import fr.leslignesclaires.kybernow.core.Near
import fr.leslignesclaires.kybernow.core.NearAsk
import fr.leslignesclaires.kybernow.core.NearFailure
import fr.leslignesclaires.kybernow.core.NearListener
import fr.leslignesclaires.kybernow.core.NearPlace
import fr.leslignesclaires.kybernow.core.NearWhat
import fr.leslignesclaires.kybernow.model.NearCenter
import fr.leslignesclaires.kybernow.model.NearComputer
import fr.leslignesclaires.kybernow.model.NearWaiting
import fr.leslignesclaires.kybernow.session.TopSwipe
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** Les appareils proches (docs/ecran-en-plus.md) : ce que l'app fait de ce que dit un ordinateur. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = android.app.Application::class)
class NearTest {
    private val calls = mutableListOf<Pair<String, Map<String, Any?>>>()
    private var covers = false
    /** Ce qui arrive pendant un appel, une fois. */
    private val during = HashMap<String, () -> Unit>()
    private var consents = ""
    private var answers = HashMap<String, Result<Any?>>()
    private var said: NearListener? = null
    private val waits = mutableListOf<String>()
    private val events = mutableListOf<NearCenter.Event>()

    private val waiting = object : NearWaiting {
        override fun start(computers: List<NearComputer>, hello: String, listener: NearListener): Long { waits += "start"; said = listener; return 7 }
        override fun present(watch: Long, hello: String) { waits += "present $hello" }
        override fun look(watch: Long, on: Boolean) { waits += "look $on" }
        override fun computers(watch: Long, computers: List<NearComputer>) { waits += "computers" }
        override fun free(watch: Long) { waits += "free" }
    }
    private val scope = CoroutineScope(Dispatchers.Unconfined)
    private val center = NearCenter(scope, { consents }, { consents = it }, { 1000 }, { _, name, fields ->
        calls += name to fields
        during.remove(name)?.invoke()
        answers[name] ?: when (name) {
            // Comme le cœur : l'accord de l'app **et** celui de la Station, que porte la demande.
            "covers" -> Result.success(covers && (fields["ask"] as JSONObject).optBoolean("known"))
            "words" -> Result.success(JSONArray(listOf("Atelier veut utiliser cet écran", "à droite", "Demande faite sur l'ordinateur.")))
            "give" -> Result.success("""{"given":[{"computer":"fp","computer_name":"Atelier","from":null,"use":"display"}]}""")
            else -> Result.success(null)
        }
    }, waiting, Dispatchers.Unconfined).also { c -> scope.launch { c.events.collect { events += it } } }

    private val atelier = NearComputer("a", "Atelier", "fp", null)
    private fun start() = center.start(listOf(atelier), "{}")
    private fun news(json: String?) = said!!.onNear("a", json)
    private fun ask(id: String = "q1", extra: String = "") = """{"ask":{"id":"$id","what":"screen","place":"left","from":null,"expires_in":60$extra}}"""
    private val ticket = JSONObject("""{"id":"q1","what":"screen","to":"moi","state":"accepted","ticket":"billet"}""")
    private val opened = JSONObject("""{"near":"q1","secret":"s","what":"screen","place":"left","display":{"id":4,"width":2560,"height":1600,"refresh":120},"kyber":{}}""")

    @Test fun une_demande_se_montre_puis_ouvre_l_ecran() {
        answers["answer"] = Result.success(ticket)
        answers["open"] = Result.success(opened)
        start(); news(ask())
        val r = center.request.value!!
        assertEquals("Atelier veut utiliser cet écran", r.title)
        assertEquals(NearPlace.LEFT, r.place)
        assertEquals(61_000, r.until)
        center.answer("q1", NearCenter.Answer.ONCE)
        assertNull(center.request.value)
        val open = (events.single() as NearCenter.Event.Open).opened
        assertEquals(listOf(2560, 1600, 120), listOf(open.width, open.height, open.refresh))
        assertEquals("billet", calls.last { it.first == "open" }.second["ticket"])
        // « Une fois » ne garde rien, et la même demande redite ne se remontre pas.
        assertEquals("", consents)
        news(ask())
        assertNull(center.request.value)
        // Un secret n'a rien à faire dans un journal.
        assertFalse(open.toString().contains("\"s\"") || NearAsk.of(ticket).toString().contains("billet"))
    }

    @Test fun toujours_garde_l_accord_et_le_suivant_passe_sans_question() {
        answers["answer"] = Result.success(ticket)
        answers["open"] = Result.success(opened)
        start(); news(ask())
        center.answer("q1", NearCenter.Answer.ALWAYS)
        assertTrue(consents.contains("\"fp\""))
        assertEquals("Atelier", center.accepted.value.single().computerName)
        assertEquals("Atelier", events.filterIsInstance<NearCenter.Event.Kept>().single().who)
        covers = true
        // Retiré chez la Station : la question revient.
        news(ask("q3"))
        assertEquals("q3", center.request.value!!.id)
        center.answer("q3", NearCenter.Answer.NO)
        news(ask("q2", ",\"known\":true"))
        assertNull(center.request.value)
        assertEquals("q2", calls.last { it.first == "answer" }.second["ask"])
    }

    @Test fun refuser_ne_demande_rien_de_plus() {
        start(); news(ask())
        center.answer("q1", NearCenter.Answer.NO)
        assertEquals("no", calls.last { it.first == "answer" }.second["reply"])
        assertTrue(calls.none { it.first == "open" || it.first == "give" } && events.isEmpty())
        assertNull(center.opening.value)
    }

    @Test fun un_autre_appareil_qui_s_ajoute_n_ouvre_rien_ici() {
        start(); news(ask(extra = ",\"adds\":true"))
        assertTrue(center.request.value!!.adds)
        center.answer("q1", NearCenter.Answer.ONCE)
        assertNull(center.opening.value)
        assertTrue(events.isEmpty())
    }

    @Test fun une_demande_retiree_s_en_va_et_un_mot_inconnu_est_ignore() {
        start(); news(ask())
        news("{}")
        assertNull(center.request.value)
        news("""{"ask":{"id":"x","what":"hologramme"},"asked":[{"id":"y","what":"hologramme","state":"open"}]}""")
        assertNull(center.request.value)
        assertTrue(center.asked.value.getValue("a").isEmpty())
    }

    @Test fun se_proposer_ouvre_ou_dit_pourquoi() {
        start()
        answers["ask"] = Result.failure(NearFailure("Déverrouillez Atelier d'abord.", "locked"))
        center.offer("a", NearPlace.RIGHT)
        assertEquals("Déverrouillez Atelier d'abord.", (events.single() as NearCenter.Event.Problem).text)
        assertNull(center.opening.value)
        answers["ask"] = Result.success(ticket)
        answers["open"] = Result.success(opened)
        center.offer("a", NearPlace.RIGHT)
        assertTrue(events.last() is NearCenter.Event.Open)
        val sent = calls.last { it.first == "ask" }.second
        assertEquals("right", sent["place"]); assertNull(sent["to"])
    }

    @Test fun un_appareil_en_session_accepte_d_abord_puis_le_billet_arrive() {
        answers["ask"] = Result.success(JSONObject("""{"id":"q1","what":"screen","to":"moi","state":"waiting"}"""))
        answers["open"] = Result.success(opened)
        start(); center.offer("a", NearPlace.LEFT)
        assertEquals("a", center.opening.value!!.computer)
        news("""{"asked":[$ticket]}""")
        assertTrue(events.single() is NearCenter.Event.Open)
        // Redit, le billet ne sert pas deux fois.
        news("""{"asked":[$ticket]}""")
        assertEquals(1, calls.count { it.first == "open" })
    }

    @Test fun la_fin_et_l_annonce_d_une_session_ne_se_disent_qu_une_fois() {
        start()
        news("""{"receiving":["q1"]}""")
        news("""{"receiving":["q1"],"leaving":["q1"]}""")
        news("""{"receiving":["q1"],"leaving":["q1"]}""")
        // Un silence n'est pas une fin.
        news(null)
        news("{}"); news("{}")
        assertEquals(listOf("Leaving", "End"), events.map { it.javaClass.simpleName })
    }

    @Test fun toujours_ne_se_garde_qu_une_fois_l_ordinateur_d_accord() {
        answers["answer"] = Result.failure(NearFailure("L'ordinateur ne répond pas.", "failed"))
        start(); news(ask())
        center.answer("q1", NearCenter.Answer.ALWAYS)
        assertEquals("", consents)
        assertEquals(listOf("Problem"), events.map { it.javaClass.simpleName })
        assertNull(center.opening.value)
    }

    @Test fun une_reponse_ne_vaut_que_pour_la_demande_lue() {
        start(); news(ask("q1")); news(ask("q2"))
        center.answer("q1", NearCenter.Answer.ONCE)
        assertEquals("q2", center.request.value!!.id)
        assertTrue(calls.none { it.first == "answer" })
    }

    private fun stopped() = calls.filter { it.first == "stop" }.map { it.second["ask"] }

    @Test fun annuler_sa_proposition_la_retire_et_le_billet_tardif_n_ouvre_rien() {
        answers["ask"] = Result.success(JSONObject("""{"id":"q1","what":"screen","to":"moi","state":"waiting"}"""))
        answers["open"] = Result.success(opened)
        start(); center.offer("a", NearPlace.LEFT)
        assertEquals("Atelier", center.opening.value!!.name)
        center.cancel()
        assertEquals(listOf("q1"), stopped())
        news("""{"asked":[$ticket]}""")
        assertTrue(calls.none { it.first == "open" } && events.isEmpty())
    }

    @Test fun partir_pendant_chaque_etape_rend_l_ecran() {
        for ((n, step) in listOf("ask", "open").withIndex()) {
            // Chaque demande a son numéro.
            answers["ask"] = Result.success(JSONObject("""{"id":"d$n","what":"screen","to":"moi","state":"accepted","ticket":"billet"}"""))
            answers["open"] = Result.success(JSONObject(opened.toString()).put("near", "d$n"))
            calls.clear()
            start()
            // L'app passe en arrière-plan, ou l'appareil se verrouille, pendant l'appel.
            during[step] = { center.stop() }
            center.offer("a", NearPlace.RIGHT)
            assertEquals(step, setOf<Any?>("d$n"), stopped().toSet())
            assertTrue(step, events.isEmpty())
            assertNull(step, center.opening.value)
        }
    }

    @Test fun un_refus_finit_l_attente_et_se_dit() {
        answers["ask"] = Result.success(JSONObject("""{"id":"q1","what":"screen","to":"moi","state":"waiting"}"""))
        answers["end"] = Result.success("La demande a été refusée sur Atelier.")
        start(); center.offer("a", NearPlace.LEFT)
        news("""{"asked":[{"id":"q1","what":"screen","state":"ended","end":"refused"}]}""")
        assertNull(center.opening.value)
        assertEquals("La demande a été refusée sur Atelier.", (events.single() as NearCenter.Event.Problem).text)
    }

    @Test fun un_ordinateur_disparu_ne_fait_pas_attendre_toujours() {
        val short = NearCenter(scope, { "" }, {}, { 0 }, { _, n, _ -> calls += n to emptyMap(); Result.success(when (n) { "ask" -> JSONObject("""{"id":"q9","what":"screen","state":"waiting"}"""); "end" -> "Personne n'a répondu."; else -> null }) }, waiting, Dispatchers.Unconfined, patience = 50)
        short.start(listOf(atelier), "{}")
        short.offer("a", NearPlace.LEFT)
        assertTrue(short.opening.value != null)
        repeat(100) { if (short.opening.value != null) Thread.sleep(10) }
        assertNull(short.opening.value)
        assertTrue(calls.any { it.first == "stop" })
    }

    /** Deux ordinateurs, et celui qui demandait s'en va : la question restait à « 0 s » sans rien répondre. */
    @Test fun la_demande_d_un_ordinateur_parti_s_efface() {
        val salon = NearComputer("s", "Salon", "fs", null)
        center.start(listOf(atelier, salon), "{}"); news(ask())
        assertEquals("q1", center.request.value!!.id)
        center.start(listOf(atelier), "{}")
        assertEquals("celui qui reste garde la sienne", "q1", center.request.value!!.id)
        center.start(listOf(salon), "{}")
        assertNull(center.request.value)
        assertTrue("rien à dire d'une question", events.isEmpty())
    }

    /** L'ordinateur ne répond plus pendant l'attente : elle finit, et le dit, seul ou non. */
    @Test fun l_attente_d_un_ordinateur_parti_finit_et_le_dit() {
        val heard = mutableListOf<String>()
        val c = NearCenter(scope, { "" }, {}, { 0 }, { _, n, _ -> Result.success(if (n == "ask") JSONObject("""{"id":"q9","what":"screen","state":"waiting"}""") else null) }, waiting, Dispatchers.Unconfined, silent = { "$it ne répond plus." })
        scope.launch { c.events.collect { heard += (it as NearCenter.Event.Problem).text } }
        val salon = NearComputer("s", "Salon", "fs", null)
        c.start(listOf(atelier, salon), "{}"); c.offer("a", NearPlace.LEFT); c.start(listOf(salon), "{}")
        assertNull(c.opening.value)
        c.start(listOf(atelier), "{}"); c.offer("a", NearPlace.LEFT); c.alone()
        assertNull(c.opening.value)
        assertEquals(listOf("Atelier ne répond plus.", "Atelier ne répond plus."), heard)
        // Partir de soi-même ne se commente pas.
        c.start(listOf(atelier), "{}"); c.offer("a", NearPlace.LEFT); c.stop()
        assertEquals(2, heard.size)
    }

    /** L'autre appareil refuse pendant que la demande part encore : l'attente finit quand même, et le dit. */
    @Test fun un_refus_arrive_avant_le_numero_compte() {
        answers["ask"] = Result.success(JSONObject("""{"id":"q1","what":"screen","to":"moi","state":"waiting"}"""))
        answers["end"] = Result.success("La demande a été refusée sur Atelier.")
        start()
        during["ask"] = { news("""{"asked":[{"id":"q0","what":"screen","state":"ended","end":"expired"},{"id":"q1","what":"screen","state":"ended","end":"refused"}]}""") }
        center.offer("a", NearPlace.LEFT)
        assertNull(center.opening.value)
        assertEquals("La demande a été refusée sur Atelier.", (events.single() as NearCenter.Event.Problem).text)
        // Celle d'avant ne finit pas la suivante.
        answers["ask"] = Result.success(JSONObject("""{"id":"q2","what":"screen","to":"moi","state":"waiting"}"""))
        center.offer("a", NearPlace.LEFT)
        assertTrue(center.opening.value != null)
    }

    // La session passe d'un appareil à l'autre (docs/envoyer.md)

    private fun mine(id: String, state: String, more: String = "", what: String = "bring") = """{"id":"$id","what":"$what","to":"","to_name":"","state":"$state"$more}"""
    private fun says(vararg asked: String) = news("""{"asked":[${asked.joinToString(",")}]}""")
    private fun replies(call: String, json: String) { answers[call] = Result.success(JSONObject(json)) }
    private fun session(id: String = "n1") = """{"near":"$id","secret":"s","what":"bring","display":{"id":4,"width":1920,"height":1080,"refresh":60},"kyber":{}}"""
    private fun opens() = events.filterIsInstance<NearCenter.Event.Open>().map { it.opened.id }
    private fun endings() = events.filterIsInstance<NearCenter.Event.Ending>().map { it.text }
    private fun count(name: String) = calls.count { it.first == name }

    /** Du bouton jusqu'à l'image : sans `to`, ce n'est pas un écran que l'on prépare, et rien ne l'arrête. */
    @Test fun reprendre_ici_s_ouvre_seul_et_rien_ne_l_arrete() {
        val short = NearCenter(scope, { "" }, {}, { 0 }, { _, n, f -> calls += n to f; answers[n] ?: Result.success(null) }, waiting, Dispatchers.Unconfined, patience = 30)
        scope.launch { short.events.collect { events += it } }
        replies("ask", mine("s1", "waiting")); replies("open", session())
        short.start(listOf(atelier), "{}")
        short.bring("a")
        assertEquals(mapOf<String, Any?>("what" to "bring"), calls.single { it.first == "ask" }.second)
        assertNull("pas un écran qui se prépare", short.opening.value)
        assertEquals("l'attente se voit avant toute nouvelle", "s1", fr.leslignesclaires.kybernow.model.brought(short.asked.value, "a")!!.id)
        short.bring("a")
        assertEquals("un second appui ne redemande rien", 1, count("ask"))
        says(mine("s1", "waiting"))
        // Plus long que l'attente d'un écran.
        Thread.sleep(120)
        repeat(2) { says(mine("s1", "accepted", ",\"ticket\":\"t1\"")) }
        assertEquals(listOf("n1"), opens())
        assertEquals(1, count("open"))
        assertTrue(stopped().isEmpty() && endings().isEmpty())
    }

    @Test fun un_accord_garde_ouvre_des_la_reponse() {
        replies("ask", mine("s1", "accepted", ",\"ticket\":\"t1\"")); replies("open", session())
        start(); center.bring("a")
        says(mine("s1", "accepted", ",\"ticket\":\"t1\""))
        assertEquals(listOf("n1"), opens())
        assertTrue(count("open") == 1 && stopped().isEmpty())
    }

    /** Après la réponse, avant elle, ou dedans : un refus se dit, une fois, avec les mots d'une session. */
    @Test fun un_refus_tres_rapide_se_dit_une_fois() {
        answers["end"] = Result.success("La demande a été refusée.")
        val no = mine("s1", "ended", ",\"end\":\"refused\"")
        for (when_ in listOf("après", "avant", "dedans", "vue, puis avant")) {
            val c = NearCenter(scope, { "" }, {}, { 0 }, { _, n, f -> calls += n to f; during.remove(n)?.invoke(); answers[n] ?: Result.success(null) }, waiting, Dispatchers.Unconfined)
            events.clear(); calls.clear()
            scope.launch { c.events.collect { events += it } }
            replies("ask", if (when_ == "dedans") no else mine("s1", "waiting"))
            c.start(listOf(atelier), "{}")
            if (when_ == "avant") during["ask"] = { says(no) }
            if (when_ == "vue, puis avant") during["ask"] = { says(mine("s1", "waiting")); says(no) }
            c.bring("a")
            repeat(2) { says(no) }
            assertEquals(when_, listOf("La demande a été refusée."), endings())
            assertEquals(when_, "Atelier", calls.first { it.first == "end" }.second["computer"])
            assertEquals(when_, "bring", (calls.first { it.first == "end" }.second["mine"] as JSONObject).getString("what"))
        }
    }

    /** L'app en arrière-plan, ou l'appareil verrouillé, à chaque moment : rien ne s'ouvre, et la demande est rendue. */
    @Test fun partir_rend_la_session_demandee() {
        start()
        replies("open", session())
        // Avant que l'ordinateur ne réponde.
        replies("ask", mine("s1", "accepted", ",\"ticket\":\"t1\""))
        during["ask"] = { center.leave() }
        center.bring("a")
        assertEquals(listOf("s1"), stopped()); assertEquals(0, count("open"))
        // Pendant que l'autre appareil réfléchit.
        replies("ask", mine("s2", "waiting"))
        calls.clear(); start(); center.bring("a"); center.leave()
        assertEquals(listOf("s2"), stopped())
        start(); says(mine("s2", "accepted", ",\"ticket\":\"t2\""))
        assertEquals("revenue, elle ne s'ouvre pas", 0, count("open"))
        // Pendant l'ouverture.
        replies("ask", mine("s3", "accepted", ",\"ticket\":\"t3\""))
        calls.clear(); during["open"] = { center.leave() }
        center.bring("a")
        assertTrue("n1" in stopped())
        // Acceptée ici, puis partie avant la réponse.
        start(); news("""{"ask":{"id":"r1","what":"session","from":{"id":"m","name":"Mac"},"expires_in":60}}""")
        replies("answer", mine("r1", "accepted", ",\"ticket\":\"t4\"", "session"))
        calls.clear(); during["answer"] = { center.leave() }
        center.answer("r1", NearCenter.Answer.ONCE)
        assertTrue("r1" in stopped() && count("open") == 0)
        assertTrue(opens().isEmpty())
    }

    @Test fun un_format_illisible_ne_s_ouvre_pas_et_se_dit_une_fois() {
        val asks = mutableListOf<JSONObject>()
        val c = NearCenter(scope, { "" }, {}, { 0 }, { _, n, f -> calls += n to f; if (n == "reads") asks += f["mine"] as JSONObject; Result.success(when (n) { "reads" -> false; "word" -> "Cet appareil ne lit pas l'image."; else -> null }) }, waiting, Dispatchers.Unconfined, decodes = { JSONObject("""{"hevc":true}""") })
        scope.launch { c.events.collect { events += it } }
        c.start(listOf(atelier), "{}")
        repeat(2) { says(mine("s1", "accepted", ",\"ticket\":\"t1\",\"image\":{\"codec\":\"av1\"}")) }
        says(mine("s1", "ended", ",\"end\":\"format\""))
        assertEquals(0, count("open")); assertEquals(1, count("unreadable"))
        assertEquals("av1", asks.single().getJSONObject("image").getString("codec"))
        assertEquals(listOf("Cet appareil ne lit pas l'image."), endings())
    }

    /** « Continuer la session ici ? » : acceptée, elle prend la place d'un écran que l'on attendait. */
    @Test fun la_session_acceptee_passe_devant_l_ecran_attendu() {
        start()
        answers["ask"] = Result.success(JSONObject("""{"id":"q1","what":"screen","to":"moi","state":"waiting"}"""))
        center.offer("a", NearPlace.LEFT)
        answers["stops"] = Result.success(JSONArray(listOf("Le partage en cours s'arrêtera.")))
        news("""{"ask":{"id":"r1","what":"session","from":{"id":"m","name":"Mac"},"stops":["share"],"expires_in":60}}""")
        assertEquals(listOf("Le partage en cours s'arrêtera."), center.request.value!!.stops)
        replies("answer", mine("r1", "accepted", ",\"ticket\":\"t4\"", "session")); replies("open", session("r1"))
        center.answer("r1", NearCenter.Answer.ONCE)
        assertEquals(listOf("r1"), opens())
        assertNull(center.opening.value)
        assertEquals(listOf("q1"), stopped())
        // Elle finit d'elle-même : ce n'est pas un écran que l'ordinateur retire.
        news("""{"receiving":["r1"]}"""); news("{}")
        assertTrue(events.none { it is NearCenter.Event.End })
    }

    @Test fun rendre_sa_session_n_ouvre_rien_ici() {
        start(); news("""{"ask":{"id":"r1","what":"bring","from":{"id":"i","name":"iPad"},"expires_in":60}}""")
        center.answer("r1", NearCenter.Answer.ONCE)
        assertTrue(count("answer") == 1 && count("open") == 0 && center.opening.value == null)
        news("""{"watched":[{"id":"x","what":"live","name":"Télé"},{"id":"r1","what":"bring","name":"iPad"}]}""")
        assertEquals("iPad", center.leaving.value.getValue("a").name)
        news("{}")
        assertTrue(center.leaving.value.isEmpty())
    }

    @Test fun continuer_ailleurs_dit_pourquoi_elle_reste() {
        answers["end"] = Result.success("La session reste ici.")
        replies("ask", mine("s1", "waiting", what = "session"))
        start(); center.ask("a", "i", NearWhat.SESSION)
        says(mine("s1", "open", what = "session")); says(mine("s1", "passed", what = "session"))
        assertTrue(endings().isEmpty())
        repeat(2) { says(mine("s1", "ended", ",\"end\":\"failed\"", "session")) }
        assertEquals(listOf("La session reste ici."), endings())
        // L'app cachée pendant l'attente ne retire pas cette demande-là : la session d'ici continue, l'autre appareil peut la prendre.
        replies("ask", mine("s2", "waiting", what = "session"))
        center.ask("a", "i", NearWhat.SESSION); center.leave()
        assertTrue(stopped().isEmpty())
    }

    @Test fun qui_est_en_session_se_sait_ou_se_devine() {
        start()
        news("""{"session":{"id":"k","name":"iPad","code":"KQ7M"}}"""); assertEquals("iPad (KQ7M)", center.sessions.value.getValue("a").device)
        news("""{"session":{"can_ask":true}}"""); assertNull(center.sessions.value.getValue("a").device)
        news("""{"session":{"can_ask":false}}"""); assertTrue(center.sessions.value.isEmpty())
        news("""{"session":{"id":"k","name":"iPad"}}"""); center.alone()
        assertTrue("plus aucun ordinateur ne répond", center.sessions.value.isEmpty())
    }

    /** La réponse à « Accepter » se perd : le billet arrive par les nouvelles, et sert une fois. */
    @Test fun une_reponse_perdue_n_empeche_pas_la_session_de_venir() {
        start(); news("""{"ask":{"id":"r1","what":"session","from":{"id":"m","name":"Mac"},"expires_in":60}}""")
        answers["answer"] = Result.failure(NearFailure("", "failed")); replies("open", session("r1"))
        center.answer("r1", NearCenter.Answer.ONCE)
        repeat(2) { says(mine("r1", "accepted", ",\"ticket\":\"t4\"", "session")) }
        assertEquals(listOf("r1"), opens()); assertEquals(1, count("open"))
        // L'app partie entre-temps : elle est rendue, pas ouverte au retour.
        news("""{"ask":{"id":"r2","what":"session","from":{"id":"m","name":"Mac"},"expires_in":60}}""")
        center.answer("r2", NearCenter.Answer.ONCE); center.leave(); start()
        says(mine("r2", "accepted", ",\"ticket\":\"t5\"", "session"))
        assertTrue(count("open") == 1 && "r2" in stopped())
    }

    /** Le billet passe devant la réponse : rien ne s'ouvre deux fois, session ou écran. */
    @Test fun le_billet_arrive_avant_la_reponse() {
        answers["answer"] = Result.success(ticket); answers["open"] = Result.success(opened)
        start(); news(ask())
        during["answer"] = { news("""{"asked":[$ticket]}""") }
        center.answer("q1", NearCenter.Answer.ONCE)
        assertEquals(1, count("open")); assertEquals(listOf("q1"), opens()); assertTrue(stopped().isEmpty())
    }

    /** En données mobiles non autorisées, l'accord gardé ne répond plus pour une session ; un écran, si. */
    @Test fun le_forfait_se_demande_malgre_un_accord() {
        var mobile = true
        covers = true
        val c = NearCenter(scope, { "" }, {}, { 0 }, { _, n, f -> calls += n to f; Result.success(if (n == "covers") true else null) }, waiting, Dispatchers.Unconfined, costs = { mobile })
        c.start(listOf(atelier), "{}")
        fun session(id: String) = news("""{"ask":{"id":"$id","what":"session","from":{"id":"m","name":"Mac"},"known":true,"expires_in":60}}""")
        session("r1")
        assertTrue(c.request.value!!.costs); assertEquals(0, count("answer"))
        c.answer("r1", NearCenter.Answer.ONCE); assertEquals(1, count("answer"))
        news("""{"ask":{"id":"q1","what":"screen","from":null,"known":true,"expires_in":60}}""")
        assertNull(c.request.value); assertEquals(2, count("answer"))
        mobile = false; session("r2")
        assertNull(c.request.value); assertEquals(3, count("answer"))
    }

    /** Une autre session s'est ouverte entre-temps : personne ne prend celle-ci, l'ordinateur la reprend. */
    @Test fun ce_que_personne_n_ouvre_est_rendu() {
        replies("ask", mine("s1", "accepted", ",\"ticket\":\"t1\"")); replies("open", session())
        start(); center.bring("a")
        val e = events.filterIsInstance<NearCenter.Event.Open>().single()
        assertTrue(stopped().isEmpty())
        repeat(400) { if (stopped().isEmpty()) Thread.sleep(10) }
        assertEquals(listOf("n1"), stopped())
        assertFalse("trop tard", e.claim())
    }

    @Test fun une_lecture_ratee_ne_fait_pas_partir_l_ordinateur() {
        var now = 0L
        val trust = fr.leslignesclaires.kybernow.model.Trust<Pair<String, Boolean>>({ now })
        fun read(vararg l: Pair<String, Boolean>) = trust.keep(l.toList(), { it.first }, { !it.second })
        assertEquals(listOf("a" to false), read("a" to false))
        read("a" to true)
        assertNull("personne ne manque", trust.left())
        now = 8_000; assertEquals(listOf("a" to true), read("a" to false))
        assertEquals("se relit de lui-même", 12_000L, trust.left())
        now = 16_000; assertEquals(listOf("a" to true), read("a" to false))
        now = 24_000; assertEquals(listOf("a" to false), read("a" to false))
        assertNull(trust.left())
        read("a" to true); read(); assertEquals("retiré, puis remis", listOf("a" to false), read("a" to false))
    }

    @Test fun retirer_un_ordinateur_efface_ses_accords_meme_lus() {
        start()
        answers["agreements"] = Result.success(JSONArray("""[{"id":"n1","use":"display","given":true,"other":{"id":"i","name":"iPad","person":"Max","code":"KQ7M-4XPA"}}]"""))
        center.loadAgreements()
        assertEquals("iPad (Max, KQ7M-4XPA)", center.accepted.value.single().from!!.label)
        center.forget("fp")
        assertTrue(center.accepted.value.isEmpty())
    }

    @Test fun les_accords_d_un_ordinateur_eteint_se_voient_et_se_retirent_au_dela_de_seize() {
        consents = JSONObject().put("given", JSONArray((1..20).map { JSONObject().put("computer", "fp$it").put("computer_name", "PC $it").put("use", "display") })).toString()
        center.loadAgreements()
        center.forget("aucun")
        assertEquals(20, center.accepted.value.size)
        center.revoke(center.accepted.value.last())
        assertTrue(calls.any { it.first == "revoke" && it.second["computer"] == "fp20" } && calls.none { it.first == "drop" })
    }

    @Test fun rien_n_arrive_d_une_attente_lachee() {
        start()
        val old = said!!
        center.stop()
        old.onNear("a", ask())
        assertNull(center.request.value)
        start()
        old.onNear("a", ask())
        assertNull(center.request.value)
        news(ask())
        assertEquals("q1", center.request.value!!.id)
        assertEquals(listOf("start", "free", "start"), waits)
    }

    @Test fun la_liste_n_est_lue_que_regardee() {
        start()
        center.look(true)
        news("""{"devices":[{"id":"t","name":"Tablette","code":"KQ7M-4XPA","kind":"tablet","can":["screen","autre"],"busy":false}],"extra":{"display":9,"place":"left"}}""")
        val d = center.devices.value.getValue("a").single()
        assertEquals("Tablette (KQ7M-4XPA)", d.label)
        assertEquals(listOf(NearWhat.SCREEN), d.can)
        assertEquals(9, center.extras.value.getValue("a").display)
        center.look(false)
        assertTrue(center.devices.value.isEmpty())
        news("{}")
        assertTrue(center.extras.value.isEmpty())
        assertEquals(listOf("start", "look true", "look false"), waits)
    }

    @Test fun un_accord_retire_l_est_des_deux_cotes() {
        start()
        answers["agreements"] = Result.success(JSONArray("""[{"id":"n1","use":"display","given":true,"other":null},{"id":"n2","use":"display","given":false}]"""))
        center.loadAgreements()
        val c = center.accepted.value.single()
        assertEquals("n1", c.agreement)
        answers["agreements"] = Result.success(JSONArray())
        center.revoke(c)
        assertTrue(calls.any { it.first == "revoke" } && calls.any { it.first == "drop" && it.second["agreement"] == "n1" })
        assertTrue(center.accepted.value.isEmpty())
    }

    @Test fun la_reponse_du_coeur_se_lit_avec_sa_raison() {
        assertEquals("ok", Near.read("""{"code":0,"value":"ok"}""").getOrNull())
        assertNull(Near.read("""{"code":0,"value":null}""").getOrThrow())
        assertEquals("locked", (Near.read("""{"code":1,"error":"non","kind":"locked"}""").exceptionOrNull() as NearFailure).kind)
        assertTrue(Near.read(null).isFailure)
        assertEquals("un écran d’Atelier", Near.word("x", "computer" to "Atelier") { _, _, _ -> Result.success("un écran de {computer}") })
        assertEquals("un écran de Salon", Near.word("x", "computer" to "Salon") { _, _, _ -> Result.success("un écran de {computer}") })
    }

    // Le doigt qui descend du bord haut

    private val passed = mutableListOf<Int>()
    private var shown = 0
    private val swipe = TopSwipe { shown++ }
    private fun touch(action: Int, x: Float, y: Float) = MotionEvent.obtain(0, 0, action, x, y, 0).let { e -> swipe.take(e, 1f) { passed += it.actionMasked; true } }

    @Test fun un_doigt_qui_descend_du_bord_montre_arreter_sans_toucher_l_ordinateur() {
        touch(MotionEvent.ACTION_DOWN, 300f, 4f); touch(MotionEvent.ACTION_MOVE, 302f, 40f); touch(MotionEvent.ACTION_MOVE, 302f, 90f); touch(MotionEvent.ACTION_UP, 302f, 90f)
        assertEquals(1, shown); assertTrue(passed.isEmpty())
    }

    @Test fun un_toucher_au_bord_reste_un_toucher() {
        touch(MotionEvent.ACTION_DOWN, 300f, 4f); touch(MotionEvent.ACTION_UP, 300f, 5f)
        assertEquals(listOf(MotionEvent.ACTION_DOWN, MotionEvent.ACTION_UP), passed); assertEquals(0, shown)
    }

    @Test fun un_glisser_de_cote_et_un_toucher_plus_bas_vont_a_l_ordinateur() {
        touch(MotionEvent.ACTION_DOWN, 300f, 4f); touch(MotionEvent.ACTION_MOVE, 340f, 8f); touch(MotionEvent.ACTION_UP, 340f, 60f)
        touch(MotionEvent.ACTION_DOWN, 300f, 200f); touch(MotionEvent.ACTION_MOVE, 300f, 300f); touch(MotionEvent.ACTION_UP, 300f, 300f)
        assertEquals(listOf(0, 2, 1, 0, 2, 1), passed); assertEquals(0, shown)
    }

    @Test fun android_qui_prend_le_geste_le_montre_aussi() {
        touch(MotionEvent.ACTION_DOWN, 300f, 2f); touch(MotionEvent.ACTION_CANCEL, 300f, 6f)
        assertEquals(1, shown); assertTrue(passed.isEmpty())
    }
}
