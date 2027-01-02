package fr.leslignesclaires.kybernow.ui.settings

import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.remember
import androidx.compose.ui.res.stringResource
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.Core
import fr.leslignesclaires.kybernow.core.Native
import fr.leslignesclaires.kybernow.model.AutoSummary
import fr.leslignesclaires.kybernow.model.HostSettings
import fr.leslignesclaires.kybernow.model.Profile
import fr.leslignesclaires.kybernow.model.PyroWaveBlock
import fr.leslignesclaires.kybernow.model.PyroWaveLink
import fr.leslignesclaires.kybernow.model.Screen
import fr.leslignesclaires.kybernow.model.SessionMode
import fr.leslignesclaires.kybernow.model.Upscaling
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.autoChosenBy
import fr.leslignesclaires.kybernow.ui.cristal.Available
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.ui.LocalForm
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.Texts
import fr.leslignesclaires.kybernow.ui.cristal.texts
import fr.leslignesclaires.kybernow.model.PadView

/** « Ce téléphone », « Cette tablette », « Cette télé » ; [inline] : dans une phrase. */
@Composable
internal fun thisDevice(inline: Boolean = false): String {
    val t = texts()
    if (LocalTv.current) return t.settings(if (inline) "tv.thisTv2" else "tv.thisTv")
    val s = stringResource(if (LocalForm.current == FormFactor.TABLET) R.string.this_tablet else R.string.this_phone)
    return if (inline) s.replaceFirstChar { it.lowercase() } else s
}

/** Pourquoi « Texte net » ne se choisit pas ; nul : il se choisit. */
@Composable
internal fun sharpRefused(t: Texts, why: SessionMode.Colours.Refused?): String? = when (why) {
    SessionMode.Colours.Refused.H264 -> t.settings("couleursNon.h264")
    SessionMode.Colours.Refused.AV1 -> t.settings("couleursNon.av1")
    SessionMode.Colours.Refused.DEVICE -> stringResource(R.string.settings_no_sharp_here)
    null -> null
}

/** Ce que la session demandera avec un profil : le plan du cœur, le même que celui de la session. */
internal class Planned(val codec: String, val mbps: Int, val width: Int, val height: Int, val hz: Int, val fullColour: Boolean, val reliable: Boolean, val sharp: Boolean = false)

internal fun planned(state: HostSettingsState, set: HostSettings = state.host.settings): Planned {
    val p = SessionMode.plan(state.host.copy(settings = set), state.decoders, state.screen, set.profile)
    val mbps = p.settings.optInt("mbps").takeIf { it > 0 } ?: set.mbps
    return Planned(p.codec, mbps, p.mode.first, p.mode.second, p.mode.third, p.settings.optBoolean("yuv444") && !state.hdr.on(set.hdr), p.settings.optBoolean("reliable", set.reliable), p.settings.optBoolean("yuv444"))
}

/** Les rubriques de « cet appareil, face à cet ordinateur » : tout se change ici, ordinateur éteint compris. */
@Composable
internal fun deviceSections(state: HostSettingsState, actions: HostSettingsActions): List<Section> {
    val t = texts()
    return listOf(picture(t, state, actions), sound(t, state, actions), controls(t, state, actions), connection(t, state, actions))
}

