package fr.leslignesclaires.kybernow.ui.home

import fr.leslignesclaires.kybernow.ui.cristal.Notice
import androidx.compose.ui.unit.Dp
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.ui.Alignment
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.model.BorrowedComputer
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.StationAction
import fr.leslignesclaires.kybernow.ui.StationTask
import fr.leslignesclaires.kybernow.ui.account.signInLabel
import fr.leslignesclaires.kybernow.ui.cristal.ActionMenu
import fr.leslignesclaires.kybernow.ui.cristal.Dialog
import fr.leslignesclaires.kybernow.ui.cristal.Form
import fr.leslignesclaires.kybernow.ui.cristal.Journey
import fr.leslignesclaires.kybernow.ui.cristal.JourneyAct
import fr.leslignesclaires.kybernow.ui.cristal.JourneyBlock
import fr.leslignesclaires.kybernow.ui.cristal.JourneyField
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.MenuEntry
import fr.leslignesclaires.kybernow.ui.cristal.Tinted
import fr.leslignesclaires.kybernow.ui.cristal.blockPlace
import fr.leslignesclaires.kybernow.ui.cristal.texts

/** L'accueil, dans la forme que permet la place, avec ce qui s'ouvre par-dessus. Le bloc est déjà là, dessous ([block]). */
@Composable
fun HomeView(state: HomeState, actions: HomeActions, block: HomeBlock?, modifier: Modifier = Modifier) {
    val t = texts()
    val tv = LocalTv.current
    var password by remember { mutableStateOf<BorrowedComputer?>(null) }
    var removing by remember { mutableStateOf<BorrowedComputer?>(null) }
    var menu by rememberSaveable { mutableStateOf("") }
    val stage = stage(state, actions, { password = it }, { removing = it })
    val item = stage.items.getOrNull(stage.at)
    LaunchedEffect(item) { block?.show(item) }
    val insets = WindowInsets.safeDrawing.asPaddingValues()
    BoxWithConstraints(modifier.fillMaxSize()) {
        val form = Form.of(maxWidth, maxHeight, tv)
        val bars = Bars(insets.calculateTopPadding(), insets.calculateBottomPadding())
        val start = insets.calculateStartPadding(LayoutDirection.Ltr)
        val end = insets.calculateEndPadding(LayoutDirection.Ltr)
        if (item == null) {
            LaunchedEffect(form, maxWidth, maxHeight, bars.top) { block?.lay(form.blockPlace(JourneyBlock.Large, maxWidth.value.toDouble(), maxHeight.value.toDouble(), bars.top)) }
            Tinted(LocalCristal.current.copy(overPicture = false)) {
                Journey(
                    form, t.link("home.empty.title"), lead = if (state.signingIn) t.link("start.account.signingIn") else t.link("home.empty.text"), top = bars.top, bottom = bars.bottom, start = start, end = end, width = maxWidth,
                    acts = listOf(if (state.signingIn) JourneyAct(t.link("start.common.cancel"), go = actions.cancelSignIn) else JourneyAct(signInLabel(), Kind.Primary, go = actions.signIn), JourneyAct(t.link("home.add"), go = actions.add), JourneyAct(t.link("home.join"), go = actions.join)),
                    foot = t.link("home.settings") to actions.appSettings,
                )
            }
        } else Tinted(LocalCristal.current.copy(tint = item.tint, overPicture = true)) {
            val a = remember(stage, actions) {
                StageActions(
                    go = { i -> stage.items.getOrNull(i)?.let { actions.select(it.id) } },
                    profile = { i -> state.hosts.firstOrNull { it.id == item.id }?.let { h -> if (i == CUSTOM) actions.hostSettings(h) else actions.setProfile(h.id, HOME_PROFILES[i]) } },
                    account = { if (state.accounts.isEmpty()) actions.signIn() else menu = if (state.accounts.size > 1) "comptes" else "compte" }, settings = actions.appSettings, add = actions.add, join = actions.join, scan = actions.scan, display = actions.display.takeIf { state.display }, more = { menu = "ordinateur" },
                    shelf = shelfActions(state, actions, item, { menu = "titres" }) { b -> password = b },
                )
            }
            val banner: (@Composable () -> Unit)? = stage.banner?.takeIf {
                // Un téléphone couché n'a pas la hauteur : l'invitation au compte attend qu'il soit debout, son bouton reste en haut.
                form != Form.PhoneLand || it.look != Banner.Look.Account
            }?.let { b -> { BannerView(b, form) } }
            when (form) {
                Form.Phone -> PhoneHome(stage.items, stage.at, a, bars, block, banner = banner)
                Form.Tv -> TvHome(stage.items, stage.at, a, block, banner = banner)
                else -> WideHome(stage.items, stage.at, a, form, bars, block, account = state.accounts.firstOrNull()?.name.orEmpty(), more = { menu = "plus" }, start = start, end = end, banner = banner)
            }
        }
        // Au-dessus de « Tout voir » : un favori refusé se dit devant la liste.
        val notice = @Composable { val said = when (val x = state.said) { is TitleSaid.Star -> t.link(if (x.on) "titles.mis" else "titles.enleve", "t" to x.name); is TitleSaid.Refused -> x.why; is TitleSaid.DisplayEnded -> t.link("titles.useAsDisplay.fin", "n" to x.name); null -> null }
        HomeNotice(state.woken?.let { t.link("titles.wake.done", "n" to it) } ?: said, form, bars.top, if (state.woken != null) Icons.ok else if (state.said is TitleSaid.Refused) Icons.non else if (state.said is TitleSaid.DisplayEnded) Icons.ecran else Icons.etoile) }
        if (item != null) {
            Tinted(LocalCristal.current.copy(tint = item.tint)) { AllTitles(menu == "titres", item, shelfActions(state, actions, item, {}) { b -> password = b }, form, { menu = "" }, bars) }
            // La carte d'un ami : ses apps se demandent une fois, à l'ouverture (chaque demande porte son mot de passe).
            val friend = state.borrowed.firstOrNull { it.id == item.id && state.friends[it.id]?.status?.borrowable == true }
            LaunchedEffect(friend?.id) { friend?.let(actions.friendShown) }
        }
        notice()
        Over(state, actions, item, form, bars, menu, { menu = it }, password, { password = it }, removing, { removing = it })
    }
}

