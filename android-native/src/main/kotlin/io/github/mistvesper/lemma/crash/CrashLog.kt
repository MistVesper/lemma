package io.github.mistvesper.lemma.crash

import java.io.File
import java.time.Instant
import java.time.LocalDate

private const val RETAINED_LOGS = 7
private const val FILE_PREFIX = "crash."
private const val FILE_SUFFIX = ".log"

/**
 * Appends every uncaught exception to `crash.<date>.log` under [logDirectory], keeps the newest 7
 * crash logs, and hands the exception to [previous], the handler installed before this one.
 */
class CrashLog(
    private val logDirectory: File,
    private val previous: Thread.UncaughtExceptionHandler?,
) : Thread.UncaughtExceptionHandler {

    override fun uncaughtException(thread: Thread, throwable: Throwable) {
        val _ = runCatching { record(thread, throwable) }
        previous?.uncaughtException(thread, throwable)
    }

    private fun record(thread: Thread, throwable: Throwable) {
        logDirectory.mkdirs()
        val file = File(logDirectory, "$FILE_PREFIX${LocalDate.now()}$FILE_SUFFIX")
        file.appendText("${Instant.now()} ${thread.name}\n${throwable.stackTraceToString()}\n")
        retainNewestLogs()
    }

    private fun retainNewestLogs() {
        logDirectory
            .walkTopDown()
            .filter { it.name.startsWith(FILE_PREFIX) && it.name.endsWith(FILE_SUFFIX) }
            .sortedByDescending { it.name }
            .drop(RETAINED_LOGS)
            .forEach { it.delete() }
    }
}
