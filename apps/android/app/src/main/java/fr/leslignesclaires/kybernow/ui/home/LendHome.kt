package fr.leslignesclaires.kybernow.ui.home

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.Core
import fr.leslignesclaires.kybernow.core.Lend
import fr.leslignesclaires.kybernow.core.LendAvailability
import fr.leslignesclaires.kybernow.core.LendSlot
import fr.leslignesclaires.kybernow.ui.FriendStatus

/*
 * Le prêt de l'ordinateur sur l'accueil (docs/link-ui.md, « Prêt de l'ordinateur (KyberNow Share) ») : chez l'ami, la
 * carte « Ordinateur de {hôte} » (son état, son créneau, « Emprunter » ou « Demander à {hôte} », l'attente de l'accord) ;
 * chez l'hôte, sur l'accueil de l'ordinateur prêté, « Prêté à {prénom} » et « Reprendre l'ordinateur ».
 */

/** La langue de l'app est le français (les heures : « 18 h » ; sinon « 6 PM »). */
@Composable
private fun french(): Boolean = LocalConfiguration.current.locales[0].language == "fr"


/**
 * L'état d'une carte d'ami : celui de la Station, « Hors ligne » si elle ne répond pas, « Recherche… » tant qu'on ne sait
 * pas ; nul sans mot de passe connu (rien à demander). Le prêt en cours est celui de l'ami : « Disponible » (il revient).
 */
@Composable
fun friendStatusLabel(st: FriendStatus?, known: Boolean): String? = when {
    st?.status != null -> Core.lendAvailabilityLabel((if (st.status.state == LendAvailability.LENT && st.status.mine) LendAvailability.FREE else st.status.state).id)
    st?.offline == true -> stringResource(R.string.home_offline)
    st?.refused != null -> null
    known -> stringResource(R.string.home_searching)
    else -> null
}

/** « Votre créneau : mercredi, 14 h – 18 h » ou, pendant le créneau, « Votre créneau, jusqu'à 18 h » ; nul sans créneau. */
@Composable
fun slotLabel(slot: LendSlot?): String? {
    val next = slot?.next ?: return null
    val fr = french()
    return if (slot.now) stringResource(R.string.lend_slot_now, Lend.hour(next.end, fr))
    else stringResource(R.string.lend_slot_next, Lend.day(next.start, fr), Lend.hour(next.start, fr), Lend.hour(next.end, fr))
}
