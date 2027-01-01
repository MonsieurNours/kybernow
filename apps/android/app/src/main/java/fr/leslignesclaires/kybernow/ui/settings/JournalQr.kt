package fr.leslignesclaires.kybernow.ui.settings

import fr.leslignesclaires.kybernow.ui.cristal.ArrivalFocus
import android.content.Context
import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.core.Core
import fr.leslignesclaires.kybernow.model.Journal
import fr.leslignesclaires.kybernow.model.JournalPost
import fr.leslignesclaires.kybernow.model.JournalState
import fr.leslignesclaires.kybernow.model.JournalUpload
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalFrozen
import fr.leslignesclaires.kybernow.ui.cristal.LocalReduced
import fr.leslignesclaires.kybernow.ui.cristal.Mark
import fr.leslignesclaires.kybernow.ui.cristal.TvButton
import fr.leslignesclaires.kybernow.ui.cristal.TvLook
import fr.leslignesclaires.kybernow.ui.cristal.Wrap
import fr.leslignesclaires.kybernow.ui.cristal.texts
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Les étapes de « Envoyer le journal » par QR code (docs/link-ui.md, « Réglages de l'app › À propos »). */
sealed class JournalQrStep {
    /** Ce que le journal contient ; rien n'est parti. */
    data object Before : JournalQrStep()
    /** « Préparation du journal… » : le fichier, compressé et chiffré. */
    data object Preparing : JournalQrStep()
    /** « Envoi du journal… » : le dépôt sur le relais. */
    data object Uploading : JournalQrStep()
    /** Le QR code ; [relay] : celui du dépôt, tel que l'app l'a donné ; [until] : l'heure (ms, horloge de l'appareil) où il expire. */
    data class Shown(val url: String, val relay: String, val id: String, val owner: String, val until: Long) : JournalQrStep()
    /** « Journal ouvert sur le téléphone. » */
    data object Opened : JournalQrStep()
    /** « Ce QR code a expiré. », « Nouveau QR code ». */
    data object Expired : JournalQrStep()
    /** « Le relais ne répond pas… », « Réessayer ». */
    data object Unreachable : JournalQrStep()
    /** « Ce relais ne prend pas encore les journaux… » */
    data object OldRelay : JournalQrStep()
    /** « Trop d'envois : réessayez dans une heure. » */
    data object TooMany : JournalQrStep()

    companion object {
        /** L'étape après le dépôt. Un relais plein (503) dit, comme trop d'envois, de réessayer plus tard. */
        fun after(post: JournalPost, now: Long): JournalQrStep = when (post) {
            is JournalPost.Posted -> post.deposit.let { Shown(it.url, it.relay, it.id, it.owner, now + it.expiresIn * 1000L) }
            JournalPost.TooMany -> TooMany
            JournalPost.OldRelay -> OldRelay
            JournalPost.Unreachable -> Unreachable
        }
    }
}

/** Prépare le journal, puis le cœur le chiffre et le dépose : l'étape à montrer ensuite. Hors du fil principal. */
private fun upload(context: Context, relayAddress: String): JournalQrStep {
    val text = runCatching { Journal.build(context).readBytes() }.getOrNull() ?: return JournalQrStep.Unreachable
    val (header, body) = JournalUpload.split(text)
    return JournalQrStep.after(JournalUpload.readPost(Core.journalDeposit(relayAddress, header, body)), System.currentTimeMillis())
}

/**
 * Android TV : « Envoyer le journal » par un QR code que le téléphone scanne. Le journal est chiffré ici (par le cœur),
 * la clé n'est que dans le QR code ; le relais du compte de l'appareil ([relay], sinon le public) le garde une heure,
 * pour une ouverture. L'écran suit le dépôt toutes les 2 s ; « Terminé » (ou Retour) retire un dépôt pas encore ouvert.
 */
@Composable
fun JournalQrScreen(relay: String, onClose: () -> Unit) {
    val context = LocalContext.current
    var attempt by remember { mutableIntStateOf(0) }
    var step by remember { mutableStateOf<JournalQrStep>(JournalQrStep.Before) }
    val current by rememberUpdatedState(step)
    BackHandler(onBack = onClose)
    var left by remember { mutableIntStateOf(60) }
    LaunchedEffect(attempt) {
        // Rien ne part sans avoir été demandé.
        if (attempt == 0) return@LaunchedEffect
        step = JournalQrStep.Preparing
        // Après une seconde de préparation, le dépôt a commencé : l'étape suivante est dite pendant l'envoi.
        val job = launch { delay(1000); if (step == JournalQrStep.Preparing) step = JournalQrStep.Uploading }
        val next = withContext(Dispatchers.IO) { upload(context.applicationContext, relay) }
        job.cancel()
        step = next
        val shown = next as? JournalQrStep.Shown ?: return@LaunchedEffect
        while (true) {
            left = ((shown.until - System.currentTimeMillis()) / 60_000L).toInt().coerceIn(0, 60)
            delay(2000)
            if (System.currentTimeMillis() >= shown.until) { step = JournalQrStep.Expired; return@LaunchedEffect }
            when (withContext(Dispatchers.IO) { JournalUpload.readState(Core.journalState(shown.relay, shown.id, shown.owner)) }) {
                JournalState.OPENED -> { step = JournalQrStep.Opened; return@LaunchedEffect }
                JournalState.GONE -> { step = JournalQrStep.Expired; return@LaunchedEffect }
                // Un suivi manqué (réseau) ne change rien : le QR code reste.
                JournalState.WAITING, JournalState.UNKNOWN -> {}
            }
        }
    }
    // En quittant l'écran, un dépôt pas encore ouvert est retiré du relais.
    DisposableEffect(Unit) {
        onDispose {
            val s = current as? JournalQrStep.Shown ?: return@onDispose
            CoroutineScope(Dispatchers.IO).launch { Core.journalDiscard(s.relay, s.id, s.owner) }
        }
    }
    JournalQrContent(step, onDone = onClose, onRetry = { attempt++ }, onSend = { attempt++ }, minutes = left)
}

/**
 * La page, d'après l'étape (docs/refonte-0.90/cristal, `tvset.journal`) : à gauche ce qui se passe et ce qu'on peut faire, à
 * droite la carte. D'abord ce que le journal contient : rien ne part avant « Afficher le QR code ».
 */
@Composable
fun JournalQrContent(step: JournalQrStep, onDone: () -> Unit, onRetry: () -> Unit, onSend: () -> Unit = {}, minutes: Int = 60) {
    val t = texts()
    val p = LocalCristal.current
    fun w(k: String, vararg v: Pair<String, String>) = t.settings("tv.endDates.$k", *v)
    val first = remember { FocusRequester() }
    ArrivalFocus(first, step::class)
    class Words(val say: String, val more: String = "", val main: Pair<String, () -> Unit>? = null, val other: Pair<String, () -> Unit>? = null, val waits: Boolean = false)
    val cancel = w("cancel") to onDone
    val x = when (step) {
        JournalQrStep.Before -> Words(w("aTextFileThatTells"), w("nothingHasBeenSentYet"), w("showTheQrCode") to onSend, cancel)
        JournalQrStep.Preparing -> Words(w("preparingTheLog"), other = cancel, waits = true)
        JournalQrStep.Uploading -> Words(w("uploadingTheLog"), other = cancel, waits = true)
        is JournalQrStep.Shown -> Words(w("scanThisQrCodeWith"), w("encryptedOnThisDeviceOnly"), other = w("done") to onDone)
        JournalQrStep.Opened -> Words(w("logOpenedOnThePhone"), w("saveItOrShareIt"), w("done") to onDone)
        JournalQrStep.Expired -> Words(w("thisQrCodeHasExpired"), w("theUploadedLogHasBeen"), w("newQrCode") to onRetry, cancel)
        JournalQrStep.Unreachable -> Words(w("theRelayIsntAnswering"), w("checkTheInternetConnectionThen"), w("tryAgain") to onRetry, cancel)
        JournalQrStep.OldRelay -> Words(w("thisRelayDoesntTakeLogs"), w("itsManagerNeedsToUpdate"), other = w("done") to onDone)
        JournalQrStep.TooMany -> Words(w("tooManyUploads"), w("tryAgainInAnHour"), other = w("done") to onDone)
    }
    val title = w("sendTheLog")
    Box(Modifier.fillMaxSize().drawBehind { drawRect(p.background) }.semantics { paneTitle = title }) {
        TvHead(t.settings("tv.appSettings"), title) { Mark(76.dp) }
        Column(Modifier.offset(82.dp, 216.dp).width(648.dp)) {
            Column(Modifier.padding(start = 24.dp, end = 24.dp, top = 6.dp, bottom = 26.dp).semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite }) {
                KText(x.say, KnStyle.body(34f, 560, 1.3f), wrap = Wrap.Balance)
                if (x.more.isNotEmpty()) KText(x.more, KnStyle.body(28f, leading = 1.35f), Modifier.padding(top = 18.dp), p.muted, wrap = Wrap.Plain)
                if (x.waits) Waiting(Modifier.padding(top = 22.dp))
            }
            x.main?.let { (n, go) -> TvButton(n, go, Modifier.fillMaxWidth().focusRequester(first), TvLook.Primary, height = 72.dp) }
            x.other?.let { (n, go) -> TvLine(n, if (x.main == null) Modifier.focusRequester(first) else Modifier, go) }
        }
        Box(Modifier.offset(800.dp, 72.dp).size(1010.dp, 568.dp).clip(CutShape(24.dp))) {
            when (step) {
                JournalQrStep.Before -> TvJournalInside()
                JournalQrStep.Preparing, JournalQrStep.Uploading -> TvQr(null, "", "")
                is JournalQrStep.Shown -> TvQr(step.url, w("qrCodeForTheLog"), w("minLeft", "m" to "$minutes"))
                JournalQrStep.Opened -> TvSign(Icons.phone, warns = false, done = true)
                JournalQrStep.Expired -> TvSign(Icons.horloge, warns = true)
                JournalQrStep.Unreachable -> TvSign(Icons.nuage, warns = true)
                JournalQrStep.OldRelay, JournalQrStep.TooMany -> TvSign(Icons.info, warns = true)
            }
        }
        TvKeys(Modifier.offset(800.dp, 1002.dp))
    }
}

/** Une attente dont on ne sait pas la durée : un trait qui va et vient, immobile en mouvement réduit. */
@Composable
private fun Waiting(modifier: Modifier) {
    val p = LocalCristal.current
    val still = LocalReduced.current || LocalFrozen.current != null
    val at = if (still) null else rememberInfiniteTransition(label = "attente").animateFloat(0f, 1f, infiniteRepeatable(tween(1400, easing = LinearEasing), RepeatMode.Reverse), "attente")
    Spacer(modifier.fillMaxWidth().height(8.dp).drawBehind {
        val r = CornerRadius(4.dp.toPx())
        drawRoundRect(p.line, cornerRadius = r)
        val w = size.width * if (at == null) 0.66f else 0.34f
        drawRoundRect(p.accent, Offset((size.width - w) * (at?.value ?: 0f), 0f), Size(w, size.height), r)
    })
}
