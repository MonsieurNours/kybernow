package fr.leslignesclaires.kybernow.session.bar

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.Core
import fr.leslignesclaires.kybernow.core.ShareQuality
import fr.leslignesclaires.kybernow.model.HostSettings
import fr.leslignesclaires.kybernow.model.PenMode
import fr.leslignesclaires.kybernow.model.Profile
import fr.leslignesclaires.kybernow.session.SessionUi
import fr.leslignesclaires.kybernow.session.Shortcut
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.core.Near
import fr.leslignesclaires.kybernow.core.NearWhat
import fr.leslignesclaires.kybernow.ui.cristal.Available
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.Texts
import fr.leslignesclaires.kybernow.ui.cristal.Wrap
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.cristal.texts
import kotlin.math.roundToInt
import androidx.compose.runtime.LaunchedEffect
import kotlinx.coroutines.delay
import fr.leslignesclaires.kybernow.model.PadChoice
import fr.leslignesclaires.kybernow.model.PadView

/** Les panneaux de la barre de session, un par groupe. */
enum class Panel { COMPUTER, STATS, PICTURE, SOUND, CONTROLS, SHARE }

internal fun Texts.codec(k: String) = when (k) { "hevc" -> "HEVC"; "h264" -> "H.264"; "av1" -> "AV1"; "pyrowave" -> "PyroWave"; else -> session("format.auto") }
internal fun profileKey(p: Profile) = listOf("game", "desktop", "max", "auto")[p.ordinal]
private val PROFILE_SIGNS = listOf(Icons.pad, Icons.texte, Signs.max, Signs.auto)

/** Le format reçu, dit court : « HEVC ». Le décodeur l'annonce avec d'autres mots. */
@Composable
internal fun received(ui: SessionUi): String {
    val d by ui.state.decoder.collectAsState()
    val s = d.orEmpty()
    return listOf("PyroWave", "AV1", "HEVC", "H.264").firstOrNull { s.contains(it, ignoreCase = true) } ?: if (s.contains("H264", true) || s.contains("AVC", true)) "H.264" else if (s.contains("H265", true)) "HEVC" else ""
}

/** « 2622 × 1206 · 120 i/s · HEVC · HDR · 49 Mbit/s ». */
@Composable
internal fun receivedLine(ui: SessionUi, rate: Boolean = true): String {
    val t = texts()
    val size by ui.state.videoSize.collectAsState()
    val mode by ui.state.mode.collectAsState()
    val hdr by ui.state.hdr.collectAsState()
    val sec by ui.state.second.collectAsState()
    return listOfNotNull(
        size?.let { (w, h) -> "$w × $h" }, mode?.third?.takeIf { it > 0 }?.let { t.session("common.fps", "n" to "$it") }, received(ui).ifEmpty { null }, if (hdr) "HDR" else null,
        sec?.mbps?.takeIf { rate && it > 0 }?.let { t.session("common.mbitS", "n" to "${it.roundToInt()}") },
    ).joinToString(" · ")
}

// Image et qualité

