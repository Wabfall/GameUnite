package app.gameunite.android

import android.app.Activity
import android.app.AppOpsManager
import android.app.usage.UsageEvents
import android.app.usage.UsageStatsManager
import android.content.ActivityNotFoundException
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.ActivityInfo
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.hardware.input.InputManager
import android.graphics.Bitmap
import android.graphics.Canvas
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.Process
import android.provider.DocumentsContract
import android.provider.Settings
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.Window
import android.webkit.WebView
import androidx.activity.result.ActivityResult
import androidx.appcompat.app.AppCompatActivity
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.lang.ref.WeakReference
import org.json.JSONObject

/** `Manifest.permission.ACCESS_LOCAL_NETWORK`, Android 17. */
private const val LOCAL_NETWORK = "android.permission.ACCESS_LOCAL_NETWORK"

/**
 * Pad and remote input for GameUnite on Android.
 *
 * [MainActivity] forwards `KeyEvent`s and `MotionEvent`s of gamepads, D-pads and joysticks here;
 * the plugin emits the desktop `nav` event names (a JSON string, as `gu_input` does), with the
 * desktop repeat timing for held directions. `padInfo` lists the connected input devices for the
 * glyph rules.
 */
@TauriPlugin(
    permissions = [Permission(strings = [LOCAL_NETWORK], alias = "localNetwork")]
)
class GuAndroidPlugin(private val activity: Activity) : Plugin(activity) {
    private var webView: WebView? = null
    private val main = Handler(Looper.getMainLooper())
    private val repeatRunnables = mutableMapOf<String, Runnable>()
    private val heldByKey = mutableSetOf<String>()
    private val heldByStick = mutableSetOf<String>()
    private var lastPadId = -1
    private val secrets by lazy { KeystoreSecrets(activity.applicationContext) }
    private val installer by lazy { Installer(activity.applicationContext) }

    private val deviceListener = object : InputManager.InputDeviceListener {
        override fun onInputDeviceAdded(deviceId: Int) {
            InputDevice.getDevice(deviceId)?.let { if (isPad(it)) padChanged(it, true) }
        }

        override fun onInputDeviceRemoved(deviceId: Int) {
            // Only the pad going away changes the glyphs (not a keyboard or a stylus).
            if (deviceId != lastPadId) return
            lastPadId = -1
            padChanged(null, false)
        }

        override fun onInputDeviceChanged(deviceId: Int) {
            InputDevice.getDevice(deviceId)?.let { if (isPad(it)) padChanged(it, true) }
        }
    }

    companion object {
        /** `UsageEvents.Event.ACTIVITY_STOPPED`, absent from older compile SDK constants. */
        private const val EVENT_ACTIVITY_STOPPED = 23

        /** Set in [load]; [MainActivity] is created before Tauri loads the plugin. */
        @Volatile
        var instance: GuAndroidPlugin? = null
            private set

        /** A real pad, for the glyphs and the pad list (not a touchpad, keyboard or stylus). */
        fun isPad(device: InputDevice): Boolean = PadEvents.isPadSource(device.sources, device.isVirtual)

        /** Events to read as navigation: gamepads, D-pads (TV remotes) and joysticks; keyboard
         * text fields stay untouched. */
        fun isPadSource(source: Int): Boolean =
            source and (
                InputDevice.SOURCE_GAMEPAD or
                    InputDevice.SOURCE_DPAD or
                    InputDevice.SOURCE_JOYSTICK
                ) != 0

        /** The activity on screen. Android makes a new one without ending the app (system font,
         * navigation mode, wallpaper colours), and the plugin keeps the one it was loaded with. */
        @Volatile
        private var onScreen = WeakReference<Activity>(null)

        /** Android's navigation bar as the interface last asked for it: hidden until then. */
        @Volatile
        private var navigationShown = false

        /** Called by `MainActivity.onCreate`: a new window gets the bars of the one before. */
        fun attach(activity: Activity) {
            onScreen = WeakReference(activity)
            showBars(activity.window, navigationShown)
        }

        /** The status bar is never shown; a swipe brings a hidden bar back for a moment. */
        private fun showBars(window: Window, navigation: Boolean) {
            WindowCompat.getInsetsController(window, window.decorView).apply {
                systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
                hide(WindowInsetsCompat.Type.statusBars())
                if (navigation) {
                    show(WindowInsetsCompat.Type.navigationBars())
                } else {
                    hide(WindowInsetsCompat.Type.navigationBars())
                }
            }
        }

        /** Called by `MainActivity.dispatchKeyEvent`. */
        fun handleKey(event: KeyEvent) {
            instance?.onKey(event)
        }

        /** Called by `MainActivity`'s back callback. */
        fun handleSystemBack() {
            instance?.handleSystemBack()
        }

        /** Called by `MainActivity.dispatchGenericMotionEvent`. */
        fun handleMotion(event: MotionEvent) {
            instance?.onMotion(event)
        }
    }

