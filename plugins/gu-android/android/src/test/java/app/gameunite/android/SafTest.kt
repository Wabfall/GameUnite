package app.gameunite.android

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class SafTest {
    @Test
    fun internalStorageMapsToEmulatedZero() {
        assertEquals(
            "/storage/emulated/0/ROMs/snes",
            Saf.localPath(Saf.EXTERNAL_AUTHORITY, "primary:ROMs/snes")
        )
        assertEquals(
            "/storage/emulated/0",
            Saf.localPath(Saf.EXTERNAL_AUTHORITY, "primary:")
        )
    }

    @Test
    fun sdCardVolumeMapsToItsUuid() {
        assertEquals(
            "/storage/1A2B-3C4D/ROMs",
            Saf.localPath(Saf.EXTERNAL_AUTHORITY, "1A2B-3C4D:ROMs")
        )
    }

    @Test
    fun anotherProviderHasNoLocalPath() {
        assertNull(Saf.localPath("com.google.android.apps.docs.storage", "abc:doc"))
        assertNull(Saf.localPath(Saf.EXTERNAL_AUTHORITY, "raw:/storage/emulated/0/ROMs"))
        assertNull(Saf.localPath(Saf.EXTERNAL_AUTHORITY, "no-volume"))
    }
}
