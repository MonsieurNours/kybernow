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
        answers[name] ?: when (name) {
            "covers" -> Result.success(covers)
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
        center.answer(NearCenter.Answer.ONCE)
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
        center.answer(NearCenter.Answer.ALWAYS)
        assertTrue(consents.contains("\"fp\""))
        assertEquals("Atelier", center.accepted.value.single().computerName)
        covers = true
        news(ask("q2"))
        assertNull(center.request.value)
        assertEquals("q2", calls.last { it.first == "answer" }.second["ask"])
    }

    @Test fun refuser_ne_demande_rien_de_plus() {
        start(); news(ask())
        center.answer(NearCenter.Answer.NO)
        assertEquals("no", calls.last { it.first == "answer" }.second["reply"])
        assertTrue(calls.none { it.first == "open" || it.first == "give" } && events.isEmpty())
        assertNull(center.opening.value)
    }

    @Test fun un_autre_appareil_qui_s_ajoute_n_ouvre_rien_ici() {
        start(); news(ask(extra = ",\"adds\":true"))
        assertTrue(center.request.value!!.adds)
        center.answer(NearCenter.Answer.ONCE)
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
        assertEquals("a", center.opening.value)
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
