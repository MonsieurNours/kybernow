package fr.leslignesclaires.kybernow.vitrine

import fr.leslignesclaires.kybernow.ui.cristal.LocalFrozen
import fr.leslignesclaires.kybernow.ui.AutoTestState
import fr.leslignesclaires.kybernow.ui.AutoTestPanel
import fr.leslignesclaires.kybernow.ui.AutoTestActions
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.runtime.CompositionLocalProvider
import fr.leslignesclaires.kybernow.ui.home.Bars
import fr.leslignesclaires.kybernow.ui.home.TitleSearch
import fr.leslignesclaires.kybernow.ui.home.ShelfActions
import fr.leslignesclaires.kybernow.ui.home.AllTitles
import fr.leslignesclaires.kybernow.ui.home.HomeNotice
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.block.BlockPlace
import fr.leslignesclaires.kybernow.ui.connection.ConnectionScreen
import fr.leslignesclaires.kybernow.ui.connection.Connecting
import fr.leslignesclaires.kybernow.ui.cristal.Form
import fr.leslignesclaires.kybernow.ui.home.BannerView
import fr.leslignesclaires.kybernow.ui.home.Banner
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.CristalTheme
import fr.leslignesclaires.kybernow.ui.cristal.Dot
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.Texts
import fr.leslignesclaires.kybernow.ui.cristal.TvUnits
import fr.leslignesclaires.kybernow.ui.cristal.texts
import fr.leslignesclaires.kybernow.ui.home.HomeBlockSurface
import fr.leslignesclaires.kybernow.ui.home.Shelf
import fr.leslignesclaires.kybernow.ui.home.StageAct
import fr.leslignesclaires.kybernow.ui.home.StageActions
import fr.leslignesclaires.kybernow.ui.home.StageItem
import fr.leslignesclaires.kybernow.ui.home.TvFocus
import fr.leslignesclaires.kybernow.ui.home.TvHome
import fr.leslignesclaires.kybernow.ui.home.WakeNote
import fr.leslignesclaires.kybernow.ui.home.rememberHomeBlock

private val ORDER = listOf("main", "studio", "attic", "montage")

/** L'accueil de la télé : les mêmes ordinateurs, dans son ordre, et la console du salon. */
private fun VitrineData.Lang.tv(t: Texts, awake: Set<String> = emptySet(), profile: Int = 0): List<StageItem> {
    val all = items(t, awake = awake, profile = profile).associateBy { it.id }
    val ps = json.getJSONObject("console")
    return ORDER.map { all.getValue(it) } + StageItem("ps5", ps.getString("name"), dot = Dot.Waiting, state = ps.getString("state"), picture = picture("attic"), thumb = thumb("attic"), console = true, profile = null)
}

@Composable
private fun Tv(s: Shot, items: List<StageItem>, at: Int = 0, focus: TvFocus = TvFocus.Connect, focusAt: Int = 0, banner: Banner? = null, connecting: Connecting? = null, over: @Composable () -> Unit = {}) {
    TvUnits(s.width) {
        CristalTheme(items[at].tint, alwaysDark = true, overPicture = true) {
            val block = rememberHomeBlock()
            LaunchedEffect(Unit) { VitrineScreens.follow(block.view); block.show(items[at]); block.view.pose(if (connecting == null) 0.0 else 1 / 3.0, 0.0) }
            Box(Modifier.fillMaxSize().background(LocalCristal.current.background)) {
                HomeBlockSurface(block)
                if (connecting != null) { block.lay(BlockPlace(384.0, 326.0, 440.0)); ConnectionScreen(connecting, Form.Tv, {}, y = 190.dp) } else
                TvHome(items.map { it.copy(note = "") }, at, StageActions(), block, focus = focus, focusAt = focusAt, banner = banner?.let { b -> { BannerView(b, Form.Tv) } })
                over()
            }
        }
    }
}

