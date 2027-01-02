package fr.leslignesclaires.kybernow.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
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
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.BuildConfig
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.model.Journal
import fr.leslignesclaires.kybernow.update.UpdateState
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.Appearance
import fr.leslignesclaires.kybernow.ui.cristal.KButton
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.core.Near
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.account.signInLabel
import fr.leslignesclaires.kybernow.ui.cristal.MiniBlock
import fr.leslignesclaires.kybernow.ui.cristal.Scale
import fr.leslignesclaires.kybernow.ui.cristal.texts

/** Les réglages de l'app : ce qui vaut pour tous les ordinateurs, sur cet appareil. */
@Composable
internal fun appSections(state: AppSettingsState, actions: AppSettingsActions, signOut: (fr.leslignesclaires.kybernow.core.AccountSummary) -> Unit = actions.signOut): List<Section> {
    val t = texts()
    val tv = LocalTv.current
    val me = thisDevice(true)
    fun section(id: String, icon: String, vararg g: SettingGroup, title: String = t.settings("section.$id.title"), lead: (@Composable () -> Unit)? = null, card: (@Composable () -> Unit)? = null, open: (() -> Unit)? = null) =
        Section(id, icon, title, (if (tv) t.maybe("settings", "tv.section.$id.help") else null) ?: t.settings("section.$id.help"), Side.APP, g.toList(), lead = lead, card = card, open = open)
    fun one(vararg s: Setting?) = SettingGroup(null, listOfNotNull(*s))
    val list = ArrayList<Section>()

    // Comptes
    val (syncTitle, syncHelp) = state.syncTexts ?: (stringResource(R.string.account_sync_settings) to stringResource(R.string.account_sync_settings_help))
    val none = stringResource(R.string.account_none)
    // À la télé, un compte est une ligne et ses actions ; ailleurs, tout se tient dans la page.
    val accounts = if (!tv) listOf(Setting("comptes", "", "", Control.Own(state.accounts.firstOrNull()?.displayName ?: "") { Accounts(state, actions) })) else buildList {
        state.accounts.forEach { a ->
            val acts = listOf(
                Option(t.settings("app.gerer"), a.console), Option(t.settings("app.sortir"), stringResource(R.string.account_sign_out_confirm, a.displayName)),
            )
            add(Setting("compte.${a.key}", a.displayName, listOf(a.email, a.relayLabel).filter { it.isNotBlank() }.joinToString(" · "), Control.Choice(acts, -1) { if (it == 0) actions.manageAccount(a) else signOut(a) }))
        }
        if (state.signingIn) add(Setting("connexion", stringResource(R.string.account_signing_in), "", Control.Fact(""), enabled = false))
        else {
            val join = if (state.accounts.isEmpty()) signInLabel() else t.settings("app.ajouter")
            add(Setting("ajouter", join, t.settings("tv.comptes.1"), Control.Button("", go = if (state.accounts.isEmpty()) actions.signIn else actions.addAccount)))
            if (state.accounts.isEmpty()) add(Setting("relais", t.settings("app.relais"), t.settings("app.relaisT", "relais" to fr.leslignesclaires.kybernow.core.Accounts.relayLabel(fr.leslignesclaires.kybernow.core.Accounts.DEFAULT_RELAY)), Control.Button("", go = actions.otherRelay)))
        }
    }
    list += section("comptes", Icons.accounts, SettingGroup(null, accounts + listOfNotNull(
        if (state.accounts.isNotEmpty()) Setting("synchro", syncTitle, syncHelp, Control.Switch(state.syncSettings, actions.setSyncSettings)) else null,
        state.deviceCode?.takeIf { it.isNotBlank() }?.let { Setting("codeappareil", stringResource(R.string.account_device_code, "").trimEnd().removeSuffix(":").trimEnd(), stringResource(R.string.account_device_code_help), Control.Own(it) { SelectionContainer { KText(it, KnStyle.mono(17f, 500)) } }) },
    )), card = { TvAccounts(state.accounts, none) })

    // Général
    val langs = listOf("auto" to t.settings("app.auto"), "fr" to t.settings("value.langue.0"), "en" to t.settings("value.langue.1"))
    val looks = listOf(Appearance.SYSTEM to t.settings("app.auto"), Appearance.LIGHT to t.settings("value.apparence.0"), Appearance.DARK to t.settings("value.apparence.1"))
    list += section("general", Icons.reglages, one(
        Setting("langue", t.settings("setting.langue.label"), t.settings("setting.langue.help"), Control.Choice(langs.map { Option(it.second) }, langs.indexOfFirst { it.first == state.language }.coerceAtLeast(0)) { actions.setLanguage(langs[it].first) }),
        // Une télé reste sombre.
        if (tv) null else Setting("apparence", t.settings("setting.apparence.label"), t.settings("setting.apparence.help"), Control.Choice(looks.map { Option(it.second) }, looks.indexOfFirst { it.first == state.appearance }.coerceAtLeast(0)) { actions.setAppearance(looks[it].first) }),
        Setting("sons", t.settings("setting.sons.label"), t.settings("setting.sons.help"), Control.Switch(state.sounds, actions.setSounds)),
        state.mobile?.let { on -> Setting("mobile", stringResource(R.string.mobile_setting), if (on) "" else stringResource(R.string.mobile_setting_help), Control.Switch(on, actions.setMobile), said = if (on) stringResource(R.string.mobile_cost) else "", warn = on) },
        Setting("accueil", t.settings("setting.accueil.label"), t.settings("setting.accueil.help"), Control.Button(t.settings("button.accueil.label"), go = actions.replayWelcome)),
    ), card = { TvHello() })

    // Cet appareil
    val d = state.decoders
    val screen = state.screen
    val vrr = screen.variableRefresh && !tv
    val yes = t.settings("app.decodeOui")
    val size = "${screen.current.width} × ${screen.current.height} · ${screen.current.refresh} Hz"
    val facts = buildList {
        add(Triple(t.settings("app.sortie"), audioLabel(state.audio), false))
        add(Triple(stringResource(R.string.app_settings_vrr), stringResource(if (vrr) R.string.app_settings_available else R.string.app_settings_unavailable), false))
        if (screen.minimalPostProcessing) add(Triple(stringResource(R.string.settings_game_mode), stringResource(R.string.app_settings_available), false))
    }
    // Un voyant éteint : ce que cet appareil ne sait pas décoder.
    val no = stringResource(R.string.app_settings_unavailable)
    val formats = listOfNotNull(
        Triple("HEVC", if (d.hevc == null) no else if (d.hevc444) t.settings("app.decodeL.0.1") else yes, d.hevc != null), Triple("H.264", if (d.h264 != null) yes else no, d.h264 != null),
        Triple("AV1", if (d.av1 != null) t.settings("app.decodeL.2.1") else no, d.av1 != null), Triple("PyroWave", if (state.pyrowave) t.settings("app.decodeL.3.1") else no, state.pyrowave),
    )
    val tvFacts = if (!tv) emptyList() else listOf(
        t.settings("tv.faits.rows.0.0") to size, t.settings("tv.faits.rows.1.0") to formats.filter { it.third }.joinToString(", ") { it.first }, t.settings("tv.faits.rows.2.0") to if (d.hevc444) yes else no,
        t.settings("tv.faits.rows.3.0") to audioLabel(state.audio), stringResource(R.string.settings_game_mode) to stringResource(if (screen.minimalPostProcessing) R.string.app_settings_available else R.string.app_settings_unavailable),
    )
    val journal = Setting(
        "journal", t.settings("setting.journal.label"), t.settings(if (tv) "tv.setting.journal.help" else "setting.journal.help"),
        Control.Button(if (state.journalPreparing) stringResource(R.string.journal_preparing) else t.settings(if (tv) "tv.button.journal" else "button.journal.label"), go = actions.sendJournal), enabled = !state.journalPreparing,
        card = { TvJournalInside() },
    )
    val pads = Setting("testpad", t.settings(if (tv) "tv.setting.manettes.label" else "setting.testpad.label"), stringResource(R.string.app_settings_gamepads_help), Control.Button(t.settings(if (tv) "tv.button.manettes" else "button.testpad.label"), go = actions.gamepads))
    val mics = state.mics
    list += section("appareil", if (tv) Icons.tv else Icons.phone, one(
        if (tv) null else Setting("faits", "", "", Control.Own { Facts(facts) }, said = if (state.audio.bluetooth) stringResource(R.string.audio_bluetooth_delay) else ""),
        // « Celui du système », puis les micros de l'appareil ; débranché, le choix reste.
        mics?.let { m ->
            val all = listOf<Pair<String?, String>>(null to t.settings("value.quelmicro.0")) + m
            Setting("quelmicro", t.settings("setting.quelmicro.label"), t.settings("setting.quelmicro.help"), Control.Choice(all.map { Option(it.second) }, all.indexOfFirst { it.first == state.micDevice }.coerceAtLeast(0), list = all.size > 3) { actions.setMic(all[it].first) })
        },
        mics?.let { Setting("echo", t.settings("setting.echo.label"), t.settings("setting.echo.help"), Control.Switch(state.voiceProcessing, actions.setVoiceProcessing)) },
        if (tv) pads else null,
        if (tv) journal else null,
    ), *listOfNotNull(accepted(state, actions, tv)).toTypedArray(), title = thisDevice(), lead = if (tv) null else ({ Decodes(state.deviceName to size, formats) }), card = { TvFacts(t.settings("tv.faits.whatThisTvCanDo"), tvFacts) })

    // Manettes : sa page à elle, la même qu'à la télé.
    if (!tv) list += section("manettes", Icons.sticks, one(pads), open = actions.gamepads)

    // Raccourcis : ceux du clavier dans la page, toute la liste du cœur derrière « Voir la liste », et le rappel.
    state.shortcuts?.let { x ->
        val keys = state.shortcutKeys
        val remote = (0..3).map { t.settings("tv.raccourcis.$it.0") to t.settings("tv.raccourcis.$it.1") }
        list += section("raccourcis", if (tv) Icons.pad else Icons.clavier, one(
            Setting("liste", x.see, x.shortcut, Control.Button(t.settings("button.licences.label"), go = actions.seeShortcuts)),
            Setting("rappel", x.reminder, x.reminderHelp, Control.Switch(state.shortcutsReminder, actions.setShortcutsReminder)),
        ), lead = if (keys == null || tv) null else ({ KeysLead(keys) }), card = { TvFacts(x.title, remote) })
    }

    // Google Play s'occupe des mises à jour de sa version : pas de lignes. À la télé, elles sont dans « À propos ».
    val updates = if (!BuildConfig.SELF_UPDATE) emptyList() else listOf(
        updateSetting(state, actions),
        Setting("canalapp", t.settings("setting.canalapp.label"), t.settings("setting.canalapp.help"), Control.Choice(listOf(Option(t.settings("value.canalapp.0")), Option(t.settings("value.canalapp.1"))), if (state.beta) 1 else 0) { actions.setBeta(it == 1) }),
    )
    if (!tv && updates.isNotEmpty()) list += section("majapp", Icons.update, SettingGroup(null, updates))
    // « 0.13.5 · essai … » pour un APK d'essai (scripts/release-apk.sh --essai).
    val version = Journal.versionLabel(state.version)
    val licences = Setting("licences", t.settings("setting.licences.label"), stringResource(R.string.app_settings_licenses_body), Control.Fact("AGPL-3.0"))
    val made = Setting("apropos", "KyberNow Link", stringResource(R.string.app_settings_about_body), Control.Fact(""))
    list += section("apropos", Icons.info, SettingGroup(null, if (tv) updates + made + licences else listOf(journal, made, licences)), lead = if (tv) null else ({ AboutLead(version + " · " + state.deviceOs) }), card = { TvAbout(version) })
    return list
}