@Composable
internal fun PicturePanel(ui: SessionUi) {
    val t = texts()
    if (ui.guest) return GuestQuality(ui)
    val set = ui.settings ?: return Column { Hdr(ui, true); Restore(ui) }
    androidx.compose.runtime.CompositionLocalProvider(LocalTight provides LocalTv.current) { Column {
        Profiles(ui, set)
        Effect(Signs.now, t.session("effet.appliesRightAway"), first = true)
        Bitrate(ui, set)
        Switch(t.session("common.adaptiveBitrate"), set.adaptive, if (LocalTv.current) t.session("adapt.lowersTheBitrateWhenThe") else "") { on -> ui.actions.change { it.copy(adaptive = on) } }
        // Un boîtier dont la sortie a la taille de l'image n'a rien à en dire ; ailleurs, l'aide l'explique.
        val up by ui.state.upscale.collectAsState()
        up?.takeIf { it.worth || !ui.tv }?.let { u ->
            Switch(t.session("common.upscaleThePictureToThe"), u.on, u.help, enabled = !u.hdr, warn = u.cut) { on -> ui.actions.setUpscale(on) }
            if (!u.hdr) Row(Modifier.fillMaxWidth().heightIn(min = if (LocalTv.current) 66.dp else 44.dp).drawBehind { drawRect(Glass.thin, size = Size(size.width, 1.dp.toPx())) }, Arrangement.spacedBy(0.8f.em), Alignment.CenterVertically) {
                KText(t.session("common.sharpness"), KnStyle.body(LocalEm.current, 560), color = if (u.on) Glass.text else Glass.text.copy(alpha = 0.45f), shaded = false)
                if (LocalTv.current) Spacer(Modifier.weight(1f))
                Slider(t.session("common.sharpness"), set.sharpness.toFloat(), 0f..100f, 5f, t.session("common.pct", "n" to "${set.sharpness}"), if (LocalTv.current) Modifier else Modifier.weight(1f), enabled = u.on) { v -> ui.actions.change { it.copy(sharpness = v.roundToInt()) } }
            }
        }
        Effect(Icons.update, t.session("effet.restartsThePictureBriefly"))
        val formats = listOfNotNull("auto", "hevc".takeIf { ui.hevc }, "h264", "av1".takeIf { ui.av1 }, "pyrowave".takeIf { ui.pyroOffered })
        Line(t.session("common.videoFormat"), if (set.codec == "auto") if (received(ui) == "HEVC") t.settings("formats.autoT.0") else "" else if (set.codec == "av1" && !ui.av1Offered) t.session("formatRefused.thisComputerCannotEncodeAv1") else "", under = true, first = true) {
            Segments(t.session("common.videoFormat"), formats.map { it to t.codec(it) }, set.codec, off = { it == "av1" && !ui.av1Offered }) { c ->
                ui.actions.change {
                    // PyroWave quitté : un débit réglé à la main pour lui est ramené à celui de HEVC.
                    val leaving = it.codec == "pyrowave" && c != "pyrowave" && it.mbps > 0
                    it.copy(codec = c, mbps = if (leaving) it.mbps.coerceAtMost(Core.values().hevcAfterPyroWaveMbps) else it.mbps)
                }
            }
        }
        Hdr(ui, false)
        // La définition suit tout de suite quand elle le peut ; la cadence attend la prochaine connexion, et le dit.
        val next = t.settings("prochaine")
        Line(t.settings("setting.def.label"), if ("def" in ui.later) next else "", under = true) {
            val sizes = listOf(0 to t.settings("value.def.0"), 2160 to t.settings("value.def.1"), 1440 to "1440p", 1080 to "1080p", 720 to "720p")
            Segments(t.settings("setting.def.label"), sizes, set.resolution) { v -> ui.actions.change { it.copy(resolution = v) } }
        }
        Line(t.settings("setting.hz.label"), if ("hz" in ui.later) next else "", under = true) {
            val rates = (listOf(0, 60, 30) + set.refresh).distinct()
            Segments(t.settings("setting.hz.label"), rates.map { it to if (it == 0) t.settings("value.hz.0") else "$it" }, set.refresh) { v -> ui.keep("hz") { it.copy(refresh = v) } }
        }
        Restore(ui)
        if (ui.settingsPage != null || Available.everything) Act(t.session("common.allSettings"), { ui.actions.openSettings() }, icon = Icons.reglages, bare = true)
    } }
}

/** La définition a changé sur l'ordinateur : revenir à celle d'avant. */
@Composable
private fun Restore(ui: SessionUi) {
    val offer by ui.state.restoreOffer.collectAsState()
    offer?.let { (w, h) -> Gap(0.4f); Act(texts().session("displays.backTo", "n" to "$w × $h"), { ui.actions.restoreMode() }) }
}

@Composable
private fun Hdr(ui: SessionUi, first: Boolean) {
    val t = texts()
    val h = ui.hdrState
    val c = ui.colours
    val sharp = c != null || Available.everything
    if (!h.shown && !sharp) return
    val now = if (h.on(ui.hdrChoice)) 2 else if (c?.sharp == true) 1 else 0
    val no = fr.leslignesclaires.kybernow.ui.settings.sharpRefused(t, c?.refused)
    val help = when { h.shown && h.reason != null -> h.reason; now == 2 -> t.session("hdr.richerColoursAndBrighterHighlights"); !sharp -> t.session("hdr.richerColoursAndBrighterHighlights"); now == 0 && no != null -> no; else -> t.settings("couleursT.$now") }
    Line(t.settings("setting.couleurs.label"), help, under = true, first = first) {
        Segments(t.settings("setting.couleurs.label"), listOfNotNull(0 to t.settings("value.couleurs.0"), (1 to t.settings("value.couleurs.1")).takeIf { sharp }, (2 to t.session("common.hdr")).takeIf { h.shown }), now, off = { it == 2 && !h.available || it == 1 && no != null }) { if (it == 2 || c == null) ui.actions.setHdr(it == 2) else ui.actions.setSharp(it == 1) }
    }
}

