package app.gameunite.android

import android.app.PendingIntent
import android.content.ActivityNotFoundException
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.net.Uri
import android.os.Build
import android.provider.Settings
import java.io.File
import java.util.concurrent.ConcurrentHashMap

/**
 * Installs an APK through Android's own installer: the system shows its confirmation and, for
 * GameUnite's update or an emulator, asks before replacing or adding an app.
 *
 * Android 8+ requires the user to allow GameUnite to install unknown apps; when that is missing
 * [install] opens that setting and returns [NEEDS_PERMISSION] so the interface can explain.
 * The Play Store and F-Droid pages use the app's own URI first, then their web page.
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

    /** Opens the Play Store page, then its https page when no store app handles it. */
    fun openStore(packageName: String) {
        openFirst(playStoreUri(packageName), playStoreUrl(packageName))
    }

    /** Opens the F-Droid page, then its web page when the app is not installed. */
    fun openFdroid(packageName: String) {
        openFirst(fdroidUri(packageName), fdroidUrl(packageName))
    }

    /** Android's per-app "install unknown apps" screen, opened on GameUnite itself. */
    fun openUnknownSources() = openPermissionSettings()

    /** Null once the system installer took over, otherwise an error code. */
    fun install(apkPath: String): String? {
        val file = File(apkPath)
        if (!file.isFile) return MISSING_APK
        if (!canInstall()) {
            openPermissionSettings()
            return NEEDS_PERMISSION
        }
        val packageName = packageNameOf(file)
        results.remove(packageName)
        return try {
            val manager = context.packageManager.packageInstaller
            val params = PackageInstaller.SessionParams(
                PackageInstaller.SessionParams.MODE_FULL_INSTALL
            )
            params.setSize(file.length())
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
                // The system's installer owns the rest; this receiver only reports the result.
                val callback = PendingIntent.getBroadcast(
                    context,
                    sessionId,
                    Intent(context, InstallResultReceiver::class.java)
                        .setAction(ACTION_INSTALL_RESULT)
                        .putExtra(EXTRA_PACKAGE, packageName),
                    flags
                )
                session.commit(callback.intentSender)
            }
            null
        } catch (e: Exception) {
            e.message ?: INSTALL_FAILED
        }
    }

    private fun openFirst(uri: String, fallback: String) {
        val intent = Intent(Intent.ACTION_VIEW, Uri.parse(uri))
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        try {
            context.startActivity(intent)
        } catch (_: ActivityNotFoundException) {
            context.startActivity(
                Intent(Intent.ACTION_VIEW, Uri.parse(fallback))
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            )
        }
    }

    private fun packageNameOf(file: File): String =
        context.packageManager.getPackageArchiveInfo(file.absolutePath, 0)?.packageName ?: ""

    companion object {
        const val NEEDS_PERMISSION = "needs_permission"
        const val MISSING_APK = "missing_apk"
        const val INSTALL_FAILED = "install_failed"
        const val ACTION_INSTALL_RESULT = "app.gameunite.android.INSTALL_RESULT"
        const val EXTRA_PACKAGE = "package"

        /** The last answer for each package, until its next install. */
        val results = ConcurrentHashMap<String, String>()

        fun playStoreUri(packageName: String): String = "market://details?id=$packageName"

        fun playStoreUrl(packageName: String): String =
            "https://play.google.com/store/apps/details?id=$packageName"

        fun fdroidUri(packageName: String): String = "fdroid.app://details?id=$packageName"

        fun fdroidUrl(packageName: String): String =
            "https://f-droid.org/packages/$packageName/"
    }
}

/**
 * Receives the [PackageInstaller] result and emits `android-install-result` with the package
 * and the status (`pendingUserAction`, `installed` or `failed`).
 */
class InstallResultReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val status = intent.getIntExtra(
            PackageInstaller.EXTRA_STATUS,
            PackageInstaller.STATUS_FAILURE
        )
        val packageName = intent.getStringExtra(Installer.EXTRA_PACKAGE) ?: ""
        when (status) {
            PackageInstaller.STATUS_PENDING_USER_ACTION -> {
                @Suppress("DEPRECATION")
                val confirmation = intent.getParcelableExtra<Intent>(Intent.EXTRA_INTENT)
                if (confirmation != null) {
                    confirmation.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                    context.startActivity(confirmation)
                }
                emit(packageName, "pendingUserAction")
            }
            PackageInstaller.STATUS_SUCCESS -> {
                Installer.results[packageName] = "installed"
                emit(packageName, "installed")
            }
            PackageInstaller.STATUS_FAILURE_ABORTED -> {
                Installer.results[packageName] = "declined"
                emit(packageName, "failed")
            }
            else -> {
                val message = intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)
                Installer.results[packageName] = "failed: ${message ?: status}"
                emit(packageName, "failed")
            }
        }
    }

    private fun emit(packageName: String, status: String) {
        GuAndroidPlugin.instance?.emitInstallResult(packageName, status)
    }
}
