package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.gen.lemma.v1.Message
import io.github.mistvesper.gen.lemma.v1.MessageRole
import io.github.mistvesper.gen.lemma.v1.MessageStatus
import io.github.mistvesper.lemma.client.epochTimestamp
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertSame

class LiveStateTest {

    private val at = epochTimestamp(9_000)
    private val earlier = listOf(askOf("q1"), stepOf("a1", "q1", textOf("Hi")))
    private val asked = userMessage("q2", "a1", "More", null)

    private fun open(leafId: String, vararg unsettled: Message) =
        WatchState(earlier, leafId, openLive(unsettled.toList()))

    @Test
    fun aClosedTurnStaysAsItIs() {
        val closed = open("a1").let { it.copy(live = it.live.copy(turnOpen = false)) }

        assertSame(closed, closeTurn(closed, MessageStatus.MESSAGE_STATUS_ERROR, "boom", at))
    }

    @Test
    fun aDoneTurnKeepsItsMessagesAndLeaf() {
        val done = closeTurn(open("a1"), MessageStatus.MESSAGE_STATUS_DONE, "", at)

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
                status = MessageStatus.MESSAGE_STATUS_UNSPECIFIED,
            )

        val aborted =
            closeTurn(open("a2", asked, step), MessageStatus.MESSAGE_STATUS_ABORTED, "", at)

        assertEquals(listOf("q1", "a1", "q2", "a2"), aborted.messages.map { it.id })
        assertEquals(
            listOf(MessageStatus.MESSAGE_STATUS_DONE, MessageStatus.MESSAGE_STATUS_ABORTED),
            aborted.messages.drop(2).map { it.status },
        )
        assertEquals(listOf(thinkingOf("p", 8_000, 9_000)), aborted.messages.last().blocksList)
        assertEquals(emptyList(), aborted.live.unsettled)
        assertSame(earlier[1], aborted.messages[1])
    }

    @Test
    fun anErrorMarksTheSettledLeafStepWithItsText() {
        val failed = closeTurn(open("a1"), MessageStatus.MESSAGE_STATUS_ERROR, "boom", at)

        assertEquals(
            listOf("a1", MessageStatus.MESSAGE_STATUS_ERROR, "boom"),
            failed.messages.last().let { listOf(it.id, it.status, it.error) },
        )
        assertSame(earlier[0], failed.messages[0])
        assertEquals("a1", failed.leafId)
    }

    @Test
    fun aTurnWithoutAStepAtItsLeafEndsWithAnOutcomeMessage() {
        val failed = closeTurn(open("q2", asked), MessageStatus.MESSAGE_STATUS_ERROR, "offline", at)

        assertEquals(
            listOf("q2:outcome", "q2", MessageRole.MESSAGE_ROLE_ASSISTANT, "offline"),
            failed.messages.last().let { listOf(it.id, it.parentId, it.role, it.error) },
        )
        assertEquals("q2:outcome", failed.leafId)
    }

    @Test
    fun anUnknownLeafKeepsTheMessages() {
        val failed = closeTurn(open("gone"), MessageStatus.MESSAGE_STATUS_ERROR, "x", at)

        assertSame(earlier, failed.messages)
        assertEquals("gone", failed.leafId)
    }
}