/** Les quatre profils : une ligne au toucher, la phrase de celui qui est pris dessous. */
@Composable
private fun Profiles(ui: SessionUi, set: HostSettings) {
    val t = texts()
    val p = LocalCristal.current
    val e = LocalEm.current
    val tv = LocalTv.current
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(0.3f.em)) {
        Profile.entries.forEach { v ->
            val on = ui.profile == v
            Command({ ui.actions.setProfile(v) }, Modifier.weight(1f), 8.dp, if (on) Glass.marker else Glass.light, selected = on, role = androidx.compose.ui.semantics.Role.RadioButton) {
                val custom = set.custom
                val line = if (!on) Modifier else Modifier.drawBehind {
                    val pad = (0.55f * e).dp.toPx()
                    val w = 2.dp.toPx()
                    if (!custom) drawRect(p.accent, Offset(pad, size.height - w), Size(size.width - 2 * pad, w))
                    // Réglé à la main à partir de ce profil : le trait devient pointillé.
                    else { var x = pad; while (x < size.width - pad) { drawRect(p.accent, Offset(x, size.height - w), Size(3.dp.toPx(), w)); x += 6.dp.toPx() } }
                }
                Row(line.heightIn(min = if (tv) 64.dp else 44.dp), Arrangement.spacedBy(0.37f.em, Alignment.CenterHorizontally), Alignment.CenterVertically) {
                    Sign(PROFILE_SIGNS[v.ordinal], 1.23f, if (on) Color.White else Glass.soft)
                    KText(t.session("profile." + profileKey(v)), KnStyle.body(e * 0.92f, 600), color = ink(Glass.text), maxLines = 1, shaded = false, fit = true)
                }
            }
        }
    }
    if (set.custom) Row(Modifier.fillMaxWidth().padding(vertical = 0.4f.em), Arrangement.SpaceBetween, Alignment.CenterVertically) {
        val name = t.session("profile." + profileKey(ui.profile))
        KText(t.session("profile.custom") + ", " + t.settings("profils.depuis", "p" to name), KnStyle.body(e * 0.9f, 600), Modifier.weight(1f), Glass.text, shaded = false)
        Act(t.settings("profils.revenir", "p" to name), { ui.actions.change { it.copy(codec = "auto", mbps = 0, transport = "auto") } }, bare = true)
    } else if (tv) Note(t.session("profileHelp." + PROFILE_HELP[ui.profile.ordinal]), Modifier.padding(top = 0.5f.em, bottom = 0.3f.em), 0.92f)
}
private val PROFILE_HELP = listOf("toPlayWithAsLittle", "toWorkWithPerfectlySharp", "theBestPictureThisDevice", "theBestSettingsForThis")

@Composable
private fun Bitrate(ui: SessionUi, set: HostSettings) {
    val t = texts()
    val e = LocalEm.current
    val sec by ui.state.second.collectAsState()
    val v = Core.values()
    val max = (if (set.codec == "pyrowave") v.manualMbpsMaxPyroWave else v.manualMbpsMax).takeIf { it > 0 } ?: 300
    val target = sec?.target?.let { (it.profile / 1_000_000).toInt() } ?: 50
    var draft by remember(set.mbps, set.codec) { mutableStateOf(set.mbps) }
    val shown = if (draft > 0) draft else target
    Row(Modifier.fillMaxWidth().heightIn(min = if (LocalTv.current) 66.dp else 44.dp), Arrangement.spacedBy(0.8f.em), Alignment.CenterVertically) {
        KText(t.session("common.bitrate"), KnStyle.body(e, 560), color = Glass.text, shaded = false)
        if (LocalTv.current) Spacer(Modifier.weight(1f))
        Command({ draft = if (draft == 0) shown else 0; ui.actions.change { it.copy(mbps = draft) } }, radius = 7.dp, fill = if (draft == 0) Glass.marker else Color.Transparent, line = if (draft == 0) Color.Unspecified else Glass.line, selected = draft == 0) {
            Box(Modifier.heightIn(min = if (LocalTv.current) 56.dp else 44.dp).padding(horizontal = 0.78f.em), Alignment.Center) { KText(t.session("debit.auto"), KnStyle.body(e * 0.92f, 560), color = ink(if (draft == 0) Color.White else Glass.soft), shaded = false) }
        }
        Slider(t.session("common.bitrate"), shown.toFloat(), 5f..max.toFloat(), if (shown >= 500) 50f else 5f, t.session("common.mbitS", "n" to "$shown"), if (LocalTv.current) Modifier else Modifier.weight(1f), log = true, done = { ui.actions.change { it.copy(mbps = draft) } }) { draft = it.roundToInt().coerceAtLeast(5) }
    }
}

