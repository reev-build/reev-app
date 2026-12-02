package dev.reev.smoke

object ReevNative {
    init { System.loadLibrary("reev_android_smoke") }
    /** Runs every data-layer check inside [dir]; returns the JSON report. */
    external fun runSmoke(dir: String): String
}
