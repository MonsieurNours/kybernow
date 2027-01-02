package fr.leslignesclaires.kybernow.block

import java.nio.ByteBuffer

/**
 * Le pont JNI du bloc (`apps/block/src/android.rs`), dans la bibliothèque native de l'app. Tous les appels se font
 * sur le fil de dessin, un seul pour tous les blocs. `h` : ce que rend [create].
 */
internal object NativeBlock {
    /** Le moteur, une fois le contexte courant. 0 : rien de possible ; 1 : en images seulement ; 2 : vivant. */
    external fun start(): Int

    /** Le contexte est perdu ou détruit. */
    external fun lose()

    /** Mémoire comptée : rend les textures du bloc, relues au besoin. */
    external fun trim()
    external fun create(shape: Int, tint: Int, dark: Boolean, large: Boolean, x: Double, y: Double, side: Double): Long
    external fun destroy(h: Long)

    /** La vue a une surface : elle prend sa place dans le moteur. */
    external fun attach(h: Long)

    /** Rien ne peut être dessiné : les phases avancent quand même. */
    external fun still(h: Long, on: Boolean)

    /** Une connexion ou un retour est en cours : même sans rien dessiner, l'état doit avancer. */
    external fun busy(h: Long): Boolean

    /** Bit 0 : le programme vivant servira ; bit 1 : les images ; 0 : une vignette, jamais dessinée par la carte. */
    external fun wants(h: Long): Int

    /** Les images à lire avant de dessiner, une par ligne ; vide : tout est là. */
    external fun missing(h: Long): String

    /** L'image de rang [at] de la dernière liste. Faux : elle n'est pas arrivée. */
    external fun load(h: Long, at: Int, width: Int, height: Int, pixels: ByteBuffer): Boolean
    /** Les textures sont là : les programmes font leur premier dessin hors écran. */
    external fun warm(h: Long)
    external fun picture(h: Long, width: Int, height: Int, pixels: ByteBuffer?)
    external fun setPicture(h: Long, width: Double, height: Double)

    /** Bit 0 : bouge ; bits 1 et 2 : programme ; bits 4 à 7 : phase ; 8 à 15 : opacité de la surface ; 16 à 23 : image au niveau fixe. */
    external fun tick(h: Long, now: Double): Int
    external fun size(h: Long): Int
    external fun draw(h: Long, width: Int, height: Int)

    /** La session couvre l'écran : rend l'image et l'instantané. */
    external fun rest(h: Long)
    external fun surface(h: Long, width: Double, height: Double, scale: Double)
    external fun reduced(h: Long, on: Boolean)
    external fun dark(h: Long, on: Boolean)
    external fun look(h: Long, shape: Int, tint: Int)
    external fun pictures(h: Long, on: Boolean)
    external fun stage(h: Long, x: Double, y: Double, width: Double, height: Double)
    /** La place du bloc au bord de l'écran (docs/ecran-en-plus.md) : [what] 0 et 1 le centre, 2 le côté, 3 le temps pour s'y rendre. */
    external fun edge(right: Boolean, width: Double, height: Double, what: Int): Double
    external fun place(h: Long, x: Double, y: Double, side: Double, ms: Double)
    external fun alive(h: Long, on: Boolean)
    external fun life(h: Long, life: Double, ms: Double)
    external fun part(h: Long, part: Double, ms: Double)

    /** Faux, pour les deux : rien ne change, inutile de redessiner. */
    external fun lean(h: Long, x: Double, y: Double, now: Boolean): Boolean
    external fun pointer(h: Long, x: Double, y: Double): Boolean
    external fun step(h: Long, n: Int, of: Int)
    external fun beam(h: Long, share: Double, ms: Double)
    external fun split(h: Long, share: Double, ms: Double)
    external fun fixed(h: Long, on: Boolean)
    external fun backdrop(h: Long, on: Boolean)
    external fun open(h: Long)
    external fun videoReady(h: Long)
    external fun close(h: Long, x: Double, y: Double, side: Double)
    external fun pose(h: Long, beam: Double, opening: Double)
    external fun startup(h: Long, kind: Int, x0: Double, y0: Double, side0: Double, x1: Double, y1: Double, side1: Double)
}
