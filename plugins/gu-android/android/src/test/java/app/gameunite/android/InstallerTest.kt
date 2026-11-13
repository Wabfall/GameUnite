package app.gameunite.android

import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * Host JVM tests for the pure parts of [Installer]: the channel URIs and their fallbacks.
 * The PackageInstaller session itself needs a device and is checked by the manual test.
 */
class InstallerTest {
    @Test
    fun playStoreUsesTheMarketUriThenTheWebPage() {
        assertEquals(
            "market://details?id=com.retroarch",
            Installer.playStoreUri("com.retroarch")
        )
        assertEquals(
            "https://play.google.com/store/apps/details?id=com.retroarch",
            Installer.playStoreUrl("com.retroarch")
        )
    }

    @Test
    fun fdroidUsesItsSchemeThenTheWebPage() {
        assertEquals(
            "fdroid.app://details?id=org.dolphinemu.dolphinemu",
            Installer.fdroidUri("org.dolphinemu.dolphinemu")
        )
        assertEquals(
            "https://f-droid.org/packages/org.dolphinemu.dolphinemu/",
            Installer.fdroidUrl("org.dolphinemu.dolphinemu")
        )
    }

    @Test
    fun thePermissionOutcomeHasItsExactWireName() {
        assertEquals("needs_permission", Installer.NEEDS_PERMISSION)
        assertEquals("install_failed", Installer.INSTALL_FAILED)
        assertEquals("missing_apk", Installer.MISSING_APK)
    }
}