    override fun load(webView: WebView) {
        super.load(webView)
        this.webView = webView
        instance = this
        val manager = activity.getSystemService(Context.INPUT_SERVICE) as? InputManager
        manager?.registerInputDeviceListener(deviceListener, null)
        val first = InputDevice.getDeviceIds().toList()
            .mapNotNull { InputDevice.getDevice(it) }
            .firstOrNull { isPad(it) }
        if (first != null) padChanged(first, true)
    }

    /** For every command that waits for Android or a file: see [Background]. */
    private fun inBackground(invoke: Invoke, ask: () -> Unit) =
        Background.run({ invoke.reject(it ?: "Android did not answer") }, ask)

    /** The app's private files folder: the Rust side builds `AppPaths::in_dir` from it. */
    @Command
    fun filesDir(invoke: Invoke) {
        invoke.resolveObject(activity.filesDir.absolutePath)
    }

    /** `auto` follows the sensor and the system lock; games keep their own orientation. */
    @Command
    fun setOrientation(invoke: Invoke) {
        val mode = invoke.getArgs().getString("mode") ?: "auto"
        val shown = onScreen.get() ?: activity
        shown.requestedOrientation = when (mode) {
            "landscape" -> ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
            "portrait" -> ActivityInfo.SCREEN_ORIENTATION_SENSOR_PORTRAIT
            else -> ActivityInfo.SCREEN_ORIENTATION_FULL_USER
        }
        invoke.resolve()
    }

    /** With a pad or in a game: full screen. With the fingers: Android's Back stays at hand. */
    @Command
    fun setImmersive(invoke: Invoke) {
        navigationShown = !invoke.getArgs().getBoolean("on")
        val shown = onScreen.get() ?: activity
        shown.runOnUiThread { showBars(shown.window, navigationShown) }
        invoke.resolve()
    }

    /** Enables or disables the home-screen alias, then lets Android ask which home app to use. */
    @Command
    fun setHomeApp(invoke: Invoke) {
        val on = invoke.getArgs().getBoolean("on")
        val component = ComponentName(activity.packageName, "app.gameunite.HomeAlias")
        val state = if (on) {
            PackageManager.COMPONENT_ENABLED_STATE_ENABLED
        } else {
            PackageManager.COMPONENT_ENABLED_STATE_DISABLED
        }
        activity.packageManager.setComponentEnabledSetting(
            component,
            state,
            PackageManager.DONT_KILL_APP
        )
        activity.startActivity(Intent(Settings.ACTION_HOME_SETTINGS))
        invoke.resolve()
    }

    @Command
    fun secretSet(invoke: Invoke) {
        val args = invoke.getArgs()
        if (secrets.set(args.getString("entry"), args.getString("value"))) {
            invoke.resolve()
        } else {
            invoke.reject("the Keystore refused the entry")
        }
    }

    @Command
    fun secretGet(invoke: Invoke) {
        invoke.resolveObject(mapOf("value" to secrets.get(invoke.getArgs().getString("entry"))))
    }

    @Command
    fun secretDelete(invoke: Invoke) {
        if (secrets.delete(invoke.getArgs().getString("entry"))) {
            invoke.resolve()
        } else {
            invoke.reject("the Keystore refused the deletion")
        }
    }

    /** Hands an APK (GameUnite's update, an emulator) to the system installer. */
    @Command
    fun installApk(invoke: Invoke) {
        val path = invoke.getArgs().getString("path")
        if (path.isNullOrEmpty()) {
            invoke.reject(Installer.MISSING_APK)
            return
        }
        val error = installer.install(path)
        if (error == null) {
            invoke.resolve()
        } else {
            invoke.reject(error)
        }
    }

    /** Name, vendor and product ids of the connected pads: nothing personal. */
    @Command
    fun padInfo(invoke: Invoke) {
        val devices = InputDevice.getDeviceIds().toList().mapNotNull { id: Int ->
            val device = InputDevice.getDevice(id) ?: return@mapNotNull null
            if (!isPad(device)) return@mapNotNull null
            mapOf(
                "name" to device.name,
                "vendorId" to device.vendorId,
                "productId" to device.productId
            )
        }
        invoke.resolveObject(devices)
    }

