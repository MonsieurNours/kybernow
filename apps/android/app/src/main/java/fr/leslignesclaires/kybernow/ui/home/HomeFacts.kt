package fr.leslignesclaires.kybernow.ui.home

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import android.os.SystemClock
import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.res.stringResource
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.Core
import fr.leslignesclaires.kybernow.core.HomeTitle
import fr.leslignesclaires.kybernow.core.HomeTitles
import fr.leslignesclaires.kybernow.core.Lend
import fr.leslignesclaires.kybernow.core.LendAvailability
import fr.leslignesclaires.kybernow.core.Near
import fr.leslignesclaires.kybernow.core.RelayFailure
import fr.leslignesclaires.kybernow.core.StationBanner
import fr.leslignesclaires.kybernow.model.BorrowedComputer
import fr.leslignesclaires.kybernow.model.Host
import fr.leslignesclaires.kybernow.model.Profile
import fr.leslignesclaires.kybernow.playstation.PsConsole
import fr.leslignesclaires.kybernow.playstation.PsStatus
import fr.leslignesclaires.kybernow.playstation.ReachError
import fr.leslignesclaires.kybernow.ui.BorrowStep
import fr.leslignesclaires.kybernow.ui.HostStatus
import fr.leslignesclaires.kybernow.ui.KnTokens
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.StationAction
import fr.leslignesclaires.kybernow.ui.StationTask
import fr.leslignesclaires.kybernow.ui.account.signInLabel
import fr.leslignesclaires.kybernow.ui.cristal.Dot
import fr.leslignesclaires.kybernow.ui.cristal.HOLD_MS
import fr.leslignesclaires.kybernow.ui.cristal.Texts
import fr.leslignesclaires.kybernow.ui.cristal.texts
import fr.leslignesclaires.kybernow.ui.playstation.psStatusLabel
import fr.leslignesclaires.kybernow.ui.stationBannerVisible
import fr.leslignesclaires.kybernow.ui.stationFailureText

/** L'accueil prêt à montrer : ses ordinateurs dans l'ordre, celui qui est choisi, et son bandeau. */
@Immutable data class Stage(val items: List<StageItem>, val at: Int, val banner: Banner? = null)

/** Ce que l'accueil doit demander à propos de l'ordinateur d'un ami : son mot de passe, ou s'il faut vraiment le retirer. */
typealias AskPassword = (BorrowedComputer) -> Unit

/** De l'état de l'app à ce qui se voit : les ordinateurs, ceux qu'on vous prête, puis les consoles. */
@Composable
fun stage(state: HomeState, actions: HomeActions, askPassword: AskPassword, askRemove: AskPassword): Stage {
    val t = texts()
    val items = state.hosts.map { host(it, state, actions, t) } + state.borrowed.map { friend(it, state, actions, t, askPassword, askRemove) } + state.ps.consoles.map { console(it, state, actions, t) }
    val at = items.indexOfFirst { it.id == state.selectedId }.coerceAtLeast(0)
    val chosen = state.hosts.firstOrNull { it.id == items.getOrNull(at)?.id }
    return Stage(items, at, chosen?.let { banner(it, state, actions, t) })
}

fun Host.tint() = if (tint == "glacier") KnTokens.Tint.Glacier else KnTokens.Tint.Spectre