/** Ce que font les titres d'un ordinateur : les siens, ou ceux d'un ami, qui partent avec la demande d'emprunt. */
private fun shelfActions(state: HomeState, a: HomeActions, item: StageItem, all: () -> Unit, ask: (BorrowedComputer) -> Unit): ShelfActions {
    val host = state.hosts.firstOrNull { it.id == item.id }
    val friend = state.borrowed.firstOrNull { it.id == item.id }
    return ShelfActions(
        open = { x -> if (host != null) a.openTitle(host, x.id) else if (friend != null) { if (friend.id in state.knownPasswords) a.borrowTitle(friend, x.id) else ask(friend) } },
        favorite = { x -> host?.let { a.favourite(it, x.id) } }, all = all, choose = { host?.let(a.chooseTitles) },
    )
}

/** Un avis bref : en haut au téléphone, au-dessus de la rangée du bas à la télé, en bas ailleurs. */
@Composable
internal fun BoxScope.HomeNotice(text: String?, form: Form, top: Dp, icon: String = Icons.ok) {
    if (text == null) return
    val at = when (form) { Form.Phone -> Modifier.align(Alignment.TopCenter).padding(top = top + 11.dp); Form.Tv -> Modifier.align(Alignment.BottomCenter).padding(bottom = 110.dp); else -> Modifier.align(Alignment.BottomCenter).padding(bottom = 28.dp) }
    Notice(text, at.padding(horizontal = 16.dp), icon, size = if (form == Form.Tv) 28f else 15f)
}

