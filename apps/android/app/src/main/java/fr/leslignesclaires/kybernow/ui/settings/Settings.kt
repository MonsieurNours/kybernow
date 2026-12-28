package fr.leslignesclaires.kybernow.ui.settings

import android.content.Intent
import android.net.Uri
import androidx.appcompat.app.AppCompatDelegate
import androidx.compose.animation.core.animateFloat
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
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.core.os.LocaleListCompat
import fr.leslignesclaires.kybernow.BuildConfig
import fr.leslignesclaires.kybernow.core.Core
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import fr.leslignesclaires.kybernow.KyberNowApp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.core.Native
import fr.leslignesclaires.kybernow.model.MicInputs
import fr.leslignesclaires.kybernow.model.MicPrefs
import fr.leslignesclaires.kybernow.model.ShortcutsPrefs
import fr.leslignesclaires.kybernow.core.ShortcutContext
import fr.leslignesclaires.kybernow.core.ShortcutSheet
import fr.leslignesclaires.kybernow.core.ShortcutTexts
import fr.leslignesclaires.kybernow.session.ShortcutsSheet
import fr.leslignesclaires.kybernow.model.AudioOutput
import fr.leslignesclaires.kybernow.model.AutoProfile
import fr.leslignesclaires.kybernow.ui.LinkButton
import fr.leslignesclaires.kybernow.ui.autoChosenBy
import fr.leslignesclaires.kybernow.ui.home.profileIcon
import fr.leslignesclaires.kybernow.model.Decoders
import fr.leslignesclaires.kybernow.model.Hdr
import fr.leslignesclaires.kybernow.model.HdrState
import fr.leslignesclaires.kybernow.model.Host
import fr.leslignesclaires.kybernow.model.HostSettings
import fr.leslignesclaires.kybernow.model.Profile
import fr.leslignesclaires.kybernow.model.PyroWave
import fr.leslignesclaires.kybernow.model.PyroWaveBlock
import fr.leslignesclaires.kybernow.model.PyroWaveChoice
import fr.leslignesclaires.kybernow.model.PyroWaveLink
import fr.leslignesclaires.kybernow.model.Screen
import fr.leslignesclaires.kybernow.ui.AppModel
import fr.leslignesclaires.kybernow.ui.Body
import fr.leslignesclaires.kybernow.ui.Eyebrow
import fr.leslignesclaires.kybernow.ui.FitTitle
import fr.leslignesclaires.kybernow.ui.FocusCard
import fr.leslignesclaires.kybernow.ui.GlassButton
import fr.leslignesclaires.kybernow.ui.hdrHelp
import fr.leslignesclaires.kybernow.ui.rememberHdrScreen
import fr.leslignesclaires.kybernow.ui.HostStatus
import fr.leslignesclaires.kybernow.ui.Kn
import fr.leslignesclaires.kybernow.ui.KnIcon
import fr.leslignesclaires.kybernow.ui.KnIcons
import fr.leslignesclaires.kybernow.ui.LocalForm
import fr.leslignesclaires.kybernow.ui.LocalMotion
import fr.leslignesclaires.kybernow.ui.LocalScale
import fr.leslignesclaires.kybernow.ui.Mono
import fr.leslignesclaires.kybernow.ui.QrCode
import fr.leslignesclaires.kybernow.ui.StationAction
import fr.leslignesclaires.kybernow.ui.StationTask
import fr.leslignesclaires.kybernow.ui.Title
import fr.leslignesclaires.kybernow.ui.home.profileHelp
import fr.leslignesclaires.kybernow.ui.home.profileLabel
import fr.leslignesclaires.kybernow.ui.home.settingsTitle
import fr.leslignesclaires.kybernow.ui.panel
import fr.leslignesclaires.kybernow.update.UpdateState

// MARK: - Briques

/** En-tête d'une page de réglages : retour et titre (une ligne, qui rapetisse pour tenir). */
@Composable
private fun Header(title: String, onBack: () -> Unit) {
    val s = LocalScale.current
    Row(verticalAlignment = Alignment.CenterVertically) {
        FocusCard(onClick = onBack) {
            Box(Modifier.background(Kn.frost.copy(alpha = 0.08f)).padding(s.dp(10f))) { KnIcon(KnIcons.back, size = 20f) }
        }
        Spacer(Modifier.width(s.dp(14f)))
        FitTitle(title, Modifier.fillMaxWidth(), size = if (s.tv) 34f else 26f, min = 12f, maxLines = 2)
    }
}

@Composable
internal fun Page(title: String, onBack: () -> Unit, content: @Composable () -> Unit) {
    val s = LocalScale.current
    Box(Modifier.fillMaxSize().background(Kn.ink).statusBarsPadding().navigationBarsPadding()) {
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(s.dp(if (s.tv) 56f else 20f)).widthIn(max = s.dp(860f)),
            verticalArrangement = Arrangement.spacedBy(s.dp(12f)),
        ) {
            Header(title, onBack)
            content()
        }
    }
}

@Composable
fun Section(title: String) {
    val s = LocalScale.current
    Spacer(Modifier.height(s.dp(10f)))
    Eyebrow(title, color = Kn.spectre)
}

/**
 * Une rangée de choix : libellé, aide, et les options en pastilles. [disabled] : les valeurs inactives (estompées,
 * leur raison dans l'aide) ; [below] : ce qui suit l'aide (l'avertissement de PyroWave).
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun <T> ChoiceRow(
    label: String,
    help: String?,
    options: List<Pair<T, String>>,
    selected: T,
    enabled: Boolean = true,
    disabled: Set<T> = emptySet(),
    below: (@Composable () -> Unit)? = null,
    onSelect: (T) -> Unit,
) {
    val s = LocalScale.current
    Column(Modifier.panel().fillMaxWidth().padding(s.dp(16f)), verticalArrangement = Arrangement.spacedBy(s.dp(10f))) {
        Body(label, size = 16f, color = if (enabled) Kn.frost else Kn.frost2)
        help?.let { Body(it, size = 13f, color = Kn.muted) }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(s.dp(8f)), verticalArrangement = Arrangement.spacedBy(s.dp(8f))) {
            options.forEach { (v, l) -> GlassButton(l, { onSelect(v) }, selected = v == selected, enabled = enabled && v !in disabled) }
        }
        below?.invoke()
    }
}

/** Une rangée oui / non. */
@Composable
fun SwitchRow(label: String, help: String?, checked: Boolean, enabled: Boolean = true, onChange: (Boolean) -> Unit) {
    val s = LocalScale.current
    FocusCard({ if (enabled) onChange(!checked) }, Modifier.fillMaxWidth()) {
        Row(Modifier.panel().fillMaxWidth().padding(s.dp(16f)), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(s.dp(4f))) {
                Body(label, size = 16f, color = if (enabled) Kn.frost else Kn.frost2)
                help?.let { Body(it, size = 13f, color = Kn.muted) }
            }
            Spacer(Modifier.width(s.dp(14f)))
            Box(
                Modifier.width(s.dp(46f)).height(s.dp(26f)).background(if (checked && enabled) Kn.spectreFlat else Kn.frost.copy(alpha = 0.14f), RoundedCornerShape(50)),
                contentAlignment = if (checked) Alignment.CenterEnd else Alignment.CenterStart,
            ) {
                Box(Modifier.padding(s.dp(3f)).width(s.dp(20f)).height(s.dp(20f)).background(Kn.neonCore, RoundedCornerShape(50)))
            }
        }
    }
}

/**
 * Une rangée d'information (lecture seule, focalisable au téléviseur) ; au téléphone, la valeur sous le libellé.
 * [enabled] faux : estompée (le texte net avec le HDR allumé).
 */
@Composable
fun InfoRow(label: String, value: String, help: String? = null, enabled: Boolean = true) {
    val s = LocalScale.current
    val labelColor = if (enabled) Kn.frost else Kn.frost2
    val valueColor = if (enabled) Kn.frost else Kn.muted
    if (LocalForm.current == FormFactor.PHONE) {
        Column(Modifier.panel().fillMaxWidth().padding(s.dp(16f)), verticalArrangement = Arrangement.spacedBy(s.dp(4f))) {
            Body(label, size = 16f, color = labelColor)
            Mono(value, size = 13f, color = valueColor, fit = true)
            help?.let { Body(it, size = 13f, color = Kn.muted) }
        }
        return
    }
    FocusCard({}, Modifier.fillMaxWidth()) {
        Row(Modifier.panel().fillMaxWidth().padding(s.dp(16f)), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(s.dp(4f))) {
                Body(label, size = 16f, color = labelColor)
                help?.let { Body(it, size = 13f, color = Kn.muted) }
            }
            Spacer(Modifier.width(s.dp(12f)))
            // La valeur à droite, moins large que le libellé : colonne étroite (pliable), elle passe à la ligne.
            Box(Modifier.weight(0.7f, fill = false), contentAlignment = Alignment.CenterEnd) { Mono(value, Modifier.widthIn(max = s.dp(260f)), size = 13f, color = valueColor, fit = true) }
        }
    }
}

/** Une action : son bouton, et ce qu'elle fait en une phrase. */
@Composable
private fun ActionRow(label: String, help: String?, enabled: Boolean = true, danger: Boolean = false, onClick: () -> Unit) {
    val s = LocalScale.current
    Column(Modifier.panel().fillMaxWidth().padding(s.dp(16f)), verticalArrangement = Arrangement.spacedBy(s.dp(10f))) {
        GlassButton(label, onClick, enabled = enabled, leading = if (danger) ({ KnIcon(KnIcons.trash, tint = Kn.warn, size = 16f); Spacer(Modifier.width(6.dp)) }) else null)
        help?.let { Body(it, size = 13f, color = Kn.muted) }
    }
}

