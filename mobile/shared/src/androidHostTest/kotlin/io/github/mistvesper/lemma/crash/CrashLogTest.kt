package io.github.mistvesper.lemma.crash

import java.io.File
import java.time.Instant
import java.time.LocalDate
import kotlin.test.Test
import kotlin.test.assertContains
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import org.junit.Rule
import org.junit.rules.TemporaryFolder

class CrashLogTest {

    @get:Rule val dataDir: TemporaryFolder = TemporaryFolder.builder().assureDeletion().build()

    @Test
    fun recordsTheTimestampThreadAndStackTraceAndDelegates() {
        val delegated = mutableListOf<Pair<Thread, Throwable>>()
        val logs = dataDir.newFolder("logs")
        val handler = CrashLog(logs) { thread, throwable -> delegated += thread to throwable }
        val thread = Thread.currentThread()
        val throwable = IllegalStateException("boom")

        handler.uncaughtException(thread, throwable)

        val text = File(logs, "crash.${LocalDate.now()}.log").readText()
        assertTrue(
            Instant.parse(text.substringBefore(" ")).isAfter(Instant.now().minusSeconds(300))
        )
        assertContains(text, thread.name)
        assertContains(text, "java.lang.IllegalStateException: boom")
        assertContains(text, "CrashLogTest")
        assertEquals(listOf<Pair<Thread, Throwable>>(thread to throwable), delegated)
    }

    @Test
    fun keepsTheNewestSevenCrashLogsAndLeavesOtherFilesAlone() {
        val logs = dataDir.newFolder("logs")
        val today = LocalDate.now()
        for (day in 1..9) {
            File(logs, "crash.${today.minusDays(day.toLong())}.log").writeText("old\n")
        }
        File(logs, "lemma.$today.log").writeText("engine\n")
        File(logs, "crash.notes.txt").writeText("notes\n")

        CrashLog(logs, null)
            .uncaughtException(Thread.currentThread(), IllegalStateException("boom"))

        for (day in 7..9) {
            assertFalse(File(logs, "crash.${today.minusDays(day.toLong())}.log").exists())
        }
        for (day in 1..6) {
            assertTrue(File(logs, "crash.${today.minusDays(day.toLong())}.log").exists())
        }
        assertTrue(File(logs, "crash.$today.log").exists())
        assertTrue(File(logs, "lemma.$today.log").exists())
        assertTrue(File(logs, "crash.notes.txt").exists())
        assertEquals(9, checkNotNull(logs.list()).size)
    }

    @Test
    fun recordsWhenNoHandlerWasInstalledBefore() {
        val logs = dataDir.newFolder("logs")

        CrashLog(logs, null)
            .uncaughtException(Thread.currentThread(), IllegalStateException("boom"))

        assertTrue(File(logs, "crash.${LocalDate.now()}.log").isFile)
    }

    @Test
    fun delegatesWhenTheLogCannotBeWritten() {
        val delegated = mutableListOf<Throwable>()
        val blocked = dataDir.newFile("logs")
        val throwable = IllegalStateException("boom")

        CrashLog(blocked) { _, cause -> delegated += cause }
            .uncaughtException(Thread.currentThread(), throwable)

        assertEquals(listOf<Throwable>(throwable), delegated)
    }
}
