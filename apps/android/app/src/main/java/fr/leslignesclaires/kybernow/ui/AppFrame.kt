package fr.leslignesclaires.kybernow.ui

import android.app.Activity
import android.app.UiModeManager
import android.content.Context
import android.database.ContentObserver
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.core.view.WindowInsetsControllerCompat
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.ui.cristal.Appearance
import fr.leslignesclaires.kybernow.ui.cristal.Commands
import fr.leslignesclaires.kybernow.ui.cristal.Cristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalCommands
import fr.leslignesclaires.kybernow.ui.cristal.LocalReduced
import fr.leslignesclaires.kybernow.ui.cristal.Tinted
import fr.leslignesclaires.kybernow.ui.cristal.TvUnits
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow

/** « Apparence » : comme le système, claire ou sombre ; propre à cet appareil. Sans effet à la télé, toujours sombre. */
class AppearanceStore(private val context: Context) {
    private val prefs = context.getSharedPreferences("apparence", Context.MODE_PRIVATE)
    private val state = MutableStateFlow(Appearance.entries.firstOrNull { it.name == prefs.getString("theme", null) } ?: Appearance.SYSTEM)
    val current = state.asStateFlow()
    fun set(a: Appearance) {
        prefs.edit().putString("theme", a.name).apply()
        state.value = a
        tellSystem(a)
    }

    /**
     * Android 12 et après : le système retient ce choix, et montre l'image du démarrage au même thème que l'app. Avant, elle
     * suit le thème du système. [set] le dit à chaque changement ; au lancement, un choix d'une version d'avant.
     */
    fun tellSystem(a: Appearance = state.value) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) return
        context.getSystemService(UiModeManager::class.java)?.setApplicationNightMode(
            when (a) { Appearance.SYSTEM -> UiModeManager.MODE_NIGHT_AUTO; Appearance.LIGHT -> UiModeManager.MODE_NIGHT_NO; Appearance.DARK -> UiModeManager.MODE_NIGHT_YES },
        )
    }
}

/**
 * Le cadre de tout écran de la 0.90 : le thème, le mouvement réduit suivi à tout moment, les cadres des commandes, et les
 * 1 920 points de la télé. [alwaysDark] : une session.
 */
@Composable
fun AppFrame(form: FormFactor, appearance: Appearance, alwaysDark: Boolean = false, content: @Composable () -> Unit) {
    val tv = form == FormFactor.TV
    val dark = alwaysDark || tv || when (appearance) { Appearance.SYSTEM -> isSystemInDarkTheme(); Appearance.LIGHT -> false; Appearance.DARK -> true }
    val commands = remember { Commands() }
    val activity = LocalContext.current as? Activity
    SideEffect {
        val w = activity?.window ?: return@SideEffect
        WindowInsetsControllerCompat(w, w.decorView).apply { isAppearanceLightStatusBars = !dark; isAppearanceLightNavigationBars = !dark }
    }
    CompositionLocalProvider(LocalReduced provides reducedMotion(), LocalCommands provides commands, LocalForm provides form) {
        val contrast = highContrast()
        SideEffect { fr.leslignesclaires.kybernow.session.bar.Glass.contrast = contrast }
        Tinted(remember(dark, contrast) { Cristal(dark, contrast = contrast) }) {
            if (!tv) content() else BoxWithConstraints(Modifier.fillMaxSize()) { TvUnits(constraints.maxWidth, content) }
        }
    }
}

/** Le contraste élevé d'Android : le curseur « Contraste » (14 et suivants) à fond, ou « Texte à contraste élevé ». */
@Composable
private fun highContrast(): Boolean {
    val context = LocalContext.current
    fun read() = runCatching { Settings.Secure.getInt(context.contentResolver, HIGH_CONTRAST_TEXT, 0) == 1 }.getOrDefault(false) ||
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE && (context.getSystemService(UiModeManager::class.java)?.contrast ?: 0f) > 0.75f
    var high by remember { mutableStateOf(read()) }
    DisposableEffect(context) {
        val o = object : ContentObserver(Handler(Looper.getMainLooper())) { override fun onChange(self: Boolean) { high = read() } }
        runCatching { context.contentResolver.registerContentObserver(Settings.Secure.getUriFor(HIGH_CONTRAST_TEXT), false, o) }
        val modes = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) context.getSystemService(UiModeManager::class.java) else null
        val l = if (modes != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) UiModeManager.ContrastChangeListener { high = read() }.also { modes.addContrastChangeListener(context.mainExecutor, it) } else null
        onDispose {
            context.contentResolver.unregisterContentObserver(o)
            if (l != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) modes?.removeContrastChangeListener(l)
        }
    }
    return high
}

private const val HIGH_CONTRAST_TEXT = "high_text_contrast_enabled"

/** « Supprimer les animations » d'Android, qui met cette durée à zéro. */
@Composable
private fun reducedMotion(): Boolean {
    val resolver = LocalContext.current.contentResolver
    fun read() = Settings.Global.getFloat(resolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f
    var reduced by remember { mutableStateOf(read()) }
    DisposableEffect(resolver) {
        val o = object : ContentObserver(Handler(Looper.getMainLooper())) { override fun onChange(self: Boolean) { reduced = read() } }
        resolver.registerContentObserver(Settings.Global.getUriFor(Settings.Global.ANIMATOR_DURATION_SCALE), false, o)
        onDispose { resolver.unregisterContentObserver(o) }
    }
    return reduced
}
