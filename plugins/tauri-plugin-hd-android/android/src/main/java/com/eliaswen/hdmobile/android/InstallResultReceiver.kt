package com.eliaswen.hdmobile.android

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.os.Build

/**
 * Receives `PackageInstaller` session results and keeps the latest state per
 * session for the app to poll. Asking the user to confirm is part of the
 * platform flow, so it is started from here.
 */
class InstallResultReceiver : BroadcastReceiver() {
    companion object {
        const val ACTION = "com.eliaswen.hdmobile.android.INSTALL_RESULT"
        private val statuses = HashMap<Int, Pair<String, String?>>()

        @Synchronized
        fun setStatus(sessionId: Int, state: String, message: String?) {
            statuses[sessionId] = Pair(state, message)
        }

        @Synchronized
        fun status(sessionId: Int): Pair<String, String?> =
            statuses[sessionId] ?: Pair("failure", "unknown install session")
    }

    override fun onReceive(context: Context, intent: Intent) {
        val sessionId = intent.getIntExtra(PackageInstaller.EXTRA_SESSION_ID, -1)
        val message = intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)
        when (val status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)) {
            PackageInstaller.STATUS_PENDING_USER_ACTION -> {
                val confirm: Intent? = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    intent.getParcelableExtra(Intent.EXTRA_INTENT, Intent::class.java)
                } else {
                    @Suppress("DEPRECATION")
                    intent.getParcelableExtra(Intent.EXTRA_INTENT)
                }
                if (confirm == null) {
                    setStatus(sessionId, "failure", "the system gave no confirmation screen")
                } else {
                    confirm.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                    context.startActivity(confirm)
                }
            }
            PackageInstaller.STATUS_SUCCESS -> setStatus(sessionId, "success", message)
            PackageInstaller.STATUS_FAILURE_ABORTED -> setStatus(sessionId, "aborted", message)
            else -> setStatus(sessionId, "failure", message ?: "status $status")
        }
    }
}
