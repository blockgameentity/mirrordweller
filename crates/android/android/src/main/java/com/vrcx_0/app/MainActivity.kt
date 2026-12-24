package com.vrcx_0.app

import android.os.Bundle
import dev.rune.RuneActivity
import java.io.File

/** The app's only activity: Rune's full-screen view, with the Rust side set up before it. */
class MainActivity : RuneActivity() {
    override fun nativeLibraryName(): String = Native.LIBRARY

    override fun onCreate(savedInstanceState: Bundle?) {
        unpackLicences()
        Native.initialize(applicationContext, filesDir.absolutePath)
        super.onCreate(savedInstanceState)
        Notifications.askOnce(this)
    }

    /** The About page reads the licences from the private folder; they come in the APK. */
    private fun unpackLicences() {
        val folder = File(filesDir, "licenses")
        val stamp = File(folder, "installed")
        val installed = packageManager.getPackageInfo(packageName, 0).lastUpdateTime.toString()
        if (stamp.exists() && stamp.readText() == installed) return
        folder.mkdirs()
        assets.open("licenses/third-party-licenses.json").use { from ->
            File(folder, "third-party-licenses.json").outputStream().use(from::copyTo)
        }
        stamp.writeText(installed)
    }
}
