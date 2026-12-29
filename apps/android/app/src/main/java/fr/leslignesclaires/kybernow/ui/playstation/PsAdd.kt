package fr.leslignesclaires.kybernow.ui.playstation

import android.annotation.SuppressLint
import android.content.pm.PackageManager
import android.webkit.CookieManager
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import fr.leslignesclaires.kybernow.KyberNowApp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.core.PsNative
import fr.leslignesclaires.kybernow.playstation.Handoff
import fr.leslignesclaires.kybernow.playstation.PairError
import fr.leslignesclaires.kybernow.playstation.PlayStations
import fr.leslignesclaires.kybernow.playstation.PsAccount
import fr.leslignesclaires.kybernow.playstation.PsConsole
import fr.leslignesclaires.kybernow.playstation.PsFound
import fr.leslignesclaires.kybernow.playstation.PsStatus
import fr.leslignesclaires.kybernow.playstation.Waiting
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.LocalForm
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.Dialog
import fr.leslignesclaires.kybernow.ui.cristal.Dot
import fr.leslignesclaires.kybernow.ui.cristal.Form
import fr.leslignesclaires.kybernow.ui.cristal.Journey
import fr.leslignesclaires.kybernow.ui.cristal.JourneyAct
import fr.leslignesclaires.kybernow.ui.cristal.JourneyField
import fr.leslignesclaires.kybernow.ui.cristal.KButton
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.Picto
import fr.leslignesclaires.kybernow.ui.cristal.Scale
import fr.leslignesclaires.kybernow.ui.cristal.TvButton
import fr.leslignesclaires.kybernow.ui.cristal.TvLook
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.cristal.texts
import fr.leslignesclaires.kybernow.ui.home.HomeBlock
import fr.leslignesclaires.kybernow.ui.start.CodeEntry
import fr.leslignesclaires.kybernow.ui.start.Digits
import fr.leslignesclaires.kybernow.ui.start.Mood
import fr.leslignesclaires.kybernow.ui.start.Place
import fr.leslignesclaires.kybernow.ui.start.Small
import fr.leslignesclaires.kybernow.ui.start.StartPage
import fr.leslignesclaires.kybernow.ui.start.Steady
import fr.leslignesclaires.kybernow.ui.start.Waits
import fr.leslignesclaires.kybernow.ui.start.Way
import fr.leslignesclaires.kybernow.ui.start.Ways
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject

/** Les étapes de l'ajout d'une console (docs/link-ui.md, « Consoles PlayStation », « Association »). */
sealed interface PsStep {
    /** Les consoles du réseau, les comptes, l'envoi et la réception. */
    data object Tab : PsStep
    /** Deux comptes ou plus pas encore associés à cette console : « Avec quel compte ? ». */
    data class ChooseAccount(val found: PsFound) : PsStep
    /** Lire un compte : connexion Sony, ou à la main ; [found] : la console à associer ensuite (nul : un compte seul). */
    data class Account(val found: PsFound?, val notRead: Boolean = false) : PsStep
    data class SignIn(val found: PsFound?) : PsStep
    data class ByHand(val found: PsFound?) : PsStep
    data class Code(val found: PsFound, val account: PsAccount) : PsStep
    /** « Associée » : y jouer tout de suite, ou plus tard. */
    data class Paired(val console: PsConsole, val account: PsAccount) : PsStep
    data object SendList : PsStep
    data class Send(val to: Waiting) : PsStep
    data object Receive : PsStep
}

/** Le nom d'un compte : son pseudo, sinon « Compte PlayStation » (compte d'une version précédente). */
@Composable
fun accountName(a: PsAccount) = a.name ?: stringResource(R.string.ps_legacy_account)

@Composable
fun psStatusLabel(st: PsStatus) = stringResource(
    when (st) {
        PsStatus.SEARCHING -> R.string.home_searching
        PsStatus.ON -> R.string.ps_on
        PsStatus.STANDBY -> R.string.ps_standby
        PsStatus.OFFLINE -> R.string.home_offline
        PsStatus.AWAY -> R.string.home_away
    },
)

/** L'état d'une console trouvée, pour la ligne « Consoles sur ce réseau ». */
@Composable
fun foundStateLabel(f: PsFound) = stringResource(if (f.ready) R.string.ps_on else R.string.ps_standby)

