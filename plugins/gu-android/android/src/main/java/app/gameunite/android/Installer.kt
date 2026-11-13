package app.gameunite.android

import android.app.PendingIntent
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.net.Uri
import android.os.Build
import android.provider.Settings
import java.io.File

/**
 * Installs an APK through Android's own installer: the system shows its confirmation and, for
 * GameUnite's update, replaces the installed app.
 *
 * Android 8+ requires the user to allow GameUnite to install unknown apps; when that is missing
 * [install] opens that setting and returns [NEEDS_PERMISSION] so the interface can explain.
 */
class Installer(private val context: Context) {
    fun canInstall(): Boolean =
        Build.VERSION.SDK_INT < Build.VERSION_CODES.O ||
            context.packageManager.canRequestPackageInstalls()

    fun openPermissionSettings() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
        try {
            context.startActivity(
                Intent(
                    Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                    Uri.parse("package:${context.packageName}")
                ).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            )
        } catch (_: ActivityNotFoundException) {
            // A TV box without that screen: the install attempt will tell the user.
        }
    }

    /** Null once the system installer took over, otherwise an error code. */
    fun install(apkPath: String): String? {
        val file = File(apkPath)
        if (!file.isFile) return MISSING_APK
        if (!canInstall()) {
            openPermissionSettings()
            return NEEDS_PERMISSION
        }
        return try {
            val manager = context.packageManager.packageInstaller
            val params = PackageInstaller.SessionParams(
                PackageInstaller.SessionParams.MODE_FULL_INSTALL
            )
            val sessionId = manager.createSession(params)
            manager.openSession(sessionId).use { session ->
                file.inputStream().use { input ->
                    session.openWrite("gameunite.apk", 0, file.length()).use { output ->
                        input.copyTo(output)
                        session.fsync(output)
                    }
                }
                val flags = PendingIntent.FLAG_UPDATE_CURRENT or
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                        PendingIntent.FLAG_MUTABLE
                    } else {
                        0
                    }
                // The system's installer owns the rest; this intent only carries the session id.
                val callback = PendingIntent.getBroadcast(
                    context,
                    sessionId,
                    Intent(ACTION_INSTALL_RESULT).setPackage(context.packageName),
                    flags
                )
                session.commit(callback.intentSender)
            }
            null
        } catch (e: Exception) {
            e.message ?: INSTALL_FAILED
        }
    }

    companion object {
        const val NEEDS_PERMISSION = "needs_permission"
        const val MISSING_APK = "missing_apk"
        const val INSTALL_FAILED = "install_failed"
        const val ACTION_INSTALL_RESULT = "app.gameunite.android.INSTALL_RESULT"
    }
}
