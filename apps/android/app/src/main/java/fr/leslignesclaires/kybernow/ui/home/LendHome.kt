package fr.leslignesclaires.kybernow.ui.home

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.Core
import fr.leslignesclaires.kybernow.core.Lend
import fr.leslignesclaires.kybernow.core.LendAvailability
import fr.leslignesclaires.kybernow.core.LendSlot
import fr.leslignesclaires.kybernow.core.LendView
import fr.leslignesclaires.kybernow.model.BorrowedComputer
import fr.leslignesclaires.kybernow.ui.Body
import fr.leslignesclaires.kybernow.ui.BorrowStep
import fr.leslignesclaires.kybernow.ui.Eyebrow
import fr.leslignesclaires.kybernow.ui.FitTitle
import fr.leslignesclaires.kybernow.ui.FocusCard
import fr.leslignesclaires.kybernow.ui.FriendStatus
import fr.leslignesclaires.kybernow.ui.GlassButton
import fr.leslignesclaires.kybernow.ui.Kn
import fr.leslignesclaires.kybernow.ui.KnIcon
import fr.leslignesclaires.kybernow.ui.KnIcons
import fr.leslignesclaires.kybernow.ui.LocalMotion
import fr.leslignesclaires.kybernow.ui.LocalScale
import fr.leslignesclaires.kybernow.ui.Mono
import fr.leslignesclaires.kybernow.ui.PrimaryButton
import kotlinx.coroutines.delay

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