@Composable
private fun picture(t: Texts, state: HostSettingsState, actions: HostSettingsActions): Section {
    val set = state.host.settings
    val tv = LocalTv.current
    val d = state.decoders
    val name = state.host.name
    val me = thisDevice(true)
    val now = remember(state.host, state.decoders, state.screen, state.hdr) { planned(state) }
    val profile = t.settings("profils.noms.${set.profile.ordinal}")
    val auto = t.settings("formats.auto")

    // Format
    val pw = state.pyrowave
    val codecs = buildList {
        add("auto" to Option(auto, if (now.codec == "pyrowave") t.settings("formats.autoT.2") else if (pw.usable && pw.link != PyroWaveLink.CABLE && set.profile >= Profile.MAX) t.settings("formats.autoT.1") else if (now.codec == "hevc") t.settings("formats.autoT.0") else now.codec.uppercase()))
        if (d.hevc != null) add("hevc" to Option("HEVC", t.settings("formats.hevc")))
        add("h264" to Option("H.264", t.settings("formats.h264")))
        // Un ordinateur qui n'encode pas l'AV1 : visible, avec la raison. Un appareil qui ne le décode pas : absent.
        if (d.av1 != null) add("av1" to Option("AV1", t.settings("formats.av1"), if (state.host.av1) null else if (state.mac) t.settings("formats.av1Mac", "n" to name) else t.settings("formats.av1Non")))
        if (pw.shown) add("pyrowave" to Option("PyroWave", t.settings("formats.pyrowave"), when (pw.block) { PyroWaveBlock.NOT_OFFERED -> t.settings("formats.pyroNon", "n" to name); PyroWaveBlock.NO_DECODER -> stringResource(R.string.pyrowave_no_decoder); null -> null }))
    }
    val pyro = set.codec == "pyrowave" && pw.usable
    val format = Setting(
        "codec", t.settings("setting.codec.label"), t.settings("setting.codec.help"),
        Control.Choice(codecs.map { it.second }, codecs.indexOfFirst { it.first == set.codec }.coerceAtLeast(0), list = true) { i ->
            val v = codecs[i].first
            // Un choix à la main : ce que l'appareil avait retenu de ses décodeurs ne s'impose plus.
            if (v != set.codec) runCatching { Native.decoderForget() }
            // PyroWave quitté : un débit réglé à la main pour lui ramené à celui de HEVC (`limits::mbps_after_pyrowave`).
            actions.update {
                val leaving = it.codec == "pyrowave" && v != "pyrowave" && it.mbps > 0
                it.copy(codec = v, mbps = if (leaving) it.mbps.coerceAtMost(Core.values().hevcAfterPyroWaveMbps) else it.mbps)
            }
        },
        said = if (pyro && pw.link == PyroWaveLink.RELAY) t.settings("formats.relais") else if (pyro && pw.link == PyroWaveLink.WIFI) t.settings("formats.wifi") else if (pyro || set.codec == "av1") t.settings("formats.video") else "",
        warn = pyro && pw.link != PyroWaveLink.CABLE,
    )

    // Débit
    val v = Core.values()
    val most = (if (now.codec == "pyrowave") v.manualMbpsMaxPyroWave else v.manualMbpsMax).takeIf { it > 0 } ?: 300
    val tested = AutoSummary.parse(set.autoResult)
    val chosenBy = if (set.profile == Profile.AUTO && !set.custom) autoChosenBy(set) else null
    val rate = Setting(
        "debit", t.settings("setting.debit.label"), t.settings("setting.debit.help"),
        Control.Level(
            now.mbps.coerceAtLeast(5), 5, most, 5, "Mbit/s", log = true, who = if (set.mbps > 0) t.settings("debit.main") else t.settings("debit.choisi", "p" to profile),
            back = if (set.mbps > 0) t.settings("debit.reprendre", "x" to "${planned(state, set.copy(mbps = 0)).mbps}") to { actions.update { it.copy(mbps = 0) } } else null,
        ) { m -> actions.update { it.copy(mbps = m) } },
        said = listOfNotNull(
            if (set.mbps > 300 && now.codec != "pyrowave" && pw.link != PyroWaveLink.CABLE) t.settings("debit.exces") else null,
            if (state.cellular) fr.leslignesclaires.kybernow.model.MobileData.cost(androidx.compose.ui.platform.LocalContext.current, now.mbps) else null,
        ).joinToString(" "), warn = true,
    )
    val test = Setting(
        "testreseau", if (tv) t.settings("test.titre") else "", chosenBy ?: t.settings(if (tested == null) "debit.jamais" else "profils.phrases.3"),
        Control.Button(t.settings(if (tested == null) "debit.tester" else "debit.refaire")) { actions.retest() },
    )

    // Couleurs : le texte net se choisit ; sans choix, le profil décide (Bureau, Max). Le HDR et lui ne vont pas ensemble.
    val hdr = state.hdr
    val hdrOn = hdr.on(set.hdr)
    val tones = remember(state.host, state.decoders, state.screen) { SessionMode.colours(state.host, state.decoders, SessionMode.screenMode(state.screen, set)) }
    val noSharp = sharpRefused(t, tones.refused)
    val colour = if (hdrOn) 2 else if (now.fullColour) 1 else 0
    val colours = Setting(
        "couleurs", t.settings("setting.couleurs.label"), t.settings("setting.couleurs.help"),
        Control.Choice(
            listOfNotNull(
                Option(t.settings("value.couleurs.0"), t.settings("couleursT.0")),
                Option(t.settings("value.couleurs.1"), t.settings("couleursT.1"), noSharp),
                // Rien d'un HDR sur un écran qui ne l'est pas.
                if (hdr.shown) Option(t.settings("value.couleurs.2"), t.settings("couleursT.2"), if (hdr.available) null else hdr.reason ?: "") else null,
            ),
            colour,
        ) { i -> actions.update { if (i == 2) it.copy(hdr = true) else it.withSharp(i == 1, tones.byProfile).copy(hdr = if (hdrOn) false else it.hdr) } },
        said = if (hdr.shown && !hdr.available) hdr.reason.orEmpty() else t.settings("couleursT.$colour"),
    )
    val transport = Setting(
        "transport", t.settings("setting.transport.label"), t.settings("setting.transport.help"),
        Control.Choice(listOf(0, 1).map { Option(t.settings("value.transport.$it"), t.settings("transportT.$it")) }, if (set.reliable) 1 else 0) { i -> actions.update { it.withTransport(i == 1) } },
        said = t.settings("transportT." + if (set.reliable) 1 else 0),
    )

    // Quel que soit le profil
    val context = androidx.compose.ui.platform.LocalContext.current
    val enlarge = upscaling(
        "", t.settings("setting.agrandir.label"), t.settings("setting.agrandir.help", "lemoi" to me), t.settings("setting.nettete.label"), t.settings("setting.nettete.help"),
        state.host.id, set.upscale, set.profile.id, set.sharpness, now.width to now.height, state.screen.current.width to state.screen.current.height, hdrOn,
        { on -> actions.update { it.copy(upscale = on) } }, { n -> actions.update { it.copy(sharpness = n) } },
    )
    val adaptive = Setting("adaptatif", t.settings("setting.adaptatif.label"), t.settings("setting.adaptatif.help"), Control.Switch(set.adaptive) { on -> actions.update { it.copy(adaptive = on) } }, said = if (now.codec == "pyrowave" || pyro) t.settings("debit.pause") else "")
    val sizes = listOf(0, 2160, 1440, 1080, 720)
    val size = Setting(
        "def", t.settings("setting.def.label"), t.settings("setting.def.help", "l" to "${state.screen.current.width}", "h" to "${state.screen.current.height}"),
        Control.Choice(sizes.map { Option(if (it == 0) t.settings("value.def.0") else if (it == 2160) t.settings("value.def.1") else "${it}p") }, sizes.indexOf(set.resolution).coerceAtLeast(0)) { i -> actions.update { it.copy(resolution = sizes[i]) } },
    )
    val best = state.screen.bestRefresh(state.screen.current.width, state.screen.current.height)
    val rates = refreshes(state.screen, set.refresh)
    val hz = Setting(
        "hz", t.settings("setting.hz.label"), t.settings("setting.hz.help", "hz" to "$best"),
        Control.Choice(rates.map { Option(if (it == 0) t.settings("value.hz.0") else "$it") }, rates.indexOf(set.refresh).coerceAtLeast(0)) { i -> actions.update { it.copy(refresh = rates[i]) } },
    )
    val always = buildList {
        add(adaptive)
        add(size)
        addAll(enlarge)
        add(hz)
        add(Setting(
            "virtuelici", stringResource(R.string.settings_virtual_display), stringResource(if (state.host.virtualDisplay) R.string.settings_virtual_display_help else R.string.settings_virtual_display_none),
            Control.Switch(set.virtualDisplay && state.host.virtualDisplay) { on -> actions.update { it.copy(virtualDisplay = on) } }, enabled = state.host.virtualDisplay,
        ))
        // Android ne sait montrer que l'image la plus récente : rien à choisir, la ligne le dit.
        add(Setting("sync", t.settings("setting.sync.label"), stringResource(R.string.settings_frame_display_help), Control.Fact(stringResource(R.string.settings_frame_immediate))))
        add(Setting("garder", t.settings("setting.garder.label"), t.settings("setting.garder.help"), Control.Switch(set.keepPicture) { on -> actions.update { it.copy(keepPicture = on) } }))
        // La sortie HDMI change de mode à la télé seulement ; un téléphone prend déjà la fréquence de la session.
        if (tv) add(Setting("caler", t.settings("tv.setting.caler.label"), t.settings("tv.setting.caler.help"), Control.Switch(set.matchDisplay) { on -> actions.update { it.copy(matchDisplay = on) } }))
        if (tv || state.screen.minimalPostProcessing) add(Setting(
            "modejeu", stringResource(R.string.settings_game_mode), stringResource(if (state.screen.minimalPostProcessing) R.string.settings_game_mode_help else R.string.settings_game_mode_unsupported),
            Control.Switch(set.gameMode && state.screen.minimalPostProcessing) { on -> actions.update { it.copy(gameMode = on) } }, enabled = state.screen.minimalPostProcessing,
        ))
    }
    val chosen = buildList {
        // À la télé, le profil est la première ligne ; ailleurs, il est en tête de page.
        if (tv) add(Setting("profil", t.settings("tv.profile"), t.settings("profils.phrases.${set.profile.ordinal}"), Control.Choice((0..3).map { Option(t.settings("profils.noms.$it"), t.settings("profils.phrases.$it")) }, set.profile.ordinal) { actions.pick(Profile.entries[it]) }))
        add(format); add(rate)
        if (!tv || tested != null) add(test)
        add(colours); add(transport)
    }
    return Section(
        "image", Icons.image, t.settings("section.image.title"), t.settings("section.image.help"), Side.DEVICE,
        listOf(SettingGroup(t.settings("groupes.0"), chosen), SettingGroup(t.settings("groupes.1"), always)),
        lead = { PictureLead(state, actions, now) },
    )
}

