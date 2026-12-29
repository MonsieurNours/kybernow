package fr.leslignesclaires.kybernow.session

import androidx.compose.ui.platform.LocalDensity
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.Core
import fr.leslignesclaires.kybernow.model.PyroWaveLink
import fr.leslignesclaires.kybernow.ui.Body
import fr.leslignesclaires.kybernow.ui.FocusCard
import fr.leslignesclaires.kybernow.ui.GlassButton
import fr.leslignesclaires.kybernow.ui.Kn
import fr.leslignesclaires.kybernow.ui.KnIcon
import fr.leslignesclaires.kybernow.ui.KnIcons
import fr.leslignesclaires.kybernow.ui.LocalScale
import fr.leslignesclaires.kybernow.ui.Mono
import kotlinx.coroutines.delay

// PyroWave en session (docs/link-ui.md, « PyroWave » ; maquettes de l'auteur) : la puce ambre de la barre et sa tuile
// au téléviseur, le bandeau du début avec « Passer en HEVC », et les lignes des statistiques.

/** Fond, bord et texte ambre de l'avertissement (ceux des maquettes). */
private val amberBg = Color(0xFF1E1A12)
private val amberLine = Color(0xFF4A3A1E)
private val amberText = Color(0xFFEAD7A8)
private val amberTitle = Color(0xFFF6E6BD)

/** L'image en cours est en PyroWave : le décodeur l'a dit (`onDecoder`, « PyroWave (Vulkan, …) »). */
@Composable
internal fun pyroActive(ui: SessionUi): Boolean {
    val decoder by ui.state.decoder.collectAsState()
    return decoder?.startsWith("PyroWave") == true
}

/** Par où passe l'image PyroWave : le relais si la route le dit, sinon le réseau de l'appareil au début. */
@Composable
internal fun pyroLink(ui: SessionUi): PyroWaveLink {
    val route by ui.state.route.collectAsState()
    return if (route?.viaRelay == true) PyroWaveLink.RELAY else ui.pyroLink
}

@Composable
private fun pyroTitle(link: PyroWaveLink): String =
    stringResource(if (link == PyroWaveLink.RELAY) R.string.pyrowave_away else R.string.pyrowave_wifi)

/**
 * Le bandeau du début : PyroWave choisi à la main, en Wi-Fi ou par le relais. « L'image peut saccader. », « Passer
 * en HEVC » (l'image repart en HEVC pour cette session seulement) et la croix ; parti tout seul après 8 s. Une fois
 * par session, à la première image PyroWave.
 *
 * Le même bandeau, titré « Le réseau sature », quand le cœur dit que le réseau sature depuis 5 s en PyroWave
 * (`SessionState.strained`, docs/debit-automatique.md) : une fois par session, hôte seulement, choisi à la main ou
 * non, par câble aussi ; il prend la place du bandeau du début s'il est encore là.
 */
/** Quand le bandeau paraît et repart ; ne montre rien. */
@Composable
internal fun pyroWatch(ui: SessionUi) {
    val active = pyroActive(ui)
    val link = pyroLink(ui)
    val strained by ui.state.strained.collectAsState()
    LaunchedEffect(active, link) {
        if (active && ui.pyroChosen && link != PyroWaveLink.CABLE && !ui.pyroBannerDone) {
            ui.pyroBannerDone = true
            ui.pyroBanner = true
            delay(8_000)
            if (!ui.pyroStrained) ui.pyroBanner = false
        }
    }
    LaunchedEffect(strained) {
        if (strained && !ui.pyroStrained) {
            ui.pyroStrained = true
            ui.pyroBanner = true
            delay(8_000)
            ui.pyroBanner = false
        }
    }
}

@Composable
internal fun pyroNotice(ui: SessionUi): PyroNotice? {
    if (!ui.pyroBanner) return null
    val link = pyroLink(ui)
    val lowered by ui.state.lowered.collectAsState()
    return PyroNotice(if (ui.pyroStrained) stringResource(R.string.pyrowave_strained) else pyroTitle(link), listOfNotNull(stringResource(R.string.pyrowave_may_stutter), lowered).joinToString(" "))
}

/** L'avis de PyroWave, hors du câble ou quand le réseau sature. */
internal class PyroNotice(val title: String, val text: String)