/** Chez un invité : la qualité qu'il demande, sans toucher à celle de l'hôte. */
@Composable
private fun GuestQuality(ui: SessionUi) {
    val t = texts()
    val q by ui.state.shareQuality.collectAsState()
    Column {
        Note(t.session("qualite.theHostAlwaysComesFirst"), Modifier.padding(bottom = 0.6f.em))
        ShareQuality.entries.forEach { v ->
            Command({ ui.actions.setShareQuality(v) }, Modifier.fillMaxWidth(), 8.dp, if (q == v) Glass.marker else Color.Transparent, selected = q == v, role = androidx.compose.ui.semantics.Role.RadioButton) {
                Row(Modifier.fillMaxWidth().heightIn(min = if (LocalTv.current) 64.dp else 48.dp).padding(horizontal = 0.9f.em), Arrangement.SpaceBetween, Alignment.CenterVertically) {
                    KText(fr.leslignesclaires.kybernow.ui.share.qualityLabel(v), KnStyle.body(LocalEm.current, 560), color = ink(Glass.text), shaded = false)
                    if (q == v) Sign(Icons.ok, 1.2f, LocalCristal.current.accent)
                }
            }
        }
    }
}

// Son, micro et caméra

@Composable
internal fun SoundPanel(ui: SessionUi) {
    val t = texts()
    Column {
        var first = true
        ui.console?.let { c -> Switch(t.session("common.muteHere"), c.muted, first = true) { c.onMute(it) }; first = false }
        ui.settings?.let { set ->
            Line(t.session("common.sound"), t.settings("prochaine").takeIf { ui.audioChanged }.orEmpty(), under = true, first = first) {
                Segments(t.session("common.sound"), listOf("auto" to "channels.auto", "stereo" to "channels.stereo", "5.1" to "channels.51", "7.1" to "channels.71", "computer" to "channels.onTheComputer").map { (v, k) -> v to t.session(k) }, set.audio) { v -> ui.audioChanged = true; ui.actions.change { it.copy(audio = v) } }
            }
            first = false
        }
        if (ui.console == null) { Switch(t.session("common.muteHere"), ui.silent, t.session("muted.soundKeepsPlayingOnThe"), first = first) { ui.actions.setSilent(it) }; first = false }
        if (ui.micShown) { Switch(t.session("common.microphone"), ui.micChoice, t.session("micro.sendsThisDevicesMicrophoneTo"), first = first) { ui.actions.setMicrophone(it) }; first = false }
        val offered by ui.state.cameraOffered.collectAsState()
        val camera by ui.state.cameraState.collectAsState()
        if (offered) {
            Switch(t.session("common.camera"), camera != 0, t.session("camera.offAtTheStartOf"), first = first) { ui.actions.toggleCamera() }
            val list = remember(camera) { ui.actions.cameras() }
            if (camera != 0 && list.size > 1) Line(t.session("camera.cameraToSend"), under = true) { Segments(t.session("camera.cameraToSend"), list, ui.actions.currentCamera()) { ui.actions.pickCamera(it) } }
        }
    }
}

