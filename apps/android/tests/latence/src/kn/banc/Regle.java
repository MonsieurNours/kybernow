package kn.banc;
/** La règle de l'app, compilée depuis `jni/src/pacing.rs` (regle.rs). */
class Regle { static { System.loadLibrary("regle"); } static native void ecran(long at, double period, boolean televiseur); static native boolean montrer(long now); }