/** « Mac », « Apple TV », « Android TV »… (le `platform` des recherches ; inconnu : tel quel). */
fun platformLabel(p: String) = when (p) {
    "macos" -> "Mac"
    "ios" -> "iPhone"
    "ipados" -> "iPad"
    "tvos" -> "Apple TV"
    "windows" -> "PC"
    "linux" -> "Linux"
    "steamdeck" -> "Steam Deck"
    "raspberrypi" -> "Raspberry Pi"
    "android" -> "Android"
    "androidtv" -> "Android TV"
    "webos" -> "LG"
    else -> p
}

/** Une WebView peut s'ouvrir (pas toujours au téléviseur : la connexion Sony n'y est pas proposée). */
@Composable
private fun canSignIn(): Boolean {
    val context = LocalContext.current
    val tv = LocalForm.current == FormFactor.TV
    return remember { !tv && runCatching { context.packageManager.hasSystemFeature(PackageManager.FEATURE_WEBVIEW) }.getOrDefault(false) }
}

/**
 * Les pages d'une console (docs/refonte-0.90, `jeux.js`, scène « console »), une à la fois comme le reste de l'ajout. [onPaired] :
 * la console associée, et s'il faut y jouer tout de suite. [search] faux : la vitrine, qui ne cherche rien sur le réseau.
 */
@Composable
fun PlayStationPages(block: HomeBlock?, step: PsStep, setStep: (PsStep) -> Unit, back: () -> Unit, onPaired: (PsConsole, Boolean) -> Unit, search: Boolean = true) {
    val ps = KyberNowApp.instance.ps
    if (search) DisposableEffect(Unit) {
        ps.start()
        onDispose { ps.stop() }
    }
    when (step) {
        PsStep.Tab -> Consoles(block, ps, setStep, back)
        is PsStep.ChooseAccount -> ChooseAccount(block, ps, step.found, setStep, back)
        is PsStep.Account -> AccountStep(block, step, setStep, back)
        is PsStep.SignIn -> SignInStep(block, step, setStep, back)
        is PsStep.ByHand -> ByHandStep(block, step, setStep, back)
        is PsStep.Code -> CodeStep(block, ps, step, setStep, back)
        is PsStep.Paired -> PairedStep(block, step, onPaired)
        PsStep.SendList -> SendListStep(block, ps, setStep, back)
        is PsStep.Send -> SendStep(block, ps, step.to, { setStep(PsStep.Tab) }, back)
        PsStep.Receive -> ReceiveStep(block, ps, { setStep(PsStep.Tab) }, back)
    }
}

/** La première étape d'une association : le compte (choisi, sauté s'il n'y en a qu'un, lu s'il n'y en a pas). */
fun startPairing(ps: PlayStations, f: PsFound): PsStep {
    val candidates = ps.store.unpairedAccounts(f.hostId)
    return when {
        candidates.size >= 2 -> PsStep.ChooseAccount(f)
        candidates.size == 1 -> PsStep.Code(f, candidates[0])
        else -> PsStep.Account(f)
    }
}

/** Après un compte lu : l'association continue, ou l'onglet revient. */
private fun afterAccount(found: PsFound?, a: PsAccount): PsStep = if (found != null) PsStep.Code(found, a) else PsStep.Tab

/** Une page à [title], avec ce que le système couvre déjà compté. */
@Composable
private fun Page(
    block: HomeBlock?, title: String, back: (() -> Unit)?, mood: Mood = Mood(), lead: String = "", small: Boolean = false, foot: Pair<String, () -> Unit>? = null, focusFirst: Boolean = true, high: Dp? = null,
    acts: List<JourneyAct> = emptyList(), body: (@Composable ColumnScope.(Place) -> Unit)? = null,
) = StartPage(block, mood) { x ->
    Journey(x.form, title, lead = lead, small = small, alone = mood.size == null, back = back, foot = foot, focusFirst = focusFirst, high = high, top = x.top, bottom = x.bottom, start = x.start, end = x.end, width = x.width, acts = acts, body = body?.let { b -> { b(x) } })
}

private val Alone = Mood(size = null)

