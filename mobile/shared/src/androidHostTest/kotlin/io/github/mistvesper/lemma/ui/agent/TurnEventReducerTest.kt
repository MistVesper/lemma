package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.client.AgentStreamEvent
import io.github.mistvesper.lemma.client.ClientInputDelivery
import io.github.mistvesper.lemma.client.ClientQueuedInput
import io.github.mistvesper.lemma.client.MessageStatus
import io.github.mistvesper.lemma.i18n.UiText
import kotlin.test.Test
import kotlin.test.assertEquals

class TurnEventReducerTest {

    private val earlier = UiMessage("a0", MessageRole.Assistant, listOf(UiBlock.Text("Hi")))
    private val question =
        UiMessage("local-0", MessageRole.User, listOf(UiBlock.Text("Weather?")), parentId = "a0")
    private val placeholder =
        UiMessage(
            "local-1",
            MessageRole.Assistant,
            status = MessageStatus.Streaming,
            providerId = "openai",
            model = "gpt-4o",
            parentId = "local-0",
        )

    private fun reduce(vararg events: AgentStreamEvent): List<UiMessage> {
        val reducer = TurnEventReducer(question.id, placeholder.id)
        return events.fold(listOf(earlier, question, placeholder)) { messages, event ->
            reducer.apply(messages, event)
        }
    }

    @Test
    fun firstStepTakesOverPlaceholderAndLaterStepsSettlePreviousOnes() {
        val messages =
            reduce(
                AgentStreamEvent.TurnStarted(1, "q1", "a0", "Weather?", "openai", "gpt-4o"),
                AgentStreamEvent.StepStarted(2, "a1", "q1", "openai", "gpt-4o"),
                AgentStreamEvent.TextDelta(3, 0, "Let me check."),
                AgentStreamEvent.StepStarted(4, "a2", "t1", "openai", "gpt-4o"),
                AgentStreamEvent.TextDelta(5, 0, "Sunny"),
                AgentStreamEvent.TurnDone(6),
            )

        assertEquals(
            listOf(
                earlier,
                question.copy(id = "q1"),
                placeholder.copy(
                    id = "a1",
                    blocks = listOf(UiBlock.Text("Let me check.")),
                    status = MessageStatus.Done,
                    parentId = "q1",
                ),
                placeholder.copy(
                    id = "a2",
                    blocks = listOf(UiBlock.Text("Sunny")),
                    status = MessageStatus.Done,
                    parentId = "a1",
                ),
            ),
            messages,
        )
    }

    @Test
    fun blocksMaintainBlockIndexOrderAndCloseOpenThinkingWhenOtherBlocksStream() {
        val messages =
            reduce(
                AgentStreamEvent.StepStarted(1, "a1", "local-0", "openai", "gpt-4o"),
                AgentStreamEvent.ThinkingDelta(2, 0, "Hmm", occurredAt = 1_000),
                AgentStreamEvent.ThinkingDelta(3, 0, ", rain?", occurredAt = 2_000),
                AgentStreamEvent.TextDelta(4, 2, "Sunny", occurredAt = 3_500),
                AgentStreamEvent.TextDelta(5, 2, " today", occurredAt = 3_600),
                AgentStreamEvent.ToolCallStarted(6, 1, "c1", "bash", """{"cmd":"date"}""", 3_700),
                AgentStreamEvent.ThinkingDelta(7, 3, "Double check", occurredAt = null),
                AgentStreamEvent.ThinkingDelta(8, 3, " now", occurredAt = 4_000),
                AgentStreamEvent.ThinkingDelta(9, 4, "Final", occurredAt = 4_500),
                AgentStreamEvent.TurnDone(10, occurredAt = 5_000),
            )

        assertEquals(
            listOf(
                UiBlock.Thinking("Hmm, rain?", 1_000, 3_500),
                UiToolCall(
                    "c1",
                    "bash",
                    """{"cmd":"date"}""",
                    running = false,
                    startedAt = 3_700,
                ),
                UiBlock.Text("Sunny today"),
                UiBlock.Thinking("Double check now", 4_000, 4_500),
                UiBlock.Thinking("Final", 4_500, 5_000),
            ),
            messages.last().blocks,
        )
    }

    @Test
    fun toolCallsStreamLiveOutputUpdatesAndSettleWithDetails() {
        val running =
            reduce(
                AgentStreamEvent.StepStarted(1, "a1", "local-0", "openai", "gpt-4o"),
                AgentStreamEvent.TextDelta(2, 0, "Checking"),
                AgentStreamEvent.ToolCallStarted(3, 1, "c1", "bash", """{"cmd":"run"}""", 1_000),
                AgentStreamEvent.ToolCallStarted(
                    4,
                    2,
                    "c2",
                    "read_file",
                    """{"path":"a"}""",
                    1_100,
                ),
                AgentStreamEvent.ToolCallUpdated(5, "c1", "line 1\n", 1_200),
                AgentStreamEvent.ToolCallUpdated(6, "c1", "line 2", 1_300),
                AgentStreamEvent.ToolCallFinished(
                    seq = 7,
                    callId = "c2",
                    content = "no such file",
                    isError = true,
                    details = """{"path":"a"}""",
                    occurredAt = 1_400,
                ),
            )

        assertEquals(
            listOf(
                UiToolCall(
                    "c1",
                    "bash",
                    """{"cmd":"run"}""",
                    running = true,
                    output = "line 1\nline 2",
                    startedAt = 1_000,
                ),
                UiToolCall(
                    "c2",
                    "read_file",
                    """{"path":"a"}""",
                    running = false,
                    output = "no such file",
                    details = """{"path":"a"}""",
                    isError = true,
                    startedAt = 1_100,
                    finishedAt = 1_400,
                ),
            ),
            running.last().toolCalls,
        )
    }

