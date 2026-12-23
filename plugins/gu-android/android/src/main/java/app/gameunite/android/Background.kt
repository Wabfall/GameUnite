package app.gameunite.android

import java.util.concurrent.Executors

/**
 * Where the questions to Android are asked. Tauri runs every command on the interface's thread,
 * and empties its whole queue before it lets go: two Rust threads that ask one slow question
 * after the other hold it for good, and Android closes an app that no longer answers.
 */
object Background {
    private val threads = Executors.newCachedThreadPool { task ->
        Thread(task, "gu-android").apply { isDaemon = true }
    }

    /** Runs `ask` away from the caller's thread; the caller always gets an answer. */
    fun run(failed: (String?) -> Unit, ask: () -> Unit) {
        threads.execute {
            try {
                ask()
            } catch (e: Exception) {
                failed(e.message)
            }
        }
    }
}
