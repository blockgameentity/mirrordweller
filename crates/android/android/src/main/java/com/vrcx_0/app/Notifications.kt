package com.vrcx_0.app

import android.Manifest
import android.app.Activity
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import java.util.concurrent.atomic.AtomicInteger

/** Notifications, which Rust shows through [show] (`crates/android/src/lib.rs`). */
object Notifications {
    private const val CHANNEL = "vrchat"
    private const val ASKED = "asked-for-notifications"

    /** Older ones make room, as a phone keeps only so many of one app. */
    private const val KEEP = 20
    private val next = AtomicInteger()

    /** Shows a notification that opens the app. False when they are switched off. Any thread. */
    @JvmStatic
    fun show(context: Context, title: String, body: String): Boolean {
        val manager = context.getSystemService(NotificationManager::class.java) ?: return false
        // Also false without Android 13's permission.
        if (!manager.areNotificationsEnabled()) return false
        manager.createNotificationChannel(
            NotificationChannel(
                CHANNEL,
                context.getString(name(context, "channel_vrchat", "string")),
                NotificationManager.IMPORTANCE_DEFAULT,
            ),
        )
        val open = PendingIntent.getActivity(
            context,
            0,
            Intent(context, MainActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val notification = Notification.Builder(context, CHANNEL)
            .setSmallIcon(name(context, "ic_stat_notify", "drawable"))
            .setContentTitle(title)
            .setContentText(body)
            .setStyle(Notification.BigTextStyle().bigText(body))
            .setContentIntent(open)
            .setAutoCancel(true)
            .build()
        manager.notify(next.getAndIncrement() % KEEP, notification)
        return true
    }

    /** Android 13 asks before an app may notify. Once: a "no" stays a "no". */
    fun askOnce(activity: Activity) {
        if (Build.VERSION.SDK_INT < 33) return
        val asked = activity.getPreferences(Context.MODE_PRIVATE)
        val permission = Manifest.permission.POST_NOTIFICATIONS
        if (asked.getBoolean(ASKED, false) ||
            activity.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED
        ) {
            return
        }
        asked.edit().putBoolean(ASKED, true).apply()
        activity.requestPermissions(arrayOf(permission), 0)
    }

    /** By name: the APK is linked without a generated `R` class. */
    private fun name(context: Context, name: String, kind: String): Int =
        context.resources.getIdentifier(name, kind, context.packageName)
}
