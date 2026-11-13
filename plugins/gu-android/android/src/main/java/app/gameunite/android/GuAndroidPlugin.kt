package app.gameunite.android

import android.app.Activity
import android.content.Context
import android.hardware.input.InputManager
import android.os.Handler
import android.os.Looper
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.webkit.WebView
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
