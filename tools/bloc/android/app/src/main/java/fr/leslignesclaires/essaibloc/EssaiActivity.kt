package fr.leslignesclaires.essaibloc

import android.graphics.BitmapFactory
import android.graphics.Color
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.Process
import android.util.Log
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.Button
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.ComposeView
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import fr.leslignesclaires.kybernow.block.BlockPlace
import fr.leslignesclaires.kybernow.block.CrystalBlockView
import fr.leslignesclaires.kybernow.block.CrystalBlockView.Shape
import fr.leslignesclaires.kybernow.block.CrystalBlockView.Startup
import fr.leslignesclaires.kybernow.block.CrystalBlockView.Tint
import fr.leslignesclaires.kybernow.block.CrystalSteps
import fr.leslignesclaires.kybernow.block.StepMark
import fr.leslignesclaires.kybernow.ui.KnTokens

/**
 * L'écran d'essai du bloc. `--ez mesure true` joue une suite de gestes et écrit ses chiffres dans le journal (MESURE),
 * démarrage compris. `--es panne images|moteur|contexte` : les images ne se lisent pas, OpenGL ES manque, ou le
 * contexte est perdu en pleine ouverture ; les phases doivent avancer quand même. `--ez petit true` : le bloc naît à zéro,
 * puis grandit. `--ez etapes true` : une connexion, étape par étape, et le nombre d'images dessinées chaque seconde (rien
 * quand l'app est cachée).
 */
class EssaiActivity : ComponentActivity() {
    companion object { init { System.loadLibrary("kybernow_block") } }

    private val main = Handler(Looper.getMainLooper())
    private lateinit var bloc: CrystalBlockView
    private lateinit var video: ImageView
    private lateinit var dit: TextView
    private val temps = ArrayList<Long>()
    private var stele = false
    private var glacier = false
    private var etapes: CrystalSteps? = null
    private var pas = 0

    private val dp get() = resources.displayMetrics.density
    private fun place(): BlockPlace {
        val w = resources.displayMetrics.widthPixels / dp.toDouble()
        val h = resources.displayMetrics.heightPixels / dp.toDouble()
        val k = minOf(w / 1280, h / 800)
        return if (w < h) BlockPlace(w / 2, h * 0.26, w * 0.5) else BlockPlace(278 * k, 275 * k, (if (stele) 430 else 318) * k)
    }

