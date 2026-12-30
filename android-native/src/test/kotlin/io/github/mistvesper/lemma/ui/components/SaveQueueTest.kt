package io.github.mistvesper.lemma.ui.components

import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.fieldFailure
import io.github.mistvesper.lemma.client.violation
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.FieldRule
import io.github.mistvesper.lemma.surface.ClientFailure
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest

@OptIn(ExperimentalCoroutinesApi::class)
class SaveQueueTest {

    private val offline = engineDisconnectedFailure()
    private val refused =
        fieldFailure(listOf(violation(Field.ProviderBaseUrl, FieldRule.MALFORMED)))

    private fun TestScope.queue() = SaveQueue(backgroundScope)

    private fun saving(millis: Long, failure: ClientFailure? = null): suspend () -> Unit = {
        delay(millis)
        failure?.let { throw ServiceException(it) }
    }

    /** Runs what is due after [millis], including the tasks at that very time. */
    private fun TestScope.pass(millis: Long) {
        advanceTimeBy(millis)
        runCurrent()
    }

    @Test
    fun aFastSaveGoesStraightToSavedAndLeavesAfterTheHold() = runTest {
        val queue = queue()

        queue.commit("a", saving(SHOW_DELAY_MILLIS - 1))
        pass(SHOW_DELAY_MILLIS - 2)
        assertEquals(SaveStatus.Idle, queue.status)
        pass(1)
        assertEquals(SaveStatus.Saved, queue.status)
        pass(SAVED_HOLD_MILLIS - 1)
        assertEquals(SaveStatus.Saved, queue.status)
        pass(1)
        assertEquals(SaveStatus.Idle, queue.status)
    }

    @Test
    fun aSlowSaveShowsSavingForItsMinimumTime() = runTest {
        val queue = queue()

        queue.commit("a", saving(SHOW_DELAY_MILLIS + 10))
        pass(SHOW_DELAY_MILLIS)
        assertEquals(SaveStatus.Saving, queue.status)
        pass(MIN_SAVING_MILLIS - 1)
        assertEquals(SaveStatus.Saving, queue.status)
        pass(1)
        assertEquals(SaveStatus.Saved, queue.status)
    }

    @Test
    fun aSaveDuringTheMinimumTimeKeepsSavingOnScreen() = runTest {
        val queue = queue()

        queue.commit("a", saving(SHOW_DELAY_MILLIS + 10))
        pass(SHOW_DELAY_MILLIS + 100)
        queue.commit("b", saving(MIN_SAVING_MILLIS))
        pass(MIN_SAVING_MILLIS - 1)
        assertEquals(SaveStatus.Saving, queue.status)
        pass(1)
        assertEquals(SaveStatus.Saved, queue.status)
    }

    @Test
    fun aFastSaveWhileSavedShowsRestartsTheHoldInPlace() = runTest {
        val queue = queue()
        queue.commit("a", saving(0))
        pass(SAVED_HOLD_MILLIS - 50)

        queue.commit("b", saving(100))
        pass(100)
        assertEquals(SaveStatus.Saved, queue.status)
        pass(SAVED_HOLD_MILLIS - 1)
        assertEquals(SaveStatus.Saved, queue.status)
        pass(1)
        assertEquals(SaveStatus.Idle, queue.status)
    }

    @Test
    fun savesRunOneAtATimeAndAWaitingOneIsReplaced() = runTest {
        val queue = queue()
        val log = mutableListOf<String>()
        fun logged(name: String): suspend () -> Unit = {
            log += "$name starts"
            delay(10)
            log += "$name ends"
        }

        queue.commit("a", logged("a1"))
        runCurrent()
        queue.commit("a", logged("a2"))
        queue.commit("b", logged("b"))
        queue.commit("a", logged("a3"))

        assertTrue(queue.flush())
        assertEquals(
            listOf("a1 starts", "a1 ends", "a3 starts", "a3 ends", "b starts", "b ends"),
            log,
        )
    }