    /** Starts an emulator with the Rust `IntentSpec`: component, action, data, extras, flags. */
    @Command
    fun launchIntent(invoke: Invoke) {
        try {
            val args = invoke.getArgs()
            val packageName = args.getString("package")
            val activityName = optString(args, "activity")
            val intent: Intent
            if (activityName == null && optString(args, "action") == null && optString(args, "data") == null) {
                // A bare package: start its own launch activity (phone, then Android TV).
                val pm = activity.packageManager
                intent = pm.getLaunchIntentForPackage(packageName)
                    ?: pm.getLeanbackLaunchIntentForPackage(packageName)
                    ?: run {
                        invoke.reject("no launch activity in $packageName")
                        return
                    }
            } else {
                intent = Intent()
                if (activityName != null) {
                    intent.component = ComponentName(packageName, activityName)
                } else {
                    intent.setPackage(packageName)
                }
            }
            optString(args, "action")?.let { intent.action = it }
            optString(args, "category")?.let { intent.addCategory(it) }
            val mime = optString(args, "mime")
            val data = optString(args, "data")
            when {
                data != null && mime != null -> intent.setDataAndType(Uri.parse(data), mime)
                data != null -> intent.data = Uri.parse(data)
                mime != null -> intent.type = mime
            }
            args.optJSONObject("extras")?.let { extras ->
                for (key in extras.keys()) putExtra(intent, key, extras.getJSONObject(key))
            }
            args.optJSONArray("flags")?.let { flags ->
                for (i in 0 until flags.length()) {
                    when (flags.getString(i)) {
                        "clearTask" -> intent.addFlags(Intent.FLAG_ACTIVITY_CLEAR_TASK)
                        "clearTop" -> intent.addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP)
                        "noHistory" -> intent.addFlags(Intent.FLAG_ACTIVITY_NO_HISTORY)
                    }
                }
            }
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            if (args.optBoolean("grantRead", false)) {
                intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                grantDocuments(intent, packageName, data, args.optJSONObject("extras"))
            }
            activity.startActivity(intent)
            invoke.resolve()
        } catch (e: android.content.ActivityNotFoundException) {
            invoke.reject(e.message ?: "no emulator activity handles this intent")
        } catch (e: SecurityException) {
            invoke.reject(e.message ?: "the emulator refused this intent")
        }
    }

    /** Foreground time of `package` between two epoch seconds, in milliseconds. */
    @Command
    fun usageTime(invoke: Invoke) = inBackground(invoke) {
        val args = invoke.getArgs()
        val packageName = args.getString("package")
        val from = args.getLong("from") * 1000L
        val to = args.getLong("to") * 1000L
        val ops = activity.getSystemService(Context.APP_OPS_SERVICE) as? AppOpsManager
        @Suppress("DEPRECATION")
        val mode = ops?.checkOpNoThrow(
            AppOpsManager.OPSTR_GET_USAGE_STATS,
            Process.myUid(),
            activity.packageName
        )
        if (mode != AppOpsManager.MODE_ALLOWED) {
            invoke.reject("usage access is not granted to GameUnite")
            return@inBackground
        }
        val manager = activity.getSystemService(Context.USAGE_STATS_SERVICE) as? UsageStatsManager
        if (manager == null) {
            invoke.reject("usage access is not available on this device")
            return@inBackground
        }
        val events = manager.queryEvents(from, to)
        val event = UsageEvents.Event()
        var resumedAt: Long? = null
        var total = 0L
        var seen = false
        while (events.hasNextEvent()) {
            events.getNextEvent(event)
            if (event.packageName != packageName) continue
            when (event.eventType) {
                UsageEvents.Event.MOVE_TO_FOREGROUND -> {
                    seen = true
                    if (resumedAt == null) resumedAt = event.timeStamp
                }
                UsageEvents.Event.MOVE_TO_BACKGROUND, EVENT_ACTIVITY_STOPPED -> {
                    val start = resumedAt ?: continue
                    total += maxOf(0L, event.timeStamp - start)
                    resumedAt = null
                }
            }
        }
        resumedAt?.let { total += maxOf(0L, to - it) }
        invoke.resolveObject(mapOf("ms" to if (seen) total else null))
    }

    /** Installed package names, limited to the manifest's `<queries>` on Android 11+. */
    @Command
    fun packages(invoke: Invoke) = inBackground(invoke) {
        val names = activity.packageManager.getInstalledPackages(0)
            .map { it.packageName }
            .distinct()
        invoke.resolveObject(names)
    }

    /**
     * Android 17 and later hide the local network (the player's PC) until the player allows it.
     * `ask`: shows Android's question; never twice in a run, Android would refuse by itself.
     */
    @Command
    fun localNetwork(invoke: Invoke) {
        if (localNetworkAllowed() || askedLocalNetwork || !invoke.getArgs().optBoolean("ask")) {
            invoke.resolveObject(localNetworkAllowed())
            return
        }
        askedLocalNetwork = true
        requestPermissionForAlias("localNetwork", invoke, "localNetworkResult")
    }

    @PermissionCallback
    @Suppress("unused")
    fun localNetworkResult(invoke: Invoke) {
        invoke.resolveObject(localNetworkAllowed())
    }

    private var askedLocalNetwork = false

    private fun localNetworkAllowed(): Boolean = Build.VERSION.SDK_INT < 37 ||
        activity.checkSelfPermission(LOCAL_NETWORK) == PackageManager.PERMISSION_GRANTED

    /** The name its owner gave the device, else its model: what a paired PC lists. */
    @Command
    fun deviceName(invoke: Invoke) {
        val given = android.provider.Settings.Global.getString(
            activity.contentResolver,
            android.provider.Settings.Global.DEVICE_NAME
        )
        invoke.resolveObject(given?.takeIf { it.isNotBlank() } ?: Build.MODEL)
    }

    /** The router of the network this device has the address `source` on, and whether it is a VPN. */
    @Command
    fun network(invoke: Invoke) {
        invoke.resolveObject(Networks.around(activity, invoke.getArgs().optString("source")))
    }

    /** The screen in its natural resolution, held in landscape as games are. */
    @Command
    fun display(invoke: Invoke) {
        val display = (activity.getSystemService(android.content.Context.DISPLAY_SERVICE)
            as android.hardware.display.DisplayManager)
            .getDisplay(android.view.Display.DEFAULT_DISPLAY)
        if (display == null) {
            invoke.reject("no display")
            return
        }
        val modes = display.supportedModes
        val hz = modes.maxOf { it.refreshRate }
        val mode = display.mode
        invoke.resolveObject(
            mapOf(
                "width" to maxOf(mode.physicalWidth, mode.physicalHeight),
                "height" to minOf(mode.physicalWidth, mode.physicalHeight),
                "hz" to Math.round(hz)
            )
        )
    }

    /** GameUnite's page in Android's settings, for a permission refused for good. */
    @Command
    fun openAppSettings(invoke: Invoke) {
        try {
            activity.startActivity(
                Intent(
                    Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                    Uri.parse("package:" + activity.packageName)
                )
            )
            invoke.resolve()
        } catch (e: ActivityNotFoundException) {
            invoke.reject(e.message ?: "Android refused to open its settings")
        }
    }

    /** Whether an app opens files by path, and the RetroArch cores its Play version ships. */
    @Command
    fun appAccess(invoke: Invoke) = inBackground(invoke) {
        val name = invoke.getArgs().getString("package") ?: ""
        try {
            val info = activity.packageManager.getPackageInfo(name, PackageManager.GET_PERMISSIONS)
            val access = AppAccess.of(activity, info)
            // A map: the release build renames the fields of a class, and Rust reads their names.
            val app = info.applicationInfo
            invoke.resolveObject(
                mapOf(
                    "readsFiles" to access.readsFiles,
                    "cores" to coresOf(name, access.cores),
                    // `…/lib/arm64`: the processor this app runs as, so do its cores.
                    "library" to app?.nativeLibraryDir?.substringAfterLast('/')
                )
            )
        } catch (e: PackageManager.NameNotFoundException) {
            invoke.reject("$name is not installed")
        }
    }

    /** The cores in the folder the player allowed, with the ones Android lists. */
    private fun coresOf(name: String, listed: List<String>?): List<String>? {
        val tree = AppFolder.allowed(activity.contentResolver, name) ?: return listed
        return try {
            (AppFolder.cores(activity.contentResolver, tree) + listed.orEmpty()).distinct()
        } catch (e: Exception) {
            // Uninstalled then installed again: the permission is there, the folder is not.
            listed
        }
    }

    /** Whether the player already allowed the private folder of an emulator. */
    @Command
    fun appFolderAllowed(invoke: Invoke) = inBackground(invoke) {
        val name = invoke.getArgs().getString("package") ?: ""
        val allowed = AppFolder.allowed(activity.contentResolver, name)?.let {
            runCatching { AppFolder.cores(activity.contentResolver, it) }.isSuccess
        } ?: false
        invoke.resolveObject(mapOf("allowed" to allowed))
    }

    /** Android's question for the private folder of an emulator, opened on that very folder. */
    @Command
    fun allowAppFolder(invoke: Invoke) {
        val name = invoke.getArgs().getString("package") ?: ""
        val dataDir = try {
            activity.packageManager.getApplicationInfo(name, 0).dataDir
        } catch (e: PackageManager.NameNotFoundException) {
            invoke.reject("$name is not installed")
            return
        }
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).apply {
            addFlags(
                Intent.FLAG_GRANT_READ_URI_PERMISSION or
                    Intent.FLAG_GRANT_WRITE_URI_PERMISSION or
                    Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION or
                    Intent.FLAG_GRANT_PREFIX_URI_PERMISSION
            )
            putExtra(DocumentsContract.EXTRA_INITIAL_URI, AppFolder.rootUri(name, dataDir))
        }
        startActivityForResult(invoke, intent, "allowAppFolderResult")
    }

    @ActivityCallback
    @Suppress("unused")
    fun allowAppFolderResult(invoke: Invoke, result: ActivityResult) {
        val name = invoke.getArgs().getString("package") ?: ""
        val uri = result.data?.data
        if (result.resultCode != Activity.RESULT_OK || uri == null) {
            invoke.reject("no folder chosen")
            return
        }
        try {
            val tree = DocumentsContract.getTreeDocumentId(uri)
            if (!AppFolder.isWhole(uri.authority, tree, name)) {
                invoke.reject("not the folder of $name")
                return
            }
            activity.contentResolver.takePersistableUriPermission(
                uri,
                Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
            )
            invoke.resolve()
        } catch (e: Exception) {
            invoke.reject(e.message ?: "the folder permission was refused")
        }
    }

    /** Copies a file of GameUnite into the private folder of an emulator. */
    @Command
    fun putAppFile(invoke: Invoke) = inBackground(invoke) {
        val args = invoke.getArgs()
        val name = args.getString("package") ?: ""
        val tree = AppFolder.allowed(activity.contentResolver, name)
        if (tree == null) {
            invoke.reject("the folder of $name is not allowed")
            return@inBackground
        }
        AppFolder.put(
            activity.contentResolver,
            tree,
            args.getString("folder") ?: "",
            args.getString("name") ?: "",
            java.io.File(args.getString("path") ?: "")
        )
        invoke.resolve()
    }

    /** Launchable apps (phone and Android TV launchers), one entry per package. */
    @Command
    fun apps(invoke: Invoke) = inBackground(invoke) {
        try {
            val pm = activity.packageManager
            val found = mutableListOf<Apps.Candidate>()
            for ((category, launcher) in listOf(
                Intent.CATEGORY_LAUNCHER to true,
                Intent.CATEGORY_LEANBACK_LAUNCHER to false
            )) {
                val query = Intent(Intent.ACTION_MAIN).addCategory(category)
                for (info in pm.queryIntentActivities(query, 0)) {
                    val ai = info.activityInfo ?: continue
                    val app = ai.applicationInfo ?: continue
                    val updated = try {
                        pm.getPackageInfo(ai.packageName, 0).lastUpdateTime / 1000
                    } catch (e: PackageManager.NameNotFoundException) {
                        0L
                    }
                    found.add(
                        Apps.Candidate(
                            packageName = ai.packageName,
                            activity = ai.name,
                            label = info.loadLabel(pm).toString(),
                            isGame = Apps.isGame(Build.VERSION.SDK_INT, app.category, app.flags),
                            updatedAt = updated,
                            launcher = launcher
                        )
                    )
                }
            }
            val list = org.json.JSONArray()
            for (c in Apps.dedupe(found)) {
                list.put(
                    JSONObject()
                        .put("package", c.packageName)
                        .put("activity", c.activity)
                        .put("label", c.label)
                        .put("isGame", c.isGame)
                        .put("updatedAt", c.updatedAt)
                )
            }
            invoke.resolveObject(list)
        } catch (e: Exception) {
            invoke.reject(e.message ?: "cannot list the installed apps")
        }
    }

    /** Writes the icon (256 px) and, when the app has one, its TV banner as PNG files. */
    @Command
    fun appIcon(invoke: Invoke) = inBackground(invoke) {
        try {
            val args = invoke.getArgs()
            val packageName = args.getString("package")
            val pm = activity.packageManager
            val info = pm.getApplicationInfo(packageName, 0)
            val icon = writePng(info.loadIcon(pm), 256, 256, java.io.File(args.getString("icon")))
            val bannerDrawable = info.loadBanner(pm)
            val banner = bannerDrawable != null && writePng(
                bannerDrawable,
                bannerDrawable.intrinsicWidth.takeIf { it > 0 } ?: 320,
                bannerDrawable.intrinsicHeight.takeIf { it > 0 } ?: 180,
                java.io.File(args.getString("banner"))
            )
            invoke.resolveObject(mapOf("icon" to icon, "banner" to banner))
        } catch (e: Exception) {
            invoke.reject(e.message ?: "cannot export the app icon")
        }
    }

    private fun writePng(drawable: android.graphics.drawable.Drawable, w: Int, h: Int, file: java.io.File): Boolean {
        val bitmap = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        drawable.setBounds(0, 0, w, h)
        drawable.draw(Canvas(bitmap))
        file.parentFile?.mkdirs()
        file.outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
        bitmap.recycle()
        return true
    }

    /**
     * Opens the system folder picker. `ACTION_OPEN_DOCUMENT_TREE` answers through
     * `onActivityResult`, hence [pickFolderResult] rather than a synchronous resolve.
     */
    @Command
    fun pickFolder(invoke: Invoke) {
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).apply {
            addFlags(
                Intent.FLAG_GRANT_READ_URI_PERMISSION or
                    Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION or
                    Intent.FLAG_GRANT_PREFIX_URI_PERMISSION
            )
        }
        startActivityForResult(invoke, intent, "pickFolderResult")
    }

    @ActivityCallback
    @Suppress("unused")
    fun pickFolderResult(invoke: Invoke, result: ActivityResult) {
        val uri = result.data?.data
        if (result.resultCode != Activity.RESULT_OK || uri == null) {
            invoke.reject("no folder chosen")
            return
        }
        try {
            activity.contentResolver.takePersistableUriPermission(
                uri,
                Intent.FLAG_GRANT_READ_URI_PERMISSION
            )
        } catch (e: SecurityException) {
            invoke.reject(e.message ?: "the folder permission was refused")
            return
        }
        // Never let a provider's odd URI crash the app (it closed after the folder was picked).
        try {
            invoke.resolveObject(
                mapOf("tree" to uri.toString(), "path" to Saf.displayPath(uri))
            )
        } catch (e: Exception) {
            invoke.reject(e.message ?: "cannot read the chosen folder")
        }
    }

    /** Direct children of a document in a picked tree (name, document URI, size, date). */
    @Command
    fun listTree(invoke: Invoke) = inBackground(invoke) {
        val args = invoke.getArgs()
        try {
            val tree = Uri.parse(args.getString("tree"))
            val document = Uri.parse(args.getString("document"))
            invoke.resolveObject(Saf.listTree(activity.contentResolver, tree, document))
        } catch (e: Exception) {
            invoke.reject(e.message ?: "cannot list this folder")
        }
    }

    /** The first `n` bytes of a document, for content recognition. */
    @Command
    fun readHead(invoke: Invoke) = inBackground(invoke) {
        val args = invoke.getArgs()
        val n = args.optInt("n", 65536).coerceIn(0, 4 * 1024 * 1024)
        try {
            val bytes = Saf.readHead(
                activity.contentResolver,
                Uri.parse(args.getString("document")),
                n
            )
            invoke.resolveObject(
                mapOf("data" to bytes?.map { it.toInt() and 0xFF })
            )
        } catch (e: Exception) {
            invoke.reject(e.message ?: "cannot read this document")
        }
    }

    /**
     * A document opened for reading, as a descriptor the caller owns and closes: a zip's list or
     * a disc image's folders need to read anywhere in the file.
     */
    @Command
    fun openDocument(invoke: Invoke) = inBackground(invoke) {
        try {
            val document = Uri.parse(invoke.getArgs().getString("document"))
            val fd = activity.contentResolver.openFileDescriptor(document, "r")?.detachFd()
            invoke.resolveObject(mapOf("fd" to fd))
        } catch (e: Exception) {
            invoke.reject(e.message ?: "cannot open this document")
        }
    }

    /** The local path behind a document, when the provider is internal or SD storage. */
    @Command
    fun filePath(invoke: Invoke) = inBackground(invoke) {
        val uri = Uri.parse(invoke.getArgs().getString("document"))
        invoke.resolveObject(mapOf("path" to Saf.localPath(uri)))
    }

    /** What the install thread waits on: the permission, GameUnite on screen, the last answer. */
    @Command
    fun installState(invoke: Invoke) {
        val packageName = invoke.getArgs().getString("package") ?: ""
        val ret = JSObject()
        ret.put("canInstall", installer.canInstall())
        ret.put("inFront", inFront)
        ret.put("result", Installer.results[packageName])
        invoke.resolve(ret)
    }

    /** Opens the Play Store page, then its https page when no store app handles it. */
    @Command
    fun openStore(invoke: Invoke) {
        try {
            installer.openStore(invoke.getArgs().getString("package"))
            invoke.resolve()
        } catch (e: Exception) {
            invoke.reject(e.message ?: "no store handles this package")
        }
    }

    /** Opens the F-Droid page, then its web page when the app is not installed. */
    @Command
    fun openFdroid(invoke: Invoke) {
        try {
            installer.openFdroid(invoke.getArgs().getString("package"))
            invoke.resolve()
        } catch (e: Exception) {
            invoke.reject(e.message ?: "no F-Droid app or browser handles this package")
        }
    }

    /** Opens Android's "install unknown apps" screen for GameUnite. */
    @Command
    fun openUnknownSources(invoke: Invoke) {
        try {
            installer.openUnknownSources()
            invoke.resolve()
        } catch (e: Exception) {
            invoke.reject(e.message ?: "Android refused to open its settings")
        }
    }

    /** Opens Android's usage-access screen, optional and used for exact play time (A1.2). */
    @Command
    fun openUsageAccess(invoke: Invoke) {
        try {
            try {
                // GameUnite's own page when the system has one.
                activity.startActivity(
                    Intent(
                        Settings.ACTION_USAGE_ACCESS_SETTINGS,
                        Uri.parse("package:" + activity.packageName)
                    )
                )
            } catch (e: ActivityNotFoundException) {
                activity.startActivity(Intent(Settings.ACTION_USAGE_ACCESS_SETTINGS))
            }
            invoke.resolve()
        } catch (e: Exception) {
            invoke.reject(e.message ?: "Android refused to open its usage access settings")
        }
    }

    /** Sends the app to the background (Back at the root on Android: no quit confirmation). */
    @Command
    fun moveToBack(invoke: Invoke) {
        activity.moveTaskToBack(true)
        invoke.resolve()
    }

    /** The system Back gesture or key: does what a pad's B does, but it is the fingers'. */
    fun handleSystemBack() {
        emitJson("system-back", "null")
    }

    /** The system installer's result: the interface reloads the emulator list. */
    fun emitInstallResult(packageName: String, status: String) {
        val payload = mapOf("package" to packageName, "status" to status)
        emitJson("android-install-result", jsonMapper().writeValueAsString(payload))
    }

    @Volatile
    private var inFront = true

    override fun onPause(activity: AppCompatActivity) {
        inFront = false
        emitJson("app-paused", "null")
    }

    override fun onResume(activity: AppCompatActivity) {
        inFront = true
        emitJson("app-resumed", "null")
    }

    private fun optString(args: JSONObject, key: String): String? =
        if (!args.has(key) || args.isNull(key)) null else args.getString(key)

    /**
     * Lets the emulator read the ROM documents of its intent: as clip data, which the intent's
     * read flag covers, and by an explicit grant, which also survives the emulator handing the
     * game to another of its activities (Dolphin: TvMainActivity, then EmulationActivity).
     */
    private fun grantDocuments(intent: Intent, packageName: String, data: String?, extras: JSONObject?) {
        val values = mutableListOf(data)
        extras?.let { ex ->
            for (key in ex.keys()) {
                val extra = ex.getJSONObject(key)
                when (extra.optString("type")) {
                    "str" -> values.add(extra.optString("value"))
                    "strArray" -> extra.optJSONArray("value")?.let { a ->
                        for (i in 0 until a.length()) values.add(a.optString(i))
                    }
                }
            }
        }
        for (tree in Saf.retroarchTrees(values)) {
            try {
                activity.grantUriPermission(
                    packageName,
                    Uri.parse(tree),
                    Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_PREFIX_URI_PERMISSION
                )
            } catch (e: SecurityException) {
                android.util.Log.w("GameUnite", "cannot grant $tree to $packageName: ${e.message}")
            }
        }
        val uris = Saf.contentUris(values).map { Uri.parse(it) }
        if (uris.isEmpty()) return
        val clip = android.content.ClipData.newRawUri("rom", uris[0])
        for (uri in uris.drop(1)) clip.addItem(android.content.ClipData.Item(uri))
        intent.clipData = clip
        for (uri in uris) {
            try {
                activity.grantUriPermission(packageName, uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
            } catch (e: SecurityException) {
                android.util.Log.w("GameUnite", "cannot grant $uri to $packageName: ${e.message}")
            }
        }
    }

    private fun putExtra(intent: Intent, key: String, extra: JSONObject) {
        when (extra.optString("type")) {
            "str" -> intent.putExtra(key, extra.getString("value"))
            "bool" -> intent.putExtra(key, extra.getBoolean("value"))
            "int" -> intent.putExtra(key, extra.getInt("value"))
            "strArray" -> {
                val values = extra.getJSONArray("value")
                intent.putExtra(key, Array(values.length()) { values.getString(it) })
            }
        }
    }

    private fun onKey(event: KeyEvent) {
        ensurePadChanged(event.device)
        val nav = PadEvents.map(event.keyCode, event.action, event.repeatCount > 0) ?: return
        when (event.action) {
            // Android's own key-repeat is ignored: the plugin times repeats like desktop.
            KeyEvent.ACTION_DOWN -> if (event.repeatCount == 0) press(nav, heldByKey)
            KeyEvent.ACTION_UP -> release(nav, heldByKey)
        }
    }

    private fun onMotion(event: MotionEvent) {
        ensurePadChanged(event.device)
        if (event.action != MotionEvent.ACTION_MOVE) return
        val directions = buildSet {
            addAll(
                PadEvents.stickNav(
                    event.getAxisValue(MotionEvent.AXIS_X),
                    event.getAxisValue(MotionEvent.AXIS_Y)
                )
            )
            addAll(
                PadEvents.stickNav(
                    event.getAxisValue(MotionEvent.AXIS_HAT_X),
                    event.getAxisValue(MotionEvent.AXIS_HAT_Y)
                )
            )
            addAll(
                PadEvents.triggerNav(
                    maxOf(
                        event.getAxisValue(MotionEvent.AXIS_LTRIGGER),
                        event.getAxisValue(MotionEvent.AXIS_BRAKE)
                    ),
                    maxOf(
                        event.getAxisValue(MotionEvent.AXIS_RTRIGGER),
                        event.getAxisValue(MotionEvent.AXIS_GAS)
                    )
                )
            )
        }
        for (nav in heldByStick - directions) release(nav, heldByStick)
        for (nav in directions - heldByStick) press(nav, heldByStick)
    }

    private fun isActive(nav: String): Boolean =
        nav in heldByKey || nav in heldByStick

    private fun press(nav: String, source: MutableSet<String>) {
        if (!source.add(nav) || isActiveElsewhere(nav, source)) return
        emitNav(nav)
        if (PadEvents.isDirection(nav)) schedule(nav, PadEvents.FIRST_REPEAT_MS)
    }

    private fun release(nav: String, source: MutableSet<String>) {
        source.remove(nav)
        if (isActive(nav)) return
        repeatRunnables.remove(nav)?.let { main.removeCallbacks(it) }
    }

    /** The same nav can be held by a key and by the stick; only a transition emits. */
    private fun isActiveElsewhere(nav: String, source: MutableSet<String>): Boolean =
        (if (source === heldByKey) nav in heldByStick else nav in heldByKey)

    private fun schedule(nav: String, delayMs: Long) {
        val runnable = Runnable {
            if (!isActive(nav)) return@Runnable
            emitNav(nav)
            schedule(nav, PadEvents.NEXT_REPEAT_MS)
        }
        repeatRunnables[nav] = runnable
        main.postDelayed(runnable, delayMs)
    }

    /** A pad just became the active one: the interface updates its glyphs. */
    private fun ensurePadChanged(device: InputDevice?) {
        if (device == null || device.id == lastPadId || !isPad(device)) return
        padChanged(device, true)
    }

    private fun padChanged(device: InputDevice?, connected: Boolean) {
        if (device != null) lastPadId = device.id
        val payload = mapOf(
            "kind" to (device?.let { PadEvents.padKind(it.vendorId, it.productId, it.name ?: "") } ?: "generic"),
            "name" to (device?.name ?: ""),
            "connected" to connected
        )
        emitJson("pad_changed", jsonMapper().writeValueAsString(payload))
    }

    /**
     * Emits a core Tauri event, the one the interface already listens to on desktop: `nav` as a
     * JSON string, like `input.rs`, and `pad_changed` as a `PadChanged` object.
     */
    private fun emitNav(nav: String) {
        emitJson("nav", jsonMapper().writeValueAsString(nav))
    }

    private fun emitJson(event: String, payloadJson: String) {
        val js =
            "window.__TAURI_INTERNALS__.invoke('plugin:event|emit',{event:'$event',payload:$payloadJson});"
        main.post { webView?.evaluateJavascript(js, null) }
    }
}