@Composable
private fun colors() = OutlinedTextFieldDefaults.colors(focusedBorderColor = Kn.spectre, unfocusedBorderColor = Kn.line, focusedLabelColor = Kn.spectre, cursorColor = Kn.spectre)

// MARK: - Réglages d'un ordinateur

/** Les six rubriques des réglages d'un ordinateur, dans l'ordre de docs/link-ui.md. */
enum class Rubric(val title: Int, val icon: ImageVector) {
    PICTURE(R.string.settings_image, KnIcons.screen),
    SOUND(R.string.settings_sound, KnIcons.sound),
    CONTROLS(R.string.settings_controls, KnIcons.gamepad),
    NETWORK(R.string.settings_network, KnIcons.network),
    STATS(R.string.settings_stats, KnIcons.pulse),
    STATION(R.string.settings_station, KnIcons.power),
}

/** La Station a été réinstallée : l'empreinte qu'Admin présente maintenant ([seen] nul : Admin ne répond pas). */
data class FingerprintCheck(val seen: String?, val reading: Boolean = false)

/** Tout ce que les réglages d'un ordinateur montrent. */
data class HostSettingsState(
    val host: Host,
    val status: HostStatus,
    val screen: Screen,
    val decoders: Decoders,
    /** Adresse d'Admin, `https://adresse:port/` (lien, QR code). */
    val adminUrl: String,
    val station: StationTask? = null,
    val fingerprint: FingerprintCheck? = null,
    /** L'instant présent, pour « hier » (fixé dans les captures). */
    val now: Long = System.currentTimeMillis(),
    /** L'appareil a un vibreur (retour haptique de la manette à l'écran). */
    val vibrator: Boolean = true,
    /** L'ordinateur est une Station Mac (`keymap::station_is_mac` du cœur) : « Ctrl agit comme ⌘ » dans Commandes. */
    val mac: Boolean = false,
    /** L'interrupteur « HDR » de Réglages › Image (absent sur un écran SDR). */
    val hdr: HdrState = HdrState.HIDDEN,
    /** PyroWave dans « Format vidéo » (absent avec une Station d'avant PyroWave), docs/link-ui.md, « PyroWave ». */
    val pyrowave: PyroWaveChoice = PyroWaveChoice.HIDDEN,
    /** L'appareil a un micro : l'interrupteur « Micro » de Réglages › Son (absent au téléviseur). */
    val microphone: Boolean = false,
)

/** Ce que les réglages d'un ordinateur demandent à l'app. */
class HostSettingsActions(
    val update: ((HostSettings) -> HostSettings) -> Unit,
    val saveAccount: (user: String, password: String) -> Unit,
    val saveMac: (String?) -> Unit,
    val openAdmin: () -> Unit,
    val station: (StationAction, Boolean) -> Unit,
    val stationDismiss: () -> Unit,
    val trustFingerprint: (String) -> Unit,
    val remove: () -> Unit,
    val back: () -> Unit,
    /**
     * Choisir un profil (le profil Auto sans test ouvre le panneau du test, docs/link-ui.md) ; nul : le profil est
     * appliqué tel quel ([HostSettings.apply]).
     */
    val pickProfile: ((Profile) -> Unit)? = null,
    /** « Refaire le test » du profil Auto (carte « Débit »). */
    val retest: () -> Unit = {},
) {
    fun pick(p: Profile) = pickProfile?.invoke(p) ?: update { it.apply(p) }
}

/** Réglages d'un ordinateur, branchés sur l'app. */
@Composable
fun HostSettingsScreen(model: AppModel, hostId: String, onBack: () -> Unit, onRemoved: () -> Unit) {
    val app = KyberNowApp.instance
    val context = LocalContext.current
    val hosts by model.hosts.collectAsState()
    val status by model.status.collectAsState()
    val tasks by model.station.collectAsState()
    val host = hosts.firstOrNull { it.id == hostId } ?: return
    val st = status[hostId] ?: HostStatus()
    val screen = remember { Screen.of(context) }
    val hdrScreen = rememberHdrScreen()
    val hdr = remember(host, st.info, hdrScreen) { Hdr.state(host, st.info, app.decoders, hdrScreen) }
    val vibrator = remember { fr.leslignesclaires.kybernow.session.Haptics.available(context) }
    // Écrite par le cœur : une IPv6 prend ses crochets (TRANS-36), sans ouvrir de connexion pour si peu.
    val adminUrl = remember(host.address, host.port) { Native.adminUrl(host.address, host.port) }
    // Certificat changé : l'empreinte présentée maintenant, à comparer à celle d'Admin.
    var check by remember { mutableStateOf<FingerprintCheck?>(null) }
    LaunchedEffect(st.certificateChanged, host.fingerprint) {
        check = if (st.certificateChanged) {
            check = FingerprintCheck(null, reading = true)
            FingerprintCheck(model.seenFingerprint(hostId))
        } else null
    }
    val actions = HostSettingsActions(
        update = { f -> app.hosts.update(hostId) { it.copy(settings = f(it.settings)) } },
        saveAccount = { user, password ->
            app.hosts.update(hostId) { it.copy(user = user) }
            if (password.isNotEmpty()) app.hosts.setPassword(hostId, password)
            model.retry(hostId)
        },
        saveMac = { mac -> app.hosts.update(hostId) { it.copy(mac = mac) } },
        openAdmin = { runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(adminUrl))) } },
        station = { a, force -> model.station(hostId, a, force) },
        stationDismiss = { model.stationDismiss(hostId) },
        trustFingerprint = { fp -> model.trustFingerprint(hostId, fp) },
        remove = { model.remove(hostId); onRemoved() },
        back = onBack,
        pickProfile = { p -> model.pickProfile(hostId, p) },
        retest = { model.openAutoTest(hostId) },
    )
    val start = when {
        st.certificateChanged -> Rubric.STATS
        st.accountRefused -> Rubric.STATION
        else -> Rubric.PICTURE
    }
    val mac = remember(host.os) { Native.stationIsMac(host.os ?: "") }
    val pyrowave = PyroWaveChoice.of(host, PyroWave.decodes, PyroWave.wired(context), st.away)
    HostSettingsContent(HostSettingsState(host, st, screen, app.decoders, adminUrl, tasks[hostId], check, vibrator = vibrator, mac = mac, hdr = hdr, pyrowave = pyrowave, microphone = app.hasMicrophone), actions, start)
}

/**
 * Réglages d'un ordinateur (docs/link-ui.md) : « Réglages de {nom} », le profil en tête, puis
 * Image, Son, Commandes, Réseau, Statistiques, Station. Au téléviseur et à la tablette, les
 * rubriques en colonne à gauche (le focus en choisit une) et leur contenu à droite ; au
 * téléphone, une page qui défile, rubrique après rubrique. [only] : une seule rubrique au
 * téléphone (captures).
 */
@Composable
fun HostSettingsContent(state: HostSettingsState, actions: HostSettingsActions, start: Rubric = Rubric.PICTURE, only: Rubric? = null) {
    if (LocalForm.current == FormFactor.PHONE) PhoneSettings(state, actions, only) else PaneSettings(state, actions, start)
}