/** Les surfaces de l'accueil : menus, confirmation d'une mise à jour, mot de passe d'un ami. */
@Composable
private fun androidx.compose.foundation.layout.BoxScope.Over(
    state: HomeState, a: HomeActions, item: StageItem?, form: Form, bars: Bars, menu: String, setMenu: (String) -> Unit,
    password: BorrowedComputer?, setPassword: (BorrowedComputer?) -> Unit, removing: BorrowedComputer?, setRemoving: (BorrowedComputer?) -> Unit,
) {
    val t = texts()
    // Plusieurs comptes : d'abord lequel, puis ce qu'on en fait.
    var chosen by remember { mutableStateOf("") }
    val account = state.accounts.firstOrNull { it.key == chosen } ?: state.accounts.firstOrNull()
    ActionMenu(
        menu == "comptes" && state.accounts.isNotEmpty(), t.settings("tv.comptes.0"), "comptes",
        state.accounts.map { x -> MenuEntry(if (state.accounts.count { it.displayName == x.displayName } > 1) x.displayName + " · " + x.relayLabel else x.displayName, Icons.accounts) { chosen = x.key; setMenu("compte") } },
        form, { setMenu("") }, bottom = bars.bottom,
    )
    ActionMenu(
        menu == "compte" && account != null, t.link("home.accountMenu.manage"), "compte",
        if (account == null) emptyList() else listOf(
            MenuEntry(t.link("home.accountMenu.manage"), Icons.reglages) { a.manageAccount(account) },
            MenuEntry(t.link("home.accountMenu.switch"), Icons.accounts) { a.switchAccount(account) },
            MenuEntry(t.link("home.accountMenu.signOut"), Icons.retour) { setMenu("quitter") },
        ),
        form, { setMenu("") }, account?.let { it.name to it.email.orEmpty() }, bottom = bars.bottom,
    )
    ActionMenu(
        menu == "plus", t.link("titles.plus"), "plus",
        listOf(MenuEntry(t.link("home.add"), Icons.plus, go = a.add), MenuEntry(t.link("home.join"), Icons.code, go = a.join)) + listOfNotNull(MenuEntry(t.link("titles.useAsDisplay.menu"), Icons.ecranplus, go = a.display).takeIf { state.display }), form, { setMenu("") }, width = 326.dp, bottom = bars.bottom,
    )
    ActionMenu(menu == "ordinateur" && item != null, item?.name.orEmpty(), "ordinateur", listOfNotNull(item?.second).plus(item?.more.orEmpty()).map { MenuEntry(it.title, it.icon, go = it.go) }, form, { setMenu("") }, bottom = bars.bottom)
    Dialog(
        menu == "quitter" && account != null, t.link("home.accountMenu.signOut"), { setMenu("") }, form, lead = stringResource(R.string.account_sign_out_confirm, account?.displayName.orEmpty()), bottom = bars.bottom,
        acts = listOf(JourneyAct(stringResource(R.string.account_sign_out), Kind.Primary) { setMenu(""); account?.let(a.signOut) }, JourneyAct(t.link("start.common.cancel"), first = true) { setMenu("") }),
    )
    val busy = state.hosts.firstOrNull { (state.stationTasks[it.id] as? StationTask.Confirm)?.action == StationAction.UPDATE && it.id in state.fromOffer }
    val device = (busy?.let { state.stationTasks[it.id] } as? StationTask.Confirm)?.device
    val who = device?.let { t.link("start.update.isConnected", "appareil" to it) } ?: stringResource(R.string.station_in_session_unknown)
    Dialog(
        busy != null, who, { busy?.let(a.stationCancel) }, form, lead = t.link("start.update.theUpdateWillCutIts"), bottom = bars.bottom,
        acts = listOf(JourneyAct(t.link("start.update.updateAnyway"), Kind.Primary) { busy?.let { a.stationUpdate(it, true) } }, JourneyAct(t.link("start.common.cancel"), first = true) { busy?.let(a.stationCancel) }),
    )
    // Le prénom que l'ami se donne maintenant, comme sur sa carte.
    fun named(b: BorrowedComputer?) = b?.let { state.friends[it.id]?.status?.host?.ifBlank { null } ?: it.host }.orEmpty()
    // Emprunter chez un ami : son mot de passe, quand l'app ne le connaît pas.
    var typed by remember(password?.id) { mutableStateOf("") }
    val send = { password?.let { a.borrow(it, typed) }; setPassword(null) }
    Dialog(
        password != null, stringResource(R.string.lend_card_title, named(password)), { setPassword(null) }, form, lead = stringResource(R.string.lend_password_needed), bottom = bars.bottom,
        acts = listOf(JourneyAct(stringResource(R.string.lend_borrow), Kind.Primary, enabled = typed.isNotEmpty(), go = send), JourneyAct(t.link("start.common.cancel")) { setPassword(null) }),
    ) {
        JourneyField(
            t.link("start.credentials.password"), typed, { typed = it }, Modifier.fillMaxWidth(), secret = true, focusFirst = true,
            keyboard = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = ImeAction.Go), actions = KeyboardActions(onGo = { if (typed.isNotEmpty()) send() }),
        )
    }
    val host = named(removing)
    Dialog(
        removing != null, stringResource(if (elides(host)) R.string.lend_remove_confirm_elided else R.string.lend_remove_confirm, host), { setRemoving(null) }, form, bottom = bars.bottom,
        acts = listOf(JourneyAct(stringResource(R.string.station_remove_yes), Kind.Primary) { removing?.let(a.removeBorrowed); setRemoving(null) }, JourneyAct(t.link("start.common.cancel"), first = true) { setRemoving(null) }),
    )
}