/** « PlayStation » : les consoles de ce réseau d'abord, puis les comptes et les autres appareils. */
@Composable
private fun Consoles(block: HomeBlock?, ps: PlayStations, setStep: (PsStep) -> Unit, back: () -> Unit) {
    val t = texts()
    val p = LocalCristal.current
    val tv = LocalTv.current
    val accounts by ps.store.accounts.collectAsState()
    val consoles by ps.store.consoles.collectAsState()
    val pairings by ps.store.pairings.collectAsState()
    val found by ps.found.collectAsState()
    var renaming by remember { mutableStateOf<PsAccount?>(null) }
    var removing by remember { mutableStateOf<PsAccount?>(null) }
    val soft = @Composable { w: String -> KText(w, KnStyle.body(if (tv) 26f else 15.5f), color = p.muted) }
    Page(block, t.games("accounts.playstation"), back, Alone) {
        val list = found.values.sortedBy { it.name }
        Steady(list.map { it.hostId }) {
        val first = remember { FocusRequester() }
        if (tv) LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
        Small(t.games("accounts.consolesOnThisNetwork"))
        if (list.isEmpty()) Waits(t.games("common.searching"), note = stringResource(R.string.ps_no_console_found))
        Ways {
            list.forEachIndexed { i, f ->
                val c = consoles.firstOrNull { it.hostId == f.hostId }
                val with = c?.let { ps.store.pairedAccounts(it) }.orEmpty()
                val more = ps.store.unpairedAccounts(f.hostId).isNotEmpty()
                val state = if (with.isEmpty()) t.games("accounts.notPairedYet") else t.games("accounts.paired", "c" to with.mapNotNull { it.name }.ifEmpty { listOf("—") }.joinToString(", "))
                Way(
                    Icons.pad, f.name, listOf(f.model, foundStateLabel(f), state).joinToString(" · "), { setStep(startPairing(ps, f)) }, if (i == 0) Modifier.focusRequester(first) else Modifier,
                    act = if (with.isEmpty()) t.games("common.pair") else if (more) stringResource(R.string.ps_pair_other) else "", enabled = with.isEmpty() || more,
                )
            }
        }
        Small(t.games("accounts.playstationNetworkAccounts"))
        accounts.forEach { a ->
            val n = consoles.count { a.id in pairings[it.id].orEmpty() }
            AccountRow(
                accountName(a), if (n == 0) stringResource(R.string.ps_no_console_of_account) else if (n == 1) stringResource(R.string.ps_one_console) else stringResource(R.string.ps_n_consoles, n), { renaming = a }, { removing = a },
            )
        }
        Ways(Modifier.padding(top = if (accounts.isEmpty()) 0.dp else if (tv) 14.dp else 8.dp)) { Way(Icons.plus, t.games("pairing.addAnAccount"), "", { setStep(PsStep.Account(null)) }, if (list.isEmpty()) Modifier.focusRequester(first) else Modifier) }
        Small(t.games("accounts.yourOtherDevices"))
        Ways {
            // Envoyer demande un compte à envoyer, et un clavier : la télé reçoit.
            if (accounts.isNotEmpty() && !tv) Way(Icons.envoi, t.games("accounts.sendToADevice"), "", { setStep(PsStep.SendList) })
            Way(Icons.telecharger, t.games("accounts.receiveFromAnotherDevice"), "", { setStep(PsStep.Receive) })
        }
        KText(t.games("accounts.accountsAndPairedConsolesTravel"), KnStyle.body(if (tv) 25f else 14.5f), Modifier.padding(top = if (tv) 16.dp else 10.dp), p.muted)
        }
    }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val form = Form.of(maxWidth, maxHeight, tv)
        val low = WindowInsets.safeDrawing.asPaddingValues().calculateBottomPadding()
        var name by remember(renaming?.id) { mutableStateOf(renaming?.name.orEmpty()) }
        Dialog(renaming != null, t.games("accounts.rename"), { renaming = null }, form, bottom = low, acts = listOf(
            JourneyAct(t.games("accounts.rename"), Kind.Primary, enabled = name.isNotBlank()) { renaming?.let { ps.store.rename(it.id, name) }; renaming = null }, JourneyAct(t.games("common.cancel")) { renaming = null },
        )) { JourneyField(t.games("pairing.name"), name, { name = it }, Modifier.fillMaxWidth(), note = t.games("pairing.toRecogniseItInThe"), focusFirst = tv) }
        // Le nom reste écrit pendant que la fenêtre se referme.
        var gone by remember { mutableStateOf("") }
        removing?.let { a -> val n = ps.store.consolesOf(a.id).size; val who = accountName(a); gone = if (n == 0) stringResource(R.string.ps_remove_account_none, who) else if (n == 1) stringResource(R.string.ps_remove_account_one, who) else stringResource(R.string.ps_remove_account_many, who, n) }
        Dialog(removing != null, gone, { removing = null }, form, lead = stringResource(R.string.ps_remove_account_body), bottom = low, acts = listOf(
            JourneyAct(t.games("accounts.remove"), Kind.Outline) { removing?.let { ps.store.removeAccount(it.id) }; removing = null }, JourneyAct(t.games("common.cancel"), first = true) { removing = null },
        ))
    }
}