@Composable
private fun PhoneSettings(state: HostSettingsState, actions: HostSettingsActions, only: Rubric?) {
    val s = LocalScale.current
    Box(Modifier.fillMaxSize().background(Kn.ink).statusBarsPadding().navigationBarsPadding()) {
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(s.dp(20f)),
            verticalArrangement = Arrangement.spacedBy(s.dp(12f)),
        ) {
            Header(settingsTitle(state.host.name), actions.back)
            if (only == null) {
                Section(stringResource(R.string.settings_profile))
                ProfileRow(state.host.settings, actions)
            }
            Rubric.entries.filter { only == null || it == only }.forEach { r ->
                Section(stringResource(r.title))
                RubricContent(r, state, actions)
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun PaneSettings(state: HostSettingsState, actions: HostSettingsActions, start: Rubric) {
    val s = LocalScale.current
    var rubric by remember { mutableStateOf(start) }
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { if (s.tv) runCatching { first.requestFocus() } }
    Box(Modifier.fillMaxSize().background(Kn.ink).statusBarsPadding().navigationBarsPadding()) {
        Column(
            Modifier.fillMaxSize().padding(horizontal = s.dp(if (s.tv) 48f else 32f), vertical = s.dp(if (s.tv) 28f else 24f)),
            verticalArrangement = Arrangement.spacedBy(s.dp(14f)),
        ) {
            Header(settingsTitle(state.host.name), actions.back)
            ProfileBar(state.host.settings, actions)
            Row(Modifier.weight(1f).fillMaxWidth()) {
                Column(Modifier.width(s.dp(if (s.tv) 230f else 220f)), verticalArrangement = Arrangement.spacedBy(s.dp(6f))) {
                    Rubric.entries.forEach { r ->
                        val selected = r == rubric
                        FocusCard(
                            { rubric = r },
                            Modifier.fillMaxWidth().then(if (selected) Modifier.focusRequester(first) else Modifier)
                                .onFocusChanged { if (it.isFocused && s.tv) rubric = r },
                            shape = RoundedCornerShape(12.dp),
                        ) {
                            Row(
                                Modifier.fillMaxWidth().background(if (selected) Kn.spectre.copy(alpha = 0.16f) else Kn.panel.copy(alpha = 0.5f))
                                    .padding(horizontal = s.dp(14f), vertical = s.dp(10f)),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                KnIcon(r.icon, tint = if (selected) Kn.spectre else Kn.frost2, size = 18f)
                                Spacer(Modifier.width(s.dp(12f)))
                                Body(stringResource(r.title), size = 15f, weight = if (selected) 600 else 400, color = if (selected) Kn.frost else Kn.frost2)
                            }
                        }
                    }
                }
                Spacer(Modifier.width(s.dp(24f)))
                Column(
                    Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(bottom = s.dp(12f)),
                    verticalArrangement = Arrangement.spacedBy(s.dp(12f)),
                ) {
                    RubricContent(rubric, state, actions)
                }
            }
        }
    }
}

/** Le profil (Jeu, Bureau, Max ; « Personnalisé » quand les réglages s'en écartent), au téléphone. */
@Composable
private fun ProfileRow(set: HostSettings, actions: HostSettingsActions) {
    val options: List<Pair<Profile?, String>> = Profile.entries.map { it to profileLabel(it) } +
        if (set.custom) listOf<Pair<Profile?, String>>(null to stringResource(R.string.profile_custom)) else emptyList()
    ChoiceRow(stringResource(R.string.settings_profile), profileHelp(set), options, if (set.custom) null else set.profile) { p ->
        p?.let { actions.pick(it) }
    }
}

/** Le profil en une ligne, au-dessus des rubriques (téléviseur, tablette). */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ProfileBar(set: HostSettings, actions: HostSettingsActions) {
    val s = LocalScale.current
    FlowRow(
        horizontalArrangement = Arrangement.spacedBy(s.dp(10f)),
        verticalArrangement = Arrangement.spacedBy(s.dp(8f)),
        itemVerticalAlignment = Alignment.CenterVertically,
    ) {
        Eyebrow(stringResource(R.string.settings_profile), color = Kn.spectre, modifier = Modifier.padding(end = s.dp(4f)))
        Profile.entries.forEach { p -> GlassButton(profileLabel(p), { actions.pick(p) }, selected = !set.custom && set.profile == p, leading = profileIcon(p)) }
        if (set.custom) GlassButton(stringResource(R.string.profile_custom), {}, selected = true)
        Body(profileHelp(set), size = 14f, color = Kn.muted, modifier = Modifier.padding(start = s.dp(6f)))
    }
}

@Composable
private fun RubricContent(r: Rubric, state: HostSettingsState, actions: HostSettingsActions) {
    when (r) {
        Rubric.PICTURE -> PictureRubric(state, actions)
        Rubric.SOUND -> SoundRubric(state, actions)
        Rubric.CONTROLS -> ControlsRubric(state, actions)
        Rubric.NETWORK -> NetworkRubric(state, actions)
        Rubric.STATS -> StatsRubric(state, actions)
        Rubric.STATION -> StationRubric(state, actions)
    }
}

@Composable
private fun PictureRubric(state: HostSettingsState, actions: HostSettingsActions) {
    val set = state.host.settings
    val tv = LocalForm.current == FormFactor.TV
    val screen = state.screen
    val d = state.decoders
    val auto = stringResource(R.string.settings_auto)
    ChoiceRow(
        stringResource(R.string.settings_resolution), null,
        listOf(0 to stringResource(R.string.settings_like_screen), 2160 to "4K", 1440 to "1440p", 1080 to "1080p", 720 to "720p"), set.resolution,
    ) { v -> actions.update { it.copy(resolution = v) } }
    val refreshes = listOf(0) + screen.modes.map { it.refresh }.filter { it >= 30 }.distinct().sortedDescending()
    ChoiceRow(
        stringResource(R.string.settings_refresh), stringResource(R.string.settings_refresh_help, screen.bestRefresh(1920, 1080), screen.bestRefresh(screen.current.width, screen.current.height)),
        refreshes.map { it to (if (it == 0) auto else "$it Hz") }, set.refresh,
    ) { v -> actions.update { it.copy(refresh = v) } }
    SwitchRow(
        stringResource(R.string.settings_virtual_display),
        stringResource(if (state.host.virtualDisplay) R.string.settings_virtual_display_help else R.string.settings_virtual_display_none),
        set.virtualDisplay && state.host.virtualDisplay, enabled = state.host.virtualDisplay,
    ) { v -> actions.update { it.copy(virtualDisplay = v) } }
    // PyroWave (docs/link-ui.md, « PyroWave ») : seulement quand l'ordinateur l'annonce ; inactif avec sa raison ;
    // choisi hors câble, l'avertissement Wi-Fi ou relais sous le choix.
    val pw = state.pyrowave
    val pyroChosen = set.codec == "pyrowave" && pw.usable
    // « Auto » prend PyroWave par câble pour Max, et pour le profil Auto quand le test l'a choisi (docs/profil-auto.md).
    val pyroAuto = set.codec == "auto" && pw.usable && pw.link == PyroWaveLink.CABLE &&
        (set.profile == Profile.MAX || (set.profile == Profile.AUTO && AutoProfile.codec(set.autoResult) == "pyrowave"))
    ChoiceRow(
        stringResource(R.string.settings_codec), codecHelp(set, pw, state.host.name),
        listOfNotNull(
            "auto" to auto, if (d.hevc != null) "hevc" to "HEVC" else null, "h264" to "H.264", if (d.av1 != null && state.host.av1) "av1" to "AV1" else null,
            if (pw.shown) "pyrowave" to "PyroWave" else null,
        ),
        set.codec,
        disabled = if (pw.usable) emptySet() else setOf("pyrowave"),
        below = if (pyroChosen && pw.link != PyroWaveLink.CABLE) ({ PyroWarning(pw.link) }) else null,
    ) { v ->
        // Un choix à la main : ce que l'appareil avait retenu de ses décodeurs ne s'impose plus.
        if (v != set.codec) runCatching { fr.leslignesclaires.kybernow.core.Native.decoderForget() }
        // PyroWave quitté : un débit réglé à la main pour lui ramené à celui de HEVC (`limits::mbps_after_pyrowave`).
        actions.update {
            val leaving = it.codec == "pyrowave" && v != "pyrowave" && it.mbps > 0
            it.copy(codec = v, mbps = if (leaving) it.mbps.coerceAtMost(Core.values().hevcAfterPyroWaveMbps) else it.mbps)
        }
    }
    ChoiceRow(
        stringResource(R.string.settings_bitrate), stringResource(R.string.settings_bitrate_help),
        listOf(0 to auto) + manualBitrates(pyroChosen).map { it to stringResource(R.string.settings_mbps, it) }, set.mbps,
    ) { v -> actions.update { it.copy(mbps = v) } }
    // Carte « Débit » (docs/link-ui.md, « Profil Auto et débit adaptatif ») : sous le débit, profil Auto, le test qui
    // l'a choisi et « Refaire le test » ; puis « Débit adaptatif », à part du profil (jamais « Personnalisé »), avec
    // l'aide de PyroWave en plus quand PyroWave est pris.
    if (set.profile == Profile.AUTO && !set.custom) {
        autoChosenBy(set)?.let { Body(it, size = 13f, color = Kn.muted) }
        LinkButton(stringResource(R.string.autotest_again), actions.retest)
    }
    val adaptiveHelp = stringResource(R.string.settings_adaptive_help)
    SwitchRow(
        stringResource(R.string.settings_adaptive),
        if (pyroChosen || pyroAuto) adaptiveHelp + " " + stringResource(R.string.settings_adaptive_pyrowave) else adaptiveHelp,
        set.adaptive,
    ) { v -> actions.update { it.copy(adaptive = v) } }
    // Le 4:4:4 vient du profil (Bureau, Max) quand l'appareil le décode : pas de choix à faire ici. Le HDR allumé
    // l'éteint (le HDR n'existe qu'en 4:2:0) : la rangée s'estompe et le dit.
    val hdrOn = state.hdr.on(set.hdr)
    InfoRow(
        stringResource(R.string.settings_444), stringResource(if (d.hevc444) R.string.settings_444_yes else R.string.settings_444_no),
        stringResource(if (hdrOn) R.string.settings_444_hdr else if (pyroChosen || pyroAuto) R.string.pyrowave_444_help else R.string.settings_444_help), enabled = !hdrOn,
    )
    // HDR : seulement sur un écran HDR ; à part du profil (jamais « Personnalisé ») ; inactif avec la raison du cœur.
    if (state.hdr.shown) {
        SwitchRow(stringResource(R.string.hdr), hdrHelp(state.hdr, settings = true), hdrOn, enabled = state.hdr.available) { v ->
            actions.update { it.copy(hdr = v) }
        }
    }
    InfoRow(stringResource(R.string.settings_frame_display), stringResource(R.string.settings_frame_immediate), stringResource(R.string.settings_frame_display_help))
    // Au téléviseur seulement : la sortie HDMI change de mode. Le téléphone et la tablette prennent
    // déjà la fréquence de la session à leur définition (SessionActivity.applyDisplay).
    if (tv) {
        SwitchRow(stringResource(R.string.settings_match_display), stringResource(R.string.settings_match_display_help), set.matchDisplay) { v -> actions.update { it.copy(matchDisplay = v) } }
    }
    if (tv || screen.minimalPostProcessing) {
        SwitchRow(
            stringResource(R.string.settings_game_mode),
            stringResource(if (screen.minimalPostProcessing) R.string.settings_game_mode_help else R.string.settings_game_mode_unsupported),
            set.gameMode && screen.minimalPostProcessing, enabled = screen.minimalPostProcessing,
        ) { v -> actions.update { it.copy(gameMode = v) } }
    }
}

/** L'aide de « Format vidéo » : celle de PyroWave quand il compte (choisi, ou « Auto » qui peut le prendre), la raison d'une valeur inactive. */
@Composable
private fun codecHelp(set: HostSettings, pw: PyroWaveChoice, name: String): String {
    val codec = set.codec
    val reason = when (pw.block) {
        PyroWaveBlock.NOT_OFFERED -> stringResource(R.string.pyrowave_not_offered, name)
        PyroWaveBlock.NO_DECODER -> stringResource(R.string.pyrowave_no_decoder)
        null -> null
    }
    val help = when {
        codec == "pyrowave" && pw.usable -> stringResource(R.string.pyrowave_help_chosen)
        // Par câble, Jeu et Bureau restent en HEVC : seuls Max et Auto prennent PyroWave.
        codec == "auto" && pw.usable && pw.link == PyroWaveLink.CABLE && (set.profile == Profile.GAME || set.profile == Profile.DESKTOP) ->
            stringResource(R.string.pyrowave_help_auto_profile)
        // Le profil Auto suit son test : PyroWave par câble seulement s'il l'a choisi.
        codec == "auto" && set.profile == Profile.AUTO && AutoProfile.codec(set.autoResult) != "pyrowave" -> stringResource(R.string.settings_codec_help)
        codec == "auto" && pw.usable && pw.link == PyroWaveLink.CABLE -> stringResource(R.string.pyrowave_help_auto_wired)
        codec == "auto" && pw.usable -> stringResource(R.string.pyrowave_help_auto_wifi)
        else -> stringResource(R.string.settings_codec_help)
    }
    return if (reason != null) "$help $reason" else help
}

/** L'avertissement ambre sous le choix : PyroWave en Wi-Fi, ou hors de chez vous (par le relais). */
@Composable
private fun PyroWarning(link: PyroWaveLink) {
    val s = LocalScale.current
    Row(
        Modifier.fillMaxWidth().background(androidx.compose.ui.graphics.Color(0xFF1E1A12), RoundedCornerShape(10.dp))
            .border(1.dp, androidx.compose.ui.graphics.Color(0xFF4A3A1E), RoundedCornerShape(10.dp)).padding(s.dp(12f)),
        verticalAlignment = Alignment.Top,
    ) {
        KnIcon(KnIcons.warning, tint = Kn.warn, size = 16f)
        Spacer(Modifier.width(s.dp(10f)))
        Body(
            stringResource(if (link == PyroWaveLink.RELAY) R.string.pyrowave_warn_relay else R.string.pyrowave_warn_wifi),
            size = 13f, color = androidx.compose.ui.graphics.Color(0xFFEAD7A8),
        )
    }
}

@Composable
private fun SoundRubric(state: HostSettingsState, actions: HostSettingsActions) {
    ChoiceRow(
        stringResource(R.string.settings_sound), stringResource(R.string.settings_sound_help),
        listOf(
            "auto" to stringResource(R.string.settings_auto), "stereo" to stringResource(R.string.audio_stereo), "5.1" to "5.1", "7.1" to "7.1",
            "computer" to stringResource(R.string.settings_sound_computer),
        ),
        state.host.settings.audio,
    ) { v -> actions.update { it.copy(audio = v) } }
    // « Micro » (docs/link-ui.md, « Micro ») : le même interrupteur que celui de la session, retenu pour cet ordinateur.
    // L'autorisation du système se demande au premier départ d'une session micro allumé.
    if (state.microphone) {
        SwitchRow(stringResource(R.string.mic), stringResource(R.string.settings_mic_help), state.host.settings.microphone) { v -> actions.update { it.copy(microphone = v) } }
    }
}

@Composable
private fun ControlsRubric(state: HostSettingsState, actions: HostSettingsActions) {
    val set = state.host.settings
    val tv = LocalForm.current == FormFactor.TV
    ChoiceRow(
        stringResource(R.string.settings_gamepad_seen), stringResource(R.string.settings_gamepad_seen_help),
        listOf(true to "Xbox 360", false to stringResource(R.string.settings_gamepad_faithful)), set.xbox360,
    ) { v -> actions.update { it.copy(xbox360 = v) } }
    SwitchRow(stringResource(R.string.settings_combo), stringResource(R.string.settings_combo_help), set.combo) { v -> actions.update { it.copy(combo = v) } }
    if (tv) SwitchRow(stringResource(R.string.settings_back_menu), stringResource(R.string.settings_back_menu_help), set.backOpensMenu) { v -> actions.update { it.copy(backOpensMenu = v) } }
    ChoiceRow(
        stringResource(R.string.settings_guide), stringResource(R.string.settings_guide_help),
        listOf("game" to stringResource(R.string.settings_guide_game), "long" to stringResource(R.string.settings_guide_long), "system" to stringResource(R.string.settings_guide_system)), set.guide,
    ) { v -> actions.update { it.copy(guide = v) } }
    ChoiceRow(
        stringResource(R.string.settings_mouse), stringResource(R.string.settings_mouse_help),
        listOf(0 to stringResource(R.string.settings_auto), 1 to stringResource(R.string.mouse_desktop), 2 to stringResource(R.string.mouse_game)), set.mouse,
    ) { v -> actions.update { it.copy(mouse = v) } }
    // « Stylet : Pression / Souris » (docs/link-ui.md, « Stylet »), sous la souris : montré même sans stylet branché ; les
    // textes du cœur, le choix retenu pour cet ordinateur (et synchronisé).
    val pen = remember { Core.penTexts() }
    if (pen.choices.isNotEmpty()) {
        ChoiceRow(pen.title, pen.help.takeIf { it.isNotEmpty() }, pen.choices, set.pen) { v -> actions.update { it.copy(pen = v) } }
    }
    // Face à une Station Mac seulement (docs/link-ui.md) : un clavier de PC tape les raccourcis du Mac avec Ctrl.
    if (state.mac) {
        SwitchRow(stringResource(R.string.settings_ctrl_command), stringResource(R.string.settings_ctrl_command_help), set.ctrlCommand ?: true) { v ->
            actions.update { it.copy(ctrlCommand = v) }
        }
    }
    if (!tv) {
        ChoiceRow(
            stringResource(R.string.settings_touch), null,
            listOf(false to stringResource(R.string.touch_trackpad), true to stringResource(R.string.touch_direct)), set.directTouch,
        ) { v -> actions.update { it.copy(directTouch = v) } }
        SwitchRow(stringResource(R.string.settings_auto_keyboard), stringResource(R.string.settings_auto_keyboard_help), set.autoKeyboard) { v ->
            actions.update { it.copy(autoKeyboard = v) }
        }
        // Le presse-papiers ne passe pas au téléviseur (SessionActivity.start).
        SwitchRow(stringResource(R.string.settings_clipboard), stringResource(R.string.settings_clipboard_help), set.clipboard) { v -> actions.update { it.copy(clipboard = v) } }
        // La caméra de l'appareil (docs/webcam.md) : une fois que l'ordinateur l'a proposée.
        if (set.cameraSeen) {
            ChoiceRow(
                stringResource(R.string.camera_resolution), stringResource(R.string.camera_resolution_help),
                listOf(false to "720p", true to "1080p"), set.camera1080,
            ) { v -> actions.update { it.copy(camera1080 = v) } }
        }
        OnScreenPadRows(state, actions)
    }
}

/** La manette à l'écran (téléphone, tablette ; docs/link-ui.md) : affichée, disposition, taille, opacité, retour haptique. */
@Composable
private fun OnScreenPadRows(state: HostSettingsState, actions: HostSettingsActions) {
    val set = state.host.settings
    SwitchRow(stringResource(R.string.pad_on_screen), stringResource(R.string.pad_on_screen_help), set.onScreenPad) { v -> actions.update { it.copy(onScreenPad = v) } }
    ChoiceRow(
        stringResource(R.string.pad_layout), null,
        listOf("full" to stringResource(R.string.pad_layout_full), "simple" to stringResource(R.string.pad_layout_simple)), set.padLayout,
    ) { v -> actions.update { it.copy(padLayout = v) } }
    ChoiceRow(
        stringResource(R.string.pad_size), null,
        listOf(0 to stringResource(R.string.pad_size_small), 1 to stringResource(R.string.pad_size_medium), 2 to stringResource(R.string.pad_size_large)), set.padSize,
    ) { v -> actions.update { it.copy(padSize = v) } }
    ChoiceRow(
        stringResource(R.string.pad_opacity), null,
        HostSettings.PAD_OPACITIES.map { it to stringResource(R.string.settings_percent, it) }, set.padOpacity,
    ) { v -> actions.update { it.copy(padOpacity = v) } }
    if (state.vibrator) {
        ChoiceRow(
            stringResource(R.string.pad_haptics), null,
            listOf(
                0 to stringResource(R.string.pad_haptics_off), 1 to stringResource(R.string.pad_haptics_light),
                2 to stringResource(R.string.pad_haptics_medium), 3 to stringResource(R.string.pad_haptics_strong),
            ),
            set.padHaptics,
        ) { v -> actions.update { it.copy(padHaptics = v) } }
    } else {
        // Sans vibreur, pas de réglage : une ligne le dit, seul le retour visuel reste.
        val s = LocalScale.current
        Column(Modifier.panel().fillMaxWidth().padding(s.dp(16f)), verticalArrangement = Arrangement.spacedBy(s.dp(4f))) {
            Body(stringResource(R.string.pad_haptics), size = 16f, color = Kn.frost2)
            Body(stringResource(R.string.pad_haptics_none), size = 13f, color = Kn.muted)
        }
    }
}

@Composable
private fun NetworkRubric(state: HostSettingsState, actions: HostSettingsActions) {
    val set = state.host.settings
    ChoiceRow(
        stringResource(R.string.settings_transport), stringResource(R.string.settings_transport_help),
        listOf(false to stringResource(R.string.settings_transport_fast), true to stringResource(R.string.settings_transport_reliable)), set.reliable,
    ) { v -> actions.update { it.withTransport(v) } }
    SwitchRow(stringResource(R.string.settings_reconnect), null, set.reconnect) { v -> actions.update { it.copy(reconnect = v) } }
    WakeRow(state.host, actions)
}

/**
 * « Réveil par le réseau » : « Prêt » et l'adresse MAC apprise d'Admin, ou « Pas encore
 * d'adresse » ; en réglage avancé, une adresse MAC saisie à la main (Station d'avant la 0.5.0).
 */
@Composable
private fun WakeRow(host: Host, actions: HostSettingsActions) {
    val s = LocalScale.current
    var mac by remember(host.id) { mutableStateOf(host.mac ?: "") }
    var manual by remember(host.id) { mutableStateOf(host.mac != null) }
    var macInvalid by remember(host.id) { mutableStateOf(false) }
    val target = host.wakeTargets.firstOrNull()
    Column(Modifier.panel().fillMaxWidth().padding(s.dp(16f)), verticalArrangement = Arrangement.spacedBy(s.dp(10f))) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Body(stringResource(R.string.settings_wake), Modifier.weight(1f), size = 16f)
            if (target != null) Body(stringResource(R.string.settings_wake_ready), size = 15f, color = Kn.spectre, weight = 600)
        }
        if (target != null) Mono(target.mac.uppercase(), size = 13f, color = Kn.frost)
        else Body(stringResource(R.string.settings_wake_none), size = 14f, color = Kn.frost2)
        Body(stringResource(R.string.settings_wake_help), size = 13f, color = Kn.muted)
        if (!manual) {
            GlassButton(stringResource(R.string.settings_mac_enter), { manual = true })
        } else {
            Body(stringResource(R.string.settings_mac_help), size = 13f, color = Kn.muted)
            OutlinedTextField(mac, { mac = it.uppercase(); macInvalid = false }, label = { Text(stringResource(R.string.settings_mac)) }, singleLine = true, modifier = Modifier.fillMaxWidth(), colors = colors())
            if (macInvalid) Body(stringResource(R.string.settings_mac_invalid), size = 13f, color = Kn.warn)
            GlassButton(stringResource(R.string.add_save), {
                // Vide : l'adresse saisie est retirée. Sinon, lue par le cœur : une adresse qui ne vaut rien n'est pas
                // gardée (« Prêt » promettait un réveil qui n'envoyait rien, AND-21).
                if (mac.isBlank()) actions.saveMac(null)
                else {
                    val parsed = Native.wakeParseMac(mac)
                    if (parsed == null) macInvalid = true else { mac = parsed; actions.saveMac(parsed) }
                }
            })
        }
    }
}

// MARK: - Statistiques

@Composable
private fun StatsRubric(state: HostSettingsState, actions: HostSettingsActions) {
    val s = LocalScale.current
    val host = state.host
    state.host.last?.let { LastSessionCard(it, state.now) } ?: Column(Modifier.panel().fillMaxWidth().padding(s.dp(18f)), verticalArrangement = Arrangement.spacedBy(s.dp(8f))) {
        Eyebrow(stringResource(R.string.last_title))
        Body(stringResource(R.string.last_none), size = 15f, color = Kn.frost2)
    }
    Spacer(Modifier.height(s.dp(4f)))
    Eyebrow(stringResource(R.string.computer_title), color = Kn.spectre)
    val info = state.status.info
    Column(Modifier.panel().fillMaxWidth().padding(horizontal = s.dp(18f), vertical = s.dp(8f))) {
        Fact(stringResource(R.string.computer_system), info?.os?.takeIf { it.isNotBlank() } ?: host.os ?: "—")
        Fact(stringResource(R.string.computer_gpu), info?.gpu ?: host.gpu ?: "—")
        Fact(stringResource(R.string.computer_address), "${host.address}:${host.port}", mono = true)
        Fact(stringResource(R.string.computer_fingerprint), Core.shortFingerprint(host.fingerprint).ifEmpty { "—" }, mono = true)
    }
    if (state.status.certificateChanged) FingerprintPanel(state.fingerprint, actions)
}

/**
 * Les débits proposés à la main (docs/link-ui.md, « Débit ») : des paliers jusqu'à 300 Mbit/s, puis, en PyroWave,
 * jusqu'à la borne du cœur (`manual_mbps`, 2 500) ; aucun au-delà de la borne du format.
 */
internal fun manualBitrates(pyrowave: Boolean): List<Int> {
    val v = Core.values()
    val max = if (pyrowave) v.manualMbpsMaxPyroWave else v.manualMbpsMax
    val stops = listOf(20, 40, 60, 90, 150, 300) + if (pyrowave) listOf(500, 1000, 1500, 2000, 2500) else emptyList()
    return if (max > 0) stops.filter { it <= max } else stops.filter { it <= 300 }
}

@Composable
private fun Fact(label: String, value: String, mono: Boolean = false) {
    val s = LocalScale.current
    Row(Modifier.fillMaxWidth().padding(vertical = s.dp(8f))) {
        Body(label, Modifier.weight(0.38f), size = 14f, color = Kn.muted)
        // Une adresse reste entière ; une empreinte, elle, prend plusieurs lignes.
        if (mono) Mono(value, Modifier.weight(0.62f), size = 13f, color = Kn.frost, fit = value.length < 30)
        else Body(value, Modifier.weight(0.62f), size = 15f)
    }
}

/** La Station a été réinstallée : la nouvelle empreinte, à comparer à celle d'Admin avant de l'épingler. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun FingerprintPanel(check: FingerprintCheck?, actions: HostSettingsActions) {
    val s = LocalScale.current
    var refused by remember { mutableStateOf(false) }
    Column(
        Modifier.panel().border(BorderStroke(1.dp, Kn.warn.copy(alpha = 0.5f)), RoundedCornerShape(18.dp)).fillMaxWidth().padding(s.dp(16f)),
        verticalArrangement = Arrangement.spacedBy(s.dp(10f)),
    ) {
        Body(stringResource(R.string.computer_fingerprint_help), size = 14f, color = Kn.warn)
        val seen = check?.seen
        when {
            check == null || check.reading -> Body(stringResource(R.string.computer_fingerprint_reading), size = 13f, color = Kn.muted)
            seen == null -> Body(stringResource(R.string.computer_fingerprint_unreachable), size = 13f, color = Kn.muted)
            else -> {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Body(stringResource(R.string.computer_fingerprint_new), Modifier.weight(0.38f), size = 14f, color = Kn.muted)
                    Mono(Core.shortFingerprint(seen), Modifier.weight(0.62f), size = 15f, color = Kn.frost, weight = 500)
                }
                if (!refused) {
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(s.dp(8f)), verticalArrangement = Arrangement.spacedBy(s.dp(8f))) {
                        GlassButton(stringResource(R.string.add_verify_same), { actions.trustFingerprint(seen) }, selected = true)
                        GlassButton(stringResource(R.string.add_verify_different), { refused = true })
                    }
                }
            }
        }
    }
}

// MARK: - Station

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun StationRubric(state: HostSettingsState, actions: HostSettingsActions) {
    val s = LocalScale.current
    val tv = LocalForm.current == FormFactor.TV
    val st = state.status
    val info = st.info
    val station = info?.station
    val update = station?.update
    val task = state.station
    // Ce que la Station dit d'elle-même : un redémarrage ou une installation en cours (demandés
    // d'ici ou d'ailleurs).
    val working = task as? StationTask.Working
        ?: if (station?.restarting == true) StationTask.Working(StationAction.RESTART, null)
        else if (update?.installing == true) StationTask.Working(StationAction.UPDATE, update.version) else null
    val busy = working != null || task is StationTask.Confirm

    // Version, et ce qui est disponible.
    Column(Modifier.panel().fillMaxWidth().padding(s.dp(16f)), verticalArrangement = Arrangement.spacedBy(s.dp(4f))) {
        val version = station?.version?.takeIf { it.isNotEmpty() } ?: info?.adminVersion
        Body(if (version != null) stringResource(R.string.station_version, version) else "KyberNow Station", size = 16f)
        val (line, color) = when {
            st.online == null -> stringResource(R.string.home_searching) to Kn.muted
            st.away -> stringResource(R.string.home_away) to Kn.muted
            info == null -> stringResource(R.string.home_offline) to Kn.muted
            station == null -> stringResource(R.string.station_too_old) to Kn.muted
            update?.available == true && update.version != null -> stringResource(R.string.station_available, update.version) to Kn.spectre
            else -> stringResource(R.string.station_up_to_date) to Kn.muted
        }
        Body(line, size = 13f, color = color)
    }

    // Où en est ce qui a été demandé.
    when {
        working != null -> StatusPanel {
            Spinner(20f)
            Spacer(Modifier.width(s.dp(12f)))
            Body(stringResource(if (working.action == StationAction.RESTART) R.string.station_restarting else R.string.station_updating), size = 15f)
        }
        task is StationTask.Done -> StatusPanel {
            KnIcon(KnIcons.check, tint = Kn.spectre, size = 20f)
            Spacer(Modifier.width(s.dp(12f)))
            Body(
                if (task.action == StationAction.RESTART) stringResource(R.string.station_restarted)
                else stringResource(R.string.station_updated, task.version ?: station?.version ?: ""),
                size = 15f,
            )
        }
        task is StationTask.Failed -> Column(Modifier.panel().fillMaxWidth().padding(s.dp(16f)), verticalArrangement = Arrangement.spacedBy(s.dp(10f))) {
            // Le même texte dans le bandeau de l'accueil et l'avis (docs/link-ui.md, « Mise à jour des Stations »).
            Body(fr.leslignesclaires.kybernow.ui.stationFailureText(task, update?.version), size = 14f, color = Kn.warn)
            GlassButton(stringResource(R.string.session_close), actions.stationDismiss)
        }
        task is StationTask.Confirm -> {
            val first = remember { FocusRequester() }
            LaunchedEffect(Unit) { if (s.tv) runCatching { first.requestFocus() } }
            Column(
                Modifier.panel().border(BorderStroke(1.dp, Kn.warn.copy(alpha = 0.5f)), RoundedCornerShape(18.dp)).fillMaxWidth().padding(s.dp(16f)),
                verticalArrangement = Arrangement.spacedBy(s.dp(10f)),
            ) {
                Title(task.device?.let { stringResource(R.string.station_in_session, it) } ?: stringResource(R.string.station_in_session_unknown), size = 20f)
                Body(stringResource(if (task.action == StationAction.RESTART) R.string.station_in_session_restart else R.string.station_in_session_update), size = 14f, color = Kn.frost2)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(s.dp(8f)), verticalArrangement = Arrangement.spacedBy(s.dp(8f))) {
                    GlassButton(
                        stringResource(if (task.action == StationAction.RESTART) R.string.station_restart_anyway else R.string.station_update_anyway),
                        { actions.station(task.action, true) }, Modifier.focusRequester(first), selected = true,
                    )
                    GlassButton(stringResource(R.string.cancel), actions.stationDismiss)
                }
            }
        }
    }

    // Admin : un lien au téléphone et à la tablette, un QR code au téléviseur.
    if (tv) {
        Row(Modifier.panel().fillMaxWidth().padding(s.dp(16f)), verticalAlignment = Alignment.CenterVertically) {
            QrCode(state.adminUrl, 132f)
            Spacer(Modifier.width(s.dp(18f)))
            Column(verticalArrangement = Arrangement.spacedBy(s.dp(8f))) {
                Body(stringResource(R.string.station_admin_qr), size = 15f)
                Mono(state.adminUrl, size = 13f, color = Kn.frost)
            }
        }
    } else {
        ActionRow(stringResource(R.string.station_open_admin), stringResource(R.string.station_admin_help), onClick = actions.openAdmin)
    }

    // Par le relais (« Hors de chez vous »), pas d'action lourde : Admin refuse le redémarrage et la mise à jour par le relais
    // (docs/relais.md) ; les actions s'effacent, la raison reste.
    if (st.away) {
        Column(Modifier.panel().fillMaxWidth().padding(s.dp(16f))) {
            Body(stringResource(R.string.station_via_relay), size = 14f, color = Kn.frost2)
        }
    }

    // Redémarrer, mettre à jour : tout appareil ajouté le peut, avec une Station qui le connaît.
    if (station != null && st.online == true && !st.away) {
        ActionRow(stringResource(R.string.station_restart), stringResource(R.string.station_restart_help), enabled = !busy) { actions.station(StationAction.RESTART, false) }
        if (update?.available == true && update.version != null) {
            if (update.installable) {
                ActionRow(stringResource(R.string.station_update), stringResource(R.string.station_update_help, update.version), enabled = !busy) { actions.station(StationAction.UPDATE, false) }
            } else if (update.requiresSetup) {
                Column(Modifier.panel().fillMaxWidth().padding(s.dp(16f))) {
                    Body(stringResource(R.string.station_requires_setup, update.version), size = 14f, color = Kn.frost2)
                }
            }
        }
    }

    // Ajouté par un code : l'indicateur gardé à l'ajout, ou Admin (`account.own_device`) pour ceux d'avant la 0.5.0.
    // Un ordinateur venu d'un compte KyberNow : ni identifiant ni mot de passe, et il part avec le compte (« Se déconnecter »
    // dans les réglages de l'app, ou détaché sur la page du compte), pas d'ici.
    if (!state.host.fromAccount) {
        AccountRow(state.host.copy(paired = state.host.paired || info?.ownDevice == true), st.accountRefused, actions)
        RemoveRow(state.host, actions)
    }
}

/** Un arc qui tourne (attente) ; immobile sans animations sans fin ([LocalMotion], captures). */
@Composable
internal fun Spinner(size: Float) {
    val s = LocalScale.current
    val turn = if (LocalMotion.current) {
        val t = androidx.compose.animation.core.rememberInfiniteTransition(label = "attente")
        t.animateFloat(
            0f, 360f,
            androidx.compose.animation.core.infiniteRepeatable(androidx.compose.animation.core.tween(900, easing = androidx.compose.animation.core.LinearEasing)),
            label = "tour",
        ).value
    } else -90f
    androidx.compose.foundation.Canvas(Modifier.width(s.dp(size)).height(s.dp(size))) {
        val w = 2.dp.toPx()
        drawCircle(Kn.line, style = androidx.compose.ui.graphics.drawscope.Stroke(w), radius = this.size.minDimension / 2 - w)
        drawArc(
            Kn.spectre, startAngle = turn, sweepAngle = 100f, useCenter = false,
            topLeft = androidx.compose.ui.geometry.Offset(w, w),
            size = androidx.compose.ui.geometry.Size(this.size.width - 2 * w, this.size.height - 2 * w),
            style = androidx.compose.ui.graphics.drawscope.Stroke(w, cap = androidx.compose.ui.graphics.StrokeCap.Round),
        )
    }
}

@Composable
private fun StatusPanel(content: @Composable () -> Unit) {
    val s = LocalScale.current
    Row(Modifier.panel().fillMaxWidth().padding(s.dp(16f)), verticalAlignment = Alignment.CenterVertically) { content() }
}

/** Le compte : l'identifiant et le mot de passe d'Admin, ou l'accès propre à cet appareil (ajouté par un code). */
@Composable
private fun AccountRow(host: Host, refused: Boolean, actions: HostSettingsActions) {
    val s = LocalScale.current
    var user by remember(host.id) { mutableStateOf(host.user) }
    var password by remember(host.id) { mutableStateOf("") }
    Column(Modifier.panel().fillMaxWidth().padding(s.dp(16f)), verticalArrangement = Arrangement.spacedBy(s.dp(10f))) {
        // L'identifiant est une donnée (chasse fixe) ; l'accès propre, une phrase. Au téléphone, sous « Compte ».
        val value = @Composable {
            if (host.paired) Body(stringResource(R.string.station_own_access), size = 14f, color = Kn.frost2)
            else Mono(host.user, size = 13f, color = Kn.frost, maxLines = 1)
        }
        if (LocalForm.current == FormFactor.PHONE) {
            Column(verticalArrangement = Arrangement.spacedBy(s.dp(4f))) {
                Body(stringResource(R.string.station_account), size = 16f)
                value()
            }
        } else {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Body(stringResource(R.string.station_account), Modifier.weight(1f), size = 16f)
                value()
            }
        }
        if (refused) Body(stringResource(R.string.home_account_refused), size = 13f, color = Kn.warn)
        if (!host.paired || refused) {
            Body(stringResource(R.string.station_account_help), size = 13f, color = Kn.muted)
            OutlinedTextField(user, { user = it }, label = { Text(stringResource(R.string.add_user)) }, singleLine = true, modifier = Modifier.fillMaxWidth(), colors = colors())
            OutlinedTextField(password, { password = it }, label = { Text(stringResource(R.string.station_new_password)) }, singleLine = true, modifier = Modifier.fillMaxWidth(), visualTransformation = PasswordVisualTransformation(), colors = colors())
            GlassButton(stringResource(R.string.add_save), { actions.saveAccount(user, password); password = "" }, enabled = user.isNotBlank())
        }
    }
}