/**
 * « Agrandir l'image » et « Netteté » d'un ordinateur ou d'une console (docs/agrandissement.md) ; [choice] nul : rien de
 * choisi. [from] : l'image que la session demandera ; [to] : cet écran. Vide : un téléviseur, une puce qui ne sait pas,
 * ou un boîtier qui n'a rien à agrandir. [hdr] : la session sera en HDR, la ligne est grisée et dit pourquoi.
 */
@Composable
internal fun upscaling(
    prefix: String, label: String, help: String, sharpLabel: String, sharpHelp: String, host: String, choice: Boolean?, profile: String, sharpness: Int,
    from: Pair<Int, Int>, to: Pair<Int, Int>, hdr: Boolean, set: (Boolean) -> Unit, sharpen: (Int) -> Unit,
): List<Setting> {
    val t = texts()
    val context = androidx.compose.ui.platform.LocalContext.current
    val television = remember { Upscaling.television(context, context.getSystemService(android.hardware.display.DisplayManager::class.java)?.getDisplay(android.view.Display.DEFAULT_DISPLAY)) }
    // Un choix « allumé » coupé en pleine session : seule la session le sait.
    val live = remember { Upscaling.live?.takeIf { it.host == host } }
    val cut = live?.view?.collectAsState()?.value?.takeIf { it.cut && choice == true }
    val kept = remember(choice, profile, hdr) { if (television) null else Upscaling.setting(choice, profile, Upscaling.onBattery(context), hdr) }
    val u = kept?.takeIf { it.hdr } ?: cut ?: kept
    val small = Upscaling.worth(from, to)
    if (u == null || (!small && LocalTv.current)) return emptyList()
    fun said(s: Pair<Int, Int>) = "${s.first} × ${s.second}"
    return listOfNotNull(
        Setting(
            "${prefix}agrandir", label, help,
            Control.Switch(u.on) { on ->
                if (on) runCatching { Native.upscaleForgive(profile) }
                set(on)
                if (on) live?.again?.invoke()
            },
            said = u.help.takeIf { small || !u.hdr }.orEmpty().ifEmpty { if (!small) Core.upscaleNothing(from, to) else t.settings(if (u.on) "upscaling.etat" else "upscaling.coupe", "a" to said(from), "b" to said(to)) },
            warn = u.cut, enabled = !u.hdr,
        ),
        // Sans objet en HDR.
        if (u.hdr) null else Setting("${prefix}nettete", sharpLabel, sharpHelp, Control.Level(sharpness, 0, 100, 5, "%", go = sharpen), enabled = u.on),
    )
}