    @Test
    fun savingAKeyAgainKeepsTheFailuresOfOtherKeys() = runTest {
        val queue = queue()
        queue.commit("a", saving(0, offline))
        queue.commit("b", saving(0, refused))
        assertFalse(queue.flush())
        runCurrent()
        assertEquals(SaveStatus.Failed(mapOf("a" to offline, "b" to refused)), queue.status)

        queue.commit("a", saving(0))
        assertFalse(queue.flush())
        runCurrent()

        assertEquals(SaveStatus.Failed(mapOf("b" to refused)), queue.status)
        assertFalse(queue.hasFailed("a"))
        assertTrue(queue.hasFailed("b"))
    }

    @Test
    fun aRetryRunsOnlyTheSavesNoRefusedFieldHoldsBack() = runTest {
        val queue = queue()
        val runs = mutableListOf<String>()
        queue.commit("a") {
            runs += "a"
            if (runs.count { it == "a" } == 1) throw ServiceException(offline)
        }
        queue.commit("b") {
            runs += "b"
            throw ServiceException(refused)
        }
        queue.flush()

        queue.retry()
        assertFalse(queue.flush())
        runCurrent()

        assertEquals(listOf("a", "b", "a"), runs)
        assertEquals(SaveStatus.Failed(mapOf("b" to refused)), queue.status)
    }

    @Test
    fun savingTheOnlyFailedKeyAgainHidesItsFailureAtOnce() = runTest {
        val restarts =
            listOf<SaveQueue.() -> Unit>(
                { commit("a", saving(SHOW_DELAY_MILLIS + 10)) },
                { retry() },
            )
        for (restart in restarts) {
            val queue = queue()
            var failing = true
            queue.commit("a") {
                delay(if (failing) 0 else SHOW_DELAY_MILLIS + 10)
                if (failing) throw ServiceException(offline)
            }
            runCurrent()
            assertEquals(SaveStatus.Failed(mapOf("a" to offline)), queue.status)

            failing = false
            queue.restart()
            assertEquals(SaveStatus.Idle, queue.status)
            pass(SHOW_DELAY_MILLIS - 1)
            assertEquals(SaveStatus.Idle, queue.status)
            pass(1)
            assertEquals(SaveStatus.Saving, queue.status)
        }
    }

    @Test
    fun aFailureShowsWhileALaterKeyStillRuns() = runTest {
        val queue = queue()

        queue.commit("a", saving(10, offline))
        queue.commit("b", saving(SHOW_DELAY_MILLIS * 2))
        pass(10)
        assertTrue(queue.isBusy)
        assertEquals(SaveStatus.Failed(mapOf("a" to offline)), queue.status)

        pass(SHOW_DELAY_MILLIS - 10)
        assertEquals(SaveStatus.Saving, queue.status)
        pass(MIN_SAVING_MILLIS)
        assertEquals(SaveStatus.Failed(mapOf("a" to offline)), queue.status)
    }

    @Test
    fun discardingEveryFailureReturnsToIdle() = runTest {
        val queue = queue()
        queue.commit("a", saving(0, offline))
        queue.commit("b", saving(0, refused))
        queue.flush()
        runCurrent()

        queue.discard("a")
        runCurrent()
        assertEquals(SaveStatus.Failed(mapOf("b" to refused)), queue.status)
        queue.discard()
        runCurrent()

        assertEquals(SaveStatus.Idle, queue.status)
        assertFalse(queue.hasUnsaved)
    }

    @Test
    fun discardingDropsWaitingSavesAndTheFailureOfTheRunningOne() = runTest {
        val queue = queue()
        var ran = false
        queue.commit("a", saving(10, offline))
        runCurrent()
        queue.commit("b") { ran = true }
        assertTrue(queue.hasUnsaved)

        queue.discard()
        val flushed = async { queue.flush() }
        advanceUntilIdle()

        assertTrue(flushed.await())
        assertFalse(ran)
        assertEquals(SaveStatus.Idle, queue.status)
    }
}
