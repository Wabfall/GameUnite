package app.gameunite.android

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class AppAccessTest {
    private val read = "android.permission.READ_EXTERNAL_STORAGE"

    @Test
    fun thePlayStoreVersionListsItsCores() {
        val splits = listOf(
            "config.arm64_v8a", "config.fr", "core_melondsds", "core_melondsds.config.arm64_v8a",
            "core_mupen64plus_next_gles3", "core_mupen64plus_next_gles3.config.arm64_v8a"
        )
        assertEquals(
            listOf("melondsds", "mupen64plus_next_gles3"),
            AppAccess.cores(setOf("android.permission.INTERNET"), splits)
        )
        // Just installed: no core yet, which is known too.
        assertEquals(emptyList<String>(), AppAccess.cores(emptySet(), listOf("config.arm64_v8a")))
        // The version of its site is one APK: it says nothing.
        assertNull(AppAccess.cores(setOf(read), emptyList()))
        assertNull(AppAccess.cores(emptySet(), emptyList()))
    }

    @Test
    fun theOldPermissionOnlyCountsForOldApps() {
        assertTrue(AppAccess.readsWithPermission(28, 36, true))
        assertFalse(AppAccess.readsWithPermission(28, 36, false))
        assertFalse(AppAccess.readsWithPermission(36, 36, true))
        assertTrue(AppAccess.readsWithPermission(33, 29, true))
    }
}