/** Un compte : son pseudo, ses consoles, « Renommer » et « Retirer ». */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun AccountRow(name: String, detail: String, rename: () -> Unit, remove: () -> Unit) {
    val t = texts()
    val p = LocalCristal.current
    val tv = LocalTv.current
    FlowRow(Modifier.padding(bottom = if (tv) 14.dp else 8.dp).fillMaxWidth().ground(p.surface.copy(alpha = 0.62f), CutShape(if (tv) 18.dp else 12.dp), p.line).padding(horizontal = if (tv) 28.dp else 14.dp, vertical = if (tv) 14.dp else 8.dp), Arrangement.spacedBy(if (tv) 14.dp else 6.dp), itemVerticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f).widthIn(min = if (tv) 420.dp else 130.dp)) {
            KText(name, KnStyle.body(if (tv) 30f else 16.5f, 620, 1.25f))
            KText(detail, KnStyle.body(if (tv) 25f else 14.5f, leading = 1.3f), color = p.muted)
        }
        for ((title, go) in listOf(t.games("accounts.rename") to rename, t.games("accounts.remove") to remove)) if (tv) TvButton(title, go, label = "$title, $name") else KButton(title, go, kind = Kind.Bare, scale = Scale.Small, label = "$title, $name")
    }
}

@Composable
private fun ChooseAccount(block: HomeBlock?, ps: PlayStations, f: PsFound, setStep: (PsStep) -> Unit, back: () -> Unit) {
    val t = texts()
    val first = remember { FocusRequester() }
    if (LocalTv.current) LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
    Page(block, t.games("common.whichAccount"), back, lead = t.games("pairing.pair", "n" to f.name) + ". " + t.games("pairing.onlyOnceAfterThatYou"), focusFirst = false) {
        Ways {
            ps.store.unpairedAccounts(f.hostId).forEachIndexed { i, a -> Way(Icons.accounts, accountName(a), "", { setStep(PsStep.Code(f, a)) }, if (i == 0) Modifier.focusRequester(first) else Modifier) }
            Way(Icons.plus, t.games("pairing.addAnAccount"), "", { setStep(PsStep.Account(f)) })
        }
    }
}

/** « Connectez-vous à votre compte PlayStation Network » : ce que l'app y lit, et ce qu'elle n'y voit pas. */
@Composable
private fun AccountStep(block: HomeBlock?, step: PsStep.Account, setStep: (PsStep) -> Unit, back: () -> Unit) {
    val t = texts()
    val p = LocalCristal.current
    val tv = LocalTv.current
    val signIn = canSignIn()
    fun g(k: String) = t.games("pairing.$k")
    val hand = JourneyAct(g("enterTheIdByHand"), if (signIn) Kind.Bare else Kind.Outline) { setStep(PsStep.ByHand(step.found)) }
    Page(
        block, g("signInToYourPlaystation"), back, lead = if (signIn) g("sonysPageOpensInIts") else t.games("accounts.accountsAndPairedConsolesTravel"),
        // La télé n'a pas de navigateur : recevoir d'un autre appareil, ou l'identifiant à la main.
        acts = if (signIn) listOf(JourneyAct(g("signInToPlaystationNetwork"), Kind.Primary) { setStep(PsStep.SignIn(step.found)) }, hand) else listOf(JourneyAct(t.games("accounts.receiveFromAnotherDevice"), Kind.Primary) { setStep(PsStep.Receive) }, hand),
    ) {
        if (signIn) Column(verticalArrangement = Arrangement.spacedBy(if (tv) 16.dp else 10.dp)) {
            for ((icon, w) in listOf(Icons.oeil2 to g("theAccountsIdAndOnline"), Icons.cadenas to g("yourPasswordYouTypeIt"))) Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) { Picto(icon, if (tv) 34.dp else 21.dp, Modifier.padding(top = 2.dp), p.accent); KText(w, KnStyle.body(if (tv) 28f else 16f)) }
        }
        if (step.notRead) KText(g("couldntReadTheAccountId"), KnStyle.body(if (tv) 27f else 15f, 550), Modifier.padding(top = 14.dp), p.bad)
    }
}