/**
 * Les images par seconde à choisir : celles que cet écran sait montrer (120 en 1080p sur une télé 4K, 90, 50…), et toujours
 * 60 et 30. « Comme cet écran » (0) prend déjà la plus haute à sa définition : elle n'est pas redite. [now] reste, même
 * venue d'un autre écran.
 */
internal fun refreshes(screen: Screen, now: Int): List<Int> {
    val best = screen.bestRefresh(screen.current.width, screen.current.height)
    val more = (screen.modes.map { it.refresh }.filter { it >= 30 && it != best } + 60 + 30 + listOf(now).filter { it > 0 }).distinct().sortedDescending()
    return listOf(0) + more
}

@Composable
private fun sound(t: Texts, state: HostSettingsState, actions: HostSettingsActions): Section {
    val set = state.host.settings
    val tv = LocalTv.current
    val ways = listOf("auto", "stereo", "5.1", "7.1", "computer")
    val list = buildList {
        add(Setting("voies", t.settings("setting.voies.label"), t.settings("setting.voies.help"), Control.Choice(ways.indices.map { Option(t.settings("value.voies.$it")) }, ways.indexOf(set.audio).coerceAtLeast(0)) { i -> actions.update { it.copy(audio = ways[i]) } }))
        // Le même interrupteur que celui de la session ; l'autorisation se demande au premier départ d'une session micro allumé.
        if (state.microphone) add(Setting("micro", t.settings("setting.micro.label"), t.settings("setting.micro.help", "n" to state.host.name), Control.Switch(set.microphone) { on -> actions.update { it.copy(microphone = on) } }))
        // Une fois que l'ordinateur l'a proposée (docs/webcam.md).
        if (set.cameraSeen) add(Setting("camera", t.settings("setting.camera.label"), t.settings("setting.camera.help").noKeys(), Control.Choice(listOf(Option("720p"), Option("1080p")), if (set.camera1080) 1 else 0) { i -> actions.update { it.copy(camera1080 = i == 1) } }))
    }
    return Section("son", Icons.sound, t.settings(if (tv) "tv.section.son.label" else "section.son.title"), t.settings(if (tv) "tv.section.son.help" else "section.son.help"), Side.DEVICE, listOf(SettingGroup(null, list)))
}

