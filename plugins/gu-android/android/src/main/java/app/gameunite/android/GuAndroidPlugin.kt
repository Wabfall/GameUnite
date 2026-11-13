package app.gameunite.android

import android.app.Activity
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.hardware.input.InputManager
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.webkit.WebView
import androidx.appcompat.app.AppCompatActivity
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin

/**
 * Pad and remote input for GameUnite on Android.
 *
 * [MainActivity] forwards `KeyEvent`s and `MotionEvent`s of gamepads, D-pads and joysticks here;
 * the plugin emits the desktop `nav` event names (a JSON string, as `gu_input` does), with the
 * desktop repeat timing for held directions. `padInfo` lists the connected input devices for the
 * glyph rules.
 */
@TauriPlugin
class GuAndroidPlugin(private val activity: Activity) : Plugin(activity) {
    private var webView: WebView? = null
    private val main = Handler(Looper.getMainLooper())
    private val repeatRunnables = mutableMapOf<String, Runnable>()
    private val heldByKey = mutableSetOf<String>()
    private val heldByStick = mutableSetOf<String>()
    private var lastPadId = -1
    private val secrets by lazy { KeystoreSecrets(activity.applicationContext) }

    private val deviceListener = object : InputManager.InputDeviceListener {
        override fun onInputDeviceAdded(deviceId: Int) {
            InputDevice.getDevice(deviceId)?.let { if (isPadSource(it.sources)) padChanged(it, true) }
        }

        override fun onInputDeviceRemoved(deviceId: Int) {
            if (deviceId == lastPadId) lastPadId = -1
            padChanged(null, false)
        }

        override fun onInputDeviceChanged(deviceId: Int) {
            InputDevice.getDevice(deviceId)?.let { if (isPadSource(it.sources)) padChanged(it, true) }
        }
    }

    companion object {
        /** Set in [load]; [MainActivity] is created before Tauri loads the plugin. */
        @Volatile
        var instance: GuAndroidPlugin? = null
            private set

        /** Gamepads, D-pads (TV remotes) and joysticks; keyboard text fields stay untouched. */
        fun isPadSource(source: Int): Boolean =
            source and (
                InputDevice.SOURCE_GAMEPAD or
                    InputDevice.SOURCE_DPAD or
                    InputDevice.SOURCE_JOYSTICK
                ) != 0

        /** Called by `MainActivity.dispatchKeyEvent`. */
        fun handleKey(event: KeyEvent) {
            instance?.onKey(event)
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
            .firstOrNull { isPadSource(it.sources) }
        if (first != null) padChanged(first, true)
    }

    /** The app's private files folder: the Rust side builds `AppPaths::in_dir` from it. */
    @Command
    fun filesDir(invoke: Invoke) {
        invoke.resolveObject(activity.filesDir.absolutePath)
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

    /** Name, vendor and product ids of the connected pads: nothing personal. */
    @Command
    fun padInfo(invoke: Invoke) {
        val devices = InputDevice.getDeviceIds().toList().mapNotNull { id: Int ->
            val device = InputDevice.getDevice(id) ?: return@mapNotNull null
            if (!isPadSource(device.sources)) return@mapNotNull null
            mapOf(
                "name" to device.name,
                "vendorId" to device.vendorId,
                "productId" to device.productId
            )
        }
        invoke.resolveObject(devices)
    }

    override fun onPause(activity: AppCompatActivity) {
        emitJson("app-paused", "null")
    }

    override fun onResume(activity: AppCompatActivity) {
        emitJson("app-resumed", "null")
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
        if (device == null || device.id == lastPadId || !isPadSource(device.sources)) return
        padChanged(device, true)
    }

    private fun padChanged(device: InputDevice?, connected: Boolean) {
        if (device != null) lastPadId = device.id
        val payload = mapOf(
            "kind" to (device?.let { PadEvents.padKind(it.vendorId, it.name ?: "") } ?: "generic"),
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
