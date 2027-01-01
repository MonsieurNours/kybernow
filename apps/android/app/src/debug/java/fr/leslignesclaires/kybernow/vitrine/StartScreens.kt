package fr.leslignesclaires.kybernow.vitrine

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.core.AccessRequest
import fr.leslignesclaires.kybernow.core.AccountSummary
import fr.leslignesclaires.kybernow.core.RelayProbe
import fr.leslignesclaires.kybernow.core.ShareLink
import fr.leslignesclaires.kybernow.core.ShareQuality
import fr.leslignesclaires.kybernow.core.TvCode
import fr.leslignesclaires.kybernow.model.Announced
import fr.leslignesclaires.kybernow.model.Gamepad
import fr.leslignesclaires.kybernow.model.PadAxes
import androidx.compose.runtime.remember
import fr.leslignesclaires.kybernow.model.PadLink
import fr.leslignesclaires.kybernow.ui.settings.ConsoleSettingsContent
import fr.leslignesclaires.kybernow.ui.playstation.PsStep
import fr.leslignesclaires.kybernow.ui.playstation.PlayStationPages
import fr.leslignesclaires.kybernow.playstation.PsStatus
import fr.leslignesclaires.kybernow.playstation.PsFound
import fr.leslignesclaires.kybernow.playstation.PsConsole
import fr.leslignesclaires.kybernow.playstation.PsAccount
import fr.leslignesclaires.kybernow.ui.account.AccessStep
import fr.leslignesclaires.kybernow.ui.account.CodeStep
import fr.leslignesclaires.kybernow.ui.account.RelayCheck
import fr.leslignesclaires.kybernow.ui.cristal.CristalTheme
import fr.leslignesclaires.kybernow.ui.cristal.Form
import fr.leslignesclaires.kybernow.ui.cristal.JourneyBlock
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.TvUnits
import fr.leslignesclaires.kybernow.ui.cristal.texts
import fr.leslignesclaires.kybernow.ui.gamepads.GamepadsContent
import fr.leslignesclaires.kybernow.ui.gamepads.StickFlow
import fr.leslignesclaires.kybernow.ui.gamepads.StickStep
import fr.leslignesclaires.kybernow.ui.start.AccessPage
import fr.leslignesclaires.kybernow.ui.start.AddListPage
import fr.leslignesclaires.kybernow.ui.start.AddWays
import fr.leslignesclaires.kybernow.ui.start.AddedPage
import fr.leslignesclaires.kybernow.ui.start.AddressPage
import fr.leslignesclaires.kybernow.ui.start.CheckPage
import fr.leslignesclaires.kybernow.ui.start.ComparePage
import fr.leslignesclaires.kybernow.ui.start.ConnectedPage
import fr.leslignesclaires.kybernow.ui.start.DeclinedPage
import fr.leslignesclaires.kybernow.ui.start.DeviceAccessPage
import fr.leslignesclaires.kybernow.ui.start.Arrival
import fr.leslignesclaires.kybernow.ui.start.AskedPage
import fr.leslignesclaires.kybernow.ui.start.JoinOverPage
import fr.leslignesclaires.kybernow.ui.start.JoinPage
import fr.leslignesclaires.kybernow.ui.start.JoinWait
import fr.leslignesclaires.kybernow.ui.start.LocalTopBar
import fr.leslignesclaires.kybernow.ui.start.ManagePage
import fr.leslignesclaires.kybernow.ui.start.RelayPage
import fr.leslignesclaires.kybernow.ui.start.ScanPage
import fr.leslignesclaires.kybernow.ui.start.Seen
import fr.leslignesclaires.kybernow.ui.start.TvAccountPage
import fr.leslignesclaires.kybernow.ui.start.WelcomePages
import fr.leslignesclaires.kybernow.ui.start.WrongPage
import fr.leslignesclaires.kybernow.ui.welcome.WelcomeActions
import fr.leslignesclaires.kybernow.ui.welcome.WelcomeUi

private const val PRINT = "7F3A 09C2 E41B 5D60"
private const val RELAY = "share.kybernow.app"
private val NONE = Lights(0.0, null)

/** L'ordinateur trouvé des maquettes. */
@Composable
private fun found() = if (texts().french) "PC du salon" else "Living room PC"

