package fr.leslignesclaires.kybernow.block

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.viewinterop.AndroidView
import android.graphics.BitmapFactory

/** Le bloc dans un écran Compose. [make] : la vue, gardée par l'écran qui la commande. */
@Composable
fun CrystalBlock(modifier: Modifier = Modifier, make: (android.content.Context) -> CrystalBlockView) {
    AndroidView(factory = make, modifier = modifier, onRelease = { it.release() })
}

/** Le bloc ou la stèle en petit : listes, cartes, barre de session. [side] : le côté, ou la hauteur de la stèle. */
@Composable
fun CrystalBlockImage(side: Dp, dark: Boolean, modifier: Modifier = Modifier, shape: CrystalBlockView.Shape = CrystalBlockView.Shape.Block, tint: CrystalBlockView.Tint = CrystalBlockView.Tint.Spectre, alive: Boolean = true) {
    val theme = if (dark) "nuit" else "jour"
    val stele = shape == CrystalBlockView.Shape.Stele
    val name = when {
        stele -> "petite-${if (alive) "allumee" else "eteinte"}-$theme"
        !alive -> "p-eteint-$theme"
        else -> "p-${if (tint == CrystalBlockView.Tint.Glacier) "glacier" else "spectre"}-$theme"
    }
    val assets = LocalContext.current.assets
    val image = remember(name) { assets.open("bloc/$name.webp").use(BitmapFactory::decodeStream).asImageBitmap() }
    Image(image, contentDescription = null, modifier.size(if (stele) side * 0.6f else side, side))
}
