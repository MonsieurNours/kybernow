package fr.leslignesclaires.kybernow.ui.start

import androidx.compose.runtime.key
import fr.leslignesclaires.kybernow.ui.cristal.ArrivalFocus
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.account.signInLabel
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.Form
import fr.leslignesclaires.kybernow.ui.cristal.Journey
import fr.leslignesclaires.kybernow.ui.cristal.JourneyAct
import fr.leslignesclaires.kybernow.ui.cristal.JourneyBlock
import fr.leslignesclaires.kybernow.ui.cristal.JourneyField
import fr.leslignesclaires.kybernow.ui.cristal.KButton
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.Pressable
import fr.leslignesclaires.kybernow.ui.cristal.Scale
import fr.leslignesclaires.kybernow.ui.cristal.ToggleFace
import fr.leslignesclaires.kybernow.ui.cristal.TvPressable
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.cristal.texts
import fr.leslignesclaires.kybernow.ui.home.HomeBlock

/** Un ordinateur vu sur le réseau. [known] : il est déjà à l'accueil. */
class Seen(val id: String, val name: String, val where: String, val known: Boolean)

/** Ce que la première page de l'ajout propose, en plus des ordinateurs trouvés ; nul : pas ici. */
class AddWays(val scan: (() -> Unit)?, val address: () -> Unit, val account: (() -> Unit)?, val join: () -> Unit, val friend: () -> Unit, val console: () -> Unit)

/** « Ajouter un ordinateur » : ceux du réseau d'abord, puis les autres façons ; [ways] nul : seulement ceux du réseau ([title], [lead]). */
@Composable
fun AddListPage(block: HomeBlock?, found: List<Seen>, add: (Seen) -> Unit, ways: AddWays?, back: () -> Unit, title: String = "", lead: String = "", address: (() -> Unit)? = null) = StartPage(block, Mood(size = if (LocalConfiguration.current.let { it.screenWidthDp >= 600 && it.screenHeightDp >= 520 }) JourneyBlock.Small else null)) { x ->
    val t = texts()
    fun a(k: String) = t.link("start.add.$k")
    val first = remember { FocusRequester() }
    val tv = x.form == Form.Tv
    // À l'ouverture seulement : un ordinateur qui apparaît ensuite ne prend pas le focus de ce qu'on allait valider.
    if (tv) ArrivalFocus(first)
    Steady(found.map { it.id to it.known }) {
    Journey(
        x.form, title.ifEmpty { a("addAComputer") }, lead = lead, small = true, alone = x.form == Form.Phone || x.form == Form.PhoneLand, back = back, foot = ways?.let { a("addAPlaystationConsole") to it.console }, focusFirst = false,
        top = x.top, bottom = x.bottom, start = x.start, end = x.end, width = x.width,
    ) {
        if (found.isEmpty()) Waits(a("searchingThisNetwork")) else {
            Small(a("onThisNetwork"), Modifier.padding(bottom = 2.dp))
            Ways {
                val at = found.firstOrNull { !it.known }?.id
                found.forEach { s -> key(s.id) { Way(Icons.laptop, s.name, if (s.known) a("alreadyAdded") else s.where, { add(s) }, if (s.id == at) Modifier.focusRequester(first) else Modifier, act = if (s.known) "" else a("add"), enabled = !s.known) } }
            }
        }
        if (ways != null || address != null) Small(a("notInTheList"))
        // L'ordinateur d'un ami, d'un autre réseau ou derrière un VPN : son adresse, puis son empreinte avant tout mot de passe.
        if (address != null) Ways { Way(Icons.network, a("enterAnAddress"), a("throughAVpnOrAnother"), address, if (found.none { !it.known }) Modifier.focusRequester(first) else Modifier) }
        if (ways != null) WayGrid(listOfNotNull(
            ways.scan?.let { go -> { m -> Way(Icons.scan, a("scanAQrCode"), a("theOneInAdminOn"), go, m) } },
            { m -> Way(Icons.network, a("enterAnAddress"), a("throughAVpnOrAnother"), ways.address, if (found.none { !it.known }) m.focusRequester(first) else m) },
            ways.account?.let { go -> { m -> Way(Icons.accounts, signInLabel(), a("yourComputersArriveByThemselves"), go, m) } },
            { m -> Way(Icons.code, a("joinWithACode"), a("someoneIsSharingOrLending"), ways.join, m) },
            { m -> Way(Icons.lend, stringResource(R.string.lend_with_account), stringResource(R.string.lend_account_short), ways.friend, m) },
        ))
    }
    }
}

