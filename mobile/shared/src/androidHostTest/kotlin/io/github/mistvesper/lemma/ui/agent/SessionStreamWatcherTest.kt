package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.gen.lemma.v1.DataLoss
import io.github.mistvesper.gen.lemma.v1.FailedPrecondition
import io.github.mistvesper.gen.lemma.v1.Failure
import io.github.mistvesper.gen.lemma.v1.FieldViolation
import io.github.mistvesper.gen.lemma.v1.NotFound
import io.github.mistvesper.gen.lemma.v1.WatchSessionResponse
import io.github.mistvesper.gen.lemma.v1.turnAborted
import io.github.mistvesper.gen.lemma.v1.turnError
import io.github.mistvesper.gen.lemma.v1.turnOutcome
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.dataLossFailure
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.failedPreconditionFailure
import io.github.mistvesper.lemma.client.fieldFailure
import io.github.mistvesper.lemma.client.generalFailure
import io.github.mistvesper.lemma.client.notFoundFailure
import io.github.mistvesper.lemma.client.requestTimeoutFailure
import io.github.mistvesper.lemma.client.sampleTextDelta
import io.github.mistvesper.lemma.client.sampleWatchFrame
import io.github.mistvesper.lemma.client.violation
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.emptyFlow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.advanceTimeBy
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

    private fun alwaysBroken(): WatchHandlers =
        WatchHandlers(
            open = { afterSeq, epoch ->
                opened += afterSeq to epoch
                flow { throw ServiceException(requestTimeoutFailure()) }
            },
            onReconnecting = { reconnecting += it },
            onBatch = { events -> batches += events.map { it.seq } },
            onRestart = { true },
        )

    private fun delta(seq: Long) = sampleTextDelta(seq, 0, "x")

    private fun broken(vararg frames: WatchSessionResponse): Flow<WatchSessionResponse> = flow {
        frames.forEach { emit(it) }
        throw ServiceException(requestTimeoutFailure())
    }

    private val failed = turnOutcome { error = turnError { failure = generalFailure("boom") } }
    private val aborted = turnOutcome { this.aborted = turnAborted {} }

    @Test
    fun onlyUnavailableAndInternalFailuresReconnect() {
        val reconnecting =
            listOf(engineDisconnectedFailure(), requestTimeoutFailure(), generalFailure())
        val ending =
            listOf(
                notFoundFailure(NotFound.Resource.RESOURCE_SESSION),
                failedPreconditionFailure(FailedPrecondition.Reason.REASON_SESSION_BUSY),
                dataLossFailure(DataLoss.Reason.REASON_API_KEY_UNREADABLE),
                fieldFailure(
                    listOf(
                        violation(
                            FieldViolation.Field.FIELD_SESSION_TITLE,
                            FieldViolation.Rule.RULE_REQUIRED,
                        )
                    )
                ),
                Failure.getDefaultInstance(),
            )

        assertTrue(reconnecting.all(::reconnectsAfter))
        assertTrue(ending.none(::reconnectsAfter))
    }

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
    fun theWatchReconnectsWhileItIsActive() = runTest {
        val handlers = alwaysBroken()
        val watch = launch { watchSessionStream(handlers, resumeBackoffMillis = 10) }

        advanceTimeBy(60_000)

        assertTrue(watch.isActive)
        assertEquals(15, opened.size)
        assertEquals(listOf(true), reconnecting)

        watch.cancel()
    }

    @Test
    fun unavailableAndInternalFailuresReconnect() = runTest {
        val outcome =
            watchSessionStream(
                handlers(
                    flow { throw ServiceException(engineDisconnectedFailure()) },
                    flow { throw ServiceException(requestTimeoutFailure()) },
                    flow { throw ServiceException(generalFailure()) },
                    flowOf(sampleWatchFrame(delta(1), lastOutcome = failed)),
                ),
                resumeBackoffMillis = 10,
            )

        assertEquals(WatchOutcome.Completed(failed), outcome)
        assertEquals(4, opened.size)
        assertEquals(70, currentTime)
    }

    @Test
    fun aFailureTheEngineAnsweredEndsTheWatchWithoutRetrying() = runTest {
        val outcome =
            watchSessionStream(
                handlers(
                    flow { throw ServiceException(requestTimeoutFailure()) },
                    flow {
                        throw ServiceException(notFoundFailure(NotFound.Resource.RESOURCE_SESSION))
                    },
                    flowOf(sampleWatchFrame(delta(1))),
                ),
                resumeBackoffMillis = 10,
            )

        assertEquals(
            WatchOutcome.Failed(notFoundFailure(NotFound.Resource.RESOURCE_SESSION)),
            outcome,
        )
        assertEquals(2, opened.size)
        assertEquals(listOf(true, false), reconnecting)
        assertEquals(10, currentTime)
    }

    @Test
    fun aFieldViolationEndsTheWatchWithoutRetrying() = runTest {
        val failure =
            fieldFailure(
                listOf(
                    violation(
                        FieldViolation.Field.FIELD_SESSION_TITLE,
                        FieldViolation.Rule.RULE_REQUIRED,
                    )
                )
            )
        val outcome =
            watchSessionStream(
                handlers(
                    flow { throw ServiceException(failure) },
                    flowOf(sampleWatchFrame(delta(1))),
                ),
                resumeBackoffMillis = 10,
            )

        assertEquals(WatchOutcome.Failed(failure), outcome)
        assertEquals(1, opened.size)
        assertEquals(emptyList(), reconnecting)
        assertEquals(0, currentTime)
    }

    @Test
    fun theReconnectWaitDoublesPerConsecutiveFailureAndResetsAfterAFrame() = runTest {
        val outcome =
            watchSessionStream(
                handlers(
                    broken(),
                    broken(),
                    broken(sampleWatchFrame(delta(1), epoch = 7)),
                    broken(),
                    flowOf(sampleWatchFrame(delta(2), epoch = 7, lastOutcome = failed)),
                ),
                resumeBackoffMillis = 10,
            )

        assertEquals(WatchOutcome.Completed(failed), outcome)
        assertEquals(listOf(true, false, true, false), reconnecting)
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
        assertEquals(emptyList(), reconnecting)
        assertEquals(0, currentTime)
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
        assertEquals(0, currentTime)
    }

    @Test
    fun aStreamThatEndsWithoutAnyFrameCountsAsAFailedAttempt() = runTest {
        val outcome =
            watchSessionStream(
                handlers(
                    emptyFlow(),
                    emptyFlow(),
                    flowOf(sampleWatchFrame(delta(1))),
                    running = true,
                ),
                resumeBackoffMillis = 10,
            )

        assertEquals(WatchOutcome.Completed(null), outcome)
        assertEquals(listOf(0L to 0L, 0L to 0L, 0L to 0L), opened)
        assertEquals(listOf(listOf(1L)), batches)
        assertEquals(listOf(true, false), reconnecting)
        assertEquals(2, restarts)
        assertEquals(30, currentTime)
    }

    @Test
    fun anEmptyStreamAfterTheRunEndsCompletes() = runTest {
        val outcome = watchSessionStream(handlers(emptyFlow()), resumeBackoffMillis = 10)

        assertEquals(WatchOutcome.Completed(null), outcome)
        assertEquals(1, restarts)
        assertEquals(listOf(true, false), reconnecting)
        assertEquals(10, currentTime)
    }

    @Test
    fun anErrorOutsideServiceCallsEndsTheWatch() = runTest {
        val handlers =
            WatchHandlers(
                open = { _, _ -> flow { throw IllegalStateException("broken") } },
                onReconnecting = { reconnecting += it },
                onBatch = { events -> batches += events.map { it.seq } },
                onRestart = { true },
            )

        assertFailsWith<IllegalStateException> {
            watchSessionStream(handlers, resumeBackoffMillis = 10)
        }

        assertEquals(emptyList(), reconnecting)
        assertEquals(0, currentTime)
    }
}
