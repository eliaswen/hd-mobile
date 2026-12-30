package com.eliaswen.hdmobile

import android.app.backup.BackupAgentHelper
import android.app.backup.FullBackupDataOutput
import android.os.Build
import java.io.File

class MobileBackupAgent : BackupAgentHelper() {
    override fun onFullBackup(data: FullBackupDataOutput) {
        val cloudLimit = 25L shl 20
        val quota = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) data.quota else cloudLimit
        val transfer = Build.VERSION.SDK_INT >= Build.VERSION_CODES.P &&
            (data.transportFlags and FLAG_DEVICE_TO_DEVICE_TRANSFER) != 0
        // Reserve room for Android's manifest, tar headers and block padding.
        var remaining = (if (transfer) quota else minOf(quota, cloudLimit)) - 64 * 1024
        fun fits(file: File): Boolean {
            remaining -= 4096
            if (file.isFile) remaining -= file.length()
            return remaining >= 0
        }

        // Keep this list in sync with both backup rule files. Never send a
        // partial account tree or separate the keystore from its password.
        val keys = listOf("signing.p12", "signing.password", "server/dumps/server-key.bin")
            .map { File(filesDir, it) }.filter { it.isFile }
        if (!keys.all(::fits)) return
        val settings = File(filesDir, "settings.json")
        val includeSettings = settings.isFile && fits(settings)
        val accounts = File(filesDir, "server/data")
        if (remaining >= 0 && accounts.walkTopDown().all(::fits)) {
            super.onFullBackup(data)
        } else {
            keys.forEach { fullBackupFile(it, data) }
            if (includeSettings) fullBackupFile(settings, data)
        }
    }
}