/** « Retirer cet ordinateur », confirmé. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun RemoveRow(host: Host, actions: HostSettingsActions) {
    val s = LocalScale.current
    var asking by remember(host.id) { mutableStateOf(false) }
    if (!asking) {
        ActionRow(stringResource(R.string.station_remove), null, danger = true) { asking = true }
        return
    }
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { if (s.tv) runCatching { first.requestFocus() } }
    Column(
        Modifier.panel().border(BorderStroke(1.dp, Kn.warn.copy(alpha = 0.5f)), RoundedCornerShape(18.dp)).fillMaxWidth().padding(s.dp(16f)),
        verticalArrangement = Arrangement.spacedBy(s.dp(12f)),
    ) {
        Body(stringResource(R.string.station_remove_confirm, host.name), size = 15f)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(s.dp(8f)), verticalArrangement = Arrangement.spacedBy(s.dp(8f))) {
            GlassButton(stringResource(R.string.station_remove_yes), actions.remove, Modifier.focusRequester(first), leading = { KnIcon(KnIcons.trash, tint = Kn.warn, size = 16f); Spacer(Modifier.width(6.dp)) })
            GlassButton(stringResource(R.string.cancel), { asking = false })
        }
    }
}

// MARK: - Réglages de l'app

/** Tout ce que les réglages de l'app montrent. */
data class AppSettingsState(
    /** `auto`, `fr`, `en`. */
    val language: String,
    val deviceName: String,
    val deviceOs: String,
    val decoders: Decoders,
    val screen: Screen,
    val audio: AudioOutput,
    val update: UpdateState,
    val beta: Boolean,
    val version: String = BuildConfig.VERSION_NAME,
    /** Les comptes KyberNow connectés sur cet appareil (sans leur jeton). */
    val accounts: List<fr.leslignesclaires.kybernow.core.AccountSummary> = emptyList(),
    /** Le retour de la page de connexion s'échange contre le compte : « Connexion au compte… ». */
    val signingIn: Boolean = false,
    /** « Synchroniser les réglages des ordinateurs » (docs/comptes.md) : allumé par défaut, gardé sur l'appareil. */
    val syncSettings: Boolean = true,
    /** Son titre et son aide, du cœur ; nuls : ceux de l'app. */
    val syncTexts: Pair<String, String>? = null,
    /**
     * Micro (docs/link-ui.md, « Micro ») : les micros de l'appareil (`clé` → nom), nul sans micro (téléviseur) ; le
     * choisi ([micDevice], nul : celui du système ; débranché, celui du système s'affiche, le choix reste) ; « Réduire
     * l'écho et le bruit ».
     */
    val mics: List<Pair<String, String>>? = null,
    val micDevice: String? = null,
    val voiceProcessing: Boolean = true,
    /** « Envoyer le journal » : le fichier se prépare (logcat lu), le bouton attend. */
    val journalPreparing: Boolean = false,
    /** « Code de cet appareil : {code} » en bas des comptes (relais privé, docs/relais-prive-et-sso.md, 3) ; nul sans clé. */
    val deviceCode: String? = null,
    /**
     * Raccourcis (docs/link-ui.md, « Raccourcis », Réglages de l'app) : les textes du cœur (nuls sans réponse : pas de
     * rubrique), « Rappel à chaque session » (allumé par défaut) et la liste ouverte par « Voir les raccourcis ».
     */
    val shortcuts: ShortcutTexts? = null,
    val shortcutsReminder: Boolean = true,
    val shortcutSheet: ShortcutSheet? = null,
)

