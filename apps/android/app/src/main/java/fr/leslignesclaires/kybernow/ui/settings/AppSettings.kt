package fr.leslignesclaires.kybernow.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.BuildConfig
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.AccountSummary
import fr.leslignesclaires.kybernow.model.Journal
import fr.leslignesclaires.kybernow.update.UpdateState
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.Appearance
import fr.leslignesclaires.kybernow.ui.cristal.KButton
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.Scale
import fr.leslignesclaires.kybernow.ui.cristal.texts

/** Les réglages de l'app : ce qui vaut pour tous les ordinateurs, sur cet appareil. */
@Composable
internal fun appSections(state: AppSettingsState, actions: AppSettingsActions): List<Section> {
    val t = texts()
    val tv = LocalTv.current
    val me = thisDevice(true)
    fun section(id: String, icon: String, vararg g: SettingGroup, title: String = t.settings("section.$id.title")) =
        Section(id, icon, title, (if (tv) t.maybe("settings", "tv.section.$id.help") else null) ?: t.settings("section.$id.help"), Side.APP, g.toList())
    fun one(vararg s: Setting?) = SettingGroup(null, listOfNotNull(*s))
    val list = ArrayList<Section>()

    // Comptes
    val (syncTitle, syncHelp) = state.syncTexts ?: (stringResource(R.string.account_sync_settings) to stringResource(R.string.account_sync_settings_help))
    list += section("comptes", Icons.accounts, one(
        Setting("comptes", "", "", Control.Own(state.accounts.firstOrNull()?.displayName ?: "") { Accounts(state, actions) }),
        if (state.accounts.isNotEmpty()) Setting("synchro", syncTitle, syncHelp, Control.Switch(state.syncSettings, actions.setSyncSettings)) else null,
        state.deviceCode?.takeIf { it.isNotBlank() }?.let { Setting("codeappareil", stringResource(R.string.account_device_code, "").trimEnd().removeSuffix(":").trimEnd(), stringResource(R.string.account_device_code_help), Control.Own(it) { SelectionContainer { KText(it, KnStyle.mono(17f, 500)) } }) },
    ))

    // Général
    val langs = listOf("auto" to t.settings("app.auto"), "fr" to t.settings("value.langue.0"), "en" to t.settings("value.langue.1"))
    val looks = listOf(Appearance.SYSTEM to t.settings("app.auto"), Appearance.LIGHT to t.settings("value.apparence.0"), Appearance.DARK to t.settings("value.apparence.1"))
    list += section("general", Icons.reglages, one(
        Setting("langue", t.settings("setting.langue.label"), t.settings("setting.langue.help"), Control.Choice(langs.map { Option(it.second) }, langs.indexOfFirst { it.first == state.language }.coerceAtLeast(0)) { actions.setLanguage(langs[it].first) }),
        // Une télé reste sombre.
        if (tv) null else Setting("apparence", t.settings("setting.apparence.label"), t.settings("setting.apparence.help"), Control.Choice(looks.map { Option(it.second) }, looks.indexOfFirst { it.first == state.appearance }.coerceAtLeast(0)) { actions.setAppearance(looks[it].first) }),
        Setting("accueil", t.settings("setting.accueil.label"), t.settings("setting.accueil.help"), Control.Button(t.settings("button.accueil.label"), go = actions.replayWelcome)),
    ))

    // Cet appareil
    val d = state.decoders
    val screen = state.screen
    val vrr = screen.variableRefresh && !tv
    val yes = t.settings("app.decodeOui")
    val facts = buildList {
        add(Triple(state.deviceName, state.deviceOs, false))
        add(Triple(t.settings("app.ecran"), "${screen.current.width} × ${screen.current.height} · ${screen.current.refresh} Hz", false))
        add(Triple(stringResource(R.string.app_settings_vrr), stringResource(if (vrr) R.string.app_settings_available else R.string.app_settings_unavailable), false))
        if (tv || screen.minimalPostProcessing) add(Triple(stringResource(R.string.settings_game_mode), stringResource(if (screen.minimalPostProcessing) R.string.app_settings_available else R.string.app_settings_unavailable), false))
        add(Triple(t.settings("app.sortie"), audioLabel(state.audio), false))
    }
    val formats = listOfNotNull(
        d.hevc?.let { Triple("HEVC", if (d.hevc444) t.settings("app.decodeL.0.1") else yes, false) }, d.h264?.let { Triple("H.264", yes, false) }, d.av1?.let { Triple("AV1", t.settings("app.decodeL.2.1"), false) },
        if (state.pyrowave) Triple("PyroWave", t.settings("app.decodeL.3.1"), false) else null,
    )
    val mics = state.mics
    list += section("appareil", if (tv) Icons.tv else Icons.phone, one(
        Setting("faits", if (tv) t.settings("tv.faits.whatThisTvCanDo") else thisDevice(), "", Control.Own(state.deviceName) { Facts(facts) }, said = if (state.audio.bluetooth) stringResource(R.string.audio_bluetooth_delay) else ""),
        Setting("decode", t.settings("app.decode", "lemoi" to me), t.settings("app.decodeT"), Control.Own(formats.joinToString(" · ") { it.first }) { Facts(formats) }),
        // « Celui du système », puis les micros de l'appareil ; débranché, le choix reste.
        mics?.let { m ->
            val all = listOf<Pair<String?, String>>(null to t.settings("value.quelmicro.0")) + m
            Setting("quelmicro", t.settings("setting.quelmicro.label"), t.settings("setting.quelmicro.help"), Control.Choice(all.map { Option(it.second) }, all.indexOfFirst { it.first == state.micDevice }.coerceAtLeast(0), list = all.size > 3) { actions.setMic(all[it].first) })
        },
        mics?.let { Setting("echo", t.settings("setting.echo.label"), t.settings("setting.echo.help"), Control.Switch(state.voiceProcessing, actions.setVoiceProcessing)) },
        Setting("testpad", t.settings(if (tv) "tv.setting.manettes.label" else "setting.testpad.label"), stringResource(R.string.app_settings_gamepads_help), Control.Button(t.settings(if (tv) "tv.button.manettes" else "button.testpad.label"), go = actions.gamepads)),
    ), title = thisDevice())

    // Raccourcis : toute la liste du cœur, et le rappel.
    state.shortcuts?.let { x ->
        list += section("raccourcis", Icons.clavier, one(
            Setting("liste", x.see, x.shortcut, Control.Button(t.settings("button.licences.label"), go = actions.seeShortcuts)),
            Setting("rappel", x.reminder, x.reminderHelp, Control.Switch(state.shortcutsReminder, actions.setShortcutsReminder)),
        ))
    }

    // Google Play s'occupe des mises à jour de sa version : pas de rubrique.
    if (BuildConfig.SELF_UPDATE) list += section("majapp", Icons.update, one(
        updateSetting(state, actions),
        Setting("canalapp", t.settings("setting.canalapp.label"), t.settings("setting.canalapp.help"), Control.Choice(listOf(Option(t.settings("value.canalapp.0")), Option(t.settings("value.canalapp.1"))), if (state.beta) 1 else 0) { actions.setBeta(it == 1) }),
    ))
    list += section("apropos", Icons.info, one(
        // « 0.13.5 · essai … » pour un APK d'essai (scripts/release-apk.sh --essai).
        Setting("apropos", "KyberNow Link", stringResource(R.string.app_settings_about_body), Control.Fact(Journal.versionLabel(state.version))),
        Setting(
            "journal", t.settings("setting.journal.label"), t.settings(if (tv) "tv.setting.journal.help" else "setting.journal.help"),
            Control.Button(if (state.journalPreparing) stringResource(R.string.journal_preparing) else t.settings(if (tv) "tv.button.journal" else "button.journal.label"), go = actions.sendJournal), enabled = !state.journalPreparing,
        ),
        Setting("licences", t.settings("setting.licences.label"), stringResource(R.string.app_settings_licenses_body), Control.Fact("AGPL-3.0")),
    ))
    return list
}

