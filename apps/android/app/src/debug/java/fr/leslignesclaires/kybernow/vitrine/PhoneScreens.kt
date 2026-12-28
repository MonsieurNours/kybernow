package fr.leslignesclaires.kybernow.vitrine

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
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
internal fun VitrineData.Lang.items(t: Texts, shelves: Boolean = true, awake: Set<String> = emptySet(), profile: Int = 0) = ORDER.map { id ->
    val c = computer(id)
    val on = c.getBoolean("enLigne") || id in awake
    StageItem(
        id, name(id), c.getString("systeme"), tint(id), on, if (on) Dot.On else Dot.Off, t.link(if (on) "home.states.online" else "home.states.offline"),
        note = if (on) t.link("phone.home.away") + ".\n" + t.link("phone.home.awayHelp") else if (shelves) t.link("titles.eteint") else c.getString("affichage"),
        picture = picture(id), profile = if (id == "montage") 1 else if (id == "main") profile else 0,
        primary = if (on) StageAct(t.link("home.connect")) {} else StageAct(t.link("titles.reveiller"), Icons.power) {},
        second = StageAct(t.link("home.computer")) {}, shelf = if (shelves) Shelf.Titles(titles(id)) else null,
    )
}

/** Un ordinateur prêté ou partagé par un ami. */
internal fun VitrineData.Lang.friend(t: Texts, guest: Boolean): StageItem {
    val id = if (guest) "sam2" else "sam"
    return StageItem(
        id, name(id), tint = tint(id), state = if (guest) t.link("titles.invite", "personne" to "Sam") else t.link("titles.ami", "personne" to "Sam", "heure" to if (t.french) "18 h" else "6 PM"),
        note = computer(id).getString("affichage"), picture = picture(id), primary = StageAct(t.link("home.connect")) {}, second = StageAct(t.link(if (guest) "titles.quitter" else "titles.rendre")) {},
        shelf = Shelf.Titles(titles(id)),
    )
}

/** Le téléphone de la maquette : les barres d'un iPhone, que le banc ne compare pas. */
internal val PHONE = Bars(47.dp, 0.dp)

@Composable
private fun Phone(s: Shot, items: List<StageItem>, at: Int = 0, solo: Boolean = false, over: @Composable () -> Unit = {}) {
    CristalTheme(items[at].tint, s.appearance, overPicture = true) {
        val block = rememberHomeBlock()
        LaunchedEffect(Unit) { VitrineScreens.follow(block.view); block.show(items[at]); block.view.pose(0.0, 0.0) }
        Box(Modifier.fillMaxSize().background(LocalCristal.current.background)) {
            HomeBlockSurface(block)
            PhoneHome(items, at, StageActions(), PHONE, block, solo = solo)
            over()
        }
    }
}

internal fun phoneScreens() = with(VitrineScreens) {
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
    add("phone.eteint.reussi") { s, d -> Phone(s, d.items(texts(), awake = setOf("attic")), 3) }
    add("phone.muet.rien") { s, d -> Phone(s, d.asleep(texts(), Dot.Warning, WakeNote.Silent(d.name("studio"))), 3) }
}

/** Le PC du grenier pendant un réveil. */
private fun VitrineData.Lang.asleep(t: Texts, dot: Dot, note: WakeNote) = items(t).map {
    if (it.id != "attic") it else it.copy(
        dot = dot, state = t.link(if (dot == Dot.Waiting) "titles.wake.etat" else "titles.wake.rien"), wake = note,
        primary = if (dot == Dot.Waiting) StageAct(t.link("titles.wake.stop"), plain = true) {} else StageAct(t.link("titles.wake.encore"), Icons.power) {},
    )
}