class AppSettingsActions(
    val setLanguage: (String) -> Unit,
    val gamepads: () -> Unit,
    /** Rechercher, télécharger ou installer la mise à jour, selon l'état. */
    val updateAct: () -> Unit,
    val setBeta: (Boolean) -> Unit,
    val back: () -> Unit,
    // Comptes KyberNow (docs/link-ui.md, « Comptes KyberNow »).
    /** « Gérer le compte » : la page du compte, dans le navigateur. */
    val manageAccount: (fr.leslignesclaires.kybernow.core.AccountSummary) -> Unit = {},
    /** « Se déconnecter », confirmé. */
    val signOut: (fr.leslignesclaires.kybernow.core.AccountSummary) -> Unit = {},
    /** « Connecter un compte » (aucun compte) : le relais public. */
    val signIn: () -> Unit = {},
    /** « Ajouter un compte » : le relais d'abord. */
    val addAccount: () -> Unit = {},
    /** « Un autre relais… » (aucun compte) : l'adresse du relais, puis la connexion. */
    val otherRelay: () -> Unit = {},
    /** « Synchroniser les réglages des ordinateurs ». */
    val setSyncSettings: (Boolean) -> Unit = {},
    /** « Revoir l'accueil » : les trois écrans du premier lancement (docs/link-ui.md, « Accueil et compte KyberNow »). */
    val replayWelcome: () -> Unit = {},
    /** Le micro choisi (nul : celui du système). */
    val setMic: (String?) -> Unit = {},
    val setVoiceProcessing: (Boolean) -> Unit = {},
    /** « Envoyer le journal » (À propos) : le fichier texte du journal, à la feuille de partage d'Android ; au téléviseur, par QR code. */
    val sendJournal: () -> Unit = {},
    /** « Voir les raccourcis » : la liste (toute celle de l'app), et sa fermeture. */
    val seeShortcuts: () -> Unit = {},
    val closeShortcuts: () -> Unit = {},
    /** « Rappel à chaque session ». */
    val setShortcutsReminder: (Boolean) -> Unit = {},
)