// Commandes

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun ControlsPanel(ui: SessionUi) {
    val trial by ui.state.trial.collectAsState()
    val t = texts()
    val tv = LocalTv.current
    val allowed = ui.keyboardMouseAllowed()
    val left = @Composable { if (allowed && ui.console == null) Keys(ui) }
    val right = @Composable {
        Column {
            var first = true
            if (!tv && allowed && ui.console == null) {
                Line(t.session("common.touch"), t.session("toucher.touchpadTheWholeScreenMoves"), under = true, first = true) {
                    Segments(t.session("common.touch"), listOf(false to t.session("touch.touchpad"), true to t.session("touch.directTouch")), ui.directTouch) { ui.actions.setDirectTouch(it) }
                }
                ui.settings?.let { set -> Switch(t.session("common.openTheKeyboardAutomatically"), set.autoKeyboard, t.session("kbAuto.itOpensWhenYouTap")) { on -> ui.autoKeyboard = on; ui.actions.change { it.copy(autoKeyboard = on) } } }
                first = false
            }
            if (!tv && (!ui.guest || ui.state.shareRole.value.pads)) {
                Line(t.session("common.onScreenController"), under = true, first = first) {
                    Segments(t.session("common.onScreenController"), listOf(false to t.session("onScreenPad.full"), true to t.session("onScreenPad.simple")), ui.pad.simple) { ui.actions.setPadLayout(it) }
                }
                first = false
            }
            if (ui.mousePlugged && allowed && ui.console == null) Line(t.session("common.mouse"), t.session("souris.autoSwitchesToTheGame"), under = true, first = first) {
                Segments(t.session("common.mouse"), listOf(0 to t.session("mouseChoice.auto"), 1 to t.session("mouseChoice.desktop"), 2 to t.session("mouseChoice.game")), ui.mouseMode) { ui.actions.setMouseMode(it) }
            }
            if (ui.pen.shown) Line(ui.pen.title, under = true) {
                Segments(ui.pen.title, listOf(PenMode.PRESSURE to t.session("statistics.pressure"), PenMode.MOUSE to t.session("statistics.mouse")), ui.pen.mode) { if (it != ui.pen.mode) ui.actions.togglePen() }
            }
            if (!tv && (ui.padShown || Available.everything)) ui.settings?.let { set -> Switch(t.session("common.hapticFeedback"), set.padHaptics > 0) { on -> ui.actions.change { it.copy(padHaptics = if (on) 2 else 0) } } }
            if (!tv && ui.console == null) ui.settings?.let { set -> Switch(t.session("common.sharedClipboard"), set.clipboard, if ("presse" in ui.later) t.settings("prochaine") else "") { on -> ui.keep("presse") { it.copy(clipboard = on) } } }
            Pads(ui)
            if (tv && allowed && ui.console == null) {
                Switch(t.session("tvMouse.remoteAsMouse"), ui.remoteMouse) { ui.actions.setRemoteMouse(it) }
                Switch(t.session("tvMouse.controllerAsMouse"), ui.padMouse, t.session("tvMouse.leftStickPointerAClick")) { ui.actions.setPadMouse(it) }
            }
            ui.vibrates?.let { on -> Switch(t.session("common.rumble"), on) { ui.actions.setVibrates(it) } }
            FlowRow(Modifier.padding(top = 1f.em), Arrangement.spacedBy(0.5f.em), Arrangement.spacedBy(0.5f.em)) {
                if (tv && allowed && ui.console == null) Act(t.session("tvMouse.typeText"), { ui.typing = true }, icon = Icons.texte)
                // Un APK d'essai seulement : le réglage suivant, dit par le bouton.
                trial?.let { Act(stringResource(R.string.stats_row_trial) + " : " + stringResource(it.label), { ui.actions.nextTrial() }) }
                if (ui.shortcutTexts != null && (tv || ui.keyboardPlugged || ui.padPlugged)) Act(t.session("common.shortcuts"), { ui.actions.openShortcuts() }, icon = Signs.help)
            }
        }
    }
    if (tv && allowed && ui.console == null) Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(2f.em)) { Box(Modifier.weight(1f)) { left() }; Box(Modifier.weight(1.15f)) { right() } }
    else Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(1.2f.em)) { right(); left() }
}