/** « Appareils acceptés » : absent tant qu'il n'y en a pas. Retirés, ils poseront de nouveau la question. */
private fun accepted(state: AppSettingsState, actions: AppSettingsActions, tv: Boolean): SettingGroup? = state.accepted.takeIf { it.isNotEmpty() }?.let { list ->
    SettingGroup(Near.word("accepted"), list.map { c ->
        val about = if (c.never) Near.word("accepted_never", "computer" to c.computerName) else if (c.from == null) Near.word("accepted_here") else Near.word("accepted_from", "computer" to c.computerName)
        // Les lignes de la télé n'ont pas de titre de groupe : l'aide le dit.
        Setting("accepte.${c.id}", c.from?.name ?: c.computerName, if (tv) Near.word("accepted") + ". " + about else about, Control.Button(Near.word("accepted_drop")) { actions.dropAccepted(c) })
    })
}

/** Les comptes de cet appareil : gérer, se déconnecter après confirmation, en ajouter un. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Accounts(state: AppSettingsState, actions: AppSettingsActions) {
    val t = texts()
    val p = LocalCristal.current
    var asking by remember { mutableStateOf<String?>(null) }
    // Les boutons à côté du nom quand la page en a la place, textes agrandis compris.
    val wide = LocalTablet.current && LocalPageWidth.current / androidx.compose.ui.platform.LocalDensity.current.fontScale >= 640f
    val row = @Composable { content: @Composable () -> Unit -> FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp), itemVerticalAlignment = androidx.compose.ui.Alignment.CenterVertically) { content() } }
    val under = Modifier.fillMaxWidth().drawBehind { drawRect(p.line, Offset(0f, size.height - 1.dp.toPx()), Size(size.width, 1.dp.toPx())) }
    Column(Modifier.fillMaxWidth()) {
        if (state.accounts.isEmpty()) KText(stringResource(R.string.account_none), KnStyle.body(16f), Modifier.padding(bottom = 14.dp), p.textSecond)
        else Spacer(Modifier.fillMaxWidth().height(1.dp).drawBehind { drawRect(p.line) })
        state.accounts.forEachIndexed { i, a ->
            val who = @Composable { m: Modifier ->
                Row(m.semantics(mergeDescendants = true) {}, Arrangement.spacedBy(18.dp), androidx.compose.ui.Alignment.CenterVertically) {
                    MiniBlock(58.dp, tint = accountTint(i))
                    Column(Modifier.weight(1f)) {
                        KText(a.displayName, KnStyle.body(18f, 620))
                        if (a.name.isNotBlank() && a.email.isNotBlank()) KText(a.email, KnStyle.body(15f, leading = 1.4f), color = p.muted)
                        KText(a.relayLabel, KnStyle.mono(13f, leading = 1.4f), color = p.muted)
                    }
                }
            }
            val acts = @Composable {
                if (asking != a.key) row { KButton(t.settings("app.gerer"), { actions.manageAccount(a) }, scale = Scale.Small); KButton(t.settings("app.sortir"), { asking = a.key }, kind = Kind.Bare, scale = Scale.Small) }
                else row { KButton(t.settings("app.sortir"), { asking = null; actions.signOut(a) }, scale = Scale.Small, ink = p.bad); KButton(t.settings("app.annuler"), { asking = null }, kind = Kind.Bare, scale = Scale.Small) }
            }
            Column(under.padding(vertical = 15.dp)) {
                if (wide) Row(horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) { who(Modifier.weight(1f)); acts() }
                else { who(Modifier.fillMaxWidth()); Spacer(Modifier.height(10.dp)); acts() }
                if (asking == a.key) KText(stringResource(R.string.account_sign_out_confirm, a.displayName), KnStyle.body(15f), Modifier.padding(top = 8.dp), p.textSecond)
            }
        }
        if (state.accounts.isNotEmpty()) Spacer(Modifier.height(14.dp))
        if (state.signingIn) row { KText(stringResource(R.string.account_signing_in), KnStyle.body(15.5f), color = p.textSecond); KButton(t.settings("app.annuler"), actions.cancelSignIn, kind = Kind.Bare) }
        else row {
            if (state.accounts.isEmpty()) KButton(signInLabel(), actions.signIn, kind = Kind.Primary) else KButton(t.settings("app.ajouter"), actions.addAccount, icon = Icons.plus)
            KButton(t.settings("app.relais"), actions.otherRelay, kind = Kind.Bare)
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
