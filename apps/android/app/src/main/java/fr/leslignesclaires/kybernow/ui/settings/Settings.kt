package fr.leslignesclaires.kybernow.ui.settings

import androidx.lifecycle.viewModelScope
import fr.leslignesclaires.kybernow.ui.cristal.texts
import fr.leslignesclaires.kybernow.ui.cristal.Tinted
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.JourneyAct
import fr.leslignesclaires.kybernow.ui.cristal.Form
import fr.leslignesclaires.kybernow.ui.cristal.Dot
import fr.leslignesclaires.kybernow.ui.cristal.Dialog
import fr.leslignesclaires.kybernow.ui.KnTokens
import fr.leslignesclaires.kybernow.core.ComputerRights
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
import kotlinx.coroutines.flow.first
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
    /** La dernière image de l'ordinateur, dans la vitre d'« Image ». */
    val picture: androidx.compose.ui.graphics.ImageBitmap? = null,
    /** Le test du profil Auto en cours : à la télé, il se suit dans la page, à droite. */
    val test: fr.leslignesclaires.kybernow.ui.AutoTestState? = null,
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
    /** À la télé : garder ce que le test propose, ou l'arrêter. */
    val applyTest: () -> Unit = {},
    val cancelTest: () -> Unit = {},
    /** L'ordinateur est hors ligne et peut être réveillé d'ici. */
    val wake: (() -> Unit)? = null,
    /** Les autres ordinateurs hors ligne, dont cet appareil connaît l'adresse : « Essayer le réveil ». */
    val asleep: List<Host> = emptyList(),
    /** Le nom et la teinte de l'ordinateur sur cet appareil. */
    val rename: (String) -> Unit = {},
    val tint: (String?) -> Unit = {},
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
    val hdr = remember(host, st.known, hdrScreen) { Hdr.state(host, st.known, app.decoders, hdrScreen) }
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
        applyTest = model::applyAutoTest,
        cancelTest = model::closeAutoTest,
        wake = if (st.online == false && host.wakeTargets.isNotEmpty()) ({ model.wake(hostId) }) else null,
        asleep = hosts.filter { it.id != hostId && it.wakeTargets.isNotEmpty() && status[it.id]?.online == false },
        rename = { n -> app.hosts.update(hostId) { it.copy(name = n) } },
        tint = { v -> app.hosts.update(hostId) { it.copy(tint = v) } },
    )
    // Ce qui est à réparer d'abord : la fiche, où sont l'empreinte et le compte.
    val start = if (st.certificateChanged || st.accountRefused) "fiche" else null
    val mac = remember(host.os) { Native.stationIsMac(host.os ?: "") }
    val pyrowave = PyroWaveChoice.of(host, PyroWave.decodes, PyroWave.wired(context), st.away)
    val images by model.images.collectAsState()
    val test by model.autoTest.collectAsState()
    // Les réglages de l'ordinateur lui-même, relus à chaque retour en ligne ; chez soi comme par le relais.
    val rights = st.known?.rights
    val computer = remember(hostId) {
        lateinit var own: ComputerModel
        // Un refus : ses droits ont pu changer depuis. Le verrou tombe dès que l'ordinateur se laisse relire.
        own = ComputerModel(model.viewModelScope, { model.viewModelScope.launch { model.look(hostId); own.load() } }, { app.sessions.value > 0 }) { model.console(hostId) }
        own
    }
    LaunchedEffect(hostId, st.online == true, rights?.readable) { if (st.online == true && rights?.readable == true) computer.load() }
    // De loin, l'accueil n'a demandé que la présence : la page demande le reste, et réessaie tant qu'elle n'a rien. Jamais en session.
    suspend fun free() { app.sessions.first { it == 0 } }
    LaunchedEffect(hostId, st.away, st.known == null) { while (st.away && st.known == null) { free(); model.look(hostId); kotlinx.coroutines.delay(10_000) } }
    LaunchedEffect(hostId, computer.unread) { if (computer.unread != null) { kotlinx.coroutines.delay(10_000); free(); computer.unread = null; computer.load() } }
    // Un réglage changé ailleurs, la confiance donnée dans Admin : relus au retour dans l'app.
    var left by remember { mutableStateOf(false) }
    androidx.lifecycle.compose.LifecycleEventEffect(androidx.lifecycle.Lifecycle.Event.ON_STOP) { left = true }
    androidx.lifecycle.compose.LifecycleEventEffect(androidx.lifecycle.Lifecycle.Event.ON_START) {
        if (left) { left = false; model.viewModelScope.launch { model.look(hostId); if (model.status.value[hostId]?.known?.rights?.readable == true) computer.load() } }
    }
    HostSettingsContent(
        HostSettingsState(host, st, screen, app.decoders, adminUrl, tasks[hostId], check, vibrator = vibrator, mac = mac, hdr = hdr, pyrowave = pyrowave, microphone = app.hasMicrophone, picture = images[hostId], test = test?.takeIf { it.hostId == hostId }),
        actions, start, computer, rights,
    )
}