@Composable
private fun host(h: Host, state: HomeState, a: HomeActions, t: Texts): StageItem {
    val st = state.status[h.id] ?: HostStatus()
    val lent = state.lend[h.id]?.takeIf { it.lent }
    val waking = h.id in state.waking && st.online != true
    val connecting = h.id in state.connecting
    val updating = (state.stationTasks[h.id] as? StationTask.Working)?.action == StationAction.UPDATE
    val off = st.online == false
    val refusal = state.refusals[h.id]
    val watch = state.watch[h.id]
    val silent = (state.wakeNotes[h.id] as? WakeNote.Silent)?.takeIf { off }
    // Un autre appareil est en session dessus : la reprendre ici sans rien fermer, ou prendre la main comme avant.
    val there = state.elsewhere[h.id]?.takeIf { st.online == true && lent == null && !updating && !connecting && !st.accountRefused && !st.certificateChanged && watch != true }
    // La Station ne nomme l'autre qu'une fois d'accord ; s'il est à soi, l'accueil le connaît déjà.
    val sent = state.bringing[h.id]?.takeIf { there != null }
    // Ces boutons se remplacent sous le doigt : un double appui sur « Reprendre ici » n'annule pas la demande.
    val since = remember(h.id, sent?.id, there != null) { SystemClock.uptimeMillis() }
    fun settled(go: () -> Unit) = { if (SystemClock.uptimeMillis() - since >= HOLD_MS) go() }
    val stateText = when {
        lent != null -> {
            val b = lent.borrower
            val until = b?.until
            if (b != null && until != null) t.link("home.states.lent", "personne" to b.name, "heure" to Lend.hour(until, t.french)) else stringResource(R.string.lend_lent_to, b?.name.orEmpty())
        }
        updating -> t.link("start.update.updatingTheStation")
        h.id in state.yours && !off -> t.settings("lend.theComputerIsYoursAgain")
        waking -> t.link("titles.wake.etat")
        silent != null -> t.link("titles.wake.rien")
        sent != null -> (sent.name.ifEmpty { there?.device.orEmpty() }).let { if (it.isEmpty()) Near.word("bring_sent") else t.session("addDisplay.requestSentTo", "n" to it) }
        there?.device != null -> Near.word("on", "device" to there.device)
        st.online == null -> t.link("home.states.searching")
        off -> t.link("home.states.offline")
        else -> t.link("home.states.online")
    }
    val planned = state.planned?.takeIf { it.computer == h.id && off }?.let { t.link("titles.prevu", "t" to it.name, "n" to h.name) }
    // Des titres que l'on voit sans pouvoir les ouvrir : la raison, une fois.
    val titles = state.titles[h.id]
    val why = when {
        titles?.shelf != HomeTitles.Shelf.Ready -> ""
        !titles.canLaunch -> t.link("titles.inviteT", "personne" to h.name)
        lent != null -> t.link("titles.prete")
        else -> ""
    }
    val note = when {
        st.accountRefused -> stringResource(R.string.home_account_refused)
        st.certificateChanged -> stringResource(R.string.home_certificate_changed)
        refusal != null -> relayRefusalText(refusal, h.name)
        !state.lendErrors[h.id].isNullOrBlank() -> state.lendErrors.getValue(h.id)
        planned != null && !waking -> planned
        lent?.notice != null && lent.takingBack -> stringResource(R.string.lend_taking_back, Lend.countdown(Lend.noticeLeft(lent.notice.at, seconds())))
        why.isNotEmpty() -> why
        lent != null || off || st.online == null -> ""
        st.away -> t.link("phone.home.away") + ".\n" + t.link("phone.home.awayHelp")
        else -> displayLine(h, state.screen, state.decoders, state.hdr[h.id]?.on(h.settings.hdr) == true)
    }
    val computer = StageAct(t.link(if (silent != null) "titles.wake.regler" else "home.computer")) { a.hostSettings(h) }
    val primary = when {
        lent != null -> StageAct(if (lent.takingBack) stringResource(R.string.lend_take_back_now) else t.link("home.takeBack")) { a.takeBack(h, lent.takingBack) }
        waking -> StageAct(t.link("titles.wake.stop"), plain = true) { a.stopWaking(h) }
        connecting -> StageAct(stringResource(R.string.home_connecting), enabled = false) {}
        st.certificateChanged -> StageAct(t.link("start.reinstalled.compareBeforeAndNow")) { a.reinstalled(h) }
        st.accountRefused -> StageAct(t.link("errors.password.action")) { a.password(h) }
        silent != null -> StageAct(t.link("titles.wake.encore")) { a.wake(h) }
        planned != null -> StageAct(t.link("titles.wake.stop"), plain = true) { a.dropTitle(h) }
        off && h.wakeTargets.isNotEmpty() -> StageAct(t.link("titles.reveiller"), Icons.power) { a.wake(h) }
        off -> StageAct(t.link("home.retry")) { a.retry(h) }
        watch == true -> StageAct(state.watchWord) { a.watch(h) }
        sent != null -> StageAct(t.session("addDisplay.cancel"), plain = true, go = settled { a.stopBring(h, sent) })
        there != null -> StageAct(Near.word("bring"), go = settled { a.bring(h) })
        else -> StageAct(t.link("home.connect")) { a.connect(h) }
    }
    return StageItem(
        h.id, h.name, listOfNotNull((st.info?.os ?: h.os)?.ifBlank { null }, state.origins[h.id]).joinToString(" · "), h.tint(), !off,
        dot = when { st.accountRefused || st.certificateChanged || refusal != null || !state.lendErrors[h.id].isNullOrBlank() -> Dot.Warning; lent != null -> Dot.Waiting; waking || updating || st.online == null -> Dot.Waiting; off -> Dot.Off; else -> Dot.On },
        state = stateText, note = note, wake = if (waking) ((state.wakeNotes[h.id] as? WakeNote.Asked) ?: WakeNote.Asked(null)).copy(opens = planned) else silent, picture = state.images[h.id]?.asAndroidBitmap(),
        tag = if (state.offers[h.id]?.chip == true) t.link("start.update.update") else "", more = if (watch == false && !off) listOf(StageAct(state.watchWord) { a.watch(h) }) else emptyList(),
        profile = if (lent != null) null else if (h.settings.custom) CUSTOM else h.settings.profile.ordinal, primary = primary, second = computer, also = if (there != null && sent == null) StageAct(t.session("openElsewhere.takeBackControl"), go = settled { a.connect(h) }) else null, shelf = shelf(titles, lent != null, why),
    )
}

