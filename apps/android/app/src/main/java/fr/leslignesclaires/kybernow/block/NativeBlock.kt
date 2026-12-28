package fr.leslignesclaires.kybernow.block

import java.nio.ByteBuffer

/**
 * Le pont JNI du bloc (`apps/block/src/android.rs`), dans la bibliothèque native de l'app. Tous les appels se font
 * sur le fil de dessin de la vue. `h` : ce que rend [create].
 */
internal object NativeBlock {
    external fun create(shape: Int, tint: Int, dark: Boolean, x: Double, y: Double, side: Double): Long
    external fun destroy(h: Long)

    /** 0 : rien de possible ; 1 : en images seulement ; 2 : vivant. */
    external fun start(h: Long): Int
    external fun texture(h: Long, program: Int, slot: Int, width: Int, height: Int, pixels: ByteBuffer)
    external fun picture(h: Long, width: Int, height: Int, pixels: ByteBuffer?)
    external fun setPicture(h: Long, width: Double, height: Double)

    /** Bit 0 : bouge ; bit 1 : en images ; bits 4 à 7 : phase ; bits 8 à 15 : opacité de la surface. */
    external fun tick(h: Long, now: Double): Int
    external fun size(h: Long): Int
    external fun draw(h: Long, width: Int, height: Int)
    external fun rendered(h: Long, ms: Double)
    external fun surface(h: Long, width: Double, height: Double, scale: Double)
    external fun reduced(h: Long, on: Boolean)
    external fun dark(h: Long, on: Boolean)
    external fun look(h: Long, shape: Int, tint: Int)
    external fun pictures(h: Long, on: Boolean)
    external fun stage(h: Long, x: Double, y: Double, width: Double, height: Double)
    external fun place(h: Long, x: Double, y: Double, side: Double, ms: Double)
    external fun alive(h: Long, on: Boolean)
    external fun part(h: Long, part: Double, ms: Double)

    /** Faux, pour les deux : rien ne change, inutile de redessiner. */
    external fun lean(h: Long, x: Double, y: Double, now: Boolean): Boolean
    external fun pointer(h: Long, x: Double, y: Double): Boolean
    external fun beam(h: Long, share: Double, ms: Double)
    external fun open(h: Long)
    external fun videoReady(h: Long)
    external fun close(h: Long, x: Double, y: Double, side: Double)
    external fun pose(h: Long, beam: Double, opening: Double)
    external fun startup(h: Long, kind: Int, x0: Double, y0: Double, side0: Double, x1: Double, y1: Double, side1: Double)
}
