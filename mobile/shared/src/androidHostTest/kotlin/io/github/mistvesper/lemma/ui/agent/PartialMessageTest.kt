package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.client.failure
import io.github.mistvesper.lemma.core.BlockDelta
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.MessageRole
import io.github.mistvesper.lemma.core.MessageStatus
import io.github.mistvesper.lemma.core.StepStart
import io.github.mistvesper.lemma.core.ToolCallStart
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertSame

class PartialMessageTest {

    private val at = 2_000L
    private val streaming = MessageStatus.DONE

    private fun text(index: Int, content: String) =
        BlockDelta(blockIndex = index, content = content)

    private fun thinking(index: Int, content: String) =
        BlockDelta(blockIndex = index, content = content)

    @Test
    fun questionsAndStepsCarryTheirIdsSourceAndTime() {
        val asked = userMessage("q1", "a0", "Hi", at)
        val step =
            assistantStep(
                StepStart(
                    messageId = "a1",
                    parentId = "q1",
                    providerId = "openai",
                    model = "gpt-4o",
                ),
                at,
            )

        assertEquals(
            listOf("q1", "a0", MessageRole.USER, "Hi", 2_000L, streaming),
            listOf(
                asked.id,
                asked.parentId,
                asked.role,
                asked.content,
                asked.createdAtMillis,
                asked.status,
            ),
        )
        assertEquals(
            listOf("a1", "q1", "openai", "gpt-4o", 2_000L, 0),
            listOf(
                step.id,
                step.parentId,
                step.providerId,
                step.model,
                step.createdAtMillis,
                step.blocks.size,
            ),
        )
    }

    @Test
    fun toolResultsAndOutcomesCarryTheirCallStatusAndTime() {
        val call = ToolCallStart(blockIndex = 0, callId = "c1", name = "bash", arguments = "")
        val running = runningToolResult(call, "a1", at)
        val bare = runningToolResult(call, null, null)
        val boom = failure(FailureReason.Internal, "boom")
        val outcome = outcomeMessage("q1", MessageStatus.ERROR, boom, at)

        assertEquals(
            listOf("tool-call:c1", "a1", "c1", "bash", 2_000L, 2_000L),
            listOf(
                running.id,
                running.parentId,
                running.toolResult?.toolCallId,
                running.toolResult?.toolName,
                running.createdAtMillis,
                running.toolResult?.startedAt,
            ),
        )
        assertEquals(
            listOf(null, null, false),
            listOf(
                bare.parentIdOrNull,
                bare.createdAtMillis,
                bare.toolResult?.startedAt != null,
            ),
        )
        assertEquals(
            listOf("q1:outcome", "q1", MessageStatus.ERROR, boom, 2_000L),
            listOf(
                outcome.id,
                outcome.parentId,
                outcome.status,
                outcome.failure,
                outcome.createdAtMillis,
            ),
        )
        assertEquals(
            null,
            outcomeMessage("q1", MessageStatus.ABORTED, null, null).createdAtMillis,
        )
        assertFalse(outcomeMessage("q1", MessageStatus.ABORTED, null, at).failure != null)
    }

    @Test
    fun textDeltasGrowTheirBlockOrAddOneAndCloseOpenThinking() {
        val step =
            stepOf(
                "a1",
                "q1",
                thinkingOf("plan", startedAt = 1_000),
                textOf("Hel"),
                status = streaming,
            )

        assertEquals(
            listOf(thinkingOf("plan", 1_000, 2_000), textOf("Hello")),
            step.withBlockDelta(text(1, "lo"), thinking = false, at = at).blocks,
        )
        assertEquals(
            listOf(thinkingOf("plan", startedAt = 1_000), textOf("Hel"), textOf("!")),
            step.withBlockDelta(text(0, "!"), thinking = false, at = null).blocks,
        )
        assertEquals(
            listOf(textOf("x")),
            stepOf("a2", "q1", status = streaming)
                .withBlockDelta(text(3, "x"), thinking = false, at = at)
                .blocks,
        )
    }

    @Test
    fun thinkingDeltasGrowTheirBlockOrStartOneAndCloseTheOtherOpenBlocks() {
        val step =
            stepOf(
                "a1",
                "q1",
                thinkingOf("a", startedAt = 1_000),
                thinkingOf("b", startedAt = 1_500),
                thinkingOf("c", 100, 200),
                textOf("t"),
                status = streaming,
            )

        assertEquals(
            listOf(
                thinkingOf("a", 1_000, 2_000),
                thinkingOf("b+", startedAt = 1_500),
                thinkingOf("c", 100, 200),
                textOf("t"),
            ),
            step.withBlockDelta(thinking(1, "+"), thinking = true, at = at).blocks,
        )
        assertEquals(
            step.blocks + thinkingOf("new"),
            step.withBlockDelta(thinking(3, "new"), thinking = true, at = null).blocks,
        )
        assertEquals(
            listOf(thinkingOf("x", startedAt = 2_000)),
            stepOf("a2", "q1", status = streaming)
                .withBlockDelta(thinking(0, "x"), thinking = true, at = at)
                .blocks,
        )
    }

    @Test
    fun toolOutputAppendsToTheRunningResult() {
        val running = runningToolResult(ToolCallStart(0, "c1", "", ""), "a1", null)

        assertEquals("Friday", running.withToolOutput("Fri").withToolOutput("day").content)
    }

    @Test
    fun settlingLocallyKeepsAnUnchangedMessageAndClosesOpenThinking() {
        val boom = failure(FailureReason.Internal, "boom")
        val settled = stepOf("a1", "q1", textOf("x"))
        val failed = settled.withStatus(MessageStatus.ERROR, boom, at)
        val open = stepOf("a2", "q1", thinkingOf("p", startedAt = 1_000), status = streaming)

        assertSame(settled, settled.withStatus(MessageStatus.DONE, null, at))
        assertSame(failed, failed.withStatus(MessageStatus.ERROR, boom, at))
        assertEquals(MessageStatus.ERROR to boom, failed.status to failed.failure)
        assertEquals(
            failure(FailureReason.Internal, "late"),
            failed
                .withStatus(MessageStatus.ERROR, failure(FailureReason.Internal, "late"), at)
                .failure,
        )
        assertFalse(settled.withStatus(MessageStatus.DONE, null, at).failure != null)
        assertEquals(
            listOf(thinkingOf("p", 1_000, 2_000)),
            open.withStatus(streaming, null, at).blocks,
        )
    }
}
