package app.gameunite.android

import android.Manifest
import android.app.AppOpsManager
import android.content.Context
import android.content.pm.PackageInfo
import android.content.pm.PackageManager
import android.os.Build

/** What another app can open, read from what Android tells everyone about it. */
object AppAccess {
    data class View(val readsFiles: Boolean, val cores: List<String>?)

    fun of(context: Context, info: PackageInfo): View {
        val asked = info.requestedPermissions?.toSet() ?: emptySet()
        val app = info.applicationInfo
        val all = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            Manifest.permission.MANAGE_EXTERNAL_STORAGE in asked && app != null &&
                managesFiles(context, app.uid, info.packageName)
        } else {
            false
        }
        val read = context.packageManager.checkPermission(
            Manifest.permission.READ_EXTERNAL_STORAGE,
            info.packageName
        ) == PackageManager.PERMISSION_GRANTED
        return View(
            all || readsWithPermission(app?.targetSdkVersion ?: 0, Build.VERSION.SDK_INT, read),
            cores(asked, info.splitNames?.toList() ?: emptyList())
        )
    }

    /** From Android 11 on, the old permission only opens images, music and videos, unless the
     * app was made for an older Android. */
    fun readsWithPermission(targetSdk: Int, sdk: Int, granted: Boolean): Boolean =
        granted && (sdk < Build.VERSION_CODES.R || targetSdk < Build.VERSION_CODES.R)

    /**
     * RetroArch from the Play Store asks for no storage permission and installs each core as
     * `core_<name>` (its libraries as `core_<name>.config.arm64_v8a`). Other versions: `null`.
     */
    fun cores(asked: Set<String>, splits: List<String>): List<String>? {
        val names = splits.filter { it.startsWith("core_") }
            .map { it.removePrefix("core_").substringBefore('.') }
            .distinct()
        val playStore = names.isNotEmpty() ||
            (splits.isNotEmpty() && Manifest.permission.READ_EXTERNAL_STORAGE !in asked)
        return if (playStore) names else null
    }

    private fun managesFiles(context: Context, uid: Int, packageName: String): Boolean = try {
        val ops = context.getSystemService(Context.APP_OPS_SERVICE) as AppOpsManager
        ops.unsafeCheckOpNoThrow("android:manage_external_storage", uid, packageName) ==
            AppOpsManager.MODE_ALLOWED
    } catch (_: Exception) {
        // Android does not answer about this app: the folder is handed over instead.
        false
    }
}