/** Les manettes branchées, à leur place de joueur ; chacune s'ouvre sur ce que les jeux voient d'elle. */
@Composable
private fun Pads(ui: SessionUi) {
    val t = texts()
    val pads by ui.state.pads.collectAsState()
    val list = pads.filter { !it.onScreen }
    if (list.isEmpty() || ui.guest && !ui.state.shareRole.value.pads) return
    val e = LocalEm.current
    val tv = LocalTv.current
    val set = ui.settings
    var open by remember { mutableStateOf(-1) }
    // Ce que disent le cœur et la Station, relu à l'ouverture et une seconde après un changement : la manette se reconnecte.
    var said by remember { mutableStateOf<PadChoice?>(null) }
    var first by remember { mutableStateOf(true) }
    var turning by remember { mutableStateOf(false) }
    if (set != null) LaunchedEffect(set.padView, list.map { it.slot }) {
        turning = !first
        first = false
        said = PadChoice.parse(ui.actions.padChoice())
        delay(1000)
        said = PadChoice.parse(ui.actions.padChoice())
        turning = false
    }
    fun seen(slot: Int) = said?.pads?.get(slot)?.model?.let { padModel(t, it) }
    Column(Modifier.fillMaxWidth().padding(top = 0.8f.em)) {
        Heading(t.session("common.controllers"))
        list.forEachIndexed { i, p ->
            Command({ open = if (open == i) -1 else i }, Modifier.fillMaxWidth(), 8.dp, enabled = set != null) {
                Row(Modifier.fillMaxWidth().heightIn(min = if (tv) 83.dp else 52.dp), Arrangement.spacedBy(0.8f.em), Alignment.CenterVertically) {
                    Sign(Icons.pad, 1.34f)
                    Column(Modifier.weight(1f)) {
                        KText(p.name, KnStyle.body(e, 560, 1.35f), color = ink(Glass.text), maxLines = 1, shaded = false, fit = true)
                        KText(listOfNotNull(t.session("common.player", "n" to "${p.slot + 1}"), seen(p.slot)?.let { t.session("gamepadView.seenByGames") + (if (t.french) "\u00A0: " else ": ") + it }).joinToString(" · "), KnStyle.body(e * 0.88f, leading = 1.32f), color = ink(Glass.soft), maxLines = 2, shaded = false, fit = true)
                    }
                    if (set != null) Sign(if (open == i) Icons.haut else Icons.bas, 1.1f)
                }
            }
            if (open == i && set != null) {
                val view = PadView.shown(set.padView)
                Line(t.session("common.controllerSeenByGames"), if (turning) t.session("gamepadView.theControllerReconnectsForA") else t.session(PAD_HELP.getValue(view)), under = true, first = true) {
                    Segments(t.session("common.controllerSeenByGames"), PadView.CHOICES.map { it to t.session("gamepadView.$it") }, view) { v -> if (v != set.padView) ui.actions.change { it.copy(padView = v) } }
                }
                val works = said?.pads?.get(p.slot)?.takeIf { it.model != null }?.features.orEmpty()
                if (works.isNotEmpty()) KText(works.map { padFeature(t, it) }.joinToString(" · "), KnStyle.body(e * 0.88f, leading = 1.4f), Modifier.padding(bottom = 0.6f.em), ink(Glass.soft), shaded = false)
            }
        }
    }
}

private val PAD_HELP = mapOf(PadView.AUTO to "gamepadViewHelp.theDualsenseForGamesThat", PadView.DUALSENSE to "gamepadViewHelp.gamesShowTheDualsenseButtons", PadView.XBOX to "gamepadView.gamesSeeItAsAn")

private fun padModel(t: Texts, model: String): String? = when (model) { "xbox", "dualsense" -> t.session("gamepadView.$model"); "dualshock4" -> "DualShock 4"; else -> null }

/** Une fonction de la manette, et pourquoi elle ne marche pas ainsi. */
@Composable
private fun padFeature(t: Texts, f: PadChoice.Feature): String {
    val name = if (f.key == "lightbar") stringResource(R.string.pad_lightbar) else t.session("gamepadFeatures.${f.key}")
    if (f.works) return name
    return "$name (${if (f.why == "xbox") t.session("gamepadFeatures.notAsXbox") else stringResource(R.string.pad_not_here)})"
}

/** Un réglage qui ne change pas en session : gardé pour la prochaine connexion, et sa ligne le dit. */
private fun SessionUi.keep(id: String, change: (HostSettings) -> HostSettings) {
    if (id !in later) later += id
    actions.change(change)
}

