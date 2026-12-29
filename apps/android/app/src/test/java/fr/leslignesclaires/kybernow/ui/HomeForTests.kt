package fr.leslignesclaires.kybernow.ui.home

import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import fr.leslignesclaires.kybernow.model.Decoders
import fr.leslignesclaires.kybernow.core.LendView
import fr.leslignesclaires.kybernow.model.BorrowedComputer
import fr.leslignesclaires.kybernow.model.Host
import fr.leslignesclaires.kybernow.ui.BorrowStep
import fr.leslignesclaires.kybernow.ui.FriendStatus
import fr.leslignesclaires.kybernow.ui.HostStatus
import fr.leslignesclaires.kybernow.ui.AppFrame
import fr.leslignesclaires.kybernow.ui.LocalForm
import fr.leslignesclaires.kybernow.ui.cristal.Appearance

/** L'accueil d'un essai, sans son bloc : le dessin en OpenGL n'existe pas hors d'un appareil. */
@Composable
fun HomeContent(state: HomeState, actions: HomeActions) = AppFrame(LocalForm.current, Appearance.DARK) { HomeView(state, actions, null) }

private fun state(hosts: List<Host>, selected: String, status: Map<String, HostStatus>, screen: fr.leslignesclaires.kybernow.model.Screen, decoders: Decoders) = HomeState(hosts, selected, status, emptyMap(), emptyList(), screen, decoders)

/** La page d'une session finie ou qui n'a pas abouti. */
@Composable
fun EndedPage(ui: fr.leslignesclaires.kybernow.session.SessionUi, home: () -> Unit) = AppFrame(LocalForm.current, Appearance.DARK) {
    val e = ui.state.ended.collectAsState().value ?: return@AppFrame
    val problem = fr.leslignesclaires.kybernow.session.sessionProblem(ui, e, fr.leslignesclaires.kybernow.session.ProblemState(), fr.leslignesclaires.kybernow.session.ProblemActions(home, {}))
    fr.leslignesclaires.kybernow.ui.connection.ProblemPage(problem, fr.leslignesclaires.kybernow.ui.cristal.Form.Phone)
}

/** L'ordinateur d'un ami, seul à l'accueil. */
@Composable
fun FriendHero(friend: BorrowedComputer, status: FriendStatus?, known: Boolean, step: BorrowStep?, error: String?, screen: fr.leslignesclaires.kybernow.model.Screen, decoders: Decoders, borrow: (String?) -> Unit, cancel: () -> Unit) = HomeContent(
    state(emptyList(), friend.id, emptyMap(), screen, decoders).copy(
        borrowed = listOf(friend), friends = status?.let { mapOf(friend.id to it) }.orEmpty(), borrowing = step?.let { mapOf(friend.id to it) }.orEmpty(),
        borrowErrors = error?.let { mapOf(friend.id to it) }.orEmpty(), knownPasswords = if (known) setOf(friend.id) else emptySet(),
    ),
    HomeActions({}, { _, _ -> }, {}, {}, {}, {}, {}, {}, {}, borrow = { _, p -> borrow(p) }, cancelBorrow = { cancel() }),
)

/** Un ordinateur prêté, vu de son propriétaire. */
@Composable
fun LentHome(view: LendView, screen: fr.leslignesclaires.kybernow.model.Screen, decoders: Decoders, takeBack: (Boolean) -> Unit) {
    val h = Host("a", "Atelier", "192.168.1.10", 9443, null, "")
    HomeContent(state(listOf(h), "a", mapOf("a" to HostStatus(true)), screen, decoders).copy(lend = mapOf("a" to view)), HomeActions({}, { _, _ -> }, {}, {}, {}, {}, {}, {}, {}, takeBack = { _, now -> takeBack(now) }))
}
