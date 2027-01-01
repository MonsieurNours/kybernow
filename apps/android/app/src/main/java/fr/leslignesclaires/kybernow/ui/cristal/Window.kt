package fr.leslignesclaires.kybernow.ui.cristal

import android.os.SystemClock
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.platform.LocalWindowInfo

/*
 * Une fenêtre par-dessus une page (test Auto, dialogue, feuille, menu, avis), à la télécommande, à la manette et au clavier :
 * tant qu'elle est là, rien dessous ne prend le focus ni n'agit ; son bouton principal a le focus à l'ouverture et à chaque
 * page ; fermée, le focus revient d'où il venait. Une seule pièce : [Modifier.overWindow] sur la fenêtre, [mainButton] sur
 * son bouton principal ; les commandes ([Pressable], [TvPressable]) suivent d'elles-mêmes ([covered], [remembered]).
 */

/** Les fenêtres ouvertes d'une activité, la dernière au-dessus, et la commande qui a le focus. */
@Stable
class Windows {
    internal val open = mutableStateListOf<OverWindow>()
    internal val top get() = open.lastOrNull()
    var last: FocusRequester? = null
        internal set
    /** Le focus vient de passer à une autre commande (Cran, à la télé). */
    var moved: (() -> Unit)? = null
}

@Stable
class OverWindow {
    /** Ses boutons principaux posés, le plus récent en dernier : pendant un changement de page, il y en a deux. */
    internal val mains = mutableStateListOf<FocusRequester>()
    /** Un champ à remplir passe avant le bouton. */
    internal val fields = mutableStateListOf<FocusRequester>()
    internal val main get() = fields.lastOrNull() ?: mains.lastOrNull()
    /** La fenêtre entière : sans bouton principal, sa première commande. */
    internal val whole = FocusRequester()
    internal var inside by mutableStateOf(false)
    internal var from: FocusRequester? = null
}

val LocalWindows = staticCompositionLocalOf<Windows?> { null }
val LocalOverWindow = staticCompositionLocalOf<OverWindow?> { null }

/** À la racine d'une activité. */
@Composable
fun WithWindows(content: @Composable () -> Unit) {
    val here = LocalWindows.current ?: remember { Windows() }
    CompositionLocalProvider(LocalWindows provides here, content = content)
}

/** Une commande est-elle sous une fenêtre ouverte (ou dans une fenêtre qui s'en va), ou tout juste arrivée ([Held]) ? À demander au moment d'agir. */
@Composable
fun covered(): () -> Boolean {
    val all = LocalWindows.current
    val mine = LocalOverWindow.current
    val hold = LocalHold.current
    return remember(all, mine, hold) { { hold() || all != null && all.top !== mine } }
}

internal val LocalHold = compositionLocalOf<() -> Boolean> { { false } }

/** Une page, une question ou une liste qui vient d'arriver, ou de changer ([what]) : aucun appui n'est pris pendant une demi-seconde. Un OK déjà parti ne répond pas à ce qu'on n'a pas lu. */
@Composable
fun Held(what: Any?, content: @Composable () -> Unit) {
    val outer = LocalHold.current
    val at = remember(what) { SystemClock.uptimeMillis() }
    val hold = remember(outer, at) { { outer() || SystemClock.uptimeMillis() - at < HOLD_MS } }
    CompositionLocalProvider(LocalHold provides hold, content = content)
}

const val HOLD_MS = 500L

/** Retient la commande qui a le focus, pour y revenir. */
@Composable
fun Modifier.remembered(): Modifier {
    val all = LocalWindows.current ?: return this
    val own = remember { FocusRequester() }
    return focusRequester(own).onFocusChanged { if (it.isFocused) { if (all.last !== own) all.moved?.invoke(); all.last = own } }
}

