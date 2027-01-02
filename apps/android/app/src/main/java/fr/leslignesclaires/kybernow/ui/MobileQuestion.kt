package fr.leslignesclaires.kybernow.ui

import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.ui.cristal.Dialog
import fr.leslignesclaires.kybernow.ui.cristal.Form
import fr.leslignesclaires.kybernow.ui.cristal.JourneyAct
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv

/** « Se connecter en données mobiles ? » : [go] ouvre la session ; vrai, et l'app ne le demandera plus. */
@Composable
fun MobileQuestion(shown: Boolean, cancel: () -> Unit, go: (Boolean) -> Unit) = BoxWithConstraints(Modifier.fillMaxSize()) {
    Dialog(
        shown, stringResource(R.string.mobile_ask), cancel, Form.of(maxWidth, maxHeight, LocalTv.current),
        lead = stringResource(R.string.mobile_cost), bottom = WindowInsets.safeDrawing.asPaddingValues().calculateBottomPadding(),
        acts = listOf(
            JourneyAct(stringResource(R.string.home_connect), Kind.Primary) { go(false) },
            JourneyAct(stringResource(R.string.mobile_always)) { go(true) },
            JourneyAct(stringResource(R.string.cancel), Kind.Bare, go = cancel),
        ),
    )
}