@Composable
private fun controls(t: Texts, state: HostSettingsState, actions: HostSettingsActions): Section {
    val set = state.host.settings
    val tv = LocalTv.current
    val list = buildList {
        add(Setting("souris", t.settings("setting.souris.label"), t.settings("setting.souris.help").noKeys(), Control.Choice((0..2).map { Option(t.settings("value.souris.$it")) }, set.mouse.coerceIn(0, 2)) { i -> actions.update { it.copy(mouse = i) } }))
        if (!tv) {
            add(Setting("toucher", stringResource(R.string.settings_touch), t.session("toucher.touchpadTheWholeScreenMoves"), Control.Choice(listOf(Option(t.session("touch.touchpad")), Option(t.session("touch.directTouch"))), if (set.directTouch) 1 else 0) { i -> actions.update { it.copy(directTouch = i == 1) } }))
            add(Setting("clavauto", t.settings("setting.clavauto.label"), t.settings("setting.clavauto.help"), Control.Switch(set.autoKeyboard) { on -> actions.update { it.copy(autoKeyboard = on) } }))
        }
        val pen = remember { Core.penTexts() }
        if (pen.choices.isNotEmpty()) add(Setting("stylet", pen.title, pen.help, Control.Choice(pen.choices.map { Option(it.second) }, pen.choices.indexOfFirst { it.first == set.pen }.coerceAtLeast(0)) { i -> actions.update { it.copy(pen = pen.choices[i].first) } }))
        // Face à une Station Mac seulement : un clavier de PC tape les raccourcis du Mac avec Ctrl.
        if (state.mac) add(Setting("cmd", stringResource(R.string.settings_ctrl_command), stringResource(R.string.settings_ctrl_command_help), Control.Switch(set.ctrlCommand ?: true) { on -> actions.update { it.copy(ctrlCommand = on) } }))
        add(Setting(
            "manette", t.settings("setting.manette.label"), t.settings("setting.manette.help", "n" to state.host.name),
            Control.Choice(
                listOf("theDualsenseForGamesThat", "gamesShowTheDualsenseButtons", "forGamesThatOnlyKnow").mapIndexed { i, h -> Option(t.settings("value.manette.$i"), t.session("gamepadViewHelp.$h")) }, PadView.CHOICES.indexOf(PadView.shown(set.padView)),
            ) { i -> if (PadView.CHOICES[i] != set.padView) actions.update { it.copy(padView = PadView.CHOICES[i]) } },
        ))
        if (tv) add(Setting("menuretour", t.settings("tv.setting.menuretour.label"), t.settings("tv.setting.menuretour.help"), Control.Switch(set.backOpensMenu) { on -> actions.update { it.copy(backOpensMenu = on) } }))
        add(Setting("menucombo", t.settings("tv.setting.menucombo.label"), t.settings("tv.setting.menucombo.help"), Control.Switch(set.combo) { on -> actions.update { it.copy(combo = on) } }))
        val guides = listOf("game" to t.settings("tv.value.guide.0"), "long" to t.settings("tv.value.guide.1"), "system" to stringResource(R.string.settings_guide_system))
        add(Setting("guide", t.settings("tv.setting.guide.label"), t.settings("tv.setting.guide.help"), Control.Choice(guides.map { Option(it.second) }, guides.indexOfFirst { it.first == set.guide }.coerceAtLeast(0)) { i -> actions.update { it.copy(guide = guides[i].first) } }))
        add(Setting("vibrations", t.settings("tv.setting.vibrations.label"), t.settings("tv.setting.vibrations.help"), Control.Switch(state.vibrates) { on -> actions.setVibrates(on) }))
        // Le presse-papiers ne passe pas à la télé (SessionActivity.start).
        if (!tv) add(Setting("presse", t.settings("setting.presse.label"), t.settings("setting.presse.help"), Control.Switch(set.clipboard) { on -> actions.update { it.copy(clipboard = on) } }))
    }
    val pad = if (tv) emptyList() else listOf(
        Setting("padecran", stringResource(R.string.pad_on_screen), stringResource(R.string.pad_on_screen_help), Control.Switch(set.onScreenPad) { on -> actions.update { it.copy(onScreenPad = on) } }),
        Setting("paddispo", stringResource(R.string.pad_layout), "", Control.Choice(listOf(Option(t.session("onScreenPad.full")), Option(t.session("onScreenPad.simple"))), if (set.padSimple) 1 else 0) { i -> actions.update { it.copy(padLayout = if (i == 1) "simple" else "full") } }),
        Setting("padtaille", stringResource(R.string.pad_size), "", Control.Choice(listOf(R.string.pad_size_small, R.string.pad_size_medium, R.string.pad_size_large).map { Option(stringResource(it)) }, set.padSize.coerceIn(0, 2)) { i -> actions.update { it.copy(padSize = i) } }),
        Setting("padopacite", stringResource(R.string.pad_opacity), "", Control.Choice(HostSettings.PAD_OPACITIES.map { Option(stringResource(R.string.settings_percent, it)) }, HostSettings.PAD_OPACITIES.indexOf(set.padOpacity).coerceAtLeast(0)) { i -> actions.update { it.copy(padOpacity = HostSettings.PAD_OPACITIES[i]) } }),
        // Sans vibreur, pas de réglage : la ligne le dit, seul le retour visuel reste.
        if (state.vibrator) Setting("padvibre", stringResource(R.string.pad_haptics), "", Control.Choice(listOf(R.string.pad_haptics_off, R.string.pad_haptics_light, R.string.pad_haptics_medium, R.string.pad_haptics_strong).map { Option(stringResource(it)) }, set.padHaptics.coerceIn(0, 3)) { i -> actions.update { it.copy(padHaptics = i) } })
        else Setting("padvibre", stringResource(R.string.pad_haptics), stringResource(R.string.pad_haptics_none), Control.Fact("—"), enabled = false),
    )
    return Section(
        "commandes", Icons.pad, t.settings("section.commandes.title"), t.settings(if (tv) "tv.section.commandes.help" else "section.commandes.help"), Side.DEVICE,
        listOfNotNull(SettingGroup(null, list), SettingGroup(t.session("common.onScreenController"), pad).takeIf { pad.isNotEmpty() }),
    )
}

