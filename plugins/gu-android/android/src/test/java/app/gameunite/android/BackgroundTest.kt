package app.gameunite.android

import java.io.File
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class BackgroundTest {
    @Test
    fun asksAwayFromTheCallersThread() {
        val asked = CompletableFuture<Thread>()
        Background.run({ asked.completeExceptionally(AssertionError(it)) }) {
            asked.complete(Thread.currentThread())
        }
        assertNotEquals(Thread.currentThread(), asked.get(5, TimeUnit.SECONDS))
    }

    @Test
    fun aFailureIsAnAnswer() {
        val failure = CompletableFuture<String?>()
        Background.run({ failure.complete(it) }) { error("no such app") }
        assertEquals("no such app", failure.get(5, TimeUnit.SECONDS))
    }

    /** 0.5.0-rc.6 was closed by Android during a game: it listed the apps on the interface's thread. */
    @Test
    fun commandsThatWaitForAndroidLeaveTheInterfacesThread() {
        val source = File("src/main/java/app/gameunite/android/GuAndroidPlugin.kt").readText()
        val commands = Regex("""@Command\n(?: {4}@.*\n)* {4}fun (\w+)\(invoke: Invoke\)(.*?)\n {4}}\n""", RegexOption.DOT_MATCHES_ALL)
            .findAll(source).associate { it.groupValues[1] to it.groupValues[2] }
        assertTrue("the commands are no longer found: ${commands.keys}", commands.size > 25)
        val slow = Regex("""contentResolver\.|Saf\.|AppFolder\.|queryEvents|getInstalledPackages|getPackageInfo|queryIntentActivities""")
        // One quick setting each, or a question whose answer comes back to the activity.
        val quick = setOf("deviceName", "allowAppFolder")
        val held = commands.filter { (name, body) ->
            name !in quick && slow.containsMatchIn(body) && !body.startsWith(" = inBackground(invoke) {")
        }.keys
        assertEquals("wrap them in inBackground", emptySet<String>(), held)
    }
}
