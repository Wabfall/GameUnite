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

    /** Analog triggers past this pull count as pressed (half way: no accidental page turn). */
    const val TRIGGER_PULL = 0.5f

    /**
     * Pages held by the analog triggers. Many handhelds (AYN Thor and Odin, Retroid Pocket) and
     * some third-party pads send L2/R2 only as `AXIS_LTRIGGER`/`AXIS_RTRIGGER` (or
     * `AXIS_BRAKE`/`AXIS_GAS`) without `KEYCODE_BUTTON_L2/R2`: the caller passes the larger of
     * each pair.
     */
    fun triggerNav(left: Float, right: Float): List<String> = buildList {
        if (left > TRIGGER_PULL) add(PAGE_PREV)
        if (right > TRIGGER_PULL) add(PAGE_NEXT)
    }

    /** Kind of pad for the glyphs, as `gu_input::pad_kind` decides it on desktop. */
    fun padKind(vendorId: Int, productId: Int, name: String): String {
        val n = name.lowercase()
        // GameCube pads (Nintendo's adapter and its clones): A is the big south button, so
        // neither the Nintendo glyphs nor the Nintendo confirm swap fit.
        if ((vendorId == 0x057e && productId == 0x0337) || n.contains("gamecube")) {
            return "generic"
        }
        return when (vendorId) {
            0x045e -> "xbox"
            0x054c -> "playstation"
            0x057e -> "nintendo"
            else -> when {
                XBOX_NAMES.any { n.contains(it) } -> "xbox"
                PLAYSTATION_NAMES.any { n.contains(it) } -> "playstation"
                NINTENDO_NAMES.any { n.contains(it) } -> "nintendo"
                else -> "generic"
            }
        }
    }

    /** Keep in sync with `crates/gu-input/src/map.rs`. */
    private val XBOX_NAMES = listOf(
        "xbox", "xinput", "steam deck", "steam controller", "steam virtual gamepad",
        // Built-in pads of handhelds, printed A/B/X/Y in the Xbox positions.
        "ayn", "odin", "thor", "retroid", "anbernic", "ayaneo", "gpd", "legion",
        "rog ally", "claw", "onexplayer", "logitech g cloud", "razer kishi", "backbone",
        "gamesir", "flydigi", "powera"
    )
    private val PLAYSTATION_NAMES = listOf(
        "ps3", "ps4", "ps5", "dualsense", "dualshock", "playstation"
    )
    private val NINTENDO_NAMES = listOf(
        "nintendo", "pro controller", "joy-con", "8bitdo", "switch"
    )
}
