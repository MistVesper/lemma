package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.gen.lemma.v1.MessageRole
import io.github.mistvesper.gen.lemma.v1.MessageStatus
import io.github.mistvesper.gen.lemma.v1.blockDelta
import io.github.mistvesper.gen.lemma.v1.stepStarted
import io.github.mistvesper.gen.lemma.v1.textDelta
import io.github.mistvesper.gen.lemma.v1.thinkingDelta
import io.github.mistvesper.gen.lemma.v1.toolCallStarted
import io.github.mistvesper.lemma.client.epochMillis
import io.github.mistvesper.lemma.client.epochTimestamp
import io.github.mistvesper.lemma.client.generalFailure
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertSame

class PartialMessageTest {

    private val at = epochTimestamp(2_000)
    private val streaming = MessageStatus.MESSAGE_STATUS_UNSPECIFIED

    private fun text(index: Int, content: String) = blockDelta {
        blockIndex = index
        text = textDelta { this.content = content }
    }

    private fun thinking(index: Int, content: String) = blockDelta {
        blockIndex = index
        thinking = thinkingDelta { this.content = content }
    }

    @Test
    fun questionsAndStepsCarryTheirIdsSourceAndTime() {
        val asked = userMessage("q1", "a0", "Hi", at)
        val step =
            assistantStep(
                stepStarted {
                    messageId = "a1"
                    parentId = "q1"
                    providerId = "openai"
                    model = "gpt-4o"
                },
                at,
            )

        assertEquals(
            listOf("q1", "a0", MessageRole.MESSAGE_ROLE_USER, "Hi", 2_000L, streaming),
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
                step.blocksCount,
            ),
        )
    }

    @Test
    fun toolResultsAndOutcomesCarryTheirCallStatusAndTime() {
        val call = toolCallStarted {
            callId = "c1"
            name = "bash"
        }
        val running = runningToolResult(call, "a1", at)
        val bare = runningToolResult(call, null, null)
        val failure = generalFailure("boom")
        val outcome = outcomeMessage("q1", MessageStatus.MESSAGE_STATUS_ERROR, failure, at)

        assertEquals(
            listOf("tool-call:c1", "a1", "c1", "bash", 2_000L, 2_000L),
            listOf(
                running.id,
                running.parentId,
                running.toolResult.toolCallId,
                running.toolResult.toolName,
                running.createdAtMillis,
                running.toolResult.startedAt.epochMillis(),
            ),
        )
        assertEquals(
            listOf(null, null, false),
            listOf(bare.parentIdOrNull, bare.createdAtMillis, bare.toolResult.hasStartedAt()),
        )
        assertEquals(
            listOf("q1:outcome", "q1", MessageStatus.MESSAGE_STATUS_ERROR, failure, 2_000L),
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
            outcomeMessage("q1", MessageStatus.MESSAGE_STATUS_ABORTED, null, null).createdAtMillis,
        )
        assertFalse(
            outcomeMessage("q1", MessageStatus.MESSAGE_STATUS_ABORTED, null, at).hasFailure()
        )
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
            step.withBlockDelta(text(1, "lo"), at).blocksList,
        )
        assertEquals(
            listOf(thinkingOf("plan", startedAt = 1_000), textOf("Hel"), textOf("!")),
            step.withBlockDelta(text(0, "!"), null).blocksList,
        )
        assertEquals(
            listOf(textOf("x")),
            stepOf("a2", "q1", status = streaming).withBlockDelta(text(3, "x"), at).blocksList,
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
            step.withBlockDelta(thinking(1, "+"), at).blocksList,
        )
        assertEquals(
            step.blocksList + thinkingOf("new"),
            step.withBlockDelta(thinking(3, "new"), null).blocksList,
        )
        assertEquals(
            listOf(thinkingOf("x", startedAt = 2_000)),
            stepOf("a2", "q1", status = streaming).withBlockDelta(thinking(0, "x"), at).blocksList,
        )
        assertSame(step, step.withBlockDelta(blockDelta { blockIndex = 0 }, at))
    }

    @Test
    fun toolOutputAppendsToTheRunningResult() {
        val running = runningToolResult(toolCallStarted { callId = "c1" }, "a1", null)

        assertEquals("Friday", running.withToolOutput("Fri").withToolOutput("day").content)
    }

    @Test
    fun settlingLocallyKeepsAnUnchangedMessageAndClosesOpenThinking() {
        val failure = generalFailure("boom")
        val settled = stepOf("a1", "q1", textOf("x"))
        val failed = settled.withStatus(MessageStatus.MESSAGE_STATUS_ERROR, failure, at)
        val open = stepOf("a2", "q1", thinkingOf("p", startedAt = 1_000), status = streaming)

        assertSame(settled, settled.withStatus(MessageStatus.MESSAGE_STATUS_DONE, null, at))
        assertSame(failed, failed.withStatus(MessageStatus.MESSAGE_STATUS_ERROR, failure, at))
        assertEquals(MessageStatus.MESSAGE_STATUS_ERROR to failure, failed.status to failed.failure)
        assertEquals(
            generalFailure("late"),
            failed
                .withStatus(MessageStatus.MESSAGE_STATUS_ERROR, generalFailure("late"), at)
                .failure,
        )
        assertFalse(settled.withStatus(MessageStatus.MESSAGE_STATUS_DONE, null, at).hasFailure())
        assertEquals(
            listOf(thinkingOf("p", 1_000, 2_000)),
            open.withStatus(streaming, null, at).blocksList,
        )
    }
}
