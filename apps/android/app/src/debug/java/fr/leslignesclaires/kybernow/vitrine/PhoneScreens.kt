package fr.leslignesclaires.kybernow.vitrine

import fr.leslignesclaires.kybernow.ui.home.TitleSearch
import fr.leslignesclaires.kybernow.ui.home.ShelfActions
import fr.leslignesclaires.kybernow.ui.home.AllTitles
import fr.leslignesclaires.kybernow.ui.home.BannerView
import fr.leslignesclaires.kybernow.ui.home.Banner
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.padding
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.block.BlockPlace
import fr.leslignesclaires.kybernow.block.CrystalSteps
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.connection.Connecting
import fr.leslignesclaires.kybernow.ui.connection.ConnectionScreen
import fr.leslignesclaires.kybernow.ui.cristal.Form
import fr.leslignesclaires.kybernow.ui.cristal.Notice
import fr.leslignesclaires.kybernow.ui.cristal.CristalTheme
import fr.leslignesclaires.kybernow.ui.cristal.Dot
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.Texts
import fr.leslignesclaires.kybernow.ui.cristal.texts
import fr.leslignesclaires.kybernow.ui.home.Bars
import fr.leslignesclaires.kybernow.ui.home.HomeBlockSurface
import fr.leslignesclaires.kybernow.ui.home.PhoneHome
import fr.leslignesclaires.kybernow.ui.home.Shelf
import fr.leslignesclaires.kybernow.ui.home.StageAct
import fr.leslignesclaires.kybernow.ui.home.StageActions
import fr.leslignesclaires.kybernow.ui.home.StageItem
import fr.leslignesclaires.kybernow.ui.home.WakeNote
import fr.leslignesclaires.kybernow.ui.home.rememberHomeBlock

/** L'ordre de l'accueil au téléphone, dans les maquettes. */
private val ORDER = listOf("main", "studio", "montage", "attic")

/** Les ordinateurs de la maquette, comme l'accueil les montre. */
internal fun VitrineData.Lang.items(t: Texts, shelves: Boolean = true, awake: Set<String> = emptySet(), profile: Int = 0, favorite: String? = null) = ORDER.map { id ->
    val c = computer(id)
    val on = c.getBoolean("enLigne") || id in awake
    StageItem(
        id, name(id), c.getString("systeme"), tint(id), on, if (on) Dot.On else Dot.Off, t.link(if (on) "home.states.online" else "home.states.offline"),
        note = if (on) t.link("phone.home.away") + ".\n" + t.link("phone.home.awayHelp") else if (shelves) t.link("titles.eteint") else c.getString("affichage"),
        picture = picture(id), thumb = thumb(id), profile = if (id == "montage") 1 else if (id == "main") profile else 0,
        primary = if (on) StageAct(t.link("home.connect")) {} else StageAct(t.link("titles.reveiller"), Icons.power) {},
        second = StageAct(t.link("home.computer")) {}, shelf = if (shelves) Shelf.Titles(titles(id, favorite)) else null,
    )
}

/** Un ordinateur prêté ou partagé par un ami. */
internal fun VitrineData.Lang.friend(t: Texts, guest: Boolean): StageItem {
    val id = if (guest) "sam2" else "sam"
    return StageItem(
        id, name(id), computer(id).getString("systeme"), tint(id), state = if (guest) t.link("titles.invite", "personne" to "Sam") else t.link("titles.ami", "personne" to "Sam", "heure" to if (t.french) "18 h" else "6 PM"),
        note = computer(id).getString("affichage"), picture = picture(id), primary = StageAct(t.link("home.connect")) {}, second = StageAct(t.link(if (guest) "titles.quitter" else "titles.rendre")) {},
        // Un invité voit les titres sans les ouvrir : ni « Reprendre », ni étoile.
        shelf = Shelf.Titles(titles(id), opens = !guest), friend = true,
    )
}