/** Les comptes de cet appareil : gérer, se déconnecter après confirmation, en ajouter un. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Accounts(state: AppSettingsState, actions: AppSettingsActions) {
    val t = texts()
    val p = LocalCristal.current
    var asking by remember { mutableStateOf<String?>(null) }
    val row = @Composable { content: @Composable () -> Unit -> FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) { content() } }
    Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(14.dp)) {
        if (state.accounts.isEmpty()) KText(stringResource(R.string.account_none), KnStyle.body(16f), color = p.textSecond)
        state.accounts.forEachIndexed { i, a ->
            Column(Modifier.fillMaxWidth().drawBehind { if (i > 0) drawRect(p.line, size = Size(size.width, 1.dp.toPx())) }.padding(top = if (i > 0) 14.dp else 0.dp), Arrangement.spacedBy(3.dp)) {
                KText(a.displayName, KnStyle.body(17f, 620))
                if (a.name.isNotBlank() && a.email.isNotBlank()) KText(a.email, KnStyle.body(15f), color = p.muted)
                KText(a.relayLabel, KnStyle.mono(13f), color = p.muted)
                Spacer(Modifier.height(8.dp))
                if (asking != a.key) row { KButton(t.settings("app.gerer"), { actions.manageAccount(a) }, scale = Scale.Small, icon = Icons.lien); KButton(t.settings("app.sortir"), { asking = a.key }, scale = Scale.Small) }
                else {
                    KText(stringResource(R.string.account_sign_out_confirm, a.displayName), KnStyle.body(15.5f), Modifier.padding(bottom = 6.dp))
                    row { KButton(t.settings("app.sortir"), { asking = null; actions.signOut(a) }, scale = Scale.Small, ink = p.bad); KButton(t.settings("app.annuler"), { asking = null }, scale = Scale.Small) }
                }
            }
        }
        if (state.signingIn) KText(stringResource(R.string.account_signing_in), KnStyle.body(15.5f), color = p.textSecond)
        else row {
            if (state.accounts.isEmpty()) KButton(fr.leslignesclaires.kybernow.ui.account.signInLabel(), actions.signIn, kind = Kind.Primary) else KButton(t.settings("app.ajouter"), actions.addAccount, scale = Scale.Small, icon = Icons.plus)
            if (state.accounts.isEmpty()) KButton(t.settings("app.relais"), actions.otherRelay)
        }
    }
}

/** L'état de la mise à jour de l'app et son bouton : rechercher, télécharger, installer. */
@Composable
private fun updateSetting(state: AppSettingsState, actions: AppSettingsActions): Setting {
    val t = texts()
    val context = LocalContext.current
    val tv = LocalTv.current
    fun mb(b: Long) = android.text.format.Formatter.formatShortFileSize(context, b)
    val said = when (val u = state.update) {
        UpdateState.Idle -> stringResource(R.string.updates_idle)
        UpdateState.Checking -> stringResource(R.string.updates_checking)
        is UpdateState.UpToDate -> t.settings("app.derniere")
        is UpdateState.Available -> stringResource(R.string.updates_available, u.version) + " · " + mb(u.size) + if (u.notes.isBlank()) "" else "\n" + u.notes.trim()
        is UpdateState.Downloading -> stringResource(R.string.updates_downloading, u.version, mb(u.received), mb(u.size))
        is UpdateState.Ready -> stringResource(R.string.updates_ready, u.version)
        is UpdateState.NeedsPermission -> stringResource(if (tv) R.string.updates_permission_tv else R.string.updates_permission)
        is UpdateState.Installing -> stringResource(R.string.updates_installing, u.version)
        is UpdateState.Failed -> stringResource(R.string.updates_failed, u.message)
    }
    val button = when (state.update) {
        is UpdateState.Available -> stringResource(R.string.updates_download)
        is UpdateState.Ready, is UpdateState.NeedsPermission -> stringResource(R.string.updates_install)
        is UpdateState.Checking, is UpdateState.Downloading, is UpdateState.Installing -> null
        else -> t.settings("button.versionapp.label")
    }
    return Setting(
        "versionapp", t.settings("setting.versionapp.label", "version" to state.version), t.settings("setting.versionapp.help"),
        if (button == null) Control.Fact("") else Control.Button(button, primary = state.update.offered != null, go = actions.updateAct), said = said, warn = state.update is UpdateState.Failed,
    )
}