/** Les touches que l'appareil garde pour lui : deux colonnes, dans l'ordre de la maquette. */
@Composable
private fun Keys(ui: SessionUi) {
    val t = texts()
    val e = LocalEm.current
    val tv = LocalTv.current
    Column(Modifier.fillMaxWidth()) {
        Heading(t.session("common.keys"))
        Note(t.session("touches.sentToTheComputerEven"), Modifier.padding(top = 0.15f.em, bottom = 0.8f.em))
        val keys = Shortcut.menu(ui.mac)
        Column(Modifier.ground(Glass.line, CutShape(8.dp)).padding(1.dp), Arrangement.spacedBy(1.dp)) {
            keys.chunked(2).forEach { row ->
                Row(horizontalArrangement = Arrangement.spacedBy(1.dp)) {
                    row.forEach { k ->
                        val (name, help) = keyTexts(k)
                        Command({ ui.actions.shortcut(k) }, Modifier.weight(1f), 0.dp, Glass.slab) {
                            Column(Modifier.fillMaxWidth().heightIn(min = if (tv) 78.dp else 54.dp).padding(horizontal = 0.85f.em, vertical = 0.35f.em), Arrangement.Center) {
                                KText(t.session("keys.$name"), KnStyle.body(e * 0.96f, 600, 1.22f), color = ink(Glass.text), maxLines = 1, shaded = false, fit = true)
                                KText(t.session("keys.$help"), KnStyle.body(e * 0.87f, leading = 1.22f), color = ink(Glass.soft), wrap = Wrap.Plain, shaded = false)
                            }
                        }
                    }
                    if (row.size == 1) Box(Modifier.weight(1f).heightIn(min = if (tv) 78.dp else 54.dp).ground(Glass.slab, CutShape(0.dp)))
                }
            }
        }
    }
}

private fun keyTexts(k: Shortcut): Pair<String, String> = when (k) {
    Shortcut.CTRL_ALT_DEL -> "ctrlAltDel" to "lockSwitchUser"
    Shortcut.WIN -> "alone" to "startMenu"
    Shortcut.ALT_TAB -> "altTab" to "switchApps"
    Shortcut.PRINT -> "printScreen" to "screenshot"
    Shortcut.WIN_D -> "d" to "desktop"
    Shortcut.WIN_L -> "l" to "lock"
    Shortcut.ALT_F4 -> "altF4" to "closeTheWindow"
    Shortcut.ESC -> "esc" to "cancel"
    Shortcut.TASK_MANAGER -> "ctrlShiftEsc" to "taskManager"
    Shortcut.F11 -> "f11" to "fullScreen"
    Shortcut.MAC_SWITCH_APP -> "m1" to "switchApp"
    Shortcut.MAC_SPOTLIGHT -> "space" to "spotlight"
    Shortcut.MAC_LOCK -> "q" to "lock"
    Shortcut.MAC_SCREENSHOT -> "n5" to "screenshot"
    Shortcut.MAC_FORCE_QUIT -> "esc2" to "forceQuit"
}

// Ordinateur

