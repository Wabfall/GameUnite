package app.gameunite.android

import android.content.pm.ApplicationInfo

/** Pure helpers behind the `apps` command, kept free of the package manager for JVM tests. */
object Apps {
    /** One launcher activity found by `queryIntentActivities`. */
    data class Candidate(
        val packageName: String,
        val activity: String,
        val label: String,
        val isGame: Boolean,
        val updatedAt: Long,
        /** True for the LAUNCHER category, false for LEANBACK_LAUNCHER. */
        val launcher: Boolean
    )

    /** One entry per package; a LAUNCHER activity wins over a LEANBACK one, else the first seen. */
    fun dedupe(found: List<Candidate>): List<Candidate> {
        val byPackage = LinkedHashMap<String, Candidate>()
        for (c in found) {
            val seen = byPackage[c.packageName]
            if (seen == null || (c.launcher && !seen.launcher)) byPackage[c.packageName] = c
        }
        return byPackage.values.toList()
    }

    /** `CATEGORY_GAME` (API 26+) or the deprecated `FLAG_IS_GAME`. */
    @Suppress("DEPRECATION")
    fun isGame(sdk: Int, category: Int, flags: Int): Boolean =
        (sdk >= 26 && category == ApplicationInfo.CATEGORY_GAME) ||
            (flags and ApplicationInfo.FLAG_IS_GAME != 0)
}
