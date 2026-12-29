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
import fr.leslignesclaires.kybernow.model.AutoChoice
import fr.leslignesclaires.kybernow.model.AutoStep
import fr.leslignesclaires.kybernow.ui.AutoTestActions
import fr.leslignesclaires.kybernow.ui.AutoTestPanel
import fr.leslignesclaires.kybernow.ui.AutoTestState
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
private fun Shown(d: VitrineData.Lang, tv: Boolean, start: String?, aim: Pair<String, String>? = null, choosing: Boolean = false, change: (HostSettings) -> HostSettings = { it }, test: AutoTestState? = null) {
    val mode = if (tv) ScreenMode(1, 3840, 2160, 60) else ScreenMode(1, 2622, 1206, 120)
    val last = LastSession(8.9, 14.2, 2520, System.currentTimeMillis() - 86_400_000, mode.width, mode.height, mode.refresh, "hevc", 49)
    val host = Host("main", d.name("main"), "192.168.1.24", 8080, "sha256:7f3a91c42d08e65b", "camille", os = "Windows 11 Pro", gpu = "GeForce RTX 3080", paired = true, last = last, settings = change(HostSettings(profile = Profile.GAME, xbox360 = false)))
    val hevc = DecoderInfo("hevc", 8192, 4320, true)
    val state = HostSettingsState(
        host, HostStatus(true), Screen(mode, listOf(mode), true, false), Decoders(DecoderInfo("avc", 4096, 2304, true), hevc, hevc, true, hevcHdr = true), "https://192.168.1.24:8080/",
        hdr = HdrState(true, true), pyrowave = PyroWaveChoice(true, null, PyroWaveLink.WIFI), microphone = !tv, picture = d.title("valrouge")?.asImageBitmap(), test = test,
    )
    val scope = rememberCoroutineScope()
    val model = remember { ComputerModel(scope) { null }.apply { all = JSONObject(COMPUTER) } }
    HostSettingsContent(state, HostSettingsActions({}, { _, _ -> }, {}, {}, { _, _ -> }, {}, {}, {}, {}), start, model, ComputerRights("open"), aim, choosing)
}

/** Les étapes du test : [done] faites, une en cours. Les mesures des maquettes. */
private fun testSteps(d: VitrineData.Lang, done: Int, measures: List<String>) = listOf("Liaison", "Latence au repos", "Débit vers cet iPhone", "Décodage de cet iPhone", "Encodeur de ${d.name("main")}").mapIndexed { i, x ->
    AutoStep("$i", x, if (i < done) AutoStep.State.DONE else if (i == done) AutoStep.State.RUNNING else AutoStep.State.WAITING, measures.getOrNull(i)?.takeIf { i < done })
}

private val AWAY = listOf("Par le relais", "24 ms, gigue 12 ms", "90 Mbit/s", "HEVC 4K : 240 images/s", "")
private val CABLE = listOf("Câble", "1,1 ms, gigue 0,2 ms", "2 350 Mbit/s", "PyroWave 4K : 180 images/s", "")
private val PROPOSED = listOf(
    AutoChoice("codec", "Format vidéo", "HEVC", "PyroWave demande un câble"), AutoChoice("def", "Définition", "2622 × 1206 · 120 Hz", "comme cet écran"),
    AutoChoice("mbps", "Débit", "35 Mbit/s", "90 Mbit/s mesurés, avec une marge"), AutoChoice("colour", "Couleurs", "HDR", "cet écran est HDR"),
    AutoChoice("reliable", "Quand une image se perd", "Fiable", "réseau irrégulier"), AutoChoice("adaptive", "Débit adaptatif", "Activé", "suit le réseau pendant la session"),
)

internal fun settingsScreens() = with(VitrineScreens) {
    fun test(id: String, make: (VitrineData.Lang) -> AutoTestState) = add("phoneset.$id", 900) { _, d ->
        AutoTestPanel(make(d), AutoTestActions({}, {}, {}), picture = d.title("valrouge")?.asImageBitmap(), onBlock = VitrineScreens::follow)
    }
    test("test") { AutoTestState("main", it.name("main"), testSteps(it, 2, AWAY)) }
    test("test.cable.cours") { AutoTestState("main", it.name("main"), testSteps(it, 4, CABLE)) }
    test("test.fin") { AutoTestState("main", it.name("main"), testSteps(it, 5, AWAY), result = "{}", choices = PROPOSED) }
    add("phoneset.liste") { s, d -> Computer(s, d, false, null) }
    for (id in listOf("image", "son", "commandes", "connexion", "ecrans", "veille", "apps", "invites", "pret", "videos", "maj", "fiche")) add("phoneset.$id") { s, d -> Computer(s, d, false, id) }
    add("phoneset.image.perso") { s, d -> Computer(s, d, false, "image") { it.copy(codec = "h264") } }
    for (id in listOf("image", "son", "commandes", "connexion", "ecrans", "veille", "invites", "pret", "videos", "maj", "fiche")) add("computer.$id") { s, d -> Computer(s, d, false, id) }
    add("tvset.image.test") { s, d -> TvUnits(s.width) { Shown(d, true, null, "image" to "profil", choosing = true, test = AutoTestState("main", d.name("main"), testSteps(d, 1, AWAY))) } }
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
