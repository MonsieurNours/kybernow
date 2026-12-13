package fr.leslignesclaires.kybernow.ui

import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.unit.dp

/** Icônes au trait (grille de 24, trait de 1,6), dans l'esprit de Phosphor (charte v2). */
object KnIcons {
    private fun icon(name: String, vararg paths: String): ImageVector {
        val b = ImageVector.Builder(name, 24.dp, 24.dp, 24f, 24f)
        for (d in paths) {
            b.addPath(
                pathData = PathParser().parsePathString(d).toNodes(),
                stroke = SolidColor(Color.White),
                strokeLineWidth = 1.6f,
                strokeLineCap = StrokeCap.Round,
                strokeLineJoin = StrokeJoin.Round,
            )
        }
        return b.build()
    }

    // Réglages : une roue crantée à six dents (« gear-six » de Phosphor) et son moyeu ; un rond
    // et huit rayons se lisaient comme un soleil (retour du 03/12/2026, comme les autres apps Link).
    val settings = icon("settings", "M9.78 4.73L10.09 2.18L13.91 2.18L14.22 4.73Q15.90 5.25 17.18 6.44L19.55 5.44L21.46 8.74L19.41 10.29Q19.80 12.00 19.41 13.71L21.46 15.26L19.55 18.56L17.18 17.56Q15.90 18.75 14.22 19.27L13.91 21.82L10.09 21.82L9.78 19.27Q8.10 18.75 6.82 17.56L4.45 18.56L2.54 15.26L4.59 13.71Q4.20 12.00 4.59 10.29L2.54 8.74L4.45 5.44L6.82 6.44Q8.10 5.25 9.78 4.73ZM12 8.8a3.2 3.2 0 1 1 0 6.4a3.2 3.2 0 0 1 0-6.4z")
    val gamepad = icon("gamepad", "M6 9h12a3 3 0 0 1 3 3l-1 5a2 2 0 0 1-3.5.8L14.5 15h-5l-2 2.8A2 2 0 0 1 4 17l-1-5a3 3 0 0 1 3-3z", "M8 11v3M6.5 12.5h3", "M15.5 12h.01M17.5 13.5h.01")
    val plus = icon("plus", "M12 5v14M5 12h14")
    val back = icon("back", "M15 5l-7 7 7 7")
    val play = icon("play", "M7 4l12 8-12 8z")
    val camera = icon("camera", "M3 7h12a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1z", "M16 10.5l5-3v9l-5-3")
    val cameraOff = icon("camera-off", "M3 7h12a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1z", "M16 10.5l5-3v9l-5-3", "M3 3l18 18")
    val sound = icon("sound", "M4 9h4l5-4v14l-5-4H4z", "M16 9a4 4 0 0 1 0 6M18.5 6.5a7.5 7.5 0 0 1 0 11")
    val screen = icon("screen", "M3 5h18v12H3z", "M8 21h8M12 17v4")
    val keyboard = icon("keyboard", "M2 6h20v12H2z", "M6 10h.01M10 10h.01M14 10h.01M18 10h.01M7 14h10")
    val keys = icon("keys", "M3 4h18v16H3z", "M7 9h2M11 9h2M15 9h2M7 13h10")
    val mic = icon("mic", "M9 5a3 3 0 0 1 6 0v6a3 3 0 0 1-6 0z", "M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21")
    val micOff = icon("micOff", "M9 5a3 3 0 0 1 6 0v6a3 3 0 0 1-6 0z", "M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21", "M4 4l16 16")
    val pen = icon("pen", "M4 20l1-4L16 5l3 3L8 19z", "M14 7l3 3")
    val mouse = icon("mouse", "M7 7a5 5 0 0 1 10 0v10a5 5 0 0 1-10 0z", "M12 6v3")
    val remote = icon("remote", "M7 2h10v20H7z", "M12 6a2 2 0 1 0 0 4a2 2 0 1 0 0-4z", "M10 14h4M10 17h4")
    val touch = icon("touch", "M9 11V5a2 2 0 0 1 4 0v6", "M13 10a2 2 0 0 1 4 0v2a2 2 0 0 1 2 2v2a6 6 0 0 1-6 6h-1a6 6 0 0 1-5-3l-2-4a1.8 1.8 0 0 1 3-2l1 1")
    val exit = icon("exit", "M10 4H5v16h5", "M15 8l4 4-4 4M19 12H9")
    val refresh = icon("refresh", "M20 12a8 8 0 1 1-2.3-5.6", "M20 4v5h-5")
    val trash = icon("trash", "M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3")
    val check = icon("check", "M5 12l5 5 9-10")
    val close = icon("close", "M6 6l12 12M18 6L6 18")
    val qr = icon("qr", "M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4z", "M14 14h2v2h-2zM18 18h2v2h-2zM14 18h2M18 14h2")
    val network = icon("network", "M2 9a15 15 0 0 1 20 0", "M5 12.5a10 10 0 0 1 14 0", "M8.5 16a5 5 0 0 1 7 0", "M12 19.5h.01")
    val code = icon("code", "M4 7h16v10H4z", "M8 12h.01M12 12h.01M16 12h.01")
    val pin = icon("pin", "M12 21s-7-6.5-7-12a7 7 0 0 1 14 0c0 5.5-7 12-7 12z", "M12 7a2 2 0 1 0 0 4a2 2 0 1 0 0-4z")
    val power = icon("power", "M12 3v8", "M6.5 6.5a8 8 0 1 0 11 0")
    /** Raccourcis : un point d'interrogation dans un rond, le même dans toutes les apps (docs/link-ui.md, « Raccourcis »). */
    val help = icon("help", "M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18z", "M9.6 9.4a2.5 2.5 0 1 1 3.6 2.2c-.7.4-1.2 1-1.2 1.8v.6", "M12 17h.01")
    val info = icon("info","M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18z", "M12 11v5M12 8h.01")
    val pulse = icon("pulse", "M3 12h4l2-6 4 12 2-6h6")
    val chevron = icon("chevron", "M9 5l7 7-7 7")
    val download = icon("download", "M12 4v11", "M7 10l5 5 5-5", "M5 20h14")
    // Accueil et compte KyberNow : la personne (bouton du compte), le globe (hors de chez vous), les appareils, les
    // amis, les réglages qui suivent (maquettes de l'accueil).
    val person = icon("person", "M12 4a4 4 0 1 0 0 8a4 4 0 1 0 0-8z", "M4 21c1-4 4-6 8-6s7 2 8 6")
    val globe = icon("globe", "M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18z", "M3 12h18M12 3c3 3.5 3 14.5 0 18M12 3c-3 3.5-3 14.5 0 18")
    val devices = icon("devices", "M2 4h14v10H2z", "M6 18h6", "M17 8h5v12h-5z")
    val friends = icon("friends", "M9 4.5a3.5 3.5 0 1 0 0 7a3.5 3.5 0 1 0 0-7z", "M2.5 20c.8-3.5 3.4-5.5 6.5-5.5s5.7 2 6.5 5.5", "M17.5 6.5a2.5 2.5 0 1 0 0 5a2.5 2.5 0 1 0 0-5z", "M17 14.5c2.3.2 4 1.8 4.5 4.5")
    val sliders = icon("sliders", "M4 7h10M4 17h6M18 7h2M14 17h6", "M16 5a2 2 0 1 0 0 4a2 2 0 1 0 0-4z", "M12 15a2 2 0 1 0 0 4a2 2 0 1 0 0-4z")
    /** Mise à jour de la Station (bandeau de l'accueil) : une flèche vers le haut. */
    val arrowUp = icon("arrowUp", "M12 20V5", "M6 11l6-6 6 6")
    /** Partager : trois points reliés. */
    /** HDR : une étincelle (docs/link-ui.md, barre de session). */
    val warning = icon("warning", "M12 3l10 18H2L12 3z", "M12 10v5M12 18v.5")
    val sparkle = icon("sparkle", "M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9z", "M18.5 15.5l.6 1.4 1.4.6-1.4.6-.6 1.4-.6-1.4-1.4-.6 1.4-.6z")
    /** Profil Auto : une baguette et ses étincelles (docs/link-ui.md, « Profil Auto et débit adaptatif »). */
    val sparkles = icon("sparkles", "M4 20L14 10", "M15.5 3l.9 2.1 2.1.9-2.1.9-.9 2.1-.9-2.1-2.1-.9 2.1-.9z", "M19.5 10.5l.6 1.4 1.4.6-1.4.6-.6 1.4-.6-1.4-1.4-.6 1.4-.6z", "M8.5 3.5l.5 1.2 1.2.5-1.2.5-.5 1.2-.5-1.2-1.2-.5 1.2-.5z")
    /** Étape passée du test : une flèche qui saute. */
    val skip = icon("skip", "M4 15a8 8 0 0 1 14-5", "M18 5v5h-5", "M12 19h.01")
    val share = icon("share", "M18 3a2.5 2.5 0 1 0 0 5a2.5 2.5 0 1 0 0-5z", "M6 9.5a2.5 2.5 0 1 0 0 5a2.5 2.5 0 1 0 0-5z", "M18 16a2.5 2.5 0 1 0 0 5a2.5 2.5 0 1 0 0-5z", "M8.2 13.2l7.6 3.6M15.8 7.2L8.2 10.8")
}

@Composable
fun KnIcon(icon: ImageVector, modifier: Modifier = Modifier, tint: Color = Kn.frost, size: Float = 22f) {
    val s = LocalScale.current
    Icon(icon, contentDescription = null, modifier = modifier.size(s.dp(size)), tint = tint)
}