/**
 * La page de connexion de Sony dans une WebView : à l'adresse de retour, la page s'arrête et le cœur lit l'identifiant et le
 * pseudo du compte (une fois). Les cookies de la page sont effacés avant et après : rien ne reste de la connexion.
 */
@SuppressLint("SetJavaScriptEnabled")
@Composable
private fun SignInStep(block: HomeBlock?, step: PsStep.SignIn, setStep: (PsStep) -> Unit, back: () -> Unit) {
    val t = texts()
    val ps = KyberNowApp.instance.ps
    val scope = rememberCoroutineScope()
    var reading by remember { mutableStateOf(false) }
    var exists by remember { mutableStateOf(false) }
    if (reading) return Page(block, t.games("pairing.signInToYourPlaystation"), back) { Waits(t.link("start.account.signingIn"), note = if (exists) stringResource(R.string.ps_account_exists) else "") }
    DisposableEffect(Unit) {
        CookieManager.getInstance().removeAllCookies(null)
        onDispose { CookieManager.getInstance().removeAllCookies(null) }
    }
    // La page prend tout l'écran sous « Retour » : c'est celle de Sony, avec ses propres marges.
    LaunchedEffect(block) { block?.mood(0.0, 0.0, null, true, true) }
    Column(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing)) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
            KButton(t.link("start.common.back"), back, kind = Kind.Bare, icon = Icons.retour, iconText = 13.5f)
            KText(t.games("pairing.sonysPage"), KnStyle.body(16f, 600))
        }
        AndroidView(
            factory = { ctx ->
                WebView(ctx).apply {
                    layoutParams = android.view.ViewGroup.LayoutParams(android.view.ViewGroup.LayoutParams.MATCH_PARENT, android.view.ViewGroup.LayoutParams.MATCH_PARENT)
                    settings.javaScriptEnabled = true
                    settings.domStorageEnabled = true
                    webViewClient = object : WebViewClient() {
                        override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
                            val url = request.url.toString()
                            if (!PsNative.isRedirect(url)) return false
                            reading = true
                            scope.launch {
                                val o = withContext(Dispatchers.IO) { JSONObject(PsNative.account(url)) }
                                val id = o.optString("account").takeIf { !o.isNull("account") && it.isNotEmpty() }
                                if (id == null) {
                                    setStep(PsStep.Account(step.found, notRead = true))
                                    return@launch
                                }
                                val name = o.optString("online_id").takeIf { !o.isNull("online_id") && it.isNotEmpty() }
                                val kept = ps.store.keep(id, name)
                                exists = kept.existed
                                // « Ce compte est déjà là. » : le temps de le lire, sans rouvrir la page de Sony.
                                if (kept.existed && step.found == null) delay(1500)
                                setStep(afterAccount(step.found, kept.account))
                            }
                            return true
                        }
                    }
                    loadUrl(PsNative.loginUrl())
                }
            },
            modifier = Modifier.fillMaxWidth().weight(1f),
        )
    }
}

@Composable
private fun ByHandStep(block: HomeBlock?, step: PsStep.ByHand, setStep: (PsStep) -> Unit, back: () -> Unit) {
    val t = texts()
    val ps = KyberNowApp.instance.ps
    val tv = LocalTv.current
    var id by remember { mutableStateOf("") }
    var name by remember { mutableStateOf("") }
    var exists by remember { mutableStateOf(false) }
    val valid = id.isNotBlank() && PsNative.accountIdValid(id.trim()) && name.isNotBlank()
    Page(block, t.games("pairing.enterTheIdByHand"), back, focusFirst = false, acts = listOf(JourneyAct(t.games("common.continue"), Kind.Primary, enabled = valid) {
        val kept = ps.store.keep(id.trim(), name.trim())
        exists = kept.existed
        if (!kept.existed || step.found != null) setStep(afterAccount(step.found, kept.account))
    })) {
        val m = Modifier.widthIn(max = if (tv) 860.dp else 460.dp)
        JourneyField(t.games("pairing.accountId"), id, { id = it.trim(); exists = false }, m, note = if (exists) stringResource(R.string.ps_account_exists) else "", mono = true, focusFirst = tv, keyboard = KeyboardOptions(KeyboardCapitalization.None, false, KeyboardType.Ascii, ImeAction.Next))
        JourneyField(t.games("pairing.name"), name, { name = it }, m.padding(top = if (tv) 26.dp else 18.dp), note = t.games("pairing.toRecogniseItInThe"))
    }
}

