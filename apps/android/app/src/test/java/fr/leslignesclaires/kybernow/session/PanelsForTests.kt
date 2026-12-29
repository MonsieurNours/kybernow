package fr.leslignesclaires.kybernow.session

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.core.LendAvailable
import fr.leslignesclaires.kybernow.core.LendDuration
import fr.leslignesclaires.kybernow.core.LendSteam
import fr.leslignesclaires.kybernow.core.LendView
import fr.leslignesclaires.kybernow.core.ShareState
import fr.leslignesclaires.kybernow.core.ShareAvailability
import fr.leslignesclaires.kybernow.model.Gamepads
import fr.leslignesclaires.kybernow.session.bar.LocalEm
import fr.leslignesclaires.kybernow.session.bar.SharingPanel
import fr.leslignesclaires.kybernow.ui.AppFrame
import fr.leslignesclaires.kybernow.ui.cristal.Appearance

@Composable
private fun Frame(computer: String, tv: Boolean, actions: SessionActions, warning: String = "", fill: SessionUi.() -> Unit) {
    val context = LocalContext.current
    val ui = remember { SessionUi(computer, tv, SessionState(context, Gamepads(context)), actions, lendWarningText = warning) }
    ui.fill()
    AppFrame(if (tv) FormFactor.TV else FormFactor.PHONE, Appearance.DARK, true) {
        CompositionLocalProvider(LocalEm provides if (tv) 26f else 16f) { Box(Modifier.verticalScroll(rememberScrollState())) { SharingPanel(ui) } }
    }
}

/** L'onglet « Partager » seul, avec ce que la Station en dit. */
@Composable
internal fun SharePanelContent(computer: String, share: ShareState?, busy: Boolean, error: String?, copy: ShareCopy?, tv: Boolean, actions: SessionActions, onClose: () -> Unit = {}, modifier: Modifier = Modifier, unavailable: String? = null) = Frame(computer, tv, actions) {
    state.share.value = share; shareBusy = busy; shareError = error; shareCopy = copy; shareTab = 0
    if (unavailable != null) { shareAvailability = ShareAvailability.entries.first { it != ShareAvailability.AVAILABLE }; shareUnavailable = unavailable }
}

/** L'onglet « Prêter » seul. */
@Composable
internal fun LendPanelContent(
    computer: String, view: LendView?, unavailable: String?, busy: Boolean, error: String?, copy: ShareCopy?, tv: Boolean, duration: LendDuration, steam: LendSteam, warning: Boolean, actions: SessionActions,
    onDuration: (LendDuration) -> Unit, onSteam: (LendSteam) -> Unit, onClose: () -> Unit = {}, modifier: Modifier = Modifier, warningText: String = "",
) {
    val was = remember { arrayOf<Any>(duration, steam) }
    val why = LendAvailable.entries.map { lendUnavailableText(it) }
    Frame(computer, tv, actions, warningText) {
        if (was[0] != lendDuration && lendDuration != LendDuration.DEFAULT) { was[0] = lendDuration; onDuration(lendDuration) }
        if (was[1] != lendSteam && lendSteam != LendSteam.FRIEND) { was[1] = lendSteam; onSteam(lendSteam) }
        state.lend.value = view; lendBusy = busy; lendError = error; lendCopy = copy; lendWarning = warning; shareTab = 1
        if (unavailable != null) lendAvailable = LendAvailable.entries.first { it == LendAvailable.OFF || why[it.ordinal] == unavailable }
    }
}