    override fun onCreate(b: Bundle?) {
        super.onCreate(b)
        val image = assets.open("bloc/entree.webp").use(BitmapFactory::decodeStream)
        val mesure = intent.getBooleanExtra("mesure", false)
        val panne = intent.getStringExtra("panne")
        val petit = intent.getBooleanExtra("petit", false)
        if (panne == "moteur") CrystalBlockView.breakEngine()
        bloc = CrystalBlockView(this, if (petit) BlockPlace(0.0, 0.0, 0.0) else place()) { if (panne == "images") error("panne demandée") else assets.open("bloc/$it.webp") }
        if (petit) main.postDelayed({ bloc.setPlace(place(), 300.0) }, 1000)
        if ((mesure || panne != null) && !petit) place().let { bloc.startup(Startup.Normal, BlockPlace(it.x, it.y + 80, 132.0), it) }
        bloc.setPicture(image)
        bloc.onFrame = { synchronized(temps) { temps.add(System.nanoTime()) } }
        bloc.onPhase = { Log.i("ESSAI", "phase $it"); if (it == CrystalBlockView.Phase.Rest) video.visibility = View.INVISIBLE }
        video = ImageView(this).apply { setImageBitmap(image); setBackgroundColor(Color.BLACK); scaleType = ImageView.ScaleType.FIT_CENTER; visibility = View.INVISIBLE }
        dit = TextView(this).apply { setTextColor(Color.WHITE); textSize = 12f }
        val rang = LinearLayout(this)
        fun bouton(nom: String, f: () -> Unit) = rang.addView(Button(this).apply { text = nom; setOnClickListener { f() } })
        fun bascule(nom: String, depart: Boolean, f: (Boolean) -> Unit) { var v = depart; bouton(nom) { v = !v; f(v) } }
        bouton("Étape") {
            // À chaque appui, l'étape suivante ; après la dernière, la Station redémarre, puis tout reprend.
            if (etapes != null) pas = (pas + 1) % 4
            suit().at(CrystalSteps.Stage.entries[pas])
        }
        bouton("Ouvrir") { note(); etapes?.picture(); bloc.open() }
        bouton("Vidéo prête") { video.visibility = View.VISIBLE; bloc.videoReady() }
        bouton("Fermer") { note(); oublie(); bloc.close() }
        bouton("Démarrage") { val p = place(); bloc.startup(Startup.Normal, BlockPlace(p.x, p.y + 80, 132.0), p) }
        bascule("Sombre", true) { bloc.setDark(it) }
        bascule("Glacier", false) { glacier = it; allure() }
        bascule("Stèle", false) { stele = it; allure(); bloc.setPlace(place(), 340.0) }
        bascule("En ligne", true) { bloc.setAlive(it) }
        bascule("Image", true) { bloc.setPicture(if (it) image else null) }
        bascule("En images", false) { bloc.setPictures(it) }
        bascule("Mouvement réduit", false) { bloc.setReduced(it) }
        bascule("Bandes noires", false) { if (it) bandes() else bloc.setStage(0.0, 0.0, 0.0, 0.0) }
        val bas = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setBackgroundColor(0xB005070A.toInt()); addView(dit); addView(HorizontalScrollView(this@EssaiActivity).apply { addView(rang) }) }
        setContentView(FrameLayout(this).apply {
            addView(video, MATCH_PARENT, MATCH_PARENT)
            addView(bloc, MATCH_PARENT, MATCH_PARENT)
            addView(liste, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.CENTER))
            addView(bas, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.BOTTOM))
        })
        if (mesure || panne != null || petit) mesure(panne)
        if (intent.getBooleanExtra("etapes", false)) connexion()
    }

    private val liste by lazy { ComposeView(this) }

    private fun suit() = etapes ?: CrystalSteps(if (stele) CrystalSteps.Route.ConsoleAsleep else CrystalSteps.Route.Computer, bloc).also { s ->
        etapes = s
        s.onStep = { Log.i("ESSAI", "étape ${it.current + 1} sur ${it.rows.size}${if (it.restarting) ", la Station redémarre" else ""}") }
        liste.setContent { Etapes(s, KnTokens.palette(true, if (stele) KnTokens.Tint.Rubis else if (glacier) KnTokens.Tint.Glacier else KnTokens.Tint.Spectre)) }
    }

    private fun oublie() {
        liste.setContent {}
        etapes?.release()
        etapes = null
        pas = 0
    }

    private fun connexion() {
        fun a(ms: Long, f: () -> Unit) = main.postDelayed(f, ms)
        a(2000) { suit().at(CrystalSteps.Stage.Preparing) }
        a(4000) { suit().at(CrystalSteps.Stage.Connecting) }
        // `--ez annule true` : annulée entre deux étapes, l'écran encore là ; plus une image ensuite.
        if (intent.getBooleanExtra("annule", false)) {
            a(6000) { suit().let { it.at(CrystalSteps.Stage.FirstImages); it.stop() }; bloc.close() }
            for (s in 7L..10L) a(s * 1000) { Log.i("ESSAI", "annulée, seconde $s : ${synchronized(temps) { temps.size }} images"); vide() }
            a(10100) { Log.i("ESSAI", "fin") }
            return
        }
        a(20000) { suit().at(CrystalSteps.Stage.FirstImages) }
        a(22000) { etapes?.picture(); bloc.open(); bloc.videoReady() }
        a(25000) { Log.i("ESSAI", "fin") }
        for (s in 2L..24L) a(s * 1000) { Log.i("ESSAI", "seconde $s : ${synchronized(temps) { temps.size }} images"); vide() }
    }

    @Composable
    private fun Etapes(s: CrystalSteps, p: KnTokens.Palette) {
        val m by s.watch()
        Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
            for (r in m?.rows.orEmpty()) Row(horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
                StepMark(r, 40.dp, p, true)
                // La clé suffit ici ; une app écrit son texte.
                Column {
                    BasicText(r.labelKey.substringAfterLast(':'), style = TextStyle(CrystalSteps.ink(r, true, p.text), 15.sp))
                    BasicText(r.noteKey.substringAfterLast(':'), Modifier.graphicsLayer { alpha = r.noteAlpha }, TextStyle(p.textSecond, 13.sp))
                }
            }
        }
    }

    private fun bandes() = bloc.setStage(0.0, 0.0, bloc.width / dp.toDouble(), bloc.height / dp.toDouble())
    private fun allure() = bloc.setLook(if (stele) Shape.Stele else Shape.Block, if (stele) Tint.Rubis else if (glacier) Tint.Glacier else Tint.Spectre)
    private fun vide() = synchronized(temps) { temps.clear() }
    private fun note() { vide(); main.postDelayed({ dit.text = lit() }, 1300) }
    private fun lit(): String = synchronized(temps) {
        val e = temps.zipWithNext { a, b -> (b - a) / 1e6 }.sorted()
        if (e.isEmpty()) return "${temps.size} image(s) dessinée(s)"
        "%d images, %.0f/s ; écart médian %.1f ms, 99 %% sous %.1f, au plus %.1f".format(temps.size, 1000 / e[e.size / 2], e[e.size / 2], e[minOf(e.size - 1, e.size * 99 / 100)], e.last())
    }

    private fun mesure(panne: String?) {
        var quand = 2500L
        main.postDelayed({ Log.i("MESURE", "démarrage : ${lit()}") }, 2300)
        fun etape(nom: String, ms: Long, geste: () -> Unit = {}) {
            var c = 0L
            main.postDelayed({ vide(); c = Process.getElapsedCpuTime(); geste() }, quand)
            quand += ms
            main.postDelayed({ Log.i("MESURE", "$nom : ${lit()} ; processeur ${(Process.getElapsedCpuTime() - c) * 100 / ms} %") }, quand - 5)
        }
        etape("repos", 3000) { bandes() }
        etape("ouverture", 1400) {
            bloc.open()
            if (panne == "contexte") main.postDelayed({ CrystalBlockView.lost = true }, 700)
        }
        etape("dans l'image", 1500)
        etape("passage à la vidéo", 800) { video.visibility = View.VISIBLE; bloc.videoReady() }
        etape("pendant la session", 2000)
        etape("fermeture", 1400) { bloc.close() }
        etape("ouverture, interface figée 400 ms", 1600) { bloc.open(); main.postDelayed({ Thread.sleep(400) }, 500) }
        etape("retour", 1400) { bloc.close() }
        main.postDelayed({ Log.i("MESURE", "fin") }, quand)
    }

    override fun onDestroy() { bloc.release(); super.onDestroy() }
}