/** Le code affiché par la console, où le trouver, et sa réponse. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun CodeStep(block: HomeBlock?, ps: PlayStations, step: PsStep.Code, setStep: (PsStep) -> Unit, back: () -> Unit) {
    val t = texts()
    val p = LocalCristal.current
    val tv = LocalTv.current
    fun g(k: String, vararg v: Pair<String, String>) = t.games("pairing.$k", *v)
    val scope = rememberCoroutineScope()
    var code by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<PairError?>(null) }
    if (error == PairError.ACCOUNT) return Page(
        block, g("theConsoleRefusesThisAccount"), back, lead = g("checkThatThisAccountIs"),
        acts = listOf(JourneyAct(g("pickAnotherAccount"), Kind.Primary) { setStep(if (ps.store.unpairedAccounts(step.found.hostId).size >= 2) PsStep.ChooseAccount(step.found) else PsStep.Account(step.found)) }, JourneyAct(t.games("common.tryAgain")) { error = null; code = "" }),
    )
    val why = when (error) { PairError.WRONG_CODE -> g("codeRefusedItChangesEvery"); PairError.NO_ANSWER -> g("theConsoleIsntAnsweringKeep"); PairError.UNREACHABLE -> stringResource(R.string.ps_console_unreachable); else -> null }
    val go = {
        if (!busy && code.length == 8) {
            busy = true
            scope.launch {
                when (val r = ps.pair(step.found, step.account, code.toInt())) {
                    is PlayStations.PairResult.Ok -> setStep(PsStep.Paired(r.console, step.account))
                    is PlayStations.PairResult.Failed -> error = r.error
                }
                busy = false
            }
        }
    }
    val act = JourneyAct(g(if (busy) "pairing" else "pair2"), Kind.Primary, enabled = !busy && code.length == 8, go = go)
    val where = @Composable {
        KText(g("onTheConsole"), KnStyle.body(if (tv) 26f else 14.5f, 600), Modifier.padding(bottom = if (tv) 12.dp else 7.dp))
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(6.dp), itemVerticalAlignment = Alignment.CenterVertically) {
            for (i in 0..3) {
                if (i > 0) Picto(Icons.suite, if (tv) 22.dp else 13.dp, color = p.muted)
                KText(g("consoleSteps.$i"), KnStyle.body(if (tv) 30f else 15f, 550), color = if (i == 3) p.text else p.textSecond)
            }
        }
    }
    val entry = @Composable { m: Modifier ->
        Column(m) {
            KText(g("n8DigitCode"), KnStyle.body(if (tv) 26f else 14.5f, 600), Modifier.padding(bottom = if (tv) 14.dp else 7.dp))
            CodeEntry(code, { code = it; error = null }, g("n8DigitCode"), 8, why, go)
            KText(why ?: g("itChangesEvery5Minutes"), KnStyle.body(if (tv) 26f else 15f, if (why != null) 550 else 400), Modifier.padding(top = if (tv) 18.dp else 10.dp), if (why != null) p.bad else p.muted)
        }
    }
    val lead = step.found.name + " · " + g("account", "c" to accountName(step.account))
    if (tv) Page(block, g("enterTheCodeShownBy"), back, Alone, lead = lead, focusFirst = false, high = 140.dp) {
        Row(horizontalArrangement = Arrangement.spacedBy(90.dp)) {
            entry(Modifier.width(760.dp))
            Column(Modifier.weight(1f)) { where(); TvButton(act.title, act.go, Modifier.padding(top = 60.dp), TvLook.Primary, enabled = act.enabled) }
        }
    } else Page(block, g("enterTheCodeShownBy"), back, Alone, lead = lead, focusFirst = false, acts = listOf(act)) { where(); entry(Modifier.padding(top = 22.dp)) }
}

@Composable
private fun PairedStep(block: HomeBlock?, step: PsStep.Paired, onPaired: (PsConsole, Boolean) -> Unit) {
    val t = texts()
    Page(
        block, t.games("pairing.isPaired", "n" to step.console.name), null, Mood(1.0), lead = t.games("pairing.canPlayOnItFrom", "c" to accountName(step.account)),
        acts = listOf(JourneyAct(t.games("common.play"), Kind.Primary) { onPaired(step.console, true) }, JourneyAct(t.games("pairing.later")) { onPaired(step.console, false) }),
    )
}

// MARK: - Plusieurs appareils

/** « Envoyer à un appareil » : ceux du réseau qui attendent un envoi, cherchés tant que la page est là. */
@Composable
private fun SendListStep(block: HomeBlock?, ps: PlayStations, setStep: (PsStep) -> Unit, back: () -> Unit) {
    val t = texts()
    fun g(k: String, vararg v: Pair<String, String>) = t.games("send.$k", *v)
    val accounts by ps.store.accounts.collectAsState()
    val consoles by ps.store.consoles.collectAsState()
    var waiting by remember { mutableStateOf(emptyList<Waiting>()) }
    LaunchedEffect(Unit) {
        while (isActive) {
            waiting = withContext(Dispatchers.IO) { Handoff.parseWaiting(PsNative.handoffDiscover(1200)) }
            delay(2000)
        }
    }
    Page(block, g("sendToADevice"), back, lead = g("goTogetherEncryptedOverYour", "x" to counted(accounts.size, consoles.size)), focusFirst = false) {
        Small(g("devicesWaiting"))
        if (waiting.isEmpty()) Waits(g("noDeviceWaiting"), note = g("onTheTvOrThe"))
        Steady(waiting.map { it.address }) { Ways { waiting.forEach { w -> Way(if (w.platform.endsWith("tv") || w.platform == "webos" || w.platform == "tvos") Icons.tv else Icons.devices, w.name, platformLabel(w.platform), { setStep(PsStep.Send(w)) }) } } }
    }
}

