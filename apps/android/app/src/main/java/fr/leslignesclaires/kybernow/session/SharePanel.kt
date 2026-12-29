package fr.leslignesclaires.kybernow.session

import android.os.SystemClock
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.res.stringResource
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.RelayPhase
import fr.leslignesclaires.kybernow.core.RelayWait
import fr.leslignesclaires.kybernow.core.ShareGuest
import fr.leslignesclaires.kybernow.core.ShareRelay
import fr.leslignesclaires.kybernow.core.ShareRole
import fr.leslignesclaires.kybernow.ui.home.duration
import kotlinx.coroutines.delay

/**
 * Où en est le lien du relais d'un code ([RelayPhase]) : `connecting` vaut « en préparation » 10 s au plus, comptées
 * de la première fois que l'app le voit pour ce code ([wait] : [RelayWait.shared] pour le partage, [RelayWait.lend]
 * pour le code de prêt), puis « injoignable ». Le panneau se recompose de lui-même à la fin des 10 s, sans attendre un
 * autre état de la Station.
 */
@Composable
internal fun relayPhase(code: String, relay: ShareRelay?, wait: RelayWait): RelayPhase? {
    val connecting = relay == ShareRelay.CONNECTING
    val waited = wait.waited(code, relay, SystemClock.elapsedRealtime())
    var expired by remember(code, connecting) { mutableStateOf(false) }
    LaunchedEffect(code, connecting) {
        if (!connecting) return@LaunchedEffect
        val left = RelayPhase.WAIT_MS - wait.waited(code, relay, SystemClock.elapsedRealtime())
        if (left > 0) delay(left)
        expired = true
    }
    return RelayPhase.of(relay, if (expired) RelayPhase.WAIT_MS else waited)
}

/** « Léa · Spectateur », « Léa · Joueur », « Léa · Clavier et souris », « Léa · Joueur, clavier et souris ». */
@Composable
internal fun guestLabel(g: ShareGuest): String = stringResource(
    when (g.role) {
        ShareRole.SPECTATOR -> R.string.share_guest_spectator
        ShareRole.PLAYER -> R.string.share_guest_player
        ShareRole.KBM -> R.string.share_guest_kbm
        ShareRole.PLAYER_KBM -> R.string.share_guest_player_kbm
    },
    g.name,
)

/** L'app de l'invité (`mac`, `windows`, `linux`, `ios`, `tvos`, `android`, `webos`, `web`) ; nul si la Station en annonce une autre. */
@Composable
internal fun appLabel(app: String): String? = when (app) {
    "mac" -> stringResource(R.string.share_app_mac)
    "windows" -> stringResource(R.string.share_app_windows)
    "linux" -> stringResource(R.string.share_app_linux)
    "ios" -> stringResource(R.string.share_app_ios)
    "tvos" -> stringResource(R.string.share_app_tvos)
    "android" -> stringResource(R.string.share_app_android)
    "webos" -> stringResource(R.string.share_app_webos)
    "web" -> stringResource(R.string.share_app_web)
    else -> null
}

/**
 * « depuis 3 min », « depuis 1 h 12 » ; moins d'une minute : « depuis moins d'une minute ». Compté
 * d'après l'horloge de la Station ([ShareGuest.since]) : jamais négatif, nul si elle ne la donne pas.
 */
@Composable
internal fun sinceLabel(since: Long?, now: Long): String? {
    val seconds = since?.let { (now - it).coerceAtLeast(0) } ?: return null
    return stringResource(R.string.share_since, if (seconds < 60) stringResource(R.string.share_duration_short) else duration(seconds))
}