    @Test
    fun steeredAndFollowUpTurnsJoinTheSameStream() {
        val reducer = TurnEventReducer(null, "a0")
        val initial =
            listOf(
                UiMessage("q0", MessageRole.User, listOf(UiBlock.Text("Hi"))),
                earlier.copy(parentId = "q0"),
            )
        val replayed =
            reducer.apply(
                initial,
                AgentStreamEvent.TurnStarted(1, "q0", null, "Hi", "openai", "gpt-4o"),
            )
        assertEquals(listOf("q0", "q0:reply"), replayed.map { it.id })

        val step1 =
            reducer.apply(
                replayed,
                AgentStreamEvent.StepStarted(2, "a1", "q0", "openai", "gpt-4o"),
            )
        val withTool =
            reducer.apply(
                step1,
                AgentStreamEvent.ToolCallStarted(3, 0, "c1", "bash", "{}", 1_000),
            )
        val steered =
            reducer.apply(
                withTool,
                AgentStreamEvent.TurnStarted(4, "q1", "t1", "Steer!", "openai", "m2", 2_000),
            )
        assertEquals(listOf("q0", "a1", "q1", "q1:reply"), steered.map { it.id })
        assertEquals(MessageStatus.Done, steered[1].status)
        assertEquals("a1", steered[2].parentId)

        val doneSteer =
            reducer.apply(
                reducer.apply(
                    steered,
                    AgentStreamEvent.StepStarted(5, "a2", "q1", "openai", "m2"),
                ),
                AgentStreamEvent.TurnDone(6),
            )
        val followedUp =
            reducer.apply(
                doneSteer,
                AgentStreamEvent.TurnStarted(7, "q2", "a2", "Next?", "openai", "gpt-4o", 3_000),
            )
        assertEquals(listOf("q0", "a1", "q1", "a2", "q2", "q2:reply"), followedUp.map { it.id })
        assertEquals("a2", followedUp[4].parentId)
    }

    @Test
    fun rootTurnWithoutInitialPlaceholderAppendsRootQuestionAndReply() {
        val rootTurn =
            TurnEventReducer(null, "")
                .apply(
                    emptyList(),
                    AgentStreamEvent.TurnStarted(1, "root-q", null, "Root", "openai", "gpt-4o"),
                )
        assertEquals(listOf("root-q", "root-q:reply"), rootTurn.map { it.id })
        assertEquals(null, rootTurn.first().parentId)
    }

    @Test
    fun abortErrorFailQueueUpdatedAndUnknownEventsSettleOrPreserveMessages() {
        assertEquals(
            MessageStatus.Aborted,
            reduce(
                    AgentStreamEvent.ThinkingDelta(1, 0, "Untimed"),
                    AgentStreamEvent.TurnAborted(2),
                )
                .last()
                .status,
        )

        val failed =
            reduce(
                    AgentStreamEvent.TextDelta(1, 0, "Sun"),
                    AgentStreamEvent.TurnError(2, "boom"),
                )
                .last()
        assertEquals(MessageStatus.Error, failed.status)
        assertEquals(UiText.Raw("boom"), failed.error)
        assertEquals("Sun", failed.content)

        val reducer = TurnEventReducer(question.id, placeholder.id)
        val failedDirectly =
            reducer.fail(listOf(earlier, question, placeholder), UiText.Raw("offline"))
        assertEquals(UiText.Raw("offline"), failedDirectly.last().error)

        val queued =
            ClientQueuedInput("q2", "Next", "openai", "gpt-4o", ClientInputDelivery.FollowUp)
        assertEquals(
            listOf(earlier, question.copy(id = "q1"), placeholder.copy(parentId = "q1")),
            reduce(
                AgentStreamEvent.TurnStarted(1, "q1", "a0", "Weather?", "openai", "gpt-4o"),
                AgentStreamEvent.QueueUpdated(2, listOf(queued)),
                AgentStreamEvent.Unknown(3),
            ),
        )

        val stepWithoutPlaceholder =
            TurnEventReducer(null, "a0")
                .apply(
                    listOf(earlier),
                    AgentStreamEvent.StepStarted(1, "a1", "a0", "openai", "gpt-4o"),
                )
        assertEquals(listOf("a0", "a1"), stepWithoutPlaceholder.map { it.id })
        assertEquals("a0", stepWithoutPlaceholder.last().parentId)
    }
}
