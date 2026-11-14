package app.gameunite.android

import android.view.InputDevice
import android.view.KeyEvent

/**
 * Pure translation of Android key and stick input into the `nav` names of `gu-input`
 * (`crates/gu-input/src/map.rs`, `Nav::as_str`). No Android runtime call: it runs in JVM unit
 * tests. The repeat timing comes from `crates/gu-input/src/repeat.rs`, the dead zone from
 * `crates/gu-input/src/thread.rs`.
 */
object PadEvents {
    /**
     * A real gamepad or joystick (its buttons pick the glyphs). Each source is matched whole:
     * the sources share the button class bit (0x1), so `sources and (GAMEPAD or DPAD or …)`
     * took every keyboard, touchpad and power key for a pad. Virtual devices never are.
     */
    fun isPadSource(sources: Int, virtual: Boolean): Boolean {
        if (virtual) return false
        fun has(source: Int) = sources and source == source
        return has(InputDevice.SOURCE_GAMEPAD) || has(InputDevice.SOURCE_JOYSTICK)
    }

    const val DEAD_ZONE = 0.6f
    const val FIRST_REPEAT_MS = 360L
    const val NEXT_REPEAT_MS = 105L

    private const val UP = "up"
    private const val DOWN = "down"
    private const val LEFT = "left"
    private const val RIGHT = "right"
    private const val ACCEPT = "accept"
    private const val BACK = "back"
    private const val FAVORITE = "favorite"
    private const val SOUND = "sound"
    private const val TAB_PREV = "tab_prev"
    private const val TAB_NEXT = "tab_next"
    private const val PAGE_PREV = "page_prev"
    private const val PAGE_NEXT = "page_next"
    private const val MENU = "menu"
    private const val SELECT = "select"

    /**
     * The `nav` command for [keyCode], or null when the key is not navigation.
     *
     * [repeat] is true for an Android key repeat (`KeyEvent.repeatCount > 0`): buttons fire
     * once (like desktop), directions keep repeating (the plugin schedules them itself, so the
     * caller ignores its own repeats for them anyway).
     */
    fun map(keyCode: Int, action: Int, repeat: Boolean): String? {
        if (action != KeyEvent.ACTION_DOWN && action != KeyEvent.ACTION_UP) {
            return null
        }
        val nav = when (keyCode) {
            KeyEvent.KEYCODE_DPAD_UP -> UP
            KeyEvent.KEYCODE_DPAD_DOWN -> DOWN
            KeyEvent.KEYCODE_DPAD_LEFT -> LEFT
            KeyEvent.KEYCODE_DPAD_RIGHT -> RIGHT
            KeyEvent.KEYCODE_BUTTON_A,
            KeyEvent.KEYCODE_DPAD_CENTER -> ACCEPT
            KeyEvent.KEYCODE_BUTTON_B,
            KeyEvent.KEYCODE_BACK -> BACK
            KeyEvent.KEYCODE_BUTTON_X -> SOUND
            KeyEvent.KEYCODE_BUTTON_Y -> FAVORITE
            KeyEvent.KEYCODE_BUTTON_L1 -> TAB_PREV
            KeyEvent.KEYCODE_BUTTON_R1 -> TAB_NEXT
            KeyEvent.KEYCODE_BUTTON_L2 -> PAGE_PREV
            KeyEvent.KEYCODE_BUTTON_R2 -> PAGE_NEXT
            KeyEvent.KEYCODE_BUTTON_START,
            KeyEvent.KEYCODE_MENU -> MENU
            KeyEvent.KEYCODE_BUTTON_SELECT -> SELECT
            else -> return null
        }
        if (action == KeyEvent.ACTION_DOWN && repeat && !isDirection(nav)) {
            return null
        }
        return nav
    }

    /** Only directions repeat, as `Nav::repeats` on desktop. */
    fun isDirection(nav: String): Boolean =
        nav == UP || nav == DOWN || nav == LEFT || nav == RIGHT

    /**
     * Directions held by one stick or hat, for `AXIS_X`/`AXIS_Y` or `AXIS_HAT_X`/`AXIS_HAT_Y`.
     *
     * Android's Y axis is positive downwards (opposite of gilrs in `thread.rs`), so a negative
     * Y is `up`. The dead zone is the desktop's 0.6; a D-pad hat reports -1/0/1 and passes it.
     */
    fun stickNav(x: Float, y: Float): List<String> = buildList {
        if (x < -DEAD_ZONE) add(LEFT)
        if (x > DEAD_ZONE) add(RIGHT)
        if (y < -DEAD_ZONE) add(UP)
        if (y > DEAD_ZONE) add(DOWN)
    }

    /** Kind of pad for the glyphs, as `gu_input::pad_kind` decides it on desktop. */
    fun padKind(vendorId: Int, name: String): String = when (vendorId) {
        0x045e -> "xbox"
        0x054c -> "playstation"
        0x057e -> "nintendo"
        else -> {
            val n = name.lowercase()
            when {
                n.contains("xbox") || n.contains("xinput") -> "xbox"
                n.contains("ps3") || n.contains("ps4") || n.contains("ps5") ||
                    n.contains("dualsense") || n.contains("dualshock") ||
                    n.contains("playstation") -> "playstation"
                n.contains("nintendo") || n.contains("pro controller") ||
                    n.contains("joy-con") -> "nintendo"
                else -> "generic"
            }
        }
    }
}
