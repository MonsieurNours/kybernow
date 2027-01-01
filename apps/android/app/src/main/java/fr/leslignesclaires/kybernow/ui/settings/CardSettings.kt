package fr.leslignesclaires.kybernow.ui.settings

import fr.leslignesclaires.kybernow.ui.cristal.followsFocus
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.ComputerRights
import fr.leslignesclaires.kybernow.core.Core
import fr.leslignesclaires.kybernow.ui.KnTokens
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.FocusLook
import fr.leslignesclaires.kybernow.ui.cristal.KButton
import fr.leslignesclaires.kybernow.ui.cristal.KField
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.MiniBlock
import fr.leslignesclaires.kybernow.ui.cristal.Pressable
import fr.leslignesclaires.kybernow.ui.cristal.Scale
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.cristal.texts

/** La fiche de l'ordinateur : son nom et sa teinte ici, ce que l'on sait de lui, son compte, le retirer. */
@Composable
internal fun cardSection(state: HostSettingsState, actions: HostSettingsActions, rights: ComputerRights?): Section {
    val t = texts()
    val h = state.host
    val info = state.status.known
    val tv = LocalTv.current
    val facts = listOf(
        Triple(t.settings("computerCard.lignes.0"), info?.os?.takeIf { it.isNotBlank() } ?: h.os ?: "—", false),
        Triple(t.settings("computerCard.lignes.1"), info?.gpu ?: h.gpu ?: "—", false),
        Triple(t.settings("computerCard.lignes.2"), "${h.address}:${h.port}", true),
        Triple(t.settings("computerCard.lignes.3"), Core.shortFingerprint(h.fingerprint).ifEmpty { "—" }, true),
    ) + listOfNotNull(rights?.let { Triple(t.settings("computerCard.lignes.4"), t.settings(if (it.readable) "computerCard.acces" else "computerCard.accesNon"), false) })
    val admin = Setting("admin", t.settings("admin"), t.settings("adminT"), Control.Own("") { AdminAddress(state.adminUrl) })
    val refused = state.status.accountRefused
    val paired = h.paired || info?.ownDevice == true
    return Section(
        "fiche", Icons.info, if (tv) t.settings("fiche") else h.name, t.settings("section.fiche.help"), Side.CARD,
        listOfNotNull(
            SettingGroup(null, listOfNotNull(
                if (state.status.certificateChanged) Setting("empreinte", stringResource(R.string.computer_fingerprint), stringResource(R.string.computer_fingerprint_help), Control.Own { NewFingerprint(state.fingerprint, actions) }, warn = true) else null,
                if (!tv) Setting("nom", t.settings("computerCard.nom"), "", Control.Own(h.name) { NameField(h.name, actions.rename) }) else null,
                Setting("teinte", t.settings("computerCard.teinte"), t.settings("computerCard.teinteT"), if (tv) Control.Choice(listOf(Option("Spectre"), Option("Glacier")), if (h.tint == "glacier") 1 else 0) { actions.tint(if (it == 1) "glacier" else null) } else Control.Own { Tints(h.tint == "glacier") { actions.tint(if (it) "glacier" else null) } }),
            )),
            SettingGroup(null, listOf(Setting("infos", t.settings("computerCard.infos"), "", Control.Own(h.os.orEmpty()) { Facts(facts) }))),
            SettingGroup(null, listOfNotNull(
                // Un ordinateur venu d'un compte KyberNow n'a ni identifiant ni mot de passe, et part avec le compte.
                if (!h.fromAccount) Setting(
                    "compte", stringResource(R.string.station_account), if (refused) stringResource(R.string.home_account_refused) else if (paired) stringResource(R.string.station_own_access) else stringResource(R.string.station_account_help),
                    if (paired && !refused) Control.Fact("") else Control.Own(h.user) { AccountFields(h.user, actions.saveAccount) }, warn = refused,
                ) else null,
                if (tv) admin else null,
                if (!h.fromAccount) Setting("retirer", t.settings("computerCard.retirer"), t.settings("computerCard.retirerT", "lemoi" to thisDevice(true)), Control.Own("") { Remove(h.name, actions.remove) }) else null,
            )),
        ),
    )
}

