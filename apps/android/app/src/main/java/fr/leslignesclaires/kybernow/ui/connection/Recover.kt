package fr.leslignesclaires.kybernow.ui.connection

import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import fr.leslignesclaires.kybernow.KyberNowApp
import fr.leslignesclaires.kybernow.core.Core
import fr.leslignesclaires.kybernow.core.Reply
import fr.leslignesclaires.kybernow.model.Host
import fr.leslignesclaires.kybernow.ui.AppModel
import fr.leslignesclaires.kybernow.ui.cristal.Form
import fr.leslignesclaires.kybernow.ui.cristal.JourneyBlock
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.blockPlace
import fr.leslignesclaires.kybernow.ui.home.HomeBlock
import kotlinx.coroutines.launch

/** « Le mot de passe a changé » : essayé auprès de l'ordinateur avant d'être gardé, puis la session repart. */
@Composable
fun PasswordRoute(model: AppModel, id: String, block: HomeBlock, askCode: () -> Unit, onBack: () -> Unit, onDone: (Host) -> Unit) {
    val hosts = KyberNowApp.instance.hosts
    val host = hosts.get(id) ?: return
    val scope = rememberCoroutineScope()
    var busy by remember { mutableStateOf(false) }
    var refused by remember { mutableStateOf(false) }
    BesideBlock(block) { form, w, safe ->
        PasswordPage(host.name, form, enter = { p ->
            busy = true
            refused = false
            scope.launch {
                val r = model.tryPassword(id, p)
                busy = false
                if (r is Reply.Failed && r.unauthorized) refused = true else { hosts.setPassword(id, p); model.retry(id); onDone(host) }
            }
        }, askCode = askCode, back = onBack, refused = refused, busy = busy, top = safe.calculateTopPadding(), bottom = safe.calculateBottomPadding(), start = safe.calculateStartPadding(LayoutDirection.Ltr), width = w)
    }
}

/** « Cet appareil ne reconnaît plus… » : l'empreinte d'avant et celle de maintenant ; rien n'est accepté sans la personne. */
@Composable
fun ReinstalledRoute(model: AppModel, id: String, block: HomeBlock, onBack: () -> Unit, onDone: (Host) -> Unit) {
    val host = KyberNowApp.instance.hosts.get(id) ?: return
    var seen by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(id) { seen = model.seenFingerprint(id) }
    BesideBlock(block) { form, w, safe ->
        ReinstalledPage(
            host.name, Core.shortFingerprint(host.fingerprint), Core.shortFingerprint(seen), form,
            accept = { seen?.let { model.trustFingerprint(id, it); onDone(host.copy(fingerprint = it)) } }, refuse = onBack, back = onBack, top = safe.calculateTopPadding(), bottom = safe.calculateBottomPadding(), start = safe.calculateStartPadding(LayoutDirection.Ltr), width = w, ready = seen != null,
        )
    }
}

/** Une page à côté du bloc de l'accueil, qui se range à la place de la maquette. */
@Composable
fun BesideBlock(block: HomeBlock, size: JourneyBlock = JourneyBlock.Large, page: @Composable (Form, androidx.compose.ui.unit.Dp, PaddingValues) -> Unit) {
    val tv = LocalTv.current
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val form = Form.of(maxWidth, maxHeight, tv)
        val w = maxWidth
        val h = maxHeight
        val safe = WindowInsets.safeDrawing.asPaddingValues()
        val top = safe.calculateTopPadding()
        LaunchedEffect(form, w, h, size, top) { block.lay(form.blockPlace(size, w.value.toDouble(), h.value.toDouble(), top)) }
        page(form, w, safe)
    }
}
