package fr.leslignesclaires.kybernow.session

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.res.stringResource
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.LendAvailable
import fr.leslignesclaires.kybernow.core.LendDuration
import fr.leslignesclaires.kybernow.core.LendSteam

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
