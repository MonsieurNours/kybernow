package fr.leslignesclaires.kybernow.ui.playstation

import androidx.compose.material3.PlainTooltip
import android.content.Context
import android.media.MediaCodecInfo
import android.media.MediaCodecList
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.model.HdrScreen
import fr.leslignesclaires.kybernow.playstation.PsAccount
import fr.leslignesclaires.kybernow.playstation.PsConsole
import fr.leslignesclaires.kybernow.playstation.PsFound
import fr.leslignesclaires.kybernow.playstation.PsStatus
import fr.leslignesclaires.kybernow.playstation.ReachError
import fr.leslignesclaires.kybernow.ui.Body
import fr.leslignesclaires.kybernow.ui.GlassButton
import fr.leslignesclaires.kybernow.ui.Kn

/** Ce que l'accueil montre des consoles (immuable, comme `HomeState`). */
@androidx.compose.runtime.Immutable
data class PsHomeState(
    val consoles: List<PsConsole> = emptyList(),
    val status: Map<String, PsStatus> = emptyMap(),
    /** Le jeu en cours, quand la console en annonce un. */
    val running: Map<String, String> = emptyMap(),
    /** Les comptes associés à chaque console, et celui choisi. */
    val accounts: Map<String, List<PsAccount>> = emptyMap(),
    val chosen: Map<String, PsAccount> = emptyMap(),
    /** Consoles trouvées sur le réseau et pas encore associées (« Sur le réseau »). */
    val unpaired: List<PsFound> = emptyList(),
    val waking: Set<String> = emptySet(),
    val reaching: Set<String> = emptySet(),
    val reachErrors: Map<String, ReachError> = emptyMap(),
    /** L'écran est HDR et l'appareil décode le HEVC HDR10 : la puce « HDR » existe. */
    val hdrScreen: Boolean = false,
    val hdrDecoder: Boolean = false,
)

/** Ce que l'accueil demande pour les consoles. */
class PsHomeActions(
    val play: (PsConsole) -> Unit = {},
    val pair: (PsFound) -> Unit = {},
    /** Une console qui n'a plus d'association : l'onglet PlayStation, sur son association. */
    val pairConsole: (PsConsole) -> Unit = {},
    val settings: (PsConsole) -> Unit = {},
    val choose: (PsConsole, PsAccount) -> Unit = { _, _ -> },
    val setHdr: (PsConsole, Boolean) -> Unit = { _, _ -> },
)

/** HDR de l'écran et du décodeur (docs/link-ui.md, « HDR » : la puce n'existe que sur un écran HDR). */
object PsHdr {
    /** L'écran principal affiche le HDR10 (la même règle que pour un ordinateur, [HdrScreen]). */
    fun screen(context: Context): Boolean = HdrScreen.of(context).hdr

    /** Un décodeur matériel HEVC qui lit le Main10 HDR10. */
    val decoder: Boolean by lazy {
        runCatching {
            MediaCodecList(MediaCodecList.REGULAR_CODECS).codecInfos.filter { !it.isEncoder && it.isHardwareAccelerated }.any { info ->
                info.supportedTypes.any { it.equals("video/hevc", true) } &&
                    info.getCapabilitiesForType("video/hevc").profileLevels.any { it.profile == MediaCodecInfo.CodecProfileLevel.HEVCProfileMain10HDR10 }
            }
        }.getOrDefault(false)
    }
}

/** La puce HDR active : écran et décodeur HDR, PS5, format H.265 ou Auto. Nul : la puce est active ; sinon la raison. */
@Composable
private fun hdrReason(c: PsConsole, state: PsHomeState): String? = when {
    !c.ps5 -> stringResource(R.string.ps_hdr_ps4)
    !state.hdrDecoder -> stringResource(R.string.ps_hdr_no_decoder)
    c.settings?.contains("\"codec\":\"h264\"") == true -> stringResource(R.string.ps_hdr_needs_hevc)
    else -> null
}

/** La puce HDR d'une console, avec son aide comme celle d'un ordinateur : la raison, sinon ce qu'il apporte (link-ui). */
@OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
private fun HdrChip(c: PsConsole, state: PsHomeState, actions: PsHomeActions) {
    val reason = hdrReason(c, state)
    val on = c.hdr && reason == null
    val desc = stringResource(if (on) R.string.ps_hdr_on else R.string.ps_hdr_off)
    val help = reason ?: stringResource(R.string.ps_hdr_help)
    androidx.compose.material3.TooltipBox(
        positionProvider = androidx.compose.material3.TooltipDefaults.rememberTooltipPositionProvider(androidx.compose.material3.TooltipAnchorPosition.Below),
        tooltip = { PlainTooltip(containerColor = Kn.panel, contentColor = Kn.frost) { Body(help, size = 13f) } },
        state = androidx.compose.material3.rememberTooltipState(),
    ) {
        GlassButton(stringResource(R.string.ps_hdr), { actions.setHdr(c, !c.hdr) }, Modifier.semantics { stateDescription = desc }, selected = on, enabled = reason == null)
    }
}

