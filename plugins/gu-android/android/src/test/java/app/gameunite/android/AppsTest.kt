package app.gameunite.android

import android.content.pm.ApplicationInfo
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class AppsTest {
    private fun app(pkg: String, activity: String, launcher: Boolean) =
        Apps.Candidate(pkg, activity, pkg, false, 0L, launcher)

    @Test
    fun launcherWinsOverLeanback() {
        val out = Apps.dedupe(
            listOf(app("a", "tv", false), app("a", "phone", true), app("b", "x", false))
        )
        assertEquals(listOf("a", "b"), out.map { it.packageName })
        assertEquals("phone", out[0].activity)
    }

    @Test
    fun firstSeenKeptWhenSameKind() {
        val out = Apps.dedupe(listOf(app("a", "one", true), app("a", "two", true)))
        assertEquals(1, out.size)
        assertEquals("one", out[0].activity)
    }

    @Test
    fun gameByCategoryNeedsApi26() {
        assertTrue(Apps.isGame(26, ApplicationInfo.CATEGORY_GAME, 0))
        assertFalse(Apps.isGame(25, ApplicationInfo.CATEGORY_GAME, 0))
        assertFalse(Apps.isGame(34, ApplicationInfo.CATEGORY_PRODUCTIVITY, 0))
    }

    @Test
    @Suppress("DEPRECATION")
    fun gameByLegacyFlag() {
        assertTrue(Apps.isGame(21, -1, ApplicationInfo.FLAG_IS_GAME))
    }
}
