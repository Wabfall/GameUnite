package app.gameunite.android

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class SafTest {
    @Test
    fun theDocumentsOfAnIntentAreItsContentUris() {
        val rom = "content://com.android.externalstorage.documents/tree/primary%3AGames/document/primary%3AGames%2Fgc%2Fa.rvz"
        assertEquals(
            listOf(rom),
            Saf.contentUris(listOf(null, rom, "android.intent.action.VIEW", "/storage/emulated/0/a.iso", rom))
        )
        assertEquals(emptyList<String>(), Saf.contentUris(listOf("true", null)))
    }

    @Test
    fun retroarchNamesGiveTheirFolder() {
        val tree = "content://com.android.externalstorage.documents/tree/primary%3AROMs"
        val name = "saf://content:%2F%2Fcom.android.externalstorage.documents%2Ftree%2Fprimary%253AROMs/snes/A 50%25.sfc"
        assertEquals(listOf(tree), Saf.retroarchTrees(listOf(null, name, "/storage/a.sfc")))
        assertEquals(emptyList<String>(), Saf.contentUris(listOf(name)))
    }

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

    @Test
    fun aPickedTreeUsesItsTreeId() {
        // What the folder picker returns: content://…/tree/primary%3ARoms (decoded segments).
        assertEquals("primary:Roms", Saf.documentId(listOf("tree", "primary:Roms")))
    }

    @Test
    fun aDocumentInsideATreeUsesItsDocumentId() {
        assertEquals(
            "primary:Roms/snes",
            Saf.documentId(listOf("tree", "primary:Roms", "document", "primary:Roms/snes"))
        )
        assertEquals("primary:Roms/snes", Saf.documentId(listOf("document", "primary:Roms/snes")))
    }

    @Test
    fun anUnknownShapeHasNoId() {
        assertNull(Saf.documentId(listOf("other", "x")))
        assertNull(Saf.documentId(emptyList()))
    }
}
