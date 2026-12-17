package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.gen.lemma.v1.WatchSessionResponse
import io.github.mistvesper.gen.lemma.v1.turnAborted
import io.github.mistvesper.gen.lemma.v1.turnError
import io.github.mistvesper.gen.lemma.v1.turnOutcome
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.ServiceFailure
import io.github.mistvesper.lemma.client.sampleTextDelta
import io.github.mistvesper.lemma.client.sampleWatchFrame
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.emptyFlow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.test.currentTime
import kotlinx.coroutines.test.runTest

@OptIn(ExperimentalCoroutinesApi::class)
class SessionStreamWatcherTest {

    private val opened = mutableListOf<Pair<Long, Long>>()
    private val batches = mutableListOf<List<Long>>()
    private val reconnecting = mutableListOf<Boolean>()
    private var restarts = 0

    private fun handlers(
        vararg streams: Flow<WatchSessionResponse>,
        running: Boolean = false,
    ): WatchHandlers {
        val queue = ArrayDeque(streams.toList())
        return WatchHandlers(
            open = { afterSeq, epoch ->
                opened += afterSeq to epoch
                queue.removeFirst()
            },
            onReconnecting = { reconnecting += it },
            onBatch = { events -> batches += events.map { it.seq } },
            onRestart = {
                restarts++
                running
            },
        )
    }

    private fun delta(seq: Long) = sampleTextDelta(seq, 0, "x")

    private fun broken(vararg frames: WatchSessionResponse): Flow<WatchSessionResponse> = flow {
        frames.forEach { emit(it) }
        throw ServiceException(ServiceFailure.Timeout)
    }

    private val failed = turnOutcome { error = turnError { message = "boom" } }
    private val aborted = turnOutcome { this.aborted = turnAborted {} }

    @Test
    fun aBrokenStreamResumesAfterItsLastEventInItsEpoch() = runTest {
        val outcome =
            watchSessionStream(
                handlers(
                    broken(sampleWatchFrame(delta(1), delta(2), epoch = 7)),
                    broken(),
                    flowOf(
                        sampleWatchFrame(delta(3), epoch = 0, lastOutcome = failed),
                        sampleWatchFrame(epoch = 0),
                    ),
                ),
                resumeBackoffMillis = 10,
            )

        assertEquals(WatchOutcome.Completed(failed), outcome)
        assertEquals(listOf(0L to 0L, 2L to 7L, 2L to 7L), opened)
        assertEquals(listOf(listOf(1L, 2L), listOf(3L)), batches)
        assertEquals(listOf(true, false), reconnecting)
        assertEquals(30, currentTime)
    }

    @Test
    fun theWatchFailsAfterThreeResumes() = runTest {
        val outcome =
            watchSessionStream(
                handlers(broken(), broken(), broken(), broken()),
                resumeBackoffMillis = 10,
            )

        assertEquals(WatchOutcome.Failed(ServiceFailure.Timeout), outcome)
        assertEquals(4, opened.size)
        assertEquals(listOf(true, false), reconnecting)
        assertEquals(60, currentTime)
    }

    @Test
    fun aResetFrameWatchesARunningTurnAgainFromItsFirstEvent() = runTest {
        val outcome =
            watchSessionStream(
                handlers(
                    flowOf(
                        sampleWatchFrame(delta(1), delta(2), epoch = 3),
                        sampleWatchFrame(epoch = 4, reset = true),
                        sampleWatchFrame(delta(9), epoch = 4),
                    ),
                    flowOf(sampleWatchFrame(delta(1), epoch = 5)),
                    running = true,
                ),
                resumeBackoffMillis = 10,
            )

        assertEquals(WatchOutcome.Completed(null), outcome)
        assertEquals(listOf(0L to 0L, 0L to 0L), opened)
        assertEquals(listOf(listOf(1L, 2L), listOf(1L)), batches)
        assertEquals(1, restarts)
    }

    @Test
    fun aResetAfterTheRunEndsCompletesWithTheLastOutcome() = runTest {
        val outcome =
            watchSessionStream(
                handlers(flowOf(sampleWatchFrame(reset = true, lastOutcome = aborted))),
                resumeBackoffMillis = 10,
            )

        assertEquals(WatchOutcome.Completed(aborted), outcome)
        assertEquals(1, opened.size)
        assertEquals(1, restarts)
    }

    @Test
    fun aStreamThatEndsWithoutAnyFrameWatchesAgainWhileATurnRuns() = runTest {
        val outcome =
            watchSessionStream(
                handlers(emptyFlow(), flowOf(sampleWatchFrame(delta(1))), running = true),
                resumeBackoffMillis = 10,
            )

        assertEquals(WatchOutcome.Completed(null), outcome)
        assertEquals(listOf(0L to 0L, 0L to 0L), opened)
        assertEquals(listOf(listOf(1L)), batches)
        assertEquals(emptyList(), reconnecting)
    }

    @Test
    fun anEmptyStreamAfterTheRunEndsCompletes() = runTest {
        val outcome = watchSessionStream(handlers(emptyFlow()), resumeBackoffMillis = 10)

        assertEquals(WatchOutcome.Completed(null), outcome)
        assertEquals(1, restarts)
    }
}