/**
 * Réglages d'un ordinateur (docs/refonte-0.90/REGLAGES.md) : d'abord ce que cet appareil en fait, puis ce qui vaut pour
 * l'ordinateur lui-même, d'après les droits. [computer] nul : pas encore lu (essais, captures). [aim] : à la télé, la
 * rubrique et le réglage visés d'office ; [choosing] : ses choix ouverts.
 */
@Composable
fun HostSettingsContent(state: HostSettingsState, actions: HostSettingsActions, start: String? = null, computer: ComputerModel? = null, rights: ComputerRights? = null, aim: Pair<String, String>? = null, choosing: Boolean = false) {
    val t = texts()
    val h = state.host
    val sections = deviceSections(state, actions) + computerSections(state, actions, computer, rights)
    val on = state.status.online == true
    val subject = Subject(h.name, state.status.known?.os?.takeIf { it.isNotBlank() } ?: h.os.orEmpty(), if (on) Dot.On else if (state.status.online == null) Dot.Waiting else Dot.Off, if (h.tint == "glacier") KnTokens.Tint.Glacier else KnTokens.Tint.Spectre, on, cardSection(state, actions, rights))
    Tinted(LocalCristal.current.with(subject.tint)) {
        Box(Modifier.fillMaxSize()) {
            if (LocalTv.current) { val now = planned(state); TvSettings(subject, sections, actions.back, state.picture, effects(state, now), now.mbps, start?.let { it to "" } ?: aim, choosing, aim != null && aim.second.isEmpty(), state.test, actions.applyTest, actions.cancelTest, SchemeFacts(state.status.online == false, h.last, state.status.known?.station?.version.orEmpty(), fr.leslignesclaires.kybernow.BuildConfig.VERSION_NAME)) }
            else SettingsView(subject, sections, actions.back, start, Triple(t.settings("admin"), t.settings("adminT"), actions.openAdmin))
            val size = androidx.compose.ui.platform.LocalConfiguration.current
            val form = Form.of(size.screenWidthDp.dp, size.screenHeightDp.dp, LocalTv.current)
            // L'ordinateur demande confirmation, ou a refusé : ses mots, tels quels.
            val asked = computer?.asked
            Dialog(asked != null, h.name, { computer?.asked = null }, form, lead = asked?.text.orEmpty(), acts = listOf(JourneyAct(t.settings("app.continuer"), Kind.Primary) { asked?.go?.invoke() }, JourneyAct(t.settings("app.annuler")) { computer?.asked = null }))
            val error = computer?.error
            Dialog(asked == null && error != null, h.name, { computer?.error = null }, form, lead = error.orEmpty(), acts = listOf(JourneyAct(stringResource(R.string.session_close), Kind.Primary) { computer?.error = null }))
        }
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
    /** Ceux du clavier, montrés dans la page. */
    val shortcutKeys: fr.leslignesclaires.kybernow.core.ShortcutSection? = null,
    val appearance: fr.leslignesclaires.kybernow.ui.cristal.Appearance = fr.leslignesclaires.kybernow.ui.cristal.Appearance.SYSTEM,
    /** La carte graphique décode PyroWave. */
    val pyrowave: Boolean = false,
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
    val setAppearance: (fr.leslignesclaires.kybernow.ui.cristal.Appearance) -> Unit = {},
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
    val appearance by app.appearance.current.collectAsState()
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
    val shortcutKeys = remember(language) { Core.shortcutsSheet(shortcutsContext)?.sections?.firstOrNull { it.id == "keyboard" } }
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
            shortcuts = shortcutTexts, shortcutsReminder = shortcutsReminder, shortcutSheet = shortcutSheet, shortcutKeys = shortcutKeys,
            appearance = appearance, pyrowave = PyroWave.decodes,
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
            setAppearance = app.appearance::set,
            setShortcutsReminder = { on -> ShortcutsPrefs.setReminder(context, on); shortcutsReminder = on },
            setSyncSettings = { on ->
                app.accounts.settings.setEnabled(on)
                // Rallumé : les réglages du compte arrivent tout de suite.
                if (on) app.accounts.refresh()
            },
        ),
    )
}

/** Les réglages de l'app, à la forme de l'écran ; la liste des raccourcis passe par-dessus. */
@Composable
fun AppSettingsContent(state: AppSettingsState, actions: AppSettingsActions, start: String? = null, aim: Pair<String, String>? = null, choosing: Boolean = false, list: Boolean = false) {
    val t = texts()
    val sections = appSections(state, actions)
    val subject = Subject(t.settings("app.titre"), t.settings("vautApp"), Dot.On, KnTokens.Tint.Spectre, true, null, app = true)
    Box(Modifier.fillMaxSize()) {
        if (LocalTv.current) TvSettings(subject, sections, actions.back, start = start?.let { it to "" } ?: aim, choosing = choosing, list = list) else SettingsView(subject, sections, actions.back, start)
        state.shortcutSheet?.let { ShortcutsSheet(it, actions.closeShortcuts) }
    }
}

/** La sortie du son de l'appareil : « HDMI · 7.1 », « Bluetooth · Stéréo ». */
@Composable
internal fun audioLabel(a: AudioOutput): String {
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
