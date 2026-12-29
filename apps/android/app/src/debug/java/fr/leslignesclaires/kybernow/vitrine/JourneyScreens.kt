package fr.leslignesclaires.kybernow.vitrine

import fr.leslignesclaires.kybernow.ui.home.BannerView
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.ui.cristal.CristalTheme
import fr.leslignesclaires.kybernow.ui.cristal.Form
import fr.leslignesclaires.kybernow.ui.cristal.JourneyAct
import fr.leslignesclaires.kybernow.ui.cristal.JourneyBlock
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.TvUnits
import fr.leslignesclaires.kybernow.ui.cristal.blockPlace
import fr.leslignesclaires.kybernow.ui.cristal.texts
import fr.leslignesclaires.kybernow.ui.connection.Connecting
import fr.leslignesclaires.kybernow.ui.connection.ConnectionScreen
import fr.leslignesclaires.kybernow.ui.connection.PasswordPage
import fr.leslignesclaires.kybernow.ui.connection.Problem
import fr.leslignesclaires.kybernow.ui.connection.ReinstalledPage
import fr.leslignesclaires.kybernow.ui.connection.ProblemPage
import fr.leslignesclaires.kybernow.ui.connection.Problems
import fr.leslignesclaires.kybernow.ui.home.Bars
import fr.leslignesclaires.kybernow.ui.home.HomeBlockSurface
import fr.leslignesclaires.kybernow.ui.home.StageActions
import fr.leslignesclaires.kybernow.ui.home.WideHome
import fr.leslignesclaires.kybernow.ui.home.rememberHomeBlock

/** Les formes d'une page dans le catalogue du banc. */
internal val FORMS = mapOf("tel" to Form.Phone, "couche" to Form.PhoneLand, "tab" to Form.Tablet, "tabp" to Form.TabletPortrait, "tele" to Form.Tv)

/** Ce que la page dit au bloc : sa vie, l'image derrière lui, son trait. */
internal data class Lights(val life: Double = 1.0, val picture: String? = "main", val beam: Double = 0.0, val place: JourneyBlock? = JourneyBlock.Large, val open: Double = 0.0)

/** Un échec, ou une page posée sur la dernière image : le bloc est à demi éteint. */
internal val DIM = Lights(0.42)

/** Une page des parcours à côté du bloc. */
@Composable
internal fun JourneyFrame(s: Shot, d: VitrineData.Lang, form: Form, l: Lights, content: @Composable BoxScope.() -> Unit) {
    val body = @Composable {
        CristalTheme(appearance = s.appearance, alwaysDark = form == Form.Tv, overPicture = l.picture != null) {
            val block = rememberHomeBlock()
            LaunchedEffect(Unit) {
                VitrineScreens.follow(block.view)
                block.lay(form.blockPlace(l.place ?: JourneyBlock.Large, s.width.toDouble(), s.height.toDouble()))
                block.view.setPicture(l.picture?.let(d::picture))
                block.view.setLife(l.life, 0.0)
                block.view.pose(l.beam, 0.0)
                if (l.open > 0) block.view.split(l.open, 0.0)
            }
            Box(Modifier.fillMaxSize().background(LocalCristal.current.background)) {
                if (l.place != null) HomeBlockSurface(block)
                content()
            }
        }
    }
    if (form == Form.Tv) TvUnits(s.width, body) else body()
}

/** Le haut des écrans des maquettes : la barre d'un iPhone sur les téléphones, rien ailleurs. */
internal fun Form.top() = if (this == Form.Phone) 47.dp else 0.dp

internal fun journeyScreens() = with(VitrineScreens) {
    for ((key, form) in FORMS) {
        fun page(id: String, l: Lights, content: @Composable BoxScope.(Shot, VitrineData.Lang) -> Unit) = add("ajouter.$key.$id") { s, d -> JourneyFrame(s, d, form, l) { content(s, d) } }
        fun problem(id: String, make: @Composable (Problems) -> Problem) = page(id, DIM) { s, d -> ProblemPage(make(Problems(texts(), d.name("main")) {}), form, top = form.top(), width = s.width.dp) }
        page("c1", Lights(beam = 1 / 3.0)) { s, d -> ConnectionScreen(Connecting(d.name("main"), steps(1)), form, {}, inPlace = false, top = form.top(), width = s.width.dp) }
        page("c2", Lights(beam = 2 / 3.0)) { s, d -> ConnectionScreen(Connecting(d.name("main"), steps(2, 8500.0)), form, {}, inPlace = false, top = form.top(), width = s.width.dp) }
        page("c3", Lights(beam = 2 / 3.0)) { s, d -> ConnectionScreen(Connecting(d.name("main"), steps(2, restarting = true)), form, {}, inPlace = false, top = form.top(), width = s.width.dp) }
        problem("x1") { it.silent {} }
        problem("x2") { it.asleep({}) {} }
        problem("x3") { it.noPicture {} }
        problem("x4") { it.revoked {} }
        problem("x5") { it.remoteOff() }
        problem("x6") { it.away({}) {} }
        problem("x7") { it.offline {} }
        problem("f4") { it.stopped("") {} }
        page("p1", DIM) { s, d -> PasswordPage(d.name("main"), form, {}, {}, {}, top = form.top(), width = s.width.dp) }
        page("p2", DIM) { s, d -> ReinstalledPage(d.name("main"), "7F3A 91C2 E804 5BD6", "19B4 C07E 3AF2 86D1", form, {}, {}, {}, top = form.top(), width = s.width.dp) }
        page("f1", Lights(0.42, "sam")) { s, d ->
            val t = texts()
            ProblemPage(Problems(t, d.name("sam")) {}.ended(t.link("start.shareStopped.stoppedSharing", "personne" to "Sam"), t.link("start.shareStopped.askThemForANew"), JourneyAct(t.link("home.join"), Kind.Primary) {}), form, top = form.top(), width = s.width.dp)
        }
        page("f2", Lights(0.42, "sam")) { s, d ->
            val t = texts()
            ProblemPage(Problems(t, d.name("sam")) {}.ended(t.link("start.removedFromShare.removedYouFromTheShare", "personne" to "Sam"), t.link("start.removedFromShare.theShareGoesOnWithout"), null), form, top = form.top(), width = s.width.dp)
        }
    }
}

/** L'accueil d'une tablette et d'un téléphone couché, dans la suite des maquettes. */
internal fun wideScreens() = with(VitrineScreens) {
    for (key in listOf("tab", "tabp", "couche")) for (said in listOf("h", "m1", "m2", "m4", "m5", "s1")) if (said == "h" || (key == "couche") == (said == "s1")) add("bienvenue.$key.$said") { s, d ->
        val form = FORMS.getValue(key)
        JourneyFrame(s, d, form, Lights(place = null)) {
            val t = texts()
            val items = plain(d.items(t), said == "m2", t).filter { it.id != "montage" }.map { x -> if (x.alive) x.copy(note = d.computer(x.id).getString("affichage")) else x }
            val block = rememberHomeBlock()
            LaunchedEffect(Unit) { VitrineScreens.follow(block.view); block.show(items[0]); block.view.pose(0.0, 0.0) }
            HomeBlockSurface(block)
            WideHome(items, 0, StageActions(), form, Bars(0.dp, 0.dp), block, account = d.json.getString("personne"), banner = banners(t, d.name("main"))[said]?.let { b -> { BannerView(b, form) } })
        }
    }
}