/** « 2 comptes et 1 console ». */
@Composable
private fun counted(accounts: Int, consoles: Int): String {
    val a = if (accounts == 1) stringResource(R.string.ps_received_accounts_one) else stringResource(R.string.ps_received_accounts_many, accounts)
    val c = if (consoles == 1) stringResource(R.string.ps_received_consoles_one) else stringResource(R.string.ps_received_consoles_many, consoles)
    return stringResource(R.string.ps_two, a, c)
}

@Composable
private fun SendStep(block: HomeBlock?, ps: PlayStations, to: Waiting, done: () -> Unit, back: () -> Unit) {
    val t = texts()
    val p = LocalCristal.current
    fun g(k: String) = t.games("send.$k", "a" to to.name)
    val app = KyberNowApp.instance
    val scope = rememberCoroutineScope()
    var code by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var sent by remember { mutableStateOf(false) }
    var why by remember { mutableStateOf<String?>(null) }
    if (sent) return Page(block, g("accountsAndConsolesSentTo").trimEnd('.'), null, Mood(1.0, 1.0), lead = g("nothingToRedoThereThe"), acts = listOf(JourneyAct(t.games("common.close"), Kind.Primary, go = done)))
    val go = {
        if (!busy && code.length == 6) {
            busy = true
            scope.launch {
                val bundle = Handoff.bundle(ps.store, app.hosts.hosts.value, app.device.name)
                val o = withContext(Dispatchers.IO) { JSONObject(PsNative.handoffSend(to.address, code, bundle)) }
                if (o.optBoolean("ok")) sent = true else why = g(if (o.optString("error") == "refused") "codeRefusedCheckItOn" else "isntAnsweringAnyMore")
                busy = false
            }
        }
    }
    Page(block, g("enterTheCodeShownOn").trimEnd('.'), back, focusFirst = false, acts = listOf(JourneyAct(if (busy) stringResource(R.string.add_contacting) else g("send"), Kind.Primary, enabled = !busy && code.length == 6, go = go))) {
        KText(g("n6DigitCode"), KnStyle.body(14.5f, 600), Modifier.padding(bottom = 7.dp))
        CodeEntry(code, { code = it; why = null }, g("n6DigitCode"), 6, why, go)
        why?.let { KText(it, KnStyle.body(15f, 550), Modifier.padding(top = 10.dp), p.bad) }
    }
}

