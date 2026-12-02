package fr.leslignesclaires.kybernow

import android.app.Application
import fr.leslignesclaires.kybernow.core.AccessRequest
import fr.leslignesclaires.kybernow.core.AccountCode
import fr.leslignesclaires.kybernow.core.AccountReply
import fr.leslignesclaires.kybernow.core.Accounts
import fr.leslignesclaires.kybernow.core.RelayProbe
import fr.leslignesclaires.kybernow.ui.account.ACCESS_POLL_MS
import fr.leslignesclaires.kybernow.ui.account.ACCESS_WAIT_MS
import fr.leslignesclaires.kybernow.ui.account.AccessStep
import fr.leslignesclaires.kybernow.ui.account.accessStep
import fr.leslignesclaires.kybernow.ui.account.canRequest
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * Relais à appareils approuvés (docs/relais-prive-et-sso.md, 3), sans bibliothèque native : la demande d'accès telle que
 * le cœur la rend (`{relay, code, status, text}`), la suite de chaque réponse (en attente, accordé, refusé, relais muet
 * pendant l'attente, refus du relais), le bouton actif ou non, la vérification qui dit `approval`, et les appels au cœur
 * qui ne font pas tomber l'app sans elle.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = Application::class)
class RelayApprovalTest {
    private val waitingText = "En attente de l'accord du gestionnaire… Code de l'appareil : KQ7M-4XPA."

    private fun value(status: String, text: String) =
        JSONObject().put("relay", "relais.exemple.org:9443").put("code", "KQ7M-4XPA").put("status", status).put("text", text)

    private fun envelope(status: String, text: String) = JSONObject().put("code", 0).put("value", value(status, text)).toString()

    private fun request(status: String = "pending", text: String = waitingText) = AccessRequest.parse(value(status, text))!!

    @Test
    fun theRequest_asTheCoreGivesIt() {
        val r = (Accounts.readAccess(envelope("pending", waitingText)) as AccountReply.Ok).value
        assertEquals("relais.exemple.org:9443", r.relay)
        assertEquals("KQ7M-4XPA", r.code)
        assertEquals("pending", r.status)
        assertEquals(waitingText, r.text)
        assertFalse(r.accepted)
        assertFalse(r.denied)
        // Repart tel quel au cœur pour la relecture.
        assertEquals("KQ7M-4XPA", JSONObject(r.json).getString("code"))
        assertTrue((Accounts.readAccess(envelope("accepted", "Accès accordé.")) as AccountReply.Ok).value.accepted)
        assertTrue((Accounts.readAccess(envelope("denied", "Le gestionnaire de ce relais a refusé cet appareil.")) as AccountReply.Ok).value.denied)
        // Sans relais ni code : illisible, un refus sans texte.
        assertTrue(Accounts.readAccess("""{"code":0,"value":{"status":"pending"}}""") is AccountReply.Refused)
        // Le refus du cœur, avec son texte.
        val refused = Accounts.readAccess("""{"code":79,"kind":"unreachable","error":"Le relais ne répond pas."}""") as AccountReply.Refused
        assertEquals(AccountCode.UNREACHABLE, refused.code)
        assertEquals("Le relais ne répond pas.", refused.message)
    }

    @Test
    fun theFirstAnswer_waitingAcceptedDeniedOrRefused() {
        val waiting = accessStep(AccountReply.Ok(request()), null)
        assertTrue(waiting is AccessStep.Waiting)
        assertEquals(waitingText, (waiting as AccessStep.Waiting).request.text)
        assertTrue(accessStep(AccountReply.Ok(request("accepted", "Accès accordé.")), null) is AccessStep.Accepted)
        assertTrue(accessStep(AccountReply.Ok(request("denied", "refusé")), null) is AccessStep.Denied)
        // Sans demande notée, tout refus s'arrête sur son texte, même un relais muet.
        assertEquals(AccessStep.Failed("Le relais ne répond pas."), accessStep(AccountReply.Refused(AccountCode.UNREACHABLE, "unreachable", "Le relais ne répond pas."), null))
        assertEquals(AccessStep.Failed(""), accessStep(AccountReply.Refused(1, "other", ""), null))
    }

    @Test
    fun whileWaiting_aSilentRelayKeepsWaiting_otherRefusalsStop() {
        val previous = request()
        assertEquals(AccessStep.Waiting(previous), accessStep(AccountReply.Refused(AccountCode.UNREACHABLE, "unreachable", "Le relais ne répond pas."), previous))
        assertEquals(AccessStep.Waiting(previous), accessStep(AccountReply.Refused(AccountCode.TOO_MANY, "too_many", "Trop d'essais."), previous))
        assertEquals(AccessStep.Failed("Adresse du relais illisible."), accessStep(AccountReply.Refused(AccountCode.BAD_RELAY, "bad_relay", "Adresse du relais illisible."), previous))
        assertTrue(accessStep(AccountReply.Ok(request("accepted", "Accès accordé.")), previous) is AccessStep.Accepted)
        assertTrue(accessStep(AccountReply.Ok(request("denied", "refusé")), previous) is AccessStep.Denied)
    }

    @Test
    fun theButton_activeWhenNothingIsPending() {
        assertTrue(AccessStep.Idle.canRequest)
        assertTrue(AccessStep.Failed("x").canRequest)
        assertTrue(AccessStep.Expired(request()).canRequest)
        assertFalse(AccessStep.Sending.canRequest)
        assertFalse(AccessStep.Waiting(request()).canRequest)
        assertFalse(AccessStep.Accepted(request("accepted", "Accès accordé.")).canRequest)
        assertFalse(AccessStep.Denied(request("denied", "refusé")).canRequest)
        // Toutes les 5 s pendant 10 minutes.
        assertEquals(5_000L, ACCESS_POLL_MS)
        assertEquals(600_000L, ACCESS_WAIT_MS)
    }

    @Test
    fun theProbe_saysApproval() {
        val p = RelayProbe.parse(JSONObject().put("relay", "relais.exemple.org").put("version", "0.11.12").put("accounts", false).put("approval", true).put("status", "Relais joint · version 0.11.12 · sans comptes"))!!
        assertFalse(p.accounts)
        assertTrue(p.approval)
        assertFalse(RelayProbe.parse(JSONObject().put("relay", "relais.exemple.org").put("accounts", false))!!.approval)
    }

    @Test
    fun withoutTheNativeLibrary_nothingFalls() = runBlocking {
        assertNull(Accounts.newDeviceSeed())
        assertFalse(Accounts.setDeviceKey("00".repeat(32), "Pixel de Léa"))
        assertNull(Accounts.deviceCode())
        val r = Accounts.requestAccess("relais.exemple.org") as AccountReply.Refused
        assertEquals("", r.message)
        assertTrue(Accounts.accessStatus(request()) is AccountReply.Refused)
    }
}
