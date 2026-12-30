package com.eliaswen.hdmobile.android

import android.Manifest
import android.app.Activity
import android.app.PendingIntent
import android.content.Intent
import android.content.pm.PackageInfo
import android.content.pm.PackageInstaller
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.OpenableColumns
import android.provider.Settings
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File
import java.security.MessageDigest

@InvokeArg
class PackageArgs {
    lateinit var packageName: String
}

@InvokeArg
class PathArgs {
    lateinit var path: String
}

@InvokeArg
class UriArgs {
    lateinit var uri: String
}

@InvokeArg
class SessionArgs {
    var sessionId: Int = 0
}

@InvokeArg
class ServiceArgs {
    lateinit var channel: String
    lateinit var title: String
    lateinit var text: String
}

/**
 * Android APIs with no Rust or Tauri route. Each command only forwards to the
 * platform; the app's Rust code decides what to do with the results.
 */
@TauriPlugin
class HdAndroidPlugin(private val activity: Activity) : Plugin(activity) {

    @Command
    fun installedApk(invoke: Invoke) {
        val info = activity.applicationInfo
        val result = JSObject()
        if (info.splitSourceDirs.isNullOrEmpty()) {
            result.put("name", info.sourceDir)
        }
        invoke.resolve(result)
    }

    @Command
    fun supportedAbis(invoke: Invoke) {
        val abis = JSArray()
        Build.SUPPORTED_ABIS.forEach { abis.put(it) }
        invoke.resolve(JSObject().put("abis", abis))
    }

    @Command
    fun deviceInfo(invoke: Invoke) {
        val result = JSObject()
            .put("manufacturer", Build.MANUFACTURER ?: "")
            .put("brand", Build.BRAND ?: "")
            .put("sdkInt", Build.VERSION.SDK_INT)
        // HyperOS sets ro.mi.os.version.name; MIUI sets ro.miui.ui.version.name.
        val hyperOs = systemProperty("ro.mi.os.version.name")
        val miui = systemProperty("ro.miui.ui.version.name")
        when {
            !hyperOs.isNullOrEmpty() -> result.put("xiaomiOs", "HyperOS $hyperOs")
            !miui.isNullOrEmpty() -> result.put("xiaomiOs", "MIUI $miui")
        }
        defaultBrowser()?.let { result.put("defaultBrowser", it) }
        invoke.resolve(result)
    }