/** « Recevoir d'un autre appareil » : un code en grand, l'attente (5 min), puis ce qui est arrivé. */
@Composable
private fun ReceiveStep(block: HomeBlock?, ps: PlayStations, done: () -> Unit, back: () -> Unit) {
    val t = texts()
    val p = LocalCristal.current
    val tv = LocalTv.current
    fun g(k: String, vararg v: Pair<String, String>) = t.games("receive.$k", *v)
    val app = KyberNowApp.instance
    val context = LocalContext.current
    var round by remember { mutableIntStateOf(0) }
    var code by remember { mutableStateOf<String?>(null) }
    var expired by remember { mutableStateOf(false) }
    var received by remember { mutableStateOf<Handoff.Received?>(null) }
    var left by remember { mutableIntStateOf(300) }
    LaunchedEffect(code) { left = 300; while (left > 0) { delay(1000); left-- } }
    received?.let { r -> return Page(block, stringResource(R.string.ps_received_short), null, Mood(1.0, 1.0), lead = counted(r.accounts, r.consoles) + ".", acts = listOf(JourneyAct(t.games("common.close"), Kind.Primary, go = done))) }
    // L'attente précédente (« Nouveau code ») : la suivante n'écoute qu'une fois celle-ci finie.
    val previous = remember { arrayOfNulls<kotlinx.coroutines.Job>(1) }
    DisposableEffect(round) {
        // Les recherches arrivent en diffusion (port 9340) : le Wi-Fi ne les laisse passer qu'avec ce verrou.
        val lock = fr.leslignesclaires.kybernow.model.Multicast.acquire(context)
        val platform = if (app.form == FormFactor.TV) "androidtv" else "android"
        code = null
        expired = false
        // Hors de la composition : la poignée n'est libérée qu'après le retour de l'appel bloquant (AND-09).
        val job = fr.leslignesclaires.kybernow.playstation.HandoffWait.launch(
            kotlinx.coroutines.MainScope(), previous[0],
            start = { PsNative.handoffReceive(app.device.name, platform) },
            next = { h -> PsNative.handoffNext(h, 500) },
            stop = { h -> PsNative.handoffStop(h) },
            onStart = { h -> code = if (h != 0L) PsNative.handoffCode(h) else null },
            onEvent = { o ->
                when (o.optString("event")) {
                    "received" -> {
                        received = Handoff.merge(ps.store, app.hosts.hosts.value, o.optString("bundle"))
                        true
                    }
                    "new_code" -> { code = o.optString("code"); false }
                    "expired" -> { expired = true; true }
                    else -> false
                }
            },
        )
        previous[0] = job
        onDispose {
            job.cancel()
            job.invokeOnCompletion { lock.release() }
        }
    }
    Page(block, g("receiveFromAnotherDevice"), back, lead = g("onYourComputerOrPhone"), acts = if (expired) listOf(JourneyAct(g("newCode"), Kind.Primary) { round++ }) else emptyList()) {
        if (expired) Waits(g("codeExpired"), dot = Dot.Warning) else {
            code?.let { Digits(it, 3, if (tv) 64f else 29f) } ?: Waits(t.link("start.relay.checking"))
            if (code != null) KText(g("validForAnother", "t" to "%d:%02d".format(left / 60, left % 60)), KnStyle.body(if (tv) 26f else 15f), Modifier.padding(top = if (tv) 26.dp else 14.dp), p.muted)
        }
    }
}

/** Retour depuis une étape : l'étape d'avant, ou la liste ; faux sur la liste elle-même. */
fun psStepBack(step: PsStep, setStep: (PsStep) -> Unit): Boolean = when (step) {
    PsStep.Tab -> false
    is PsStep.SignIn -> { setStep(PsStep.Account(step.found)); true }
    is PsStep.ByHand -> { setStep(PsStep.Account(step.found)); true }
    is PsStep.Send -> { setStep(PsStep.SendList); true }
    else -> { setStep(PsStep.Tab); true }
}