/** « Comparez ce code » : la demande est sur l'ordinateur choisi, et rien d'autre ne part. */
@Composable
fun ComparePage(block: HomeBlock?, name: String, code: String, cancel: () -> Unit, elsewhere: () -> Unit, back: () -> Unit) = StartPage(block, Mood(beam = 0.35)) { x ->
    val t = texts()
    fun s(k: String, vararg v: Pair<String, String>) = t.link("start.compareCode.$k", *v)
    val tv = x.form == Form.Tv
    Journey(
        x.form, s("compareThisCode"), lead = s("aRequestIsShowingOn", "n" to name), back = back, top = x.top, bottom = x.bottom, start = x.start, end = x.end, width = x.width,
        acts = listOf(JourneyAct(t.link("start.common.cancel"), go = cancel), JourneyAct(s("imNotAtTheComputer"), Kind.Bare, go = elsewhere)),
    ) {
        KText(s("thisDevicesCode"), KnStyle.body(if (tv) 26f else 15f), Modifier.padding(bottom = if (tv) 14.dp else 10.dp), LocalCristal.current.muted)
        Digits(code, 3, if (tv) 64f else if (LocalWide.current) 36f else 29f)
        Waits(s("waitingForYouToAccept", "n" to name), Modifier.padding(top = if (tv) 46.dp else 24.dp), s("youOnlyDoThisOnce"))
    }
}

/** La demande n'a pas abouti : refusée, échue, ou l'ordinateur n'a pas pu la recevoir. [title], [why] : lequel. */
@Composable
fun DeclinedPage(block: HomeBlock?, title: String, why: String, again: () -> Unit, list: () -> Unit, back: () -> Unit) = StartPage(block, Mood()) { x ->
    val t = texts()
    Journey(
        x.form, title, lead = why, back = back, top = x.top, bottom = x.bottom, start = x.start, end = x.end, width = x.width,
        acts = listOf(JourneyAct(t.link("start.compareCode.askForANewCode"), Kind.Primary, go = again), JourneyAct(t.link("start.wrongComputer.backToTheList"), go = list)),
    )
}