/** La rangée, telle que le cœur la donne. */
private fun shelf(v: HomeTitles?, lent: Boolean = false, why: String = ""): Shelf? = when (v?.shelf) {
    null, HomeTitles.Shelf.Hidden -> null
    HomeTitles.Shelf.Reading -> Shelf.Reading.takeIf { !lent }
    HomeTitles.Shelf.Empty -> Shelf.Empty.takeIf { !lent }
    // Celui que l'on reprend est toujours le premier de la liste.
    HomeTitles.Shelf.Ready -> Shelf.Titles(v.titles.map { title(it, v.canLaunch) }, v.resume != null && v.titles.firstOrNull()?.id == v.resume, v.canLaunch && !lent, v.note.orEmpty(), lent && v.canLaunch, why)
}

internal fun title(x: HomeTitle, opens: Boolean) = Title(x.id, x.name, !x.game, null, x.source, x.sourceText, x.favourite && opens, x.opened, file = x.image, data = x.data, initials = x.initials, from = x.from, to = x.to)

/** L'heure, en secondes, relue chaque seconde : un préavis qui s'écoule. */
@Composable
private fun seconds(): Long {
    val now by androidx.compose.runtime.produceState(System.currentTimeMillis() / 1000) { while (true) { kotlinx.coroutines.delay(1000); value = System.currentTimeMillis() / 1000 } }
    return now
}

/** Le profil « Personnalisé » : les réglages s'écartent de celui qui est choisi. */
const val CUSTOM = 4
val HOME_PROFILES = Profile.entries

@Composable
private fun friend(c: BorrowedComputer, state: HomeState, a: HomeActions, t: Texts, ask: AskPassword, remove: AskPassword): StageItem {
    val st = state.friends[c.id]
    val s = st?.status
    val known = c.id in state.knownPasswords && st?.refused == null
    val host = s?.host?.ifBlank { null } ?: c.host
    val step = state.borrowing[c.id]
    val busy = s?.state == LendAvailability.BUSY && !s.mine
    val possible = (s == null || s.borrowable) && st?.offline != true
    return StageItem(
        c.id, stringResource(R.string.lend_card_title, host), s?.computer?.ifBlank { null } ?: c.computer, alive = st?.offline != true,
        dot = when { step != null -> Dot.Waiting; st?.offline == true -> Dot.Off; s?.borrowable == true -> Dot.On; else -> Dot.Waiting },
        state = when (step) { is BorrowStep.Waiting -> stringResource(R.string.lend_waiting, step.host.ifBlank { host }); BorrowStep.Preparing -> stringResource(R.string.lend_preparing); null -> friendStatusLabel(st, known).orEmpty() },
        note = state.borrowErrors[c.id] ?: st?.refused ?: slotLabel(s?.slot) ?: if (!known) stringResource(R.string.lend_password_needed) else s?.computer?.ifBlank { null } ?: c.computer,
        profile = null, friend = true, shelf = if (s?.borrowable == true && step == null) shelf(state.titles[c.id]) else null,
        primary = when {
            step is BorrowStep.Waiting -> StageAct(t.link("connection.cancel"), plain = true) { a.cancelBorrow(c) }
            step != null -> StageAct(stringResource(R.string.lend_preparing), enabled = false) {}
            else -> StageAct(if (busy) stringResource(R.string.lend_ask, host) else stringResource(R.string.lend_borrow), enabled = possible) { if (known || !c.proven) a.borrow(c, null) else ask(c) }
        },
        second = StageAct(stringResource(R.string.station_remove)) { remove(c) },
    )
}