@Composable
fun AppSettingsScreen(onBack: () -> Unit, onGamepads: () -> Unit, onSignIn: () -> Unit = {}, onAddAccount: () -> Unit = {}, onReplayWelcome: () -> Unit = {}, onOtherRelay: () -> Unit = {}) {
    val app = KyberNowApp.instance
    val context = LocalContext.current
    val stored by app.accounts.accounts.collectAsState()
    val accounts = remember(stored) { stored.map { fr.leslignesclaires.kybernow.core.Accounts.summary(it) } }
    val signingIn by app.accounts.signingIn.collectAsState()
    val syncSettings by app.accounts.settings.enabled.collectAsState()
    val syncTexts = remember { fr.leslignesclaires.kybernow.core.Accounts.syncSettingsTexts() }
    val deviceCode = remember { fr.leslignesclaires.kybernow.core.Accounts.deviceCode() }
    val screen = remember { Screen.of(context) }
    val audio = remember { AudioOutput.current(context) }
    val update by app.updates.state.collectAsState()
    val beta by app.updates.beta.collectAsState()
    val language = AppCompatDelegate.getApplicationLocales().let { if (it.isEmpty) "auto" else it[0]!!.language }
    // Les micros de l'appareil, relus quand on en branche ou débranche un.
    val unnamed = stringResource(R.string.app_settings_mic_unnamed)
    var mics by remember { mutableStateOf(if (app.hasMicrophone) MicInputs.list(context, unnamed) else null) }
    if (app.hasMicrophone) DisposableEffect(context) {
        val am = context.getSystemService(android.media.AudioManager::class.java)
        val cb = object : android.media.AudioDeviceCallback() {
            override fun onAudioDevicesAdded(added: Array<out android.media.AudioDeviceInfo>?) { mics = MicInputs.list(context, unnamed) }
            override fun onAudioDevicesRemoved(removed: Array<out android.media.AudioDeviceInfo>?) { mics = MicInputs.list(context, unnamed) }
        }
        am?.registerAudioDeviceCallback(cb, null)
        onDispose { am?.unregisterAudioDeviceCallback(cb) }
    }
    var micDevice by remember { mutableStateOf(MicPrefs.device(context)) }
    var voice by remember { mutableStateOf(MicPrefs.voiceProcessing(context)) }
    var journalPreparing by remember { mutableStateOf(false) }
    // Raccourcis : toute la liste de l'app (face à un PC, puis « Partie PlayStation »), telle que le cœur la donne.
    val shortcutsContext = ShortcutContext.settings(LocalForm.current == FormFactor.TV)
    val shortcutTexts = remember(language) { Core.shortcutsTexts(shortcutsContext) }
    var shortcutsReminder by remember { mutableStateOf(ShortcutsPrefs.reminder(context)) }
    var shortcutSheet by remember { mutableStateOf<ShortcutSheet?>(null) }
    // Retour (et Échap d'un clavier) ferme la liste avant de quitter les réglages.
    androidx.activity.compose.BackHandler(enabled = shortcutSheet != null) { shortcutSheet = null }
    // Android TV : le journal passe par le relais et un QR code (`JournalQrScreen`) ; le relais du compte de l'appareil,
    // sinon le relais public.
    val tv = LocalForm.current == FormFactor.TV
    var journalQr by remember { mutableStateOf(false) }
    val scope = androidx.compose.runtime.rememberCoroutineScope()
    val journalTitle = stringResource(R.string.journal_send)
    if (journalQr) {
        JournalQrScreen(stored.firstOrNull()?.relay ?: Core.values().defaultRelay) { journalQr = false }
        return
    }
    // « Gérer le compte » au téléviseur : le QR code de la page du compte (docs/link-ui.md, « Comptes KyberNow »).
    var manageQr by remember { mutableStateOf<fr.leslignesclaires.kybernow.core.AccountSummary?>(null) }
    manageQr?.let { a -> fr.leslignesclaires.kybernow.ui.account.AccountManageQrDialog(a) { manageQr = null } }
    AppSettingsContent(
        AppSettingsState(
            language, app.device.name, app.device.os, app.decoders, screen, audio, update, beta, accounts = accounts, signingIn = signingIn,
            syncSettings = syncSettings, syncTexts = syncTexts, mics = mics, micDevice = micDevice, voiceProcessing = voice,
            journalPreparing = journalPreparing, deviceCode = deviceCode,
            shortcuts = shortcutTexts, shortcutsReminder = shortcutsReminder, shortcutSheet = shortcutSheet,
        ),
        AppSettingsActions(
            setLanguage = { v -> AppCompatDelegate.setApplicationLocales(if (v == "auto") LocaleListCompat.getEmptyLocaleList() else LocaleListCompat.forLanguageTags(v)) },
            gamepads = onGamepads,
            updateAct = { app.updates.act() },
            setBeta = { app.updates.setBeta(it) },
            back = onBack,
            // Au téléviseur, il n'y a pas toujours de navigateur : le QR code de la page du compte.
            manageAccount = { a -> if (tv) manageQr = a else runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(a.console))) } },
            signOut = { a -> app.accounts.signOut(a.key) },
            signIn = onSignIn,
            addAccount = onAddAccount,
            otherRelay = onOtherRelay,
            replayWelcome = onReplayWelcome,
            setMic = { k -> MicPrefs.setDevice(context, k); micDevice = k },
            setVoiceProcessing = { on -> MicPrefs.setVoiceProcessing(context, on); voice = on },
            sendJournal = {
                if (tv) journalQr = true
                else if (!journalPreparing) {
                    journalPreparing = true
                    scope.launch {
                        val file = runCatching { withContext(kotlinx.coroutines.Dispatchers.IO) { fr.leslignesclaires.kybernow.model.Journal.build(context) } }.getOrNull()
                        journalPreparing = false
                        // Au téléviseur, il n'y a pas toujours d'app pour le recevoir : rien ne s'ouvre, l'app ne tombe pas.
                        if (file != null) runCatching { context.startActivity(fr.leslignesclaires.kybernow.model.Journal.shareIntent(context, file, journalTitle)) }
                    }
                }
            },
            seeShortcuts = { shortcutSheet = Core.shortcutsSheet(shortcutsContext) },
            closeShortcuts = { shortcutSheet = null },
            setShortcutsReminder = { on -> ShortcutsPrefs.setReminder(context, on); shortcutsReminder = on },
            setSyncSettings = { on ->
                app.accounts.settings.setEnabled(on)
                // Rallumé : les réglages du compte arrivent tout de suite.
                if (on) app.accounts.refresh()
            },
        ),
    )
}