/** Les premiers pas, dans les états des maquettes : aucune recherche sur le réseau, aucun envoi. */
internal fun startScreens() = with(VitrineScreens) {
    for ((key, form) in FORMS) {
        val tv = form == Form.Tv
        val phone = form == Form.Phone || form == Form.PhoneLand
        val small = NONE.copy(place = if (phone) null else JourneyBlock.Small)
        fun page(scene: String, id: String, l: Lights, content: @Composable (VitrineData.Lang) -> Unit) = add("$scene.$key.$id") { s, d -> JourneyFrame(s, d, form, l) { CompositionLocalProvider(LocalTopBar provides form.top()) { content(d) } } }
        val code = TvCode(RELAY, "KQ7M-4XPA", "$RELAY/tv", "https://$RELAY/tv?code=KQ7M4XPA", 5, "{}")

        // Bienvenue
        val seen = @Composable { emptyList<Announced>() }
        for (i in 0..2) page("bienvenue", "b${i + 1}", when (i) { 0 -> Lights(1.0, "main", 1.0, open = 0.105); 1 -> if (phone || tv) NONE.copy(place = null) else Lights(1.0, "main", 0.0, place = JourneyBlock.Small); else -> NONE.copy(place = if (phone) null else JourneyBlock.Large) }) { d -> WelcomePages(null, WelcomeUi(i, seen(), RELAY, texts().link("start.welcomeScreen3.wwwKybernowAppEnDownload"), if (tv) CodeStep.Showing(code, 9) else null), WelcomeActions()) }

        // Ajouter
        page("ajouter", "a1", small) { d ->
            AddListPage(null, emptyList(), {}, AddWays(if (tv) null else ({}), {}, {}, {}, {}, {}), {})
        }
        page("ajouter", "a2", NONE.copy(beam = 0.35)) { d -> ComparePage(null, found(), "482913", {}, {}, {}) }
        page("ajouter", "a3", NONE) { d -> val t = texts(); DeclinedPage(null, t.link("start.compareCode.theRequestWasDeclinedOn", "n" to found()), t.link("start.compareCode.ifThatWasAMistake"), {}, {}, {}) }
        if (!tv) page("ajouter", "a4", NONE.copy(place = null)) { val t = texts(); ScanPage(null, { m -> Box(m.background(androidx.compose.ui.graphics.Color(0xFF0B1118))) }, t.link("start.scan.scanTheQrCode"), t.link("start.scan.onTheComputerOpenAdmin"), fr.leslignesclaires.kybernow.ui.cristal.JourneyAct(t.link("start.add.enterAnAddress")) {}, {}) }
        page("ajouter", "a5", NONE) { AddressPage(null, "192.168.1.24", false, null, {}, {}) }
        page("ajouter", "a6", NONE.copy(beam = 0.35, place = if (form == Form.Phone) JourneyBlock.Small else JourneyBlock.Large)) { d -> CheckPage(null, found(), PRINT, {}, {}, {}) }
        page("ajouter", "a7", NONE) { WrongPage(null, {}, {}) }
        page("ajouter", "a8", NONE.copy(beam = 0.7)) { d -> val t = texts(); AccessPage(null, t.link("start.credentials.yourAccessTo", "n" to found()), t.link("start.credentials.theUsernameAndPasswordChosen"), t.link("start.credentials.addTheComputer"), "", false, null, { _, _ -> }, {}) }
        page("ajouter", "a9", Lights()) { d -> AddedPage(null, found(), d.picture("main")?.asImageBitmap(), {}, {}, {}) }
        for ((id, error) in listOf("j1" to "", "j5" to "noShareWithThisCode", "j6" to "thisShareIsFullFour")) page("ajouter", id, small.copy(place = if (phone || tv) null else JourneyBlock.Small)) {
            val link = if (error.isEmpty()) null else "305718"
            JoinPage(null, null, "Camille", ShareQuality.AUTO, JoinWait.NONE, if (error.isEmpty()) null else texts().link("start.join.$error"), if (tv) null else ({}), {}, { _, _, _ -> }, typed = link.orEmpty())
        }
        page("ajouter", "j2", NONE.copy(beam = 0.5)) { AskedPage(null, "Camille", null, {}, 118) }
        page("ajouter", "j3", NONE) { JoinOverPage(null, false, {}, {}) }
        page("ajouter", "j4", NONE) { JoinOverPage(null, true, {}, {}) }

        // Comptes
        if (tv) {
            page("compte", "k1", NONE.copy(place = null)) { TvAccountPage(null, CodeStep.Showing(code, 9), RELAY, {}, {}, {}, {}) }
            page("compte", "k2", NONE) { TvAccountPage(null, CodeStep.Denied, RELAY, {}, {}, {}, {}) }
            page("compte", "g1", NONE.copy(place = null)) { ManagePage(null, AccountSummary("a", "Camille", "camille@exemple.org", RELAY, "https://$RELAY/compte"), {}, {}) }
        }
        page("compte", "k3", Lights()) { d -> ConnectedPage(null, "Camille", listOf("main", "studio", "attic").map { Arrival(d.name(it), d.thumb(it)?.asImageBitmap(), d.tint(it), it != "attic") }) {} }
        val probe = RelayProbe("https://relais.exemple.org:9443", "1.0", true, status = "")
        for ((id, x) in listOf(
            "r1" to ("relais.exemple.org:9443" to RelayCheck.Reached(probe)), "r2" to ("relais-du-salon.exemple.org" to RelayCheck.Reached(probe.copy(accounts = false))), "r1.verif" to ("relais.exemple.org:9443" to RelayCheck.Checking),
        )) page("compte", id, NONE) { RelayPage(null, x.first, x.second, {}, {}, {}, {}, {}) }
        for (id in listOf("r3", "r1.muet")) page("compte", id, NONE) { RelayPage(null, if (id == "r3") "ancien-relais.exemple.org" else "relais.exemple.org:9443", RelayCheck.Refused(texts().link("start.relay.theRelayIsntAnsweringCheck")), {}, {}, {}, {}, {}) }
        val ask = AccessRequest("relais.studio-meridien.org", "7KD2-M9QX", "pending", "", "{}")
        for ((id, x) in listOf("d1" to (NONE to AccessStep.Idle), "d2" to (NONE.copy(beam = 0.5) to AccessStep.Waiting(ask)), "d3" to (Lights(0.5, null, 1.0) to AccessStep.Accepted(ask)), "d4" to (NONE to AccessStep.Denied(ask)))) page("compte", id, x.first) { DeviceAccessPage(null, "relais.studio-meridien.org", x.second, {}, {}, {}, {}) }
    }

    // Une console, dans les formes d'Android : les maquettes ne montrent que l'ordinateur et la télé.
    for ((key, form) in FORMS) for ((id, start) in listOf("image" to null, "touches" to "console.commandes", "manette" to "console.manette", "console" to "console.console")) add("console.$key.$id") { s, _ ->
        val body = @Composable {
            CristalTheme(appearance = s.appearance, alwaysDark = form == Form.Tv) {
                val c = PsConsole("h", "h", "PlayStation 5 du salon", "PS5", "", "")
                ConsoleSettingsContent(c, PsStatus.ON, listOf(PsAccount("a", "Camille_R"), PsAccount("b", "Leo-77")), {}, {}, {}, {}, {}, start)
            }
        }
        if (form == Form.Tv) TvUnits(s.width, body) else body()
    }

    for ((key, form) in FORMS) {
        val f = PsFound("192.168.1.40", "h", "PlayStation 5 du salon", "PS5", "ready", "", null, 0)
        val a = PsAccount("a", "Camille_R")
        for ((id, step) in listOf("psn" to PsStep.Tab, "compte" to PsStep.Account(f), "main" to PsStep.ByHand(f), "code" to PsStep.Code(f, a), "associee" to PsStep.Paired(PsConsole("h", "h", "PlayStation 5 du salon", "PS5", "", ""), a)))
            add("console.$key.$id") { s, d -> JourneyFrame(s, d, form, NONE.copy(place = if (id == "psn" || id == "code") null else JourneyBlock.Large)) { CompositionLocalProvider(LocalTopBar provides form.top()) { PlayStationPages(null, step, {}, {}, { _, _ -> }, search = false) } } }
    }

    // Les manettes, à la télé
    // À la télé ou au téléphone : la même page, les mêmes états.
    fun pads(id: String, list: List<Gamepad>, chosen: Int = 1, trying: Boolean = false, hand: Boolean = false, sticks: (StickFlow.() -> Unit)? = null) = add(if (hand) "tvset.tel.manettes" + id else "manettes.$id") { s, _ ->
        val flow = remember { StickFlow(null).apply { sticks?.invoke(this) } }
        // Les noms des maquettes, dans leur langue.
        val named = list.map { it.copy(name = it.name.split('|')[if (s.lang == "fr") 0 else 1]) }
        if (hand) CristalTheme(appearance = s.appearance) { Box(Modifier.fillMaxSize().background(LocalCristal.current.background).padding(top = 42.dp)) { GamepadsContent(named, { null }, { _, _ -> }, {}, trying, first = chosen, sticks = flow) } } // la barre d'état des maquettes
        else TvUnits(s.width) { CristalTheme(appearance = s.appearance, alwaysDark = true) { Box(Modifier.fillMaxSize().background(LocalCristal.current.background)) { GamepadsContent(named, { null }, { _, _ -> }, {}, trying, first = chosen, sticks = flow) } } }
    }
    fun pad(i: Int, name: String, sony: Boolean, link: PadLink, battery: Int, slot: Int) = Gamepad(i, "$i", name, if (sony) 0x054C else 0x045E, 0, 2, battery, slot, false, link = link)
    val two = listOf(pad(1, "DualSense de Camille|Camille’s DualSense", true, PadLink.USB, 82, 0), pad(2, "Manette Xbox|Xbox controller", false, PadLink.WIRELESS, 47, 1))
    pads("liste", two)
    pads("quatre", two + listOf(pad(3, "DualSense de Léo|Léo’s DualSense", true, PadLink.WIRELESS, 100, 2), pad(4, "Manette 8BitDo|8BitDo controller", false, PadLink.WIRELESS, 64, 3), pad(5, "Manette Switch Pro|Switch Pro controller", false, PadLink.WIRELESS, 80, -1)))
    pads("xbox", two, chosen = 2)
    pads("essai", two, trying = true)
    pads("aucune", emptyList())
    // Un stick qui bouge tout seul (docs/manettes.md) : au repos à 14 % à droite et 7,5 % en haut.
    fun StickFlow.rest(x: Float, y: Float, calm: Boolean = false) { heard = true; raw = PadAxes((x * 32767).toInt(), (y * 32767).toInt(), 0, 0, 0, 0, 0, 0); sent = if (calm) PadAxes.REST else raw }
    pads("derive", two) { rest(0.14f, -0.075f); bits = 1 }
    pads("mesure", two) { rest(0.14f, -0.075f); bits = 1 shl 2 or (124 shl 8); step = StickStep.MEASURE }
    pads("muet", two) { bits = 1 shl 2; step = StickStep.MEASURE }
    pads("tenu", two) { rest(0.3f, 0.22f); bits = 1 shl 2; held = true; step = StickStep.MEASURE }
    pads("corrige", two) { rest(0.14f, -0.075f, calm = true); bits = 18 shl 16; step = StickStep.ADJUST }
    pads("grandi", two) { rest(0.14f, -0.075f, calm = true); bits = 22 shl 16; grew = true; step = StickStep.ADJUST }
    pads("sain", two) { rest(0.01f, 0.01f); choice = true; step = StickStep.ADJUST }
    pads("usee", two) { rest(0.47f, -0.16f); worn = true; step = StickStep.ADJUST }
    pads("", two, hand = true)
    pads(".derive", two, hand = true) { rest(0.14f, -0.075f); bits = 1 }
    pads(".mesure", two, hand = true) { rest(0.14f, -0.075f); bits = 1 shl 2 or (124 shl 8); step = StickStep.MEASURE }
    pads(".tenu", two, hand = true) { rest(0.3f, 0.22f); bits = 1 shl 2; held = true; step = StickStep.MEASURE }
    pads(".corrige", two, hand = true) { rest(0.14f, -0.075f, calm = true); bits = 18 shl 16; step = StickStep.ADJUST }
    pads(".sain", two, hand = true) { rest(0.01f, 0.01f); choice = true; step = StickStep.ADJUST }
    pads(".usee", two, hand = true) { rest(0.47f, -0.16f); worn = true; step = StickStep.ADJUST }
}