    /**
     * The package that opens web links without asking, or null when the user
     * has not picked one (Android then shows a chooser) or none is installed.
     */
    @Suppress("DEPRECATION")
    private fun defaultBrowser(): String? = try {
        val intent = Intent(Intent.ACTION_VIEW, Uri.parse("https://www.apkmirror.com/"))
            .addCategory(Intent.CATEGORY_BROWSABLE)
        val pm = activity.packageManager
        val info = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            pm.resolveActivity(intent, PackageManager.ResolveInfoFlags.of(PackageManager.MATCH_DEFAULT_ONLY.toLong()))
        } else {
            pm.resolveActivity(intent, PackageManager.MATCH_DEFAULT_ONLY)
        }
        // With no default, the match is the system's chooser ("android" or a resolver package).
        info?.activityInfo?.packageName?.takeUnless { it == "android" || it.contains("resolver") }
    } catch (_: Exception) {
        null
    }

    /** A read-only system property, or null. Apps may read these through the hidden API. */
    private fun systemProperty(name: String): String? = try {
        @Suppress("PrivateApi")
        val clazz = Class.forName("android.os.SystemProperties")
        clazz.getMethod("get", String::class.java).invoke(null, name) as? String
    } catch (_: Exception) {
        null
    }

    @Command
    fun packageInfo(invoke: Invoke) {
        val args = invoke.parseArgs(PackageArgs::class.java)
        val result = JSObject()
        val info = try {
            loadPackageInfo(args.packageName)
        } catch (_: PackageManager.NameNotFoundException) {
            null
        }
        if (info == null) {
            result.put("installed", false)
            invoke.resolve(result)
            return
        }
        val certificates = JSArray()
        signatures(info).forEach { certificates.put(sha256(it)) }
        result.put("installed", true)
        result.put("versionName", info.versionName)
        result.put("versionCode", versionCode(info))
        result.put("certificates", certificates)
        invoke.resolve(result)
    }

    /** The name a document provider gives a picked `content://` URI. */
    @Command
    fun displayName(invoke: Invoke) {
        val args = invoke.parseArgs(UriArgs::class.java)
        val result = JSObject()
        try {
            activity.contentResolver.query(
                Uri.parse(args.uri), arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null
            )?.use { cursor ->
                if (cursor.moveToFirst() && !cursor.isNull(0)) {
                    result.put("name", cursor.getString(0))
                }
            }
        } catch (_: Exception) {
            // No name: the app falls back to the URI.
        }
        invoke.resolve(result)
    }

    @Command
    fun canInstallPackages(invoke: Invoke) {
        val allowed = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            activity.packageManager.canRequestPackageInstalls()
        } else {
            // Before Android 8 the switch is the global "Unknown sources",
            // which an app cannot read; the installer asks if needed.
            true
        }
        invoke.resolve(JSObject().put("allowed", allowed))
    }

    @Command
    fun openInstallPermissionSettings(invoke: Invoke) {
        val intent = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            Intent(
                Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                Uri.parse("package:" + activity.packageName)
            )
        } else {
            Intent(Settings.ACTION_SECURITY_SETTINGS)
        }
        activity.startActivity(intent)
        invoke.resolve()
    }

    @Command
    fun beginInstall(invoke: Invoke) {
        val args = invoke.parseArgs(PathArgs::class.java)
        // Copying a large APK into the session must not block the main thread.
        Thread {
            try {
                val file = File(args.path)
                val installer = activity.packageManager.packageInstaller
                val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
                val sessionId = installer.createSession(params)
                var committed = false
                try {
                    InstallResultReceiver.setStatus(sessionId, "pending", null)
                    installer.openSession(sessionId).use { session ->
                        file.inputStream().use { input ->
                            session.openWrite("base.apk", 0, file.length()).use { output ->
                                input.copyTo(output, 1 shl 20)
                                session.fsync(output)
                            }
                        }
                        val intent = Intent(activity, InstallResultReceiver::class.java)
                            .setAction(InstallResultReceiver.ACTION)
                        var flags = PendingIntent.FLAG_UPDATE_CURRENT
                        // The system fills in the status extras, so it must be mutable.
                        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                            flags = flags or PendingIntent.FLAG_MUTABLE
                        }
                        val pending = PendingIntent.getBroadcast(activity, sessionId, intent, flags)
                        session.commit(pending.intentSender)
                        committed = true
                    }
                } finally {
                    // Closing a session doesn't discard its staged files. Don't
                    // mask the original failure if Android already removed it.
                    if (!committed) runCatching { installer.abandonSession(sessionId) }
                }
                invoke.resolve(JSObject().put("sessionId", sessionId))
            } catch (e: Exception) {
                invoke.reject(e.message ?: e.toString())
            }
        }.start()
    }

    @Command
    fun installStatus(invoke: Invoke) {
        val args = invoke.parseArgs(SessionArgs::class.java)
        val (state, message) = InstallResultReceiver.status(args.sessionId)
        val result = JSObject().put("state", state)
        if (message != null) result.put("message", message)
        invoke.resolve(result)
    }

    @Command
    fun requestUninstall(invoke: Invoke) {
        val args = invoke.parseArgs(PackageArgs::class.java)
        @Suppress("DEPRECATION")
        val intent = Intent(Intent.ACTION_UNINSTALL_PACKAGE, Uri.parse("package:" + args.packageName))
        activity.startActivity(intent)
        invoke.resolve()
    }

    @Command
    fun startService(invoke: Invoke) {
        val args = invoke.parseArgs(ServiceArgs::class.java)
        val intent = Intent(activity, ServerService::class.java)
            .putExtra(ServerService.EXTRA_CHANNEL, args.channel)
            .putExtra(ServerService.EXTRA_TITLE, args.title)
            .putExtra(ServerService.EXTRA_TEXT, args.text)
        try {
            ContextCompat.startForegroundService(activity, intent)
            invoke.resolve()
        } catch (e: Exception) {
            invoke.reject(e.message ?: e.toString())
        }
    }

    @Command
    fun stopService(invoke: Invoke) {
        activity.stopService(Intent(activity, ServerService::class.java))
        invoke.resolve()
    }

    @Command
    fun requestNotificationPermission(invoke: Invoke) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            ContextCompat.checkSelfPermission(activity, Manifest.permission.POST_NOTIFICATIONS) !=
            PackageManager.PERMISSION_GRANTED
        ) {
            ActivityCompat.requestPermissions(activity, arrayOf(Manifest.permission.POST_NOTIFICATIONS), 4711)
        }
        invoke.resolve()
    }

    @Command
    fun launchApp(invoke: Invoke) {
        val args = invoke.parseArgs(PackageArgs::class.java)
        val intent = activity.packageManager.getLaunchIntentForPackage(args.packageName)
        if (intent == null) {
            invoke.reject("The game is not installed.")
            return
        }
        try {
            activity.startActivity(intent)
            invoke.resolve()
        } catch (e: Exception) {
            invoke.reject(e.message ?: e.toString())
        }
    }

    @Command
    fun openUrl(invoke: Invoke) {
        val args = invoke.parseArgs(UriArgs::class.java)
        try {
            activity.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(args.uri)))
            invoke.resolve()
        } catch (e: Exception) {
            invoke.reject(e.message ?: e.toString())
        }
    }

    @Suppress("DEPRECATION")
    private fun loadPackageInfo(packageName: String): PackageInfo {
        val flags = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            PackageManager.GET_SIGNING_CERTIFICATES
        } else {
            PackageManager.GET_SIGNATURES
        }
        return activity.packageManager.getPackageInfo(packageName, flags)
    }

    @Suppress("DEPRECATION")
    private fun signatures(info: PackageInfo): List<ByteArray> {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            val signing = info.signingInfo ?: return emptyList()
            val signers = if (signing.hasMultipleSigners()) {
                signing.apkContentsSigners
            } else {
                signing.signingCertificateHistory
            }
            return signers?.map { it.toByteArray() } ?: emptyList()
        }
        return info.signatures?.map { it.toByteArray() } ?: emptyList()
    }

    @Suppress("DEPRECATION")
    private fun versionCode(info: PackageInfo): Long =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) info.longVersionCode else info.versionCode.toLong()

    private fun sha256(bytes: ByteArray): String =
        MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }
}