@Composable
private fun connection(t: Texts, state: HostSettingsState, actions: HostSettingsActions): Section {
    val set = state.host.settings
    val list = buildList {
        val last = state.host.last
        add(Setting("derniere", t.settings("lastSession.0"), if (last == null) stringResource(R.string.last_none) else "", if (last == null) Control.Fact("—") else Control.Own(lastShort(last)) { LastSessionView(last, state.now) }))
        // Absente face à une Station d'avant ; grisée, avec la raison, si Admin ne l'autorise pas.
        val allowed = state.directAllowed ?: true.takeIf { Available.everything }
        if (Available.directPath && allowed != null) {
            val open = allowed || state.allowDirect != null
            add(Setting("chemin", t.settings("setting.chemin.label"), t.settings("setting.chemin.help", "n" to state.host.name, "lemoi" to thisDevice(true)), Control.Fact(t.session(if (state.status.away) "common.viaTheRelay" else "common.direct"))))
            add(Setting("directe", t.settings("setting.directe.label"), if (open) t.settings("setting.directe.help") else t.settings("path.adm", "n" to state.host.name), Control.Switch(set.direct && allowed) { on ->
                if (on && !allowed) state.allowDirect?.invoke()
                actions.update { it.copy(direct = on) }
            }, said = if (state.directForAll) t.settings("path.tous") else "", warn = state.directForAll, enabled = open))
            add(Setting("invrelais", t.settings("setting.invrelais.label"), t.settings("setting.invrelais.help"), Control.Fact(t.session("common.viaTheRelay"))))
        }
        add(Setting("reconnexion", t.settings("setting.reconnexion.label"), t.settings("setting.reconnexion.help"), Control.Switch(set.reconnect) { on -> actions.update { it.copy(reconnect = on) } }))
        val target = state.host.wakeTargets.firstOrNull()
        add(Setting("reveilici", stringResource(R.string.settings_wake), stringResource(R.string.settings_wake_help), Control.Own(if (target != null) stringResource(R.string.settings_wake_ready) else "—") { WakeAddress(state.host, actions) }))
    }
    return Section("connexion", Icons.route, t.settings("section.connexion.title"), t.settings("section.connexion.help"), Side.DEVICE, listOf(SettingGroup(null, list)))
}
