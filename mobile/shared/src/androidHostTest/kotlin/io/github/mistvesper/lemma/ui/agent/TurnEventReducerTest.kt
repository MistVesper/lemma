package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.gen.lemma.v1.InputDelivery
import io.github.mistvesper.gen.lemma.v1.MessageRole as ProtoMessageRole
import io.github.mistvesper.gen.lemma.v1.MessageStatus
import io.github.mistvesper.gen.lemma.v1.SessionEvent
import io.github.mistvesper.gen.lemma.v1.blockDelta
import io.github.mistvesper.gen.lemma.v1.contentBlock
import io.github.mistvesper.gen.lemma.v1.copy
import io.github.mistvesper.gen.lemma.v1.queuedInput
import io.github.mistvesper.gen.lemma.v1.sessionEvent
import io.github.mistvesper.gen.lemma.v1.textBlock
import io.github.mistvesper.gen.lemma.v1.toolCallBlock
import io.github.mistvesper.gen.lemma.v1.turnAborted
import io.github.mistvesper.gen.lemma.v1.turnDone
import io.github.mistvesper.gen.lemma.v1.turnError
import io.github.mistvesper.gen.lemma.v1.turnOutcome
import io.github.mistvesper.gen.lemma.v1.webSearchFinished
import io.github.mistvesper.gen.lemma.v1.webSearchStarted
import io.github.mistvesper.lemma.client.at
import io.github.mistvesper.lemma.client.epochTimestamp
import io.github.mistvesper.lemma.client.sampleMessage
import io.github.mistvesper.lemma.client.sampleMessageSettled
import io.github.mistvesper.lemma.client.sampleQueueUpdated
import io.github.mistvesper.lemma.client.sampleStepStarted
import io.github.mistvesper.lemma.client.sampleTextDelta
import io.github.mistvesper.lemma.client.sampleThinkingDelta
import io.github.mistvesper.lemma.client.sampleToolCallStarted
import io.github.mistvesper.lemma.client.sampleToolCallUpdated
import io.github.mistvesper.lemma.client.sampleToolMessage
import io.github.mistvesper.lemma.client.sampleTurnAborted
import io.github.mistvesper.lemma.client.sampleTurnDone
import io.github.mistvesper.lemma.client.sampleTurnError
import io.github.mistvesper.lemma.client.sampleTurnStarted
import io.github.mistvesper.lemma.client.withText
import io.github.mistvesper.lemma.i18n.UiText
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class TurnEventReducerTest {

    private val earlier = UiMessage("a0", MessageRole.Assistant, listOf(UiBlock.Text("Hi")))
    private val question =
        UiMessage("local-0", MessageRole.User, listOf(UiBlock.Text("Weather?")), parentId = "a0")
    private val placeholder =
        UiMessage(
            "local-1",
            MessageRole.Assistant,
            status = UiMessageStatus.Streaming,
            providerId = "openai",
            model = "gpt-4o",
            parentId = "local-0",
        )

    private fun reduce(vararg events: SessionEvent): List<UiMessage> {
        val reducer = TurnEventReducer(question.id, placeholder.id)
        return reducer
            .applyBatch(listOf(earlier, question, placeholder), events.toList())
            .liveMessages
    }

    @Test
    fun firstStepTakesOverPlaceholderAndLaterStepsSettlePreviousOnes() {
        val messages =
            reduce(
                sampleTurnStarted(1, "q1", parentId = "a0", content = "Weather?"),
                sampleStepStarted(2, "a1", "q1"),
                sampleTextDelta(3, 0, "Let me check."),
                sampleStepStarted(4, "a2", "t1"),
                sampleTextDelta(5, 0, "Sunny"),
                sampleTurnDone(6),
            )

        assertEquals(
            listOf(
                earlier,
                question.copy(id = "q1"),
                placeholder.copy(
                    id = "a1",
                    blocks = listOf(UiBlock.Text("Let me check.")),
                    status = UiMessageStatus.Done,
                    parentId = "q1",
                ),
                placeholder.copy(
                    id = "a2",
                    blocks = listOf(UiBlock.Text("Sunny")),
                    status = UiMessageStatus.Done,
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
                sampleStepStarted(1, "a1", "local-0"),
                sampleThinkingDelta(2, 0, "Hmm", at = 1_000),
                sampleThinkingDelta(3, 0, ", rain?", at = 2_000),
                sampleTextDelta(4, 2, "Sunny", at = 3_500),
                sampleTextDelta(5, 2, " today", at = 3_600),
                sampleToolCallStarted(6, 1, "c1", "bash", """{"cmd":"date"}"""),
                sampleToolCallStarted(7, 1, "c1", "bash", """{"cmd":"date"}""").at(3_700),
                sampleToolCallStarted(8, 1, "c1", "bash", """{"cmd":"date"}""").at(3_800),
                sampleThinkingDelta(9, 3, "Double check", at = null),
                sampleThinkingDelta(10, 3, " now", at = 4_000),
                sampleThinkingDelta(11, 4, "Final", at = 4_500),
                sampleTurnDone(12, at = 5_000),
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
    fun toolCallsStreamLiveOutputUpdatesAndSettleViaMessageSettled() {
        val settledTool =
            sampleToolMessage("t2", "a1", "c2", content = "no such file") {
                toolName = "read_file"
                isError = true
                details = """{"path":"a"}"""
                startedAt = epochTimestamp(1_100)
                finishedAt = epochTimestamp(1_400)
            }
        val running =
            reduce(
                sampleStepStarted(1, "a1", "local-0"),
                sampleTextDelta(2, 0, "Checking"),
                sampleToolCallStarted(3, 1, "c1", "bash", """{"cmd":"run"}""").at(1_000),
                sampleToolCallStarted(4, 2, "c2", "read_file", """{"path":"a"}""").at(1_100),
                sampleMessageSettled(5, settledAssistantWithTools(), at = 1_150),
                sampleToolCallUpdated(6, "c1", "line 1\n", at = 1_200),
                sampleToolCallUpdated(7, "c1", "line 2", at = 1_300),
                sampleMessageSettled(8, settledTool, at = 1_400),
            )

        val assistant = running.first { it.id == "a1" }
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
                UiToolCall("c3", "write_file", """{"path":"b"}""", running = true),
            ),
            assistant.toolCalls,
        )
        assertTrue(running.any { it.id == "t2" && it.role == MessageRole.Tool })
    }

    private fun settledAssistantWithTools() =
        sampleMessage("a1", ProtoMessageRole.MESSAGE_ROLE_ASSISTANT, "openai", "gpt-4o", "local-0")
            .copy {
                blocks.clear()
                blocks += contentBlock { text = textBlock { text = "Checking" } }
                blocks += contentBlock {
                    toolCall = toolCallBlock {
                        id = "c1"
                        name = "bash"
                        arguments = """{"cmd":"run"}"""
                    }
                }
                blocks += contentBlock {
                    toolCall = toolCallBlock {
                        id = "c2"
                        name = "read_file"
                        arguments = """{"path":"a"}"""
                    }
                }
                blocks += contentBlock {
                    toolCall = toolCallBlock {
                        id = "c3"
                        name = "write_file"
                        arguments = """{"path":"b"}"""
                    }
                }
            }

    @Test
    fun messageSettledHydratesUserPlaceholderAndStandaloneAssistantOrToolMessages() {
        val reducer = TurnEventReducer(question.id, placeholder.id)
        val userSettled =
            sampleMessage("q1", ProtoMessageRole.MESSAGE_ROLE_USER, parentId = "a0")
                .withText("Weather?")
        val afterUser =
            reducer.apply(
                listOf(earlier, question, placeholder),
                sampleMessageSettled(1, userSettled),
            )
        assertEquals(listOf("a0", "q1", "local-1"), afterUser.liveMessages.map { it.id })
        assertEquals("q1", afterUser.liveMessages.last().parentId)

        val standaloneUser =
            sampleMessage("q2", ProtoMessageRole.MESSAGE_ROLE_USER, parentId = "a0")
                .withText("Extra")
        val afterSecondUser =
            reducer.apply(afterUser.liveMessages, sampleMessageSettled(2, standaloneUser))
        assertTrue(afterSecondUser.liveMessages.any { it.id == "q2" })

        val plainTool =
            sampleMessage("t-no-meta", ProtoMessageRole.MESSAGE_ROLE_TOOL, parentId = "q1")
                .withText("raw")
        val afterPlainTool =
            reducer.apply(afterSecondUser.liveMessages, sampleMessageSettled(3, plainTool))
        assertTrue(afterPlainTool.liveMessages.any { it.id == "t-no-meta" })

        val unknownAssistant =
            sampleMessage("a-extra", ProtoMessageRole.MESSAGE_ROLE_ASSISTANT, parentId = "q1")
                .withText("ok")
                .copy {
                    status = MessageStatus.MESSAGE_STATUS_ERROR
                    error = "err"
                }
        val detachedReducer = TurnEventReducer(null, "missing-reply")
        val afterDetached =
            detachedReducer.apply(listOf(earlier), sampleMessageSettled(4, unknownAssistant))
        assertEquals(listOf("a0", "a-extra"), afterDetached.liveMessages.map { it.id })
        assertEquals(UiMessageStatus.Error, afterDetached.liveMessages.last().status)
    }

    @Test
    fun steeredAndFollowUpTurnsPromoteCompletedTurnsIntoBatchResult() {
        val reducer = TurnEventReducer(null, "a0")
        val initial =
            listOf(
                UiMessage("q0", MessageRole.User, listOf(UiBlock.Text("Hi"))),
                earlier.copy(parentId = "q0"),
            )
        val replayed = reducer.apply(initial, sampleTurnStarted(1, "q0", content = "Hi"))
        assertEquals(listOf("q0", "q0:reply"), replayed.liveMessages.map { it.id })

        val batch =
            reducer.applyBatch(
                replayed.liveMessages,
                listOf(
                    sampleStepStarted(2, "a1", "q0"),
                    sampleToolCallStarted(3, 0, "c1", "bash", "{}").at(1_000),
                    sampleTurnStarted(4, "q1", parentId = "a1", content = "Steer!") { model = "m2" }
                        .at(2_000),
                    sampleStepStarted(5, "a2", "q1", model = "m2"),
                    sampleTurnDone(6),
                    sampleTurnStarted(7, "q2", parentId = "a2", content = "Next?").at(3_000),
                ),
            )

        assertEquals(listOf("q0", "a1", "q1", "a2"), batch.completedMessages.map { it.id })
        assertEquals(UiMessageStatus.Done, batch.completedMessages[1].status)
        assertEquals(listOf("q2", "q2:reply"), batch.liveMessages.map { it.id })
        assertEquals("a2", batch.liveMessages.first().parentId)
    }

    @Test
    fun rootTurnWithoutInitialPlaceholderAppendsRootQuestionAndReply() {
        val rootTurn =
            TurnEventReducer(null, "")
                .apply(emptyList(), sampleTurnStarted(1, "root-q", parentId = "", content = "Root"))
        assertEquals(listOf("root-q", "root-q:reply"), rootTurn.liveMessages.map { it.id })
        assertEquals(null, rootTurn.liveMessages.first().parentId)

        val emptyPlaceholder = listOf(UiMessage("q-empty", MessageRole.User), earlier)
        val replayedEmpty =
            TurnEventReducer(null, "")
                .apply(emptyPlaceholder, sampleTurnStarted(2, "q-empty", content = ""))
        assertEquals("", replayedEmpty.liveMessages.first().content)
    }

    @Test
    fun abortErrorFailAndTurnOutcomeUpdateTerminalStatus() {
        val live = listOf(earlier, question, placeholder)
        assertEquals(
            UiMessageStatus.Aborted,
            reduce(sampleThinkingDelta(1, 0, "Untimed"), sampleTurnAborted(2)).last().status,
        )

        val failed = reduce(sampleTextDelta(1, 0, "Sun"), sampleTurnError(2, "boom")).last()
        assertEquals(UiMessageStatus.Error, failed.status)
        assertEquals(UiText.Raw("boom"), failed.error)
        assertEquals("Sun", failed.content)
        assertEquals(null, reduce(sampleTurnError(1, "")).last().error)

        val reducer = TurnEventReducer(question.id, placeholder.id)
        assertEquals(UiText.Raw("offline"), reducer.fail(live, UiText.Raw("offline")).last().error)
        assertEquals(
            null,
            reducer
                .applyOutcome(live, turnOutcome { error = turnError { message = "" } })
                .last()
                .error,
        )
        assertEquals(
            UiMessageStatus.Aborted,
            reducer.applyOutcome(live, turnOutcome { aborted = turnAborted {} }).last().status,
        )
        val outcomeErr =
            reducer
                .applyOutcome(live, turnOutcome { error = turnError { message = "oops" } })
                .last()
        assertEquals(UiMessageStatus.Error, outcomeErr.status)
        assertEquals(UiText.Raw("oops"), outcomeErr.error)
        assertEquals(
            UiMessageStatus.Done,
            reducer.applyOutcome(live, turnOutcome { done = turnDone {} }).last().status,
        )
        assertEquals(UiMessageStatus.Done, reducer.applyOutcome(live, turnOutcome {}).last().status)
    }

    @Test
    fun queueUpdatedIgnoredEventsAndStandaloneStepBehaveConsistently() {
        val queued = queuedInput {
            messageId = "q2"
            content = "Next"
            providerId = "openai"
            model = "gpt-4o"
            delivery = InputDelivery.INPUT_DELIVERY_FOLLOW_UP
        }
        val batch =
            TurnEventReducer(question.id, placeholder.id)
                .applyBatch(
                    listOf(earlier, question, placeholder),
                    listOf(
                        sampleTurnStarted(1, "q1", parentId = "a0", content = "Weather?"),
                        sampleQueueUpdated(2, listOf(queued)),
                        sessionEvent {
                            seq = 3
                            blockDelta = blockDelta { blockIndex = 0 }
                        },
                        sessionEvent {
                            seq = 4
                            webSearchStarted = webSearchStarted {
                                blockIndex = 0
                                id = "ws-1"
                                query = "q"
                            }
                        },
                        sessionEvent {
                            seq = 5
                            webSearchFinished = webSearchFinished {
                                id = "ws-1"
                                query = "q"
                            }
                        },
                        sessionEvent { seq = 6 },
                    ),
                )
        assertEquals(1, batch.queuedCount)
        assertEquals(
            listOf(earlier, question.copy(id = "q1"), placeholder.copy(parentId = "q1")),
            batch.liveMessages,
        )

        val stepWithoutPlaceholder =
            TurnEventReducer(null, "a0")
                .apply(listOf(earlier), sampleStepStarted(1, "a1", "a0"))
                .liveMessages
        assertEquals(listOf("a0", "a1"), stepWithoutPlaceholder.map { it.id })
        assertEquals("a0", stepWithoutPlaceholder.last().parentId)
    }
}