/** Le téléphone de la maquette : les barres d'un iPhone, que le banc ne compare pas. */
internal val PHONE = Bars(47.dp, 0.dp)

@Composable
private fun Phone(s: Shot, items: List<StageItem>, at: Int = 0, solo: Boolean = false, connecting: Connecting? = null, banner: Banner? = null, over: @Composable BoxScope.() -> Unit = {}) {
    CristalTheme(items[at].tint, s.appearance, overPicture = true) {
        val block = rememberHomeBlock()
        LaunchedEffect(Unit) { VitrineScreens.follow(block.view); block.show(items[at]); block.view.pose(if (connecting == null) 0.0 else 1 / 3.0, 0.0) }
        Box(Modifier.fillMaxSize().background(LocalCristal.current.background)) {
            HomeBlockSurface(block)
            if (connecting == null) PhoneHome(items, at, StageActions(), PHONE, block, solo = solo, banner = banner?.let { b -> { BannerView(b, Form.Phone) } })
            else {
                block.lay(BlockPlace(195.0, 200.0, 196.0))
                ConnectionScreen(connecting, Form.Phone, {}, y = 350.dp)
            }
            over()
        }
    }
}

/** Les bandeaux de l'accueil, dans les états de la maquette. */
internal fun banners(t: Texts, name: String): Map<String, Banner> {
    fun u(k: String, vararg v: Pair<String, String>) = t.link("start.update.$k", *v)
    val later = StageAct(t.link("home.update.later")) {}
    val ready = u("kybernowStationIsAvailable", "v" to "0.91")
    return mapOf(
        "m1" to Banner(Banner.Look.Update, ready, u("aboutAMinute"), StageAct(u("update2")) {}, later),
        "m2" to Banner(Banner.Look.Working, u("updatingTheStation"), u("willBeBackInAbout", "n" to name)),
        "m4" to Banner(Banner.Look.Failed, u("theUpdateDidntGoThrough"), u("stillWorksWithThePrevious", "n" to name), StageAct(t.link("home.retry")) {}, later, other = StageAct(u("openAdmin")) {}),
        "m5" to Banner(Banner.Look.Update, ready, u("itInstallsOnTheComputer"), close = later),
        "s1" to Banner(Banner.Look.Account, t.link("start.accountHint.findItAwayFromHome"), t.link("start.account.connectAnAccount"), close = later, whole = {}, wide = t.link("start.accountHint.findYourComputersEverywhere") to t.link("start.accountHint.onAllYourDevicesEven")),
    )
}

/** Cette suite des maquettes montre les titres sans étoile, et l'ordinateur occupé pendant sa mise à jour. */
internal fun plain(items: List<StageItem>, busy: Boolean, t: Texts) = items.mapIndexed { i, x ->
    val titles = (x.shelf as? Shelf.Titles)?.let { l -> Shelf.Titles(l.list.map { it.copy(favorite = false) }) } ?: x.shelf
    if (i == 0 && busy) x.copy(shelf = titles, dot = Dot.Waiting, state = t.link("start.update.updatingTheStation")) else x.copy(shelf = titles)
}

/** « Tout voir », dans les états du catalogue. */
internal val SEARCHES = listOf("tout" to TitleSearch(), "tout.source" to TitleSearch(source = "steam"), "tout.recherche" to TitleSearch("col"), "tout.rien" to TitleSearch("zzz"))