@Composable
private fun console(c: PsConsole, state: HomeState, a: HomeActions, t: Texts): StageItem {
    val ps = state.ps
    val st = ps.status[c.id] ?: PsStatus.SEARCHING
    val paired = ps.accounts[c.id].orEmpty().isNotEmpty()
    val error = ps.reachErrors[c.id]?.let { e ->
        when (e) {
            is ReachError.Relay -> (if (e.code == RelayFailure.STATION_OFFLINE.code || e.code == RelayFailure.ACCESS_OFF.code) Core.relayErrorText(e.code, e.station) else null)
                ?.takeIf { it.isNotBlank() } ?: e.message.ifBlank { stringResource(R.string.ps_end_unreachable) }
            ReachError.NotAnswering -> stringResource(R.string.ps_end_unreachable)
        }
    }
    return StageItem(
        c.id, c.name, c.model, KnTokens.Tint.Rubis, st != PsStatus.OFFLINE && st != PsStatus.STANDBY,
        dot = when { error != null -> Dot.Warning; st == PsStatus.ON || st == PsStatus.AWAY -> Dot.On; st == PsStatus.OFFLINE -> Dot.Off; else -> Dot.Waiting },
        state = psStatusLabel(st), note = error ?: ps.running[c.id].orEmpty(), picture = state.images[c.id]?.asAndroidBitmap(), profile = null, console = true, friend = true,
        primary = when {
            !paired -> StageAct(stringResource(R.string.ps_pair)) { a.ps.pairConsole(c) }
            c.id in ps.waking -> StageAct(stringResource(R.string.ps_waking), enabled = false) {}
            c.id in ps.reaching -> StageAct(stringResource(R.string.ps_connecting), enabled = false) {}
            st == PsStatus.STANDBY -> StageAct(stringResource(R.string.ps_wake_play), Icons.power) { a.ps.play(c) }
            else -> StageAct(stringResource(R.string.ps_play), enabled = st != PsStatus.OFFLINE) { a.ps.play(c) }
        },
        second = StageAct(stringResource(R.string.home_host_settings)) { a.ps.settings(c) },
    )
}

/** Un seul bandeau : la mise à jour de la Station d'abord, le compte ensuite. */
@Composable
private fun banner(h: Host, state: HomeState, a: HomeActions, t: Texts): Banner? {
    if (state.lend[h.id]?.lent == true) return null
    val offer = state.offers[h.id]
    val task = state.stationTasks[h.id]
    val mine = h.id in state.fromOffer
    fun u(k: String, vararg v: Pair<String, String>) = t.link("start.update.$k", *v)
    val b = offer?.banner ?: StationBanner.None
    val version = when (b) { is StationBanner.Update -> b.version; is StationBanner.Setup -> b.version; is StationBanner.Away -> b.version; else -> null }
    val later = StageAct(t.link("home.update.later")) { if (version != null) a.stationLater(h, version) else a.stationCancel(h) }
    if (stationBannerVisible(offer, task, mine)) return when {
        (task as? StationTask.Working)?.action == StationAction.UPDATE -> Banner(Banner.Look.Working, u("updatingTheStation"), u("willBeBackInAbout", "n" to h.name))
        task is StationTask.Failed && mine -> Banner(Banner.Look.Failed, u("theUpdateDidntGoThrough"), stationFailureText(task, version), StageAct(t.link("home.retry")) { a.stationUpdate(h, false) }, later, other = StageAct(u("openAdmin")) { a.admin(h) })
        // La confirmation est une feuille, par-dessus l'accueil ; le bandeau reste celui de la proposition.
        task is StationTask.Confirm && mine -> Banner(Banner.Look.Update, u("kybernowStationIsAvailable", "v" to version.orEmpty()), u("aboutAMinute"), StageAct(u("update2")) { a.stationUpdate(h, false) }, later)
        b is StationBanner.Update -> Banner(Banner.Look.Update, u("kybernowStationIsAvailable", "v" to b.version), if (state.status[h.id]?.away == true) stringResource(R.string.station_away_note) else u("aboutAMinute"), StageAct(u("update2")) { a.stationUpdate(h, false) }, later)
        b is StationBanner.Setup -> Banner(Banner.Look.Update, u("kybernowStationIsAvailable", "v" to b.version), u("itInstallsOnTheComputer"), close = later)
        b is StationBanner.Away -> Banner(Banner.Look.Update, u("kybernowStationIsAvailable", "v" to b.version), u("itCantBeInstalledWhile"), close = later)
        else -> Banner(Banner.Look.Working, u("updatingTheStation"), u("willBeBackInAbout", "n" to h.name))
    }
    // L'app elle-même : après la Station, avant l'invitation au compte.
    state.update?.let { return Banner(Banner.Look.Update, u("kybernowLinkIsReady", "v" to it), u("itInstallsInOneClick"), StageAct(u("update2"), go = a.appSettings)) }
    if (state.hasAccount) return null
    if (state.pairedPending == h.id) androidx.compose.runtime.LaunchedEffect(h.id) { a.showPairedBanner(h) }
    if (state.pairedBanner != h.id && !state.accountCard) return null
    val paired = state.pairedBanner == h.id
    return Banner(
        Banner.Look.Account, t.link("start.accountHint.findItAwayFromHome"), signInLabel(), whole = { if (paired) a.dismissPairedBanner(); a.signIn() },
        close = StageAct(t.link(if (state.accountCardFinal && !paired) "start.accountHint.dontShowAgain" else "home.update.later")) { if (paired) a.dismissPairedBanner() else a.closeAccountCard() },
        wide = if (paired) t.link("start.accountHint.findItAwayFromHomeAnd") to "" else t.link("start.accountHint.findYourComputersEverywhere") to t.link("start.accountHint.onAllYourDevicesEven"),
    )
}
