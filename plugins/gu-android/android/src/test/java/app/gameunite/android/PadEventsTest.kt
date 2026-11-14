package app.gameunite.android

import android.view.InputDevice
import android.view.KeyEvent
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Host JVM tests for [PadEvents]: the mapper must match `gu-input`'s `map.rs` exactly, so that
 * the interface behaves the same on Android and on desktop.
 */
class PadEventsTest {
    private fun down(keyCode: Int) = PadEvents.map(keyCode, KeyEvent.ACTION_DOWN, false)
    private fun up(keyCode: Int) = PadEvents.map(keyCode, KeyEvent.ACTION_UP, false)

    @Test
    fun dpadDirections() {
        assertEquals("up", down(KeyEvent.KEYCODE_DPAD_UP))
        assertEquals("down", down(KeyEvent.KEYCODE_DPAD_DOWN))
        assertEquals("left", down(KeyEvent.KEYCODE_DPAD_LEFT))
        assertEquals("right", down(KeyEvent.KEYCODE_DPAD_RIGHT))
    }

    @Test
    fun confirmAndBack() {
        assertEquals("accept", down(KeyEvent.KEYCODE_BUTTON_A))
        assertEquals("accept", down(KeyEvent.KEYCODE_DPAD_CENTER))
        assertEquals("back", down(KeyEvent.KEYCODE_BUTTON_B))
        assertEquals("back", down(KeyEvent.KEYCODE_BACK))
    }

    @Test
    fun faceButtonsMatchNavFor() {
        assertEquals("sound", down(KeyEvent.KEYCODE_BUTTON_X))
        assertEquals("favorite", down(KeyEvent.KEYCODE_BUTTON_Y))
    }

    @Test
    fun shouldersAndTriggers() {
        assertEquals("tab_prev", down(KeyEvent.KEYCODE_BUTTON_L1))
        assertEquals("tab_next", down(KeyEvent.KEYCODE_BUTTON_R1))
        assertEquals("page_prev", down(KeyEvent.KEYCODE_BUTTON_L2))
        assertEquals("page_next", down(KeyEvent.KEYCODE_BUTTON_R2))
    }

    @Test
    fun startSelectAndRemoteMenu() {
        assertEquals("menu", down(KeyEvent.KEYCODE_BUTTON_START))
        assertEquals("select", down(KeyEvent.KEYCODE_BUTTON_SELECT))
        assertEquals("menu", down(KeyEvent.KEYCODE_MENU))
    }

    @Test
    fun buttonsFireOnceButDirectionsRepeat() {
        // An Android key repeat must not send `accept` again, but keeps a held direction.
        assertNull(PadEvents.map(KeyEvent.KEYCODE_BUTTON_A, KeyEvent.ACTION_DOWN, true))
        assertEquals("down", PadEvents.map(KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.ACTION_DOWN, true))
        // The first press has no repeat flag.
        assertEquals("accept", PadEvents.map(KeyEvent.KEYCODE_BUTTON_A, KeyEvent.ACTION_DOWN, false))
    }

    @Test
    fun releasesKeepTheSameNameForThePlugin() {
        assertEquals("accept", up(KeyEvent.KEYCODE_BUTTON_A))
        assertEquals("back", up(KeyEvent.KEYCODE_BACK))
        assertEquals("up", up(KeyEvent.KEYCODE_DPAD_UP))
    }

    @Test
    fun unknownKeysAndOtherActionsAreIgnored() {
        assertNull(PadEvents.map(KeyEvent.KEYCODE_Q, KeyEvent.ACTION_DOWN, false))
        assertNull(PadEvents.map(KeyEvent.KEYCODE_BUTTON_A, KeyEvent.ACTION_MULTIPLE, false))
        assertNull(PadEvents.map(0, KeyEvent.ACTION_DOWN, false))
    }

    @Test
    fun onlyDirectionsRepeat() {
        assertTrue(PadEvents.isDirection("up"))
        assertTrue(PadEvents.isDirection("down"))
        assertTrue(PadEvents.isDirection("left"))
        assertTrue(PadEvents.isDirection("right"))
        assertTrue(!PadEvents.isDirection("accept"))
        assertTrue(!PadEvents.isDirection("back"))
        assertTrue(!PadEvents.isDirection("page_next"))
    }