/**
 * Réglages de l'app : langue, cet appareil (nom, ce qu'il décode, son écran, son son), manettes
 * (test), mises à jour, à propos. Ce qui vaut pour toute l'app, pas pour un ordinateur.
 */
@Composable
fun AppSettingsContent(state: AppSettingsState, actions: AppSettingsActions) {
    val s = LocalScale.current
    val tv = LocalForm.current == FormFactor.TV
    val d = state.decoders
    val screen = state.screen
    // « Voir les raccourcis » reprend le focus quand la liste se referme (télécommande, clavier).
    val seeShortcuts = remember { FocusRequester() }
    var shortcutsShown by remember { mutableStateOf(false) }
    LaunchedEffect(state.shortcutSheet != null) {
        if (state.shortcutSheet != null) shortcutsShown = true
        else if (shortcutsShown) runCatching { seeShortcuts.requestFocus() }
    }
    Box(Modifier.fillMaxSize()) {
    Page(stringResource(R.string.app_settings_title), actions.back) {
        Section(stringResource(R.string.app_settings_language))
        ChoiceRow(
            stringResource(R.string.app_settings_language), stringResource(R.string.app_settings_language_help),
            listOf("auto" to stringResource(R.string.settings_auto), "fr" to "Français", "en" to "English"), state.language,
        ) { v -> actions.setLanguage(v) }

        Section(stringResource(R.string.account_section))
        fr.leslignesclaires.kybernow.ui.account.AccountsRows(
            state.accounts, state.signingIn, actions.manageAccount, actions.signOut, actions.signIn, actions.addAccount,
            state.syncSettings, state.syncTexts, actions.setSyncSettings, actions.otherRelay, state.deviceCode,
        )

        Section(stringResource(R.string.app_settings_device))
        InfoRow(stringResource(R.string.app_settings_device_name), state.deviceName, state.deviceOs)
        InfoRow(stringResource(R.string.app_settings_decoders), listOfNotNull("H.264".takeIf { d.h264 != null }, "HEVC".takeIf { d.hevc != null }, "AV1".takeIf { d.av1 != null }).joinToString(" · "), (d.hevc ?: d.h264)?.name)
        InfoRow(stringResource(R.string.app_settings_screen), "${screen.current.width} × ${screen.current.height} · ${screen.current.refresh} Hz", screen.modes.map { "${it.height}p${it.refresh}" }.distinct().joinToString(" · "))
        // Au téléviseur, plusieurs fréquences ne font pas du VRR : Android ne le pilote pas en HDMI.
        val vrr = screen.variableRefresh && !tv
        InfoRow(
            stringResource(R.string.app_settings_vrr), stringResource(if (vrr) R.string.app_settings_available else R.string.app_settings_unavailable),
            stringResource(if (vrr) R.string.app_settings_vrr_help_yes else R.string.app_settings_vrr_help_no),
        )
        if (tv || screen.minimalPostProcessing) {
            InfoRow(stringResource(R.string.settings_game_mode), stringResource(if (screen.minimalPostProcessing) R.string.app_settings_available else R.string.app_settings_unavailable))
        }
        InfoRow(stringResource(R.string.app_settings_sound), audioLabel(state.audio), if (state.audio.bluetooth) stringResource(R.string.audio_bluetooth_delay) else null)
        // « Micro », sous « Son » (docs/link-ui.md, « Micro ») : « Celui du système », puis les micros de l'appareil.
        state.mics?.let { mics ->
            ChoiceRow(
                stringResource(R.string.mic), null,
                listOf<Pair<String?, String>>(null to stringResource(R.string.app_settings_mic_system)) + mics,
                state.micDevice?.takeIf { k -> mics.any { it.first == k } },
            ) { v -> actions.setMic(v) }
            SwitchRow(stringResource(R.string.app_settings_voice), stringResource(R.string.app_settings_voice_help), state.voiceProcessing) { v -> actions.setVoiceProcessing(v) }
        }

        Section(stringResource(R.string.app_settings_gamepads))
        FocusCard(actions.gamepads, Modifier.fillMaxWidth()) {
            Row(Modifier.panel().fillMaxWidth().padding(s.dp(16f)), verticalAlignment = Alignment.CenterVertically) {
                KnIcon(KnIcons.gamepad)
                Spacer(Modifier.width(s.dp(12f)))
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(s.dp(4f))) {
                    Body(stringResource(R.string.gamepads_title), size = 16f)
                    Body(stringResource(R.string.app_settings_gamepads_help), size = 13f, color = Kn.muted)
                }
                KnIcon(KnIcons.chevron, size = 18f)
            }
        }

        // « Raccourcis » : « Voir les raccourcis » (la liste) et « Rappel à chaque session ».
        state.shortcuts?.let { t ->
            Section(t.entry)
            FocusCard(actions.seeShortcuts, Modifier.fillMaxWidth().focusRequester(seeShortcuts)) {
                Row(Modifier.panel().fillMaxWidth().padding(s.dp(16f)), verticalAlignment = Alignment.CenterVertically) {
                    KnIcon(KnIcons.help)
                    Spacer(Modifier.width(s.dp(12f)))
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(s.dp(4f))) {
                        Body(t.see, size = 16f)
                        // Avec un clavier : le raccourci qui l'ouvre en session.
                        t.shortcut.takeIf { it.isNotEmpty() }?.let { Mono(it, size = 12f, color = Kn.muted) }
                    }
                    KnIcon(KnIcons.chevron, size = 18f)
                }
            }
            SwitchRow(t.reminder, t.reminderHelp, state.shortcutsReminder) { v -> actions.setShortcutsReminder(v) }
        }

        // Version Google Play : Play s'occupe des mises à jour, pas de rubrique.
        if (fr.leslignesclaires.kybernow.BuildConfig.SELF_UPDATE) {
            Section(stringResource(R.string.updates_section))
            UpdateRow(state.update, state.version, actions.updateAct)
            ChoiceRow(
                stringResource(R.string.updates_channel), stringResource(R.string.updates_channel_help),
                listOf(false to stringResource(R.string.updates_stable), true to stringResource(R.string.updates_beta)), state.beta,
            ) { v -> actions.setBeta(v) }
        }

        Section(stringResource(R.string.app_settings_about))
        // « 0.13.5 · essai … » pour un APK d'essai (scripts/release-apk.sh --essai).
        InfoRow("KyberNow Link", fr.leslignesclaires.kybernow.model.Journal.versionLabel(state.version), stringResource(R.string.app_settings_about_body))
        ActionRow(
            stringResource(if (state.journalPreparing) R.string.journal_preparing else R.string.journal_send),
            stringResource(if (tv) R.string.journal_send_help_tv else R.string.journal_send_help), enabled = !state.journalPreparing, onClick = actions.sendJournal,
        )
        GlassButton(stringResource(R.string.welcome_replay), actions.replayWelcome)
        InfoRow(stringResource(R.string.app_settings_licenses), "AGPL-3.0", stringResource(R.string.app_settings_licenses_body))
    }
    // La liste, centrée sur la fenêtre, par-dessus les réglages.
    state.shortcutSheet?.let { ShortcutsSheet(it, actions.closeShortcuts) }
    }
}

