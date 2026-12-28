package fr.leslignesclaires.kybernow.ui.cristal

import android.app.ActivityManager
import android.content.Context
import android.graphics.BitmapFactory
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.Dp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.block.BlockPlace
import fr.leslignesclaires.kybernow.block.CrystalBlockView
import fr.leslignesclaires.kybernow.ui.KnTokens
import java.io.InputStream

/** Le symbole de KyberNow Link, dans la teinte et le thème de l'écran. */
@Composable
fun Mark(side: Dp, modifier: Modifier = Modifier, link: Boolean = true) {
    val p = LocalCristal.current
    val glacier = p.tint == KnTokens.Tint.Glacier
    val id = if (link) when {
        glacier -> if (p.dark) R.drawable.kn_mark_link_glacier_dark else R.drawable.kn_mark_link_glacier_light
        else -> if (p.dark) R.drawable.kn_mark_link_spectre_dark else R.drawable.kn_mark_link_spectre_light
    } else when {
        glacier -> if (p.dark) R.drawable.kn_mark_kybernow_glacier_dark else R.drawable.kn_mark_kybernow_glacier_light
        else -> if (p.dark) R.drawable.kn_mark_kybernow_spectre_dark else R.drawable.kn_mark_kybernow_spectre_light
    }
    Image(painterResource(id), null, modifier.size(side))
}

/** Le bloc en petit, pour une liste ou une carte : la teinte de l'ordinateur, ou éteint. Jamais une vue. */
@Composable
fun MiniBlock(side: Dp, modifier: Modifier = Modifier, tint: KnTokens.Tint = LocalCristal.current.tint, alive: Boolean = true) {
    val theme = if (LocalCristal.current.dark) "nuit" else "jour"
    val name = "p-${if (!alive) "eteint" else if (tint == KnTokens.Tint.Glacier) "glacier" else "spectre"}-$theme"
    Image(product(name), null, modifier.size(side), filterQuality = FilterQuality.High)
}

/** La stèle d'une console, en petit. [height] : sa hauteur. */
@Composable
fun MiniStele(height: Dp, modifier: Modifier = Modifier, lit: Boolean = true) {
    val theme = if (LocalCristal.current.dark) "nuit" else "jour"
    Image(product("petite-${if (lit) "allumee" else "eteinte"}-$theme"), null, modifier.size(height * KnTokens.Stele.width, height), filterQuality = FilterQuality.High)
}

/** Une image des produits de `brand/v3`, lue une fois. */
@Composable
private fun product(name: String): ImageBitmap {
    val context = LocalContext.current.applicationContext
    return remember(name) { products.getOrPut(name) { context.assets.open("bloc/$name.webp").use(BitmapFactory::decodeStream).asImageBitmap() } }
}

private val products = HashMap<String, ImageBitmap>()

fun KnTokens.Tint.block() = when (this) {
    KnTokens.Tint.Spectre -> CrystalBlockView.Tint.Spectre
    KnTokens.Tint.Glacier -> CrystalBlockView.Tint.Glacier
    KnTokens.Tint.Rubis -> CrystalBlockView.Tint.Rubis
}

/** Le bloc vivant, avec ses images dans l'app : textures de 960 pixels, de 480 sur un appareil à court de mémoire (petites box). */
fun liveBlock(context: Context, place: BlockPlace, dark: Boolean, tint: KnTokens.Tint): CrystalBlockView {
    val assets = context.applicationContext.assets
    val memory = context.getSystemService(ActivityManager::class.java)
    val small = memory.isLowRamDevice || memory.memoryClass < 192
    val read: (String) -> InputStream = if (!small) { n -> assets.open("bloc/$n.webp") } else { n -> runCatching { assets.open("bloc480/$n.webp") }.getOrElse { assets.open("bloc/$n.webp") } }
    return CrystalBlockView(context, place, tint = tint.block(), dark = dark, large = !small, read = read)
}