internal fun tvScreens() = with(VitrineScreens) {
    add("tv.connexion") { s, d -> Tv(s, d.items(texts()), connecting = Connecting(d.name("main"), steps(1))) }
    add("tv.connexion.titre") { s, d -> Tv(s, d.items(texts()).map { it.copy(picture = d.title("cap")) }, connecting = Connecting("Cap Mistral", steps(1), texts().link("titles.sur", "n" to d.name("main")))) }
    for (k in listOf("m1", "m2", "m4", "m5", "s1")) add("bienvenue.tele.$k") { s, d -> Tv(s, plain(d.items(texts()), k == "m2", texts()), banner = banners(texts(), d.name("main")).getValue(k)) }
    add("tv.accueil") { s, d -> Tv(s, d.tv(texts())) }
    add("tv.accueil.titres") { s, d -> Tv(s, d.tv(texts()), focus = TvFocus.Titles) }
    add("tv.accueil.titre3") { s, d -> Tv(s, d.tv(texts()), focus = TvFocus.Titles, focusAt = 2) }
    add("tv.accueil.fin") { s, d -> Tv(s, d.tv(texts()), focus = TvFocus.Titles, focusAt = 9) }
    add("tv.accueil.autres") { s, d -> Tv(s, d.tv(texts()), focus = TvFocus.Others, focusAt = 1) }
    add("tv.accueil.haut") { s, d -> Tv(s, d.tv(texts()), focus = TvFocus.Top) }
    add("tv.accueil.profil") { s, d -> Tv(s, d.tv(texts(), profile = 1), focus = TvFocus.Profile, focusAt = 1) }
    add("tv.accueil.mac") { s, d -> Tv(s, d.tv(texts()), 1) }
    for ((id, search) in SEARCHES) add("tv.$id") { s, d -> Tv(s, d.tv(texts())) { Box(Modifier.fillMaxSize()) { AllTitles(true, d.tv(texts())[0], ShelfActions(), Form.Tv, {}, Bars(0.dp, 0.dp), search) } } }
    add("tv.vide") { s, d -> Tv(s, d.tv(texts()).map { it.copy(shelf = Shelf.Empty) }) }
    add("tv.lecture") { s, d -> Tv(s, d.tv(texts()).map { it.copy(shelf = Shelf.Reading) }) }
    add("tv.travail") { s, d -> Tv(s, d.tv(texts()), 3) }
    add("tv.ami") { s, d -> Tv(s, listOf(d.friend(texts(), false)) + d.tv(texts())) }
    add("tv.invite") { s, d -> Tv(s, listOf(d.friend(texts(), true)) + d.tv(texts())) }
    add("tv.eteint") { s, d -> Tv(s, d.tv(texts()), 2) }
    add("tv.eteint.demande") { s, d -> Tv(s, d.tvAsleep(texts(), Dot.Waiting, WakeNote.Asked(d.name("studio"))), 2) }
    add("tv.eteint.reussi") { s, d -> Tv(s, d.tv(texts(), awake = setOf("attic")), 2) { Box(Modifier.fillMaxSize()) { HomeNotice(texts().link("titles.wake.done", "n" to d.name("attic")), Form.Tv, 0.dp) } } }
    // Le vrai panneau du test Auto par-dessus l'accueil, avec son mouvement : le bloc s'ouvre et l'image s'arrête quand il a fini.
    fun test(id: String, make: (VitrineData.Lang) -> AutoTestState) = add("tv.test.$id", 2500) { s, d ->
        Tv(s, d.tv(texts())) { CompositionLocalProvider(LocalFrozen provides null) { AutoTestPanel(make(d), AutoTestActions({}, {}, {}), picture = d.title("valrouge")?.asImageBitmap(), onBlock = VitrineScreens::follow) } }
    }
    test("cours") { AutoTestState("main", it.name("main"), testSteps(it, 2, AWAY)) }
    test("fin") { AutoTestState("main", it.name("main"), testSteps(it, 5, AWAY), result = "{}", choices = PROPOSED) }
    add("tv.muet.rien") { s, d -> Tv(s, d.tvAsleep(texts(), Dot.Warning, WakeNote.Silent(d.name("studio"))), 2) }
}

private fun VitrineData.Lang.tvAsleep(t: Texts, dot: Dot, note: WakeNote) = tv(t).map {
    if (it.id != "attic") it else it.copy(
        dot = dot, state = t.link(if (dot == Dot.Waiting) "titles.wake.etat" else "titles.wake.rien"), wake = note,
        primary = if (dot == Dot.Waiting) StageAct(t.link("titles.wake.stop"), plain = true) {} else StageAct(t.link("titles.wake.encore"), Icons.power) {},
        second = if (dot == Dot.Waiting) it.second else StageAct(t.link("titles.wake.regler")) {},
    )
}