/** « Scannez le QR code » : la caméra dans un cadre. [camera] nul : elle n'est pas permise, et la page dit quoi faire. */
@Composable
fun ScanPage(block: HomeBlock?, camera: (@Composable (Modifier) -> Unit)?, title: String, lead: String, other: JourneyAct?, back: () -> Unit) = StartPage(block, Mood(size = null)) { x ->
    val t = texts()
    val p = LocalCristal.current
    val wide = LocalWide.current
    val finder = @Composable { m: Modifier ->
        val shape = CutShape(if (wide) 22.dp else 24.dp)
        Box(m.clip(shape).ground(Color(0xFF0B1118), shape, p.line), Alignment.Center) {
            if (camera == null) KText(t.link("start.scan.kybernowLinkCantUseThe"), KnStyle.body(16f), Modifier.padding(32.dp), Color(0xFFE3EDF0), align = 0)
            else {
                camera(Modifier.matchParentSize())
                // Le cadre : quatre coins, l'image reste visible autour.
                Box(Modifier.matchParentSize().drawWithContent {
                    drawContent()
                    val side = 228.dp.toPx().coerceAtMost(size.height * 0.72f)
                    val o = Offset((size.width - side) / 2, (42.dp.toPx()).coerceAtMost((size.height - side) / 2))
                    val a = 34.dp.toPx(); val w = 3.dp.toPx(); val r = 10.dp.toPx(); val h = w / 2
                    val corner = Path().apply { moveTo(h, a); lineTo(h, r); quadraticTo(h, h, r, h); lineTo(a, h) }
                    for (k in 0..3) withTransform({ translate(o.x, o.y); rotate(k * 90f, Offset(side / 2, side / 2)) }) { drawPath(corner, Color(0xFFF4F1FF), style = Stroke(w)) }
                })
                KText(t.link("start.scan.placeTheQrCodeIn"), KnStyle.body(15f), Modifier.align(Alignment.BottomCenter).padding(bottom = 18.dp).ground(Color(0x9905070A), CutShape(8.dp)).padding(12.dp, 5.dp), Color(0xFFE3EDF0), align = 0, shaded = false)
            }
        }
    }
    if (!wide) return@StartPage Journey(x.form, title, lead = lead, alone = true, back = back, top = x.top, bottom = x.bottom, start = x.start, end = x.end, width = x.width, acts = listOfNotNull(other)) { finder(Modifier.widthIn(max = 520.dp).fillMaxWidth().height(if (x.form == Form.PhoneLand) 220.dp else 372.dp)) }
    // Une tablette se tient devant le code : tout est au milieu.
    Box(Modifier.fillMaxSize()) {
        Column(Modifier.align(Alignment.Center).verticalScroll(rememberScrollState()).padding(horizontal = 52.dp, vertical = 24.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            KText(title, KnStyle.title(44f, 1.04f, -0.028f), align = 0, title = true)
            KText(lead, KnStyle.body(17.5f), Modifier.padding(top = 14.dp), p.textSecond, align = 0)
            finder(Modifier.padding(top = 24.dp).size(340.dp))
            other?.let { KButton(it.title, it.go, Modifier.padding(top = 28.dp), it.kind, Scale.Large, it.icon) }
        }
        KButton(t.link("start.common.back"), back, Modifier.offset(maxOf(26.dp, x.start + 8.dp), maxOf(24.dp, x.top)), Kind.Bare, icon = Icons.retour, iconText = 13.5f)
    }
}

/** « Entrez l'adresse de l'ordinateur ». [start] : celle d'un lien, cherchée tout de suite ; [looks] : on le cherche ; [error] : ce qui n'a pas répondu. */
@Composable
fun AddressPage(block: HomeBlock?, start: String, looks: Boolean, error: String?, go: (String) -> Unit, back: () -> Unit) = StartPage(block, Mood()) { x ->
    val t = texts()
    fun s(k: String) = t.link("start.address.$k")
    var value by remember { mutableStateOf(start) }
    // L'adresse d'un lien : la recherche part d'elle-même, sans rien confier ; son empreinte se compare ensuite.
    LaunchedEffect(Unit) { if (start.isNotBlank()) go(start) }
    Journey(
        x.form, s("enterTheComputersAddress"), lead = s("itsShownInAdminOn"), back = back, top = x.top, bottom = x.bottom, start = x.start, end = x.end, width = x.width, focusFirst = false,
        acts = listOf(JourneyAct(s("continue"), Kind.Primary, enabled = value.isNotBlank() && !looks) { go(value) }),
    ) {
        JourneyField(
            s("address"), value, { value = it.trim() }, Modifier.widthIn(max = if (x.form == Form.Tv) 860.dp else 460.dp), note = error.orEmpty(), error = error != null, mono = true,
            keyboard = KeyboardOptions(KeyboardCapitalization.None, false, KeyboardType.Uri, ImeAction.Go), actions = KeyboardActions(onGo = { if (value.isNotBlank() && !looks) go(value) }), focusFirst = x.form == Form.Tv,
        )
        if (looks) Waits(s("lookingForTheComputer"), Modifier.padding(top = if (x.form == Form.Tv) 30.dp else 18.dp))
    }
}

/** « Est-ce bien {nom} ? » : l'empreinte vue d'ici, à comparer à celle d'Admin. Rien n'est cru avant la réponse. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
/** [away] : l'ordinateur est chez quelqu'un d'autre ([who], si on sait son prénom), qui lit les groupes dans son Admin. */
fun CheckPage(block: HomeBlock?, name: String, fingerprint: String, same: () -> Unit, different: () -> Unit, back: () -> Unit, away: Boolean = false, who: String? = null) = StartPage(block, Mood(beam = 0.35, size = if (LocalConfiguration.current.let { it.screenWidthDp < 600 && it.screenHeightDp >= 520 }) JourneyBlock.Small else JourneyBlock.Large)) { x ->
    val t = texts()
    val p = LocalCristal.current
    fun s(k: String, vararg v: Pair<String, String>) = t.link("start.checkComputer.$k", *v)
    val tv = x.form == Form.Tv
    val label = @Composable { w: String, m: Modifier -> KText(w, KnStyle.body(if (tv) 26f else 15f), m, p.muted) }
    Journey(
        x.form, s("isThisReally", "n" to name), lead = if (!away) s("lookAtAdminOnThe") else if (who.isNullOrBlank()) s("askThePersonWhoInvited") else s("askToReadYouThese", "n" to who), small = x.form == Form.Phone, back = back, top = x.top, bottom = x.bottom, start = x.start, end = x.end, width = x.width, tight = x.form != Form.Phone,
        acts = listOf(JourneyAct(s("theyMatch"), Kind.Primary, go = same), JourneyAct(s("theyreDifferent"), go = different)),
        footer = { KText(s("adminCallsThemTheFingerprint"), KnStyle.body(if (tv) 25f else if (x.form == Form.Phone) 14.5f else 15f), Modifier.padding(top = if (x.form == Form.Phone) 12.dp else 18.dp).fillMaxWidth(), p.muted, align = if (x.form == Form.Phone) 0 else -1) },
    ) {
        val here = @Composable { Column { label(s("onThisDevice"), Modifier.padding(bottom = if (tv) 16.dp else 10.dp)); Groups(fingerprint, if (tv) 48f else if (x.form == Form.Phone) 20f else 24f) } }
        val there = @Composable { Column { label(s("inAdmin"), Modifier.padding(bottom = if (tv) 16.dp else 10.dp)); AdminGlimpse() } }
        when (x.form) {
            Form.Phone -> { here(); Row(Modifier.padding(top = 18.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) { label(s("inAdmin"), Modifier); AdminGlimpse() } }
            Form.Tv -> { here(); Spacer(Modifier.height(34.dp)); there() }
            // La maquette prend un peu sur la marge de droite.
            else -> if (x.width >= 1160.dp) Row(Modifier.wrapContentWidth(Alignment.Start, unbounded = true), Arrangement.spacedBy(28.dp)) { here(); there() } else FlowRow(horizontalArrangement = Arrangement.spacedBy(28.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) { here(); there() }
        }
    }
}

/** « N'allez pas plus loin » : ce n'est pas cet ordinateur. */
@Composable
fun WrongPage(block: HomeBlock?, list: () -> Unit, back: () -> Unit) = StartPage(block, Mood()) { x ->
    val t = texts()
    fun s(k: String) = t.link("start.wrongComputer.$k")
    Journey(x.form, s("dontGoAnyFurther"), lead = s("thisIsntTheComputerYou"), back = back, top = x.top, bottom = x.bottom, start = x.start, end = x.end, width = x.width, acts = listOf(JourneyAct(s("backToTheList"), Kind.Primary, go = list)))
}

/**
 * Un identifiant et un mot de passe : « Votre accès à {nom} », ou celui d'un ami. [error] : refusé, et pourquoi. [keep],
 * [onKeep] : retenir le mot de passe d'un ami, au choix.
 */
@Composable
fun AccessPage(
    block: HomeBlock?, title: String, lead: String, action: String, login: String, busy: Boolean, error: String?, go: (String, String) -> Unit, back: () -> Unit,
    byCode: (() -> Unit)? = null, keep: Boolean? = null, onKeep: (Boolean) -> Unit = {},
) = StartPage(block, Mood(beam = 0.7)) { x ->
    val t = texts()
    fun s(k: String) = t.link("start.credentials.$k")
    val tv = x.form == Form.Tv
    var user by remember { mutableStateOf(login) }
    var password by remember { mutableStateOf("") }
    val ready = user.isNotBlank() && !busy && (keep == null || password.isNotEmpty())
    val first = @Composable { m: Modifier ->
        JourneyField(
            s("username"), user, { user = it.trim() }, m, keyboard = KeyboardOptions(KeyboardCapitalization.None, false, KeyboardType.Ascii, ImeAction.Next), focusFirst = tv && login.isEmpty(),
        )
    }
    val second = @Composable { m: Modifier ->
        JourneyField(
            s("password"), password, { password = it }, m, note = error ?: s("thisDeviceKeepsItIn"), error = error != null, secret = true,
            keyboard = KeyboardOptions(KeyboardCapitalization.None, false, KeyboardType.Password, ImeAction.Go), actions = KeyboardActions(onGo = { if (ready) go(user, password) }), focusFirst = tv && login.isNotEmpty(),
        )
    }
    Journey(
        x.form, title, lead = lead, back = back, top = x.top, bottom = x.bottom, start = x.start, end = x.end, width = x.width, focusFirst = false,
        acts = listOfNotNull(JourneyAct(action, Kind.Primary, enabled = ready) { go(user, password) }, byCode?.let { JourneyAct(stringResource(R.string.add_by_code_instead), Kind.Bare, go = it) }),
    ) {
        if (x.form == Form.Phone) { first(Modifier.fillMaxWidth()); second(Modifier.padding(top = 39.dp).fillMaxWidth()) }
        else Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(if (tv) 24.dp else 14.dp)) { first(Modifier.weight(1f)); second(Modifier.weight(1f)) }
        if (keep != null) {
            val row = @Composable { Row(Modifier.padding(vertical = 8.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) { ToggleFace(keep); KText(stringResource(R.string.lend_remember), KnStyle.body(if (tv) 27f else 15.5f)) } }
            if (tv) TvPressable({ onKeep(!keep) }, Modifier.padding(top = 18.dp), label = stringResource(R.string.lend_remember), selected = keep) { f -> Box(Modifier.ground(Color.Transparent, CutShape(12.dp), if (f) LocalCristal.current.text else Color.Transparent, 3.dp).padding(horizontal = 14.dp)) { row() } }
            else Pressable({ onKeep(!keep) }, Modifier.padding(top = 10.dp), role = androidx.compose.ui.semantics.Role.Switch, label = stringResource(R.string.lend_remember), selected = keep) { row() }
        }
    }
}

/** « {nom} est ajouté ». [picture] : sa dernière image, s'il y en a une. [account] : aucun compte encore. */
@Composable
fun AddedPage(block: HomeBlock?, name: String, picture: ImageBitmap?, connect: () -> Unit, home: () -> Unit, account: (() -> Unit)?) = StartPage(block, Mood(1.0, 0.0, picture)) { x ->
    val t = texts()
    val p = LocalCristal.current
    Journey(
        x.form, t.link("start.added.hasBeenAdded", "n" to name), lead = if (picture != null) t.link("start.added.hereIsItsLatestPicture") else t.link("start.compareCode.youOnlyDoThisOnce"), back = home,
        top = x.top, bottom = x.bottom, start = x.start, end = x.end, width = x.width,
        acts = listOf(JourneyAct(t.link("start.common.connect"), Kind.Primary, go = connect), JourneyAct(t.link("start.common.backToHome"), go = home)),
        footer = account?.let { go -> {
            val tv = x.form == Form.Tv
            Column(Modifier.padding(top = if (tv) 34.dp else 14.dp).fillMaxWidth().drawBehind { drawRect(p.line, size = Size(size.width, 1.dp.toPx())) }.padding(top = if (tv) 34.dp else 14.dp)) {
                Way(Icons.accounts, signInLabel(), t.link("start.accountHint.findItAwayFromHomeAnd"), go)
            }
        } },
    )
}

/** Un ordinateur prêté rejoint l'accueil : qui, et quel ordinateur. */
@Composable
fun LentPage(block: HomeBlock?, title: String, lead: String, add: () -> Unit, back: () -> Unit) = StartPage(block, Mood(1.0, 1.0)) { x ->
    Journey(x.form, title, lead = lead, back = back, top = x.top, bottom = x.bottom, start = x.start, end = x.end, width = x.width, acts = listOf(JourneyAct(stringResource(R.string.lend_add), Kind.Primary, go = add)))
}
