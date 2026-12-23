package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.client.failure
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.Message
import io.github.mistvesper.lemma.core.MessageRole
import io.github.mistvesper.lemma.core.MessageStatus
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertSame

class LiveStateTest {

    private val at = 9_000L
    private val earlier = listOf(askOf("q1"), stepOf("a1", "q1", textOf("Hi")))
    private val asked = userMessage("q2", "a1", "More", null)
    private val interrupted = failure(FailureReason.ReplyInterrupted, "stream closed")

    private fun open(leafId: String, vararg unsettled: Message) =
        WatchState(earlier, leafId, openLive(unsettled.toList()))

    @Test
    fun aClosedTurnStaysAsItIs() {
        val closed = open("a1").let { it.copy(live = it.live.copy(turnOpen = false)) }

        assertSame(closed, closeTurn(closed, MessageStatus.ERROR, interrupted, at))
    }

    @Test
    fun aDoneTurnKeepsItsMessagesAndLeaf() {
        val done = closeTurn(open("a1"), MessageStatus.DONE, null, at)

        assertSame(earlier, done.messages)
        assertEquals("a1", done.leafId)
        assertFalse(done.live.turnOpen)
    }

    @Test
    fun partialMessagesSettleLocallyAndAnAbortMarksTheStreamingStep() {
        val step =
            stepOf(
                "a2",
                "q2",
                thinkingOf("p", startedAt = 8_000),
                status = MessageStatus.DONE,
            )

        val aborted = closeTurn(open("a2", asked, step), MessageStatus.ABORTED, null, at)

        assertEquals(listOf("q1", "a1", "q2", "a2"), aborted.messages.map { it.id })
        assertEquals(
            listOf(MessageStatus.DONE, MessageStatus.ABORTED),
            aborted.messages.drop(2).map { it.status },
        )
        assertEquals(listOf(thinkingOf("p", 8_000, 9_000)), aborted.messages.last().blocks)
        assertEquals(emptyList(), aborted.live.unsettled)
        assertSame(earlier[1], aborted.messages[1])
    }

    @Test
    fun anErrorMarksTheSettledLeafStepWithItsFailure() {
        val failed = closeTurn(open("a1"), MessageStatus.ERROR, interrupted, at)

        assertEquals(
            listOf("a1", MessageStatus.ERROR, interrupted),
            failed.messages.last().let { listOf(it.id, it.status, it.failure) },
        )
        assertSame(earlier[0], failed.messages[0])
        assertEquals("a1", failed.leafId)
    }

    @Test
    fun aTurnWithoutAStepAtItsLeafEndsWithAnOutcomeMessage() {
        val failed = closeTurn(open("q2", asked), MessageStatus.ERROR, interrupted, at)

        assertEquals(
            listOf("q2:outcome", "q2", MessageRole.ASSISTANT, interrupted),
            failed.messages.last().let { listOf(it.id, it.parentId, it.role, it.failure) },
        )
        assertEquals("q2:outcome", failed.leafId)
    }

    @Test
    fun anUnknownLeafKeepsTheMessages() {
        val failed = closeTurn(open("gone"), MessageStatus.ERROR, interrupted, at)

        assertSame(earlier, failed.messages)
        assertEquals("gone", failed.leafId)
    }
}