internal fun phoneScreens() = with(VitrineScreens) {
    for (k in listOf("m1", "m2", "m4", "m5", "s1")) add("bienvenue.tel.$k") { s, d -> Phone(s, plain(d.items(texts()), k == "m2", texts()), banner = banners(texts(), d.name("main")).getValue(if (k == "m2") "m2" else k)) }
    add("phone.accueil") { s, d -> Phone(s, d.items(texts())) }
    add("phone.accueil.bureau") { s, d -> Phone(s, d.items(texts(), profile = 1)) }
    add("phone.accueil.mac") { s, d -> Phone(s, d.items(texts()), 1) }
    add("phone.vide") { s, d -> Phone(s, d.items(texts()).map { it.copy(shelf = Shelf.Empty) }) }
    add("phone.lecture") { s, d -> Phone(s, d.items(texts()).map { it.copy(shelf = Shelf.Reading) }) }
    add("phone.travail") { s, d -> Phone(s, d.items(texts()), 2) }
    add("phone.ami") { s, d -> Phone(s, listOf(d.friend(texts(), false)), solo = true) }
    add("phone.invite") { s, d -> Phone(s, listOf(d.friend(texts(), true)), solo = true) }
    add("phone.eteint") { s, d -> Phone(s, d.items(texts()), 3) }
    add("phone.eteint.demande") { s, d -> Phone(s, d.asleep(texts(), Dot.Waiting, WakeNote.Asked(d.name("studio"))), 3) }
    add("phone.eteint.reussi") { s, d -> Phone(s, d.items(texts(), awake = setOf("attic")), 3) { PhoneNotice(texts().link("titles.wake.done", "n" to d.name("attic"))) } }
    add("phone.favori") { s, d -> Phone(s, d.items(texts(), favorite = "col")) { PhoneNotice(texts().link("titles.mis", "t" to "Col de Minuit"), Icons.etoile) } }
    add("phone.connexion") { s, d -> Phone(s, d.items(texts()), connecting = Connecting(d.name("main"), steps(1))) }
    add("phone.connexion.titre") { s, d -> Phone(s, d.items(texts()).map { it.copy(picture = d.title("col")) }, connecting = Connecting("Col de Minuit", steps(1), texts().link("titles.sur", "n" to d.name("main")))) }
    for ((id, search) in SEARCHES) add("phone.$id") { s, d -> Phone(s, d.items(texts())) { AllTitles(true, d.items(texts())[0], ShelfActions(), Form.Phone, {}, PHONE, search) } }
    add("phone.muet.rien") { s, d -> Phone(s, d.asleep(texts(), Dot.Warning, WakeNote.Silent(d.name("studio"))), 3) }
}

/** Un avis bref, sous la barre d'état. */
@Composable
private fun BoxScope.PhoneNotice(text: String, icon: String = Icons.ok) = Notice(text, Modifier.align(Alignment.TopCenter).padding(start = 20.dp, end = 20.dp, top = 58.dp), icon, size = 15f)

/** Les étapes au moment où le banc les photographie : la [current]-ième en cours depuis un moment, la lumière au repos. */
@Composable
internal fun steps(current: Int, wait: Double = 900.0, restarting: Boolean = false): CrystalSteps.Moment? = remember {
    val s = CrystalSteps(CrystalSteps.Route.Computer)
    // La lumière ne dépend que de l'heure : un multiple de sa période, puis l'instant de la photographie.
    var now = 160_000.0
    fun go(ms: Double) { now += ms }
    s.moment((now * 1e6).toLong())
    for (i in 1..current) { s.at(CrystalSteps.Stage.entries[i]); go(20.0); s.moment((now * 1e6).toLong()); go(400.0); s.moment((now * 1e6).toLong()) }
    if (restarting) { s.at(CrystalSteps.Stage.Restarting); go(20.0); s.moment((now * 1e6).toLong()) }
    repeat((wait / 50).toInt()) { go(50.0); s.moment((now * 1e6).toLong()) }
    s.moment((now * 1e6).toLong())
}

/** Le PC du grenier pendant un réveil. */
private fun VitrineData.Lang.asleep(t: Texts, dot: Dot, note: WakeNote) = items(t).map {
    if (it.id != "attic") it else it.copy(
        dot = dot, state = t.link(if (dot == Dot.Waiting) "titles.wake.etat" else "titles.wake.rien"), wake = note,
        primary = if (dot == Dot.Waiting) StageAct(t.link("titles.wake.stop"), plain = true) {} else StageAct(t.link("titles.wake.encore"), Icons.power) {},
    )
}