/** La sortie du son de l'appareil : « HDMI · 7.1 », « Bluetooth · Stéréo ». */
@Composable
private fun audioLabel(a: AudioOutput): String {
    val kind = when {
        a.hdmi -> stringResource(R.string.audio_hdmi)
        a.bluetooth -> stringResource(R.string.audio_bluetooth)
        else -> a.label.ifEmpty { stringResource(R.string.audio_device) }
    }
    val ch = when {
        a.maxChannels >= 8 -> "7.1"
        a.maxChannels >= 6 -> "5.1"
        else -> stringResource(R.string.audio_stereo)
    }
    return "$kind · $ch"
}

/** État de la mise à jour de l'app et son bouton (rechercher, télécharger, installer). */
@Composable
private fun UpdateRow(st: UpdateState, version: String, act: () -> Unit) {
    val s = LocalScale.current
    val context = LocalContext.current
    val tv = LocalForm.current == FormFactor.TV
    fun mb(b: Long) = android.text.format.Formatter.formatShortFileSize(context, b)
    val status = when (val u = st) {
        UpdateState.Idle -> stringResource(R.string.updates_idle)
        UpdateState.Checking -> stringResource(R.string.updates_checking)
        is UpdateState.UpToDate -> stringResource(R.string.updates_up_to_date)
        is UpdateState.Available -> stringResource(R.string.updates_available, u.version) + " · " + mb(u.size)
        is UpdateState.Downloading -> stringResource(R.string.updates_downloading, u.version, mb(u.received), mb(u.size))
        is UpdateState.Ready -> stringResource(R.string.updates_ready, u.version)
        is UpdateState.NeedsPermission -> stringResource(if (tv) R.string.updates_permission_tv else R.string.updates_permission)
        is UpdateState.Installing -> stringResource(R.string.updates_installing, u.version)
        is UpdateState.Failed -> stringResource(R.string.updates_failed, u.message)
    }
    val button = when (st) {
        is UpdateState.Available -> stringResource(R.string.updates_download)
        is UpdateState.Ready, is UpdateState.NeedsPermission -> stringResource(R.string.updates_install)
        is UpdateState.Checking, is UpdateState.Downloading, is UpdateState.Installing -> null
        else -> stringResource(R.string.updates_check)
    }
    Column(Modifier.panel().fillMaxWidth().padding(s.dp(16f)), verticalArrangement = Arrangement.spacedBy(s.dp(10f))) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(s.dp(4f))) {
                Body(stringResource(R.string.updates_title, version), size = 16f)
                Body(status, size = 13f, color = if (st is UpdateState.Failed) Kn.warn else if (st.offered != null) Kn.spectre else Kn.muted)
            }
            if (st is UpdateState.Checking || st is UpdateState.Downloading || st is UpdateState.Installing) {
                Spinner(22f)
            }
        }
        (st as? UpdateState.Downloading)?.let { d ->
            androidx.compose.material3.LinearProgressIndicator(
                progress = { if (d.size > 0) d.received.toFloat() / d.size else 0f },
                modifier = Modifier.fillMaxWidth(), color = Kn.spectre, trackColor = Kn.line,
            )
        }
        (st as? UpdateState.Available)?.notes?.takeIf { it.isNotBlank() }?.let { notes ->
            Eyebrow(stringResource(R.string.updates_notes))
            Body(notes.trim(), size = 13f, color = Kn.frost2, maxLines = 12)
        }
        Body(stringResource(R.string.updates_signed), size = 12f, color = Kn.muted)
        button?.let { GlassButton(it, act, selected = st.offered != null) }
    }
}
