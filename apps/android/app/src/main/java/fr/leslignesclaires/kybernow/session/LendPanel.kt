package fr.leslignesclaires.kybernow.session

import fr.leslignesclaires.kybernow.ui.FitTitle
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.LendAvailable
import fr.leslignesclaires.kybernow.core.LendCodeView
import fr.leslignesclaires.kybernow.core.LendDuration
import fr.leslignesclaires.kybernow.core.LendRequest
import fr.leslignesclaires.kybernow.core.LendSteam
import fr.leslignesclaires.kybernow.core.LendView
import fr.leslignesclaires.kybernow.core.RelayPhase
import fr.leslignesclaires.kybernow.core.RelayWait
import fr.leslignesclaires.kybernow.ui.Body
import fr.leslignesclaires.kybernow.ui.Eyebrow
import fr.leslignesclaires.kybernow.ui.GlassButton
import fr.leslignesclaires.kybernow.ui.Kn
import fr.leslignesclaires.kybernow.ui.KnIcons
import fr.leslignesclaires.kybernow.ui.LocalScale
import fr.leslignesclaires.kybernow.ui.Mono
import fr.leslignesclaires.kybernow.ui.PrimaryButton

/*
 * Le prêt de l'ordinateur, côté hôte, dans la session (docs/link-ui.md, « Prêt de l'ordinateur (KyberNow Share) ») :
 * « Prêter l'ordinateur… » dans la barre (et sa tuile au téléviseur), et son panneau « Prêter {nom} » : la durée, le
 * compte Steam, « Créer un code », puis le code, le lien et le QR code comme le partage, « Annuler le code » ; au-dessus,
 * les demandes d'amis (« Léa veut emprunter l'ordinateur. », « Accepter », « Refuser »).
 */

/** Pourquoi « Prêter l'ordinateur… » est impossible (Station trop ancienne, prêt coupé dans Admin) ; nul s'il est possible ou inconnu. */
@Composable
internal fun lendUnavailableText(a: LendAvailable?): String? = when (a) {
    LendAvailable.TOO_OLD -> stringResource(R.string.lend_too_old)
    LendAvailable.UNAVAILABLE -> stringResource(R.string.lend_unavailable)
    LendAvailable.OFF -> stringResource(R.string.lend_off)
    LendAvailable.ON, null -> null
}

/** « 1 heure », « 2 heures », « 4 heures », « Jusqu'à ce que je reprenne ». */
@Composable
internal fun durationLabel(d: LendDuration) = stringResource(
    when (d) {
        LendDuration.ONE_HOUR -> R.string.lend_duration_1h
        LendDuration.TWO_HOURS -> R.string.lend_duration_2h
        LendDuration.FOUR_HOURS -> R.string.lend_duration_4h
        LendDuration.OPEN -> R.string.lend_duration_open
    },
)

/** « Son compte Steam », « Votre compte Steam ». */
@Composable
internal fun steamLabel(st: LendSteam) = stringResource(if (st == LendSteam.FRIEND) R.string.lend_steam_friend else R.string.lend_steam_host)
