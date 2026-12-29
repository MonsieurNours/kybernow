package fr.leslignesclaires.kybernow.ui.settings

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import fr.leslignesclaires.kybernow.ui.HostStatus
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch

/** Entre deux essais d'une lecture ratée. */
internal const val READ_AGAIN = 10_000L

/**
 * Garde lus les réglages d'un ordinateur, chez soi comme par le relais : dès qu'il est en ligne et que cet appareil y a
 * droit, puis au retour dans l'app (un réglage changé ailleurs, la confiance donnée dans Admin). De loin, l'accueil n'a
 * demandé au relais que la présence : la page demande le reste ([look]) et réessaie tant qu'elle n'a rien, jamais pendant une
 * session ([sessions]). [now] : l'état du moment, après [look].
 */
@Composable
internal fun KeepRead(id: String, st: HostStatus, computer: ComputerModel, sessions: StateFlow<Int>, now: () -> HostStatus?, look: suspend () -> Unit) {
    val scope = rememberCoroutineScope()
    suspend fun free() { sessions.first { it == 0 } }
    val readable = st.online == true && st.known?.rights?.readable == true
    LaunchedEffect(id, readable) { if (readable) computer.load() }
    LaunchedEffect(id, st.away, st.known == null) { while (st.away && st.known == null) { free(); look(); delay(READ_AGAIN) } }
    LaunchedEffect(id, computer.unread) { if (computer.unread != null) { delay(READ_AGAIN); free(); computer.unread = null; computer.load() } }
    var left by remember { mutableStateOf(false) }
    LifecycleEventEffect(Lifecycle.Event.ON_STOP) { left = true }
    LifecycleEventEffect(Lifecycle.Event.ON_START) { if (left) { left = false; scope.launch { look(); if (now()?.known?.rights?.readable == true) computer.load() } } }
}