    @Test
    fun leftStickDeadZone() {
        assertTrue(PadEvents.stickNav(0f, 0f).isEmpty())
        assertTrue(PadEvents.stickNav(0.59f, -0.59f).isEmpty())
        assertTrue(PadEvents.stickNav(-0.6f, 0.6f).isEmpty())
        assertEquals(listOf("left"), PadEvents.stickNav(-0.61f, 0f))
        assertEquals(listOf("right"), PadEvents.stickNav(0.61f, 0f))
        // Android's Y axis is positive downwards.
        assertEquals(listOf("up"), PadEvents.stickNav(0f, -0.9f))
        assertEquals(listOf("down"), PadEvents.stickNav(0f, 0.9f))
        assertEquals(setOf("left", "up"), PadEvents.stickNav(-1f, -1f).toSet())
        assertEquals(setOf("right", "down"), PadEvents.stickNav(1f, 1f).toSet())
    }

    @Test
    fun bothSticksGoThroughTheSameMapper() {
        // Left stick: AXIS_X / AXIS_Y (Y positive down).
        assertEquals(listOf("up"), PadEvents.stickNav(0f, -1f))
        assertEquals(listOf("down"), PadEvents.stickNav(0f, 1f))
        assertEquals(listOf("left"), PadEvents.stickNav(-1f, 0f))
        assertEquals(listOf("right"), PadEvents.stickNav(1f, 0f))
        // Hat / right stick: AXIS_HAT_X / AXIS_HAT_Y, same values and dead zone.
        assertEquals(listOf("up"), PadEvents.stickNav(0f, -1f))
        assertEquals(listOf("down"), PadEvents.stickNav(0f, 1f))
        assertEquals(listOf("left"), PadEvents.stickNav(-1f, 0f))
        assertEquals(listOf("right"), PadEvents.stickNav(1f, 0f))
        assertTrue(PadEvents.stickNav(0f, 0f).isEmpty())
    }

    @Test
    fun padKindMatchesTheDesktopRules() {
        assertEquals("xbox", PadEvents.padKind(0x045e, "Wireless Controller"))
        assertEquals("playstation", PadEvents.padKind(0x054c, "Wireless Controller"))
        assertEquals("nintendo", PadEvents.padKind(0x057e, "Pro Controller"))
        assertEquals("xbox", PadEvents.padKind(0, "Xbox Wireless Controller"))
        assertEquals("playstation", PadEvents.padKind(0, "DualSense Wireless Controller"))
        assertEquals("nintendo", PadEvents.padKind(0, "Joy-Con (L)"))
        assertEquals("generic", PadEvents.padKind(0, "USB Gamepad"))
    }

    @Test
    fun axesAreIndependent() {
        // Only the X axis past the dead zone: no vertical direction.
        assertEquals(listOf("right"), PadEvents.stickNav(0.8f, 0f))
        // Only the Y axis: no horizontal direction.
        assertEquals(listOf("down"), PadEvents.stickNav(0f, 0.8f))
        // One axis inside the dead zone does not cancel the other.
        assertEquals(listOf("up"), PadEvents.stickNav(0.2f, -0.9f))
    }

    @Test
    fun onlyGamepadsAndJoysticksArePads() {
        assertTrue(PadEvents.isPadSource(InputDevice.SOURCE_GAMEPAD or InputDevice.SOURCE_JOYSTICK or InputDevice.SOURCE_KEYBOARD, false))
        assertTrue(PadEvents.isPadSource(InputDevice.SOURCE_JOYSTICK, false))
    }

    @Test
    fun aPhoneIsNoPad() {
        // Samsung's sec_touchpad and sec_touchscreen, the power key: keyboards share the
        // button class bit (0x1) with gamepads, which made every one of them a "pad".
        assertFalse(PadEvents.isPadSource(InputDevice.SOURCE_KEYBOARD or InputDevice.SOURCE_MOUSE or InputDevice.SOURCE_TOUCHPAD, false))
        assertFalse(PadEvents.isPadSource(InputDevice.SOURCE_KEYBOARD or InputDevice.SOURCE_TOUCHSCREEN or InputDevice.SOURCE_STYLUS, false))
        assertFalse(PadEvents.isPadSource(InputDevice.SOURCE_KEYBOARD, false))
        assertFalse(PadEvents.isPadSource(InputDevice.SOURCE_KEYBOARD or InputDevice.SOURCE_DPAD, false))
    }

    @Test
    fun aVirtualDeviceIsNoPad() {
        assertFalse(PadEvents.isPadSource(InputDevice.SOURCE_GAMEPAD, true))
    }
}
