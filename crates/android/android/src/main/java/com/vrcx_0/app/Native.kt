package com.vrcx_0.app

import android.content.Context

/** The Rust side of the app, `libmirrordweller_android.so`, built from `crates/android`. */
object Native {
    const val LIBRARY = "mirrordweller_android"

    init {
        System.loadLibrary(LIBRARY)
    }

    /**
     * Hands over the application and its private folder, before Rune's view starts the app. Later
     * calls in the same process do nothing.
     */
    @JvmStatic
    external fun initialize(context: Context, filesDir: String)
}