@Composable
private fun NameField(name: String, save: (String) -> Unit) {
    var v by remember(name) { mutableStateOf(name) }
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
        KField(v, { v = it.take(60) }, Modifier.weight(1f), prompt = name)
        if (v.trim() != name) KButton(stringResource(R.string.add_save), { save(v.trim()) }, scale = Scale.Small, enabled = v.isNotBlank())
    }
}

@Composable
private fun Tints(glacier: Boolean, pick: (Boolean) -> Unit) = Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
    val p = LocalCristal.current
    for ((g, name) in listOf(false to "Spectre", true to "Glacier")) {
        val on = g == glacier
        Pressable({ pick(g) }, role = Role.RadioButton, selected = on, focus = FocusLook(9.dp)) {
            Row(Modifier.ground(p.band, CutShape(9.dp), if (on) p.accent else p.line, if (on) 2.dp else 1.dp).heightIn(min = 58.dp).padding(horizontal = 12.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                MiniBlock(38.dp, tint = if (g) KnTokens.Tint.Glacier else KnTokens.Tint.Spectre)
                KText(name, KnStyle.body(15.5f, 560))
            }
        }
    }
}

@Composable
private fun AccountFields(user: String, save: (String, String) -> Unit) {
    var name by remember(user) { mutableStateOf(user) }
    var password by remember(user) { mutableStateOf("") }
    Column(Modifier.widthIn(max = 460.dp), Arrangement.spacedBy(10.dp)) {
        KField(name, { name = it }, Modifier.fillMaxWidth(), title = stringResource(R.string.add_user))
        KField(password, { password = it }, Modifier.fillMaxWidth(), title = stringResource(R.string.station_new_password), hidden = PasswordVisualTransformation())
        KButton(stringResource(R.string.add_save), { save(name, password); password = "" }, scale = Scale.Small, enabled = name.isNotBlank())
    }
}

/** La Station a été réinstallée : la nouvelle empreinte, à comparer à celle d'Admin avant de l'épingler. */
@Composable
private fun NewFingerprint(check: FingerprintCheck?, actions: HostSettingsActions) {
    val p = LocalCristal.current
    var refused by remember { mutableStateOf(false) }
    val seen = check?.seen
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        if (check == null || check.reading) KText(stringResource(R.string.computer_fingerprint_reading), KnStyle.body(15f), color = p.muted)
        else if (seen == null) KText(stringResource(R.string.computer_fingerprint_unreachable), KnStyle.body(15f), color = p.muted)
        else {
            KText(Core.shortFingerprint(seen), KnStyle.mono(17f, 500))
            if (!refused) Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                KButton(stringResource(R.string.add_verify_same), { actions.trustFingerprint(seen) }, kind = Kind.Primary, scale = Scale.Small)
                KButton(stringResource(R.string.add_verify_different), { refused = true }, scale = Scale.Small)
            }
        }
    }
}

/** À la télé : l'adresse d'Admin en QR code. */
@Composable
private fun AdminAddress(url: String) = Row(horizontalArrangement = Arrangement.spacedBy(18.dp), verticalAlignment = Alignment.CenterVertically) {
    fr.leslignesclaires.kybernow.ui.QrCode(url, 132f)
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) { KText(stringResource(R.string.station_admin_qr), KnStyle.body(15f)); KText(url, KnStyle.mono(13f)) }
}

@Composable
private fun Remove(name: String, go: () -> Unit) {
    val t = texts()
    val p = LocalCristal.current
    var asking by remember { mutableStateOf(false) }
    var back by remember { mutableStateOf(false) }
    if (!asking) return KButton(t.settings("computerCard.retirer"), { asking = true; back = true }, Modifier.followsFocus(back), scale = Scale.Small, icon = Icons.corbeille, ink = p.bad)
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        KText(t.settings("computerCard.confirme", "n" to name), KnStyle.body(16f, 600))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) { KButton(t.settings("computerCard.oui"), go, scale = Scale.Small, ink = p.bad); KButton(t.settings("computerCard.non"), { asking = false }, Modifier.followsFocus(), scale = Scale.Small) }
    }
}
