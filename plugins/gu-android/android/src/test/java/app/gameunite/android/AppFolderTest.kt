package app.gameunite.android

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class AppFolderTest {
    @Test
    fun onlyCoreFilesAreCores() {
        assertEquals("mesen", AppFolder.coreName("mesen_libretro_android.so"))
        assertNull(AppFolder.coreName("mesen_libretro_android.so.gu-tmp"))
        assertNull(AppFolder.coreName("libc++_shared.so"))
    }

    @Test
    fun onlyTheAppsWholeFolderIsKept() {
        val app = "com.retroarch"
        assertTrue(AppFolder.isWhole("com.retroarch.documents", "/data/user/0/com.retroarch", app))
        assertTrue(AppFolder.isWhole("com.retroarch.documents", "/data/data/com.retroarch/", app))
        assertFalse(AppFolder.isWhole("com.retroarch.documents", "/data/user/0/com.retroarch/cores", app))
        // The Play Store version also shares the player's own files.
        assertFalse(
            AppFolder.isWhole(
                "com.retroarch.documents",
                "/storage/emulated/0/Android/data/com.retroarch/files/RetroArch",
                app
            )
        )
        assertFalse(AppFolder.isWhole("com.android.externalstorage.documents", "primary:com.retroarch", app))
    }
}
