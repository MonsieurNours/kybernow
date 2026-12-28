package fr.leslignesclaires.kybernow.vitrine

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.TvUnits
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.graphics.asImageBitmap
import fr.leslignesclaires.kybernow.core.ComputerRights
import fr.leslignesclaires.kybernow.model.DecoderInfo
import fr.leslignesclaires.kybernow.model.Decoders
import fr.leslignesclaires.kybernow.model.HdrState
import fr.leslignesclaires.kybernow.model.Host
import fr.leslignesclaires.kybernow.model.HostSettings
import fr.leslignesclaires.kybernow.model.LastSession
import fr.leslignesclaires.kybernow.model.Profile
import fr.leslignesclaires.kybernow.model.PyroWaveChoice
import fr.leslignesclaires.kybernow.model.PyroWaveLink
import fr.leslignesclaires.kybernow.model.Screen
import fr.leslignesclaires.kybernow.model.ScreenMode
import fr.leslignesclaires.kybernow.ui.HostStatus
import fr.leslignesclaires.kybernow.ui.settings.ComputerModel
import fr.leslignesclaires.kybernow.ui.settings.HostSettingsActions
import fr.leslignesclaires.kybernow.ui.settings.HostSettingsContent
import fr.leslignesclaires.kybernow.ui.settings.HostSettingsState
import org.json.JSONObject

private const val COMPUTER = """{"screen":{"trigger":"apps","on_mode_change":"follow","hdr":"auto","hdr_desktop_gamma":"2.2"},"sound":{"trigger":"apps","quality":"hd"},
"waking":{"by":null,"others":true,"computers":[{"id":"studio","name":"Mac de l’atelier"}]},"awake":{"session":true},"startup":{"with_computer":true},"titles":{"show":true,"guests":"none"},
"share":{"enabled":true},"lend":{"enabled":true,"steam":false,"duration":7200,"host_name":"Camille","apps":[{"name":"Steam"},{"name":"Playnite"}]},"recordings":{"allowed":true,"keep_days":30,"folder":"KyberNow"},"update":{"channel":"stable"}}"""

/** Le téléphone des maquettes a une barre d'état ; la télé se compte sur 1 920 points. */
@Composable
private fun Computer(s: Shot, d: VitrineData.Lang, tv: Boolean, start: String?, aim: Pair<String, String>? = null, choosing: Boolean = false, change: (HostSettings) -> HostSettings = { it }) {
    if (tv) TvUnits(s.width) { Shown(d, true, start, aim, choosing, change) }
    else Box(Modifier.fillMaxSize().background(LocalCristal.current.background).padding(top = if (s.width < s.height) 40.dp else 0.dp)) { Shown(d, false, start, aim, choosing, change) }
}

@Composable
private fun Shown(d: VitrineData.Lang, tv: Boolean, start: String?, aim: Pair<String, String>? = null, choosing: Boolean = false, change: (HostSettings) -> HostSettings = { it }) {
    val mode = if (tv) ScreenMode(1, 3840, 2160, 60) else ScreenMode(1, 2622, 1206, 120)
    val last = LastSession(8.9, 14.2, 2520, System.currentTimeMillis() - 86_400_000, mode.width, mode.height, mode.refresh, "hevc", 49)
    val host = Host("main", d.name("main"), "192.168.1.24", 8080, "sha256:7f3a91c42d08e65b", "camille", os = "Windows 11 Pro", gpu = "GeForce RTX 3080", paired = true, last = last, settings = change(HostSettings(profile = Profile.GAME, xbox360 = false)))
    val hevc = DecoderInfo("hevc", 8192, 4320, true)
    val state = HostSettingsState(
        host, HostStatus(true), Screen(mode, listOf(mode), true, false), Decoders(DecoderInfo("avc", 4096, 2304, true), hevc, hevc, true, hevcHdr = true), "https://192.168.1.24:8080/",
        hdr = HdrState(true, true), pyrowave = PyroWaveChoice(true, null, PyroWaveLink.WIFI), microphone = !tv, picture = d.title("valrouge")?.asImageBitmap(),
    )
    val scope = rememberCoroutineScope()
    val model = remember { ComputerModel(scope) { null }.apply { all = JSONObject(COMPUTER) } }
    HostSettingsContent(state, HostSettingsActions({}, { _, _ -> }, {}, {}, { _, _ -> }, {}, {}, {}, {}), start, model, ComputerRights("open"), aim, choosing)
}

internal fun settingsScreens() = with(VitrineScreens) {
    add("phoneset.liste") { s, d -> Computer(s, d, false, null) }
    for (id in listOf("image", "son", "commandes", "connexion", "ecrans", "veille", "apps", "invites", "pret", "videos", "maj", "fiche")) add("phoneset.$id") { s, d -> Computer(s, d, false, id) }
    add("phoneset.image.perso") { s, d -> Computer(s, d, false, "image") { it.copy(codec = "h264") } }
    for (id in listOf("image", "son", "commandes", "connexion", "ecrans", "veille", "invites", "pret", "videos", "maj", "fiche")) add("computer.$id") { s, d -> Computer(s, d, false, id) }
    // À la télé : la rubrique, le réglage visé, la décision.
    for ((r, list) in listOf("image" to listOf("profil", "codec", "debit", "couleurs", "transport", "adaptatif", "def", "hz", "sync", "caler"), "son" to listOf("voies"), "commandes" to listOf("menuretour", "menucombo", "manette", "guide"), "connexion" to listOf("reconnexion"),
        "ecrans" to listOf("virtuel", "jeudef", "hdrpc", "gamma", "sonpc", "qualite"), "veille" to listOf("reveilpar", "reveille", "eveille", "demarrer"), "invites" to listOf("partage"), "pret" to listOf("pretok", "duree", "steam"), "videos" to listOf("enreg", "gardervid"), "maj" to listOf("version", "canal", "relance"), "apps" to emptyList())) {
        add("tvset.$r") { s, d -> Computer(s, d, true, null, aim = r to "") }
        for (x in list) {
            add("tvset.$r.$x") { s, d -> Computer(s, d, true, null, aim = r to x) }
            add("tvset.$r.$x.choix") { s, d -> Computer(s, d, true, null, aim = r to x, choosing = true) }
        }
    }
}