/** Le contenu d'une fenêtre, ouverte tant que [shown]. [modifier] : sa place et son dessin. */
@Composable
fun Window(shown: Boolean = true, modifier: Modifier = Modifier, content: @Composable () -> Unit) = WithWindows {
    val all = LocalWindows.current!!
    val own = remember { OverWindow() }
    val input = LocalInputModeManager.current
    DisposableEffect(own, shown) {
        if (shown) { own.from = all.last; all.open += own }
        // La fenêtre suivante (un menu qui mène à un autre) revient au même endroit, pas à un bouton parti.
        onDispose { if (own in all.open) { all.open -= own; own.from?.let { all.last = it } } }
    }
    val top = all.top === own
    val main = own.main
    // Le bouton principal, dès qu'il est posé ; et si le focus se perd (un bouton qui part), il y revient.
    LaunchedEffect(top, main, input.inputMode) { if (top && input.inputMode == InputMode.Keyboard) take(main) { false } }
    LaunchedEffect(top, own.inside, input.inputMode) { if (top && !own.inside && input.inputMode == InputMode.Keyboard) take(own.main ?: own.whole) { own.inside } }
    // Fermée : d'où l'on venait. L'effet vit dans la page, pas dans la fenêtre qui s'en va.
    if (!shown) LaunchedEffect(own) { giveBack(own) }
    CompositionLocalProvider(LocalOverWindow provides own) {
        Box(modifier.focusRequester(own.whole).focusProperties { onExit = { if (all.top === own) cancelFocusChange() } }.onFocusChanged { own.inside = it.hasFocus }.focusGroup(), propagateMinConstraints = true) { content() }
    }
}

/** Demandé à chaque image tant qu'il n'est pas pris : un bouton qui vient d'arriver n'est pas encore posé. */
internal suspend fun take(to: FocusRequester?, done: () -> Boolean) {
    if (to == null) return
    repeat(20) {
        if (done() || runCatching { to.requestFocus() }.getOrDefault(false)) return
        withFrameNanos { }
    }
}

/**
 * Le focus d'arrivée d'une page : [to], et si celui-ci est grisé, [or]. Au lancement à froid, la page se compose avant d'être posée et
 * avant que l'appareil ne passe à la télécommande : demandé une seule fois, le focus se perdait, et Android le donnait au premier bouton
 * venu (« Passer »). Redemandé donc jusqu'à ce qu'il soit pris, une fois par [key] ; ensuite, il est à la personne.
 */
@Composable
fun ArrivalFocus(to: FocusRequester, vararg key: Any?, or: FocusRequester? = null) {
    val input = LocalInputModeManager.current
    val window = LocalWindowInfo.current
    val taken = remember(to, *key) { booleanArrayOf(false) }
    LaunchedEffect(taken, input.inputMode, window.isWindowFocused) {
        repeat(20) {
            if (taken[0]) return@LaunchedEffect
            taken[0] = runCatching { to.requestFocus() }.getOrDefault(false) || or != null && runCatching { or.requestFocus() }.getOrDefault(false)
            if (!taken[0]) withFrameNanos { }
        }
    }
}

private suspend fun giveBack(w: OverWindow) {
    val to = w.from ?: return
    w.from = null
    take(to) { false }
}

/** Après le départ d'une fenêtre retirée d'un coup (`if (ouverte) Window { … }`) : la page rend le focus. À poser une fois, dans la page. */
@Composable
fun ReturnsFocus(open: Boolean) {
    val all = LocalWindows.current ?: return
    var from by remember { mutableStateOf<FocusRequester?>(null) }
    val input = LocalInputModeManager.current
    // Retenu avant que la fenêtre ne prenne le focus.
    if (open && from == null) from = all.last
    LaunchedEffect(open) { if (!open && from != null) { val to = from; from = null; if (input.inputMode == InputMode.Keyboard) take(to) { false } } }
}

/** Le bouton principal d'une fenêtre, ou d'une de ses pages. Hors d'une fenêtre : il prend le focus en arrivant. */
@Composable
fun Modifier.mainButton(field: Boolean = false): Modifier {
    val w = LocalOverWindow.current
    val own = remember { FocusRequester() }
    if (w == null) ArrivalFocus(own)
    else DisposableEffect(w, own) { val l = if (field) w.fields else w.mains; l += own; onDispose { l -= own } }
    return focusRequester(own)
}

/** À la télé, le bouton qui remplace celui qu'on vient de choisir (« Supprimer » devient « Annuler ») : le focus l'y suit. */
@Composable
fun Modifier.followsFocus(now: Boolean = true): Modifier = if (now && LocalTv.current) mainButton() else this

/** Rien ne passe à l'écran de dessous, au doigt et à la souris ; ce n'est pas une commande : la télécommande ne s'y pose pas. */
fun Modifier.stopsTouch() = pointerInput(Unit) { awaitPointerEventScope { while (true) awaitPointerEvent().changes.forEach { it.consume() } } }