@Composable
internal fun ComputerPanel(ui: SessionUi) {
    val t = texts()
    val e = LocalEm.current
    val p = LocalCristal.current
    val tv = LocalTv.current
    val displays by ui.state.displays.collectAsState()
    val current by ui.state.display.collectAsState()
    val watched by ui.state.watchDisplay.collectAsState()
    val watch = ui.watch
    val near = ui.near
    if (near?.adding == true) return AddDisplay(near, ui.computerName)
    val asked = near?.center?.asked?.collectAsState()?.value.orEmpty()
    val list = if (watch != null) watch.screens.map { Triple(it.first, it.second.substringBefore(" — "), it.second.substringAfter(" — ", "")) } else displays.mapIndexed { i, d -> Triple(d.id, t.session("displays.display", "n" to "${i + 1}"), if (d.width > 0) "${d.width} × ${d.height}" else "") }
    val on = if (watch != null) watched else current?.id
    Column {
        if (list.isNotEmpty()) {
            Heading(t.session("displays.displayShown"))
            FlexRow(Modifier.padding(top = 0.6f.em, bottom = 1f.em)) {
                list.forEachIndexed { i, (id, name, size) ->
                    val here = id == on || list.size == 1
                    Command({ if (watch != null) ui.actions.watchScreen(id) else ui.actions.pickDisplay(id) }, Modifier.weight(if (i == 0) (if (tv) 1.265f else 1.3f) else 1f), 6.dp, if (here) Glass.marker else Color(0x4D000000), line = if (here) Color.Unspecified else Color(0x52E3EDF0), selected = here) {
                        Column(Modifier.then(if (here && !LocalInk.current) Modifier.ground(Color.Transparent, CutShape(6.dp), p.accent, 2.dp) else Modifier).then(if (tv) Modifier.height(5.4f.em) else Modifier.heightIn(min = (if (i == 0) 6f else 4.8f).em)).padding(horizontal = 0.5f.em), Arrangement.Center, Alignment.CenterHorizontally) {
                            KText(name, KnStyle.body(e, 600, 1.2f), color = ink(Glass.text), align = 0, maxLines = 1, shaded = false, fit = true)
                            if (size.isNotEmpty()) KText(size, KnStyle.mono(e * (if (tv) 0.8f else 0.84f), tracking = -0.035f), color = ink(Glass.soft), align = 0, maxLines = 1, shaded = false, fit = true)
                        }
                    }
                }
                if (if (near != null) near.canAdd && near.added(asked)?.stage != fr.leslignesclaires.kybernow.core.NearAsk.Stage.OPEN else Available.everything && watch == null) Command({ near?.open(NearWhat.SCREEN) }, Modifier.weight(0.9f), 6.dp) {
                    Column(Modifier.drawBehind { drawRoundRect(Color(0x73E3EDF0), Offset(0.5.dp.toPx(), 0.5.dp.toPx()), Size(size.width - 1.dp.toPx(), size.height - 1.dp.toPx()), CornerRadius(6.dp.toPx()), Stroke(1.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(3.dp.toPx(), 3.dp.toPx())))) }.heightIn(min = (if (tv) 4.416f else 4.8f).em).padding(horizontal = 0.4f.em), Arrangement.Center, Alignment.CenterHorizontally) {
                        Sign(Icons.plus, 1.1f)
                        KText(t.session("displays.addADisplay"), KnStyle.body(e * (if (tv) 0.92f else 0.94f), if (tv) 560 else 400, 1.2f), color = ink(Glass.soft), align = 0, wrap = Wrap.Balance, shaded = false)
                    }
                }
            }
        }
        if (near != null) AddedDisplay(near)
        if (Available.handoff && watch == null && (near?.canContinue ?: Available.everything)) Line(t.session("continueOn.continueOn"), if (near == null) t.session("continueOn.yourSessionOrJustOne") else Near.word("continue_help"), under = !LocalTv.current) { Act(t.session("continueOn.choose"), { near?.open(NearWhat.SESSION) }, if (LocalTv.current) Modifier else Modifier.fillMaxWidth()) }
        if (ui.others.isNotEmpty() && watch == null) {
            Heading(t.session("displays.yourOtherComputers"), Modifier.padding(top = 1f.em, bottom = (if (tv) 0.37f else 0.3f).em))
            ui.others.forEachIndexed { i, o ->
                Row(Modifier.fillMaxWidth().heightIn(min = if (LocalTv.current) 96.dp else 60.dp).drawBehind { if (i > 0) drawRect(Glass.thin, size = Size(size.width, 1.dp.toPx())) }, Arrangement.spacedBy(0.9f.em), Alignment.CenterVertically) {
                    fr.leslignesclaires.kybernow.ui.cristal.MiniBlock(if (tv) 70.dp else 42.dp, tint = o.tint, alive = o.on)
                    Column(Modifier.weight(1f)) { KText(o.name, KnStyle.body(e, 600, 1.25f), color = Glass.text, maxLines = 1, shaded = false, fit = true); KText(t.session(if (o.waking) "displays.wakingTheComputer" else if (o.on) "displays.online" else "displays.offline"), KnStyle.body(e * 0.9f, leading = 1.35f), color = Glass.soft, maxLines = 1, shaded = false) }
                    // Le temps du réveil, la commande reste, grisée : à la télé, le focus y est.
                    if (o.on || o.wakes) Act(t.session(if (o.on) "displays.open" else "displays.wake"), { if (o.on) ui.goTo(o.id) else ui.actions.wakeOther(o.id) }, enabled = o.on || !o.waking, spoken = t.session(if (o.on) "displays.open" else "displays.wake") + ", " + o.name)
                }
            }
        }
        Restore(ui)
        if ((ui.settingsPage != null || Available.everything) && watch == null) Act(t.session("displays.yourComputer"), { ui.actions.openSettings() }, icon = Icons.reglages, bare = true)
    }
}

@Composable private fun FlexRow(modifier: Modifier, content: @Composable androidx.compose.foundation.layout.RowScope.() -> Unit) = Row(modifier.fillMaxWidth(), Arrangement.spacedBy(0.6f.em), Alignment.Bottom, content)
