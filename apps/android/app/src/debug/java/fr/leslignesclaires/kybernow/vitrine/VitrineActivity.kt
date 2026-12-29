package fr.leslignesclaires.kybernow.vitrine

import android.content.res.Configuration
import android.graphics.Bitmap
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.view.PixelCopy
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.remember
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.platform.AndroidUiDispatcher
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import androidx.lifecycle.lifecycleScope
import fr.leslignesclaires.kybernow.ui.cristal.AT_REST
import fr.leslignesclaires.kybernow.ui.cristal.Appearance
import fr.leslignesclaires.kybernow.ui.cristal.Available
import fr.leslignesclaires.kybernow.ui.cristal.LocalFrozen
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.suspendCancellableCoroutine
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.Locale
import kotlin.coroutines.resume

/** Une photographie demandée par le banc : une ligne de KYBERNOW_VITRINE_LISTE. */
@androidx.compose.runtime.Immutable
class Shot(val screen: String, val lang: String, val dark: Boolean, val instant: Double?, val width: Int, val height: Int, val out: String) {
    companion object {
        fun list(json: String) = JSONArray(json).let { a ->
            (0 until a.length()).map { i ->
                val o = a.getJSONObject(i)
                val size = o.getJSONArray("taille")
                Shot(o.getString("ecran"), o.getString("langue"), o.getString("theme") != "clair", if (o.isNull("instant")) null else o.optDouble("instant").takeIf { !it.isNaN() }, size.getInt(0), size.getInt(1), o.getString("sortie"))
            }
        }
    }
}

/**
 * La vitrine dans un vrai appareil (émulateur) : les vraies vues, le vrai moteur du bloc, les données des maquettes.
 * Le banc pose `files/vitrine/liste.json`, `donnees.json` et les images des titres, lance l'activité, puis relève
 * `files/vitrine/sortie/`. Ni réseau, ni Station, ni préférences : rien n'est lu ni gardé.
 */
class VitrineActivity : ComponentActivity() {
    private val shown = mutableStateOf<Shot?>(null)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        window.attributes = window.attributes.apply { layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES }
        hideBars()
        Available.everything = true
        val dir = File(filesDir, "vitrine")
        val shots = Shot.list(File(dir, "liste.json").readText())
        val data = VitrineData(JSONObject(File(dir, "donnees.json").readText()), File(dir, "images"))
        val out = File(dir, "sortie").apply { mkdirs() }
        setContent {
            val s = shown.value ?: return@setContent
            key(s) { VitrineFrame(s) { VitrineScreens.Show(s, data.of(s.lang)) } }
        }
        lifecycleScope.launch(AndroidUiDispatcher.Main) {
            delay(300)
            for (s in shots) {
                if (!VitrineScreens.knows(s.screen)) {
                    Log.w(TAG, "inconnue ${s.screen}")
                    continue
                }
                // La télécommande, pas le doigt : le focus se montre et se garde.
                if (s.width == 1920) window.decorView.requestFocusFromTouch()
                VitrineScreens.drawn = 0
                VitrineScreens.expected = false
                shown.value = s
                // Quelques images réellement affichées : la composition, la mise en page, les effets.
                repeat(4) { withFrameNanos { } }
                delay(VitrineScreens.wait(s.screen))
                for (i in 0 until 160) if (VitrineScreens.settled()) break else delay(50)
                val b = shot() ?: continue
                File(out, s.out).outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 100, it) }
                b.recycle()
                Log.i(TAG, "prete ${s.screen}")
            }
            Log.i(TAG, "fini")
            finish()
        }
    }

    private fun hideBars() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            window.insetsController?.hide(WindowInsets.Type.systemBars())
            window.insetsController?.systemBarsBehavior = WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        } else {
            @Suppress("DEPRECATION")
            window.decorView.systemUiVisibility = android.view.View.SYSTEM_UI_FLAG_FULLSCREEN or android.view.View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or android.view.View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY or
                android.view.View.SYSTEM_UI_FLAG_LAYOUT_STABLE or android.view.View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN or android.view.View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
        }
    }

    /** Les pixels de la fenêtre, tels que la carte les a posés. */
    private suspend fun shot(): Bitmap? = suspendCancellableCoroutine { k ->
        val v = window.decorView
        val b = Bitmap.createBitmap(v.width, v.height, Bitmap.Config.ARGB_8888)
        PixelCopy.request(window, b, { r -> k.resume(if (r == PixelCopy.SUCCESS) b else null) }, Handler(Looper.getMainLooper()))
    }

    companion object {
        /** L'étiquette lue par le banc ; ce mot refuse aussi l'app à la publication (`node banc.mjs livraison`). */
        const val TAG = "KYBERNOW_VITRINE"
    }
}

/** La langue, le thème, la densité et l'instant d'une photographie. */
@Composable
fun VitrineFrame(s: Shot, content: @Composable () -> Unit) {
    val context = LocalContext.current
    // Les phrases du cœur dans la langue photographiée, pas dans celle de l'appareil.
    remember(s.lang) { runCatching { fr.leslignesclaires.kybernow.core.Native.init(s.lang, fr.leslignesclaires.kybernow.model.Journal.dir(context).path) } }
    val config = Configuration(LocalConfiguration.current).apply {
        setLocale(Locale.forLanguageTag(s.lang))
        fontScale = 1f
        uiMode = uiMode and Configuration.UI_MODE_NIGHT_MASK.inv() or if (s.dark) Configuration.UI_MODE_NIGHT_YES else Configuration.UI_MODE_NIGHT_NO
    }
    CompositionLocalProvider(
        LocalContext provides context.createConfigurationContext(config).let { c -> object : android.content.ContextWrapper(context) { override fun getResources() = c.resources; override fun getAssets() = c.assets } },
        LocalConfiguration provides config,
        LocalDensity provides Density(LocalDensity.current.density, 1f),
        LocalFrozen provides (s.instant ?: AT_REST),
        content = content,
    )
}

/** Le thème imposé par la photographie. */
val Shot.appearance get() = if (dark) Appearance.DARK else Appearance.LIGHT
