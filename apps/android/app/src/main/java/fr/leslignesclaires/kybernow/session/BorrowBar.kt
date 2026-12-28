package fr.leslignesclaires.kybernow.session

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.Core
import fr.leslignesclaires.kybernow.core.Lend
import fr.leslignesclaires.kybernow.core.RouteTransport
import fr.leslignesclaires.kybernow.ui.Body
import fr.leslignesclaires.kybernow.ui.Eyebrow
import fr.leslignesclaires.kybernow.ui.GlassButton
import fr.leslignesclaires.kybernow.ui.HdrChip
import fr.leslignesclaires.kybernow.ui.Kn
import fr.leslignesclaires.kybernow.ui.KnIcons
import fr.leslignesclaires.kybernow.ui.LocalMotion
import fr.leslignesclaires.kybernow.ui.LocalScale
import fr.leslignesclaires.kybernow.ui.PrimaryButton
import fr.leslignesclaires.kybernow.ui.Title
import fr.leslignesclaires.kybernow.ui.panel
import fr.leslignesclaires.kybernow.ui.home.duration
import kotlinx.coroutines.delay

/*
 * La session d'emprunt, côté ami (docs/link-ui.md, « Prêt de l'ordinateur (KyberNow Share) », « L'ami ») : la barre et le
 * menu du téléviseur (« Prêté par {hôte} », le temps restant, « Rendre l'ordinateur » avec sa confirmation ; latence et
 * statistiques, son, souris et touches, manettes ; ni profil de la Station, ni réglages, ni presse-papiers), et la carte de
 * fin (« Vous pouvez revenir pendant 15 min. », « Revenir »).
 */

/**
 * « Encore 1 h 20 » (la fin prévue, ou celle du préavis : « Encore 2 min ») ou « Jusqu'à ce que {hôte} reprenne ». Le
 * temps avance de lui-même (chaque seconde pendant un préavis) ; sans animations (captures, essais), une seule fois.
 */
@Composable
internal fun lendTimeText(ui: SessionUi): String {
    val notice by ui.state.lendNotice.collectAsState()
    val at = Lend.endsAt(ui.lendUntil, notice) ?: return stringResource(R.string.lend_until_taken, ui.lender)
    val motion = LocalMotion.current
    val now by produceState(System.currentTimeMillis() / 1000, motion, at) {
        while (motion) {
            delay(if (notice != null) 1000 else 15_000)
            value = System.currentTimeMillis() / 1000
        }
    }
    return stringResource(R.string.lend_left, duration(Lend.roundUpToMinute(Lend.left(at, now))))
}
