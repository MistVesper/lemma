package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.gen.lemma.v1.InputDelivery
import io.github.mistvesper.gen.lemma.v1.Message
import io.github.mistvesper.gen.lemma.v1.MessageRole
import io.github.mistvesper.gen.lemma.v1.MessageStatus
import io.github.mistvesper.gen.lemma.v1.SessionEvent
import io.github.mistvesper.gen.lemma.v1.copy
import io.github.mistvesper.gen.lemma.v1.messageSettled
import io.github.mistvesper.gen.lemma.v1.queuedInput
import io.github.mistvesper.gen.lemma.v1.sessionEvent
import io.github.mistvesper.gen.lemma.v1.stepStarted
import io.github.mistvesper.gen.lemma.v1.toolCallStarted
import io.github.mistvesper.gen.lemma.v1.webSearchFinished
import io.github.mistvesper.gen.lemma.v1.webSearchStarted
import io.github.mistvesper.lemma.client.at
import io.github.mistvesper.lemma.client.epochTimestamp
import io.github.mistvesper.lemma.client.generalFailure
import io.github.mistvesper.lemma.client.sampleMessageSettled
import io.github.mistvesper.lemma.client.sampleQueueUpdated
import io.github.mistvesper.lemma.client.sampleStepStarted
import io.github.mistvesper.lemma.client.sampleTextDelta
import io.github.mistvesper.lemma.client.sampleThinkingDelta
import io.github.mistvesper.lemma.client.sampleToolCallStarted
import io.github.mistvesper.lemma.client.sampleToolCallUpdated
import io.github.mistvesper.lemma.client.sampleTurnAborted
import io.github.mistvesper.lemma.client.sampleTurnDone
import io.github.mistvesper.lemma.client.sampleTurnError
import io.github.mistvesper.lemma.client.sampleTurnStarted
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertSame

class SessionEventReducerTest {

    private val streaming = MessageStatus.MESSAGE_STATUS_UNSPECIFIED
    private val earlier = listOf(askOf("q0"), stepOf("a0", "q0", textOf("Hi")))

    private fun watching(messages: List<Message> = earlier, leafId: String? = "a0") =
        WatchState(messages, leafId, openLive(emptyList()))

    private fun WatchState.after(vararg events: SessionEvent): WatchState =
        events.fold(this, ::applySessionEvent)

    private val run =
        listOf(
            sampleTurnStarted(1, "q1", parentId = "a0", content = "Date?").at(1_000),
            sampleMessageSettled(2, askOf("q1", "a0", "Date?")),
            sampleStepStarted(3, "a1", "q1").at(1_100),
            sampleThinkingDelta(4, 0, "Check", at = 1_200),
            sampleMessageSettled(
                5,
                stepOf("a1", "q1", thinkingOf("Check", 1_200, 1_300), callOf("c1")),
            ),
            sampleToolCallStarted(6, 1, "c1", "bash", "{}").at(1_400),
            sampleToolCallUpdated(7, "c1", "Fri"),
            sampleMessageSettled(8, resultOf("t1", "a1", "c1", output = "Fri")),
            sampleStepStarted(9, "a2", "t1"),
            sampleTextDelta(10, 0, "Friday"),
            sampleMessageSettled(11, stepOf("a2", "t1", textOf("Friday"))),
            sampleTurnDone(12),
        )

    @Test
    fun aRunBuildsPartialMessagesThatSettleIntoTheTree() {
        val states = run.runningFold(watching(), ::applySessionEvent)

        assertEquals(
            listOf(
                listOf("q1"),
                emptyList(),
                listOf("a1"),
                listOf("a1"),
                emptyList(),
                listOf("tool-call:c1"),
                listOf("tool-call:c1"),
                emptyList(),
                listOf("a2"),
                listOf("a2"),
                emptyList(),
                emptyList(),
            ),
            states.drop(1).map { state -> state.live.unsettled.map { it.id } },
        )
        assertEquals(
            listOf("q1", "q1", "a1", "a1", "a1", "tool-call:c1", "tool-call:c1", "t1", "a2"),
            states.drop(1).take(9).map { it.leafId },
        )
        val asked = states[1].live.unsettled.single()
        assertEquals(
            listOf("a0", "Date?", 1_000L),
            listOf(asked.parentId, asked.content, asked.createdAtMillis),
        )
        assertEquals(
            listOf(thinkingOf("Check", startedAt = 1_200)),
            states[4].live.unsettled.single().blocksList,
        )
        assertEquals("Fri", states[7].live.unsettled.single().content)
        val done = states.last()
        assertEquals(listOf("q0", "a0", "q1", "a1", "t1", "a2"), done.messages.map { it.id })
        assertEquals("a2", done.leafId)
        assertFalse(done.live.turnOpen)
    }

    @Test
    fun replayingARunOverItsSnapshotKeepsTheSettledMessages() {
        val played = watching().after(*run.toTypedArray())
        val snapshot = watching(played.messages, played.leafId)

        val replayed = snapshot.after(*run.toTypedArray())

        assertEquals(played.messages, replayed.messages)
        played.messages.zip(replayed.messages).forEach { (a, b) -> assertSame(a, b) }
        assertEquals(emptyList(), replayed.live.unsettled)
        assertEquals("a2", replayed.leafId)
    }

    @Test
    fun aKnownUserMessageReopensTheTurnWithoutAnotherCopy() {
        val optimistic = userMessage("q1", "a0", "Date?", null)
        val sent = WatchState(earlier, "q1", openLive(listOf(optimistic)))
        val closed = watching().copy(live = openLive(emptyList()).copy(turnOpen = false))

        val fromUnsettled = sent.after(sampleTurnStarted(1, "q1", parentId = "a0"))
        val fromSettled = closed.after(sampleTurnStarted(1, "q0"))
        val rooted = watching().after(sampleTurnStarted(1, "q2", parentId = ""))

        assertSame(optimistic, fromUnsettled.live.unsettled.single())
        assertEquals("q0" to true, fromSettled.leafId to fromSettled.live.turnOpen)
        assertEquals(emptyList(), fromSettled.live.unsettled)
        assertEquals(null, rooted.live.unsettled.single().parentIdOrNull)
        assertEquals(null, rooted.live.unsettled.single().createdAtMillis)
    }

    @Test
    fun deltasWithoutAStreamingStepAndUnknownOutputsChangeNothing() {
        val state = watching()

        listOf(
                sampleTextDelta(1, 0, "lost"),
                sampleToolCallUpdated(2, "missing", "lost"),
                sessionEvent { messageSettled = messageSettled {} },
                sessionEvent { webSearchStarted = webSearchStarted { id = "ws" } },
                sessionEvent { webSearchFinished = webSearchFinished { id = "ws" } },
                sessionEvent { seq = 3 },
            )
            .forEach { assertSame(state, applySessionEvent(state, it)) }
        val stepped = state.after(sampleStepStarted(1, "a0", "q0"))
        assertSame(state.messages, stepped.messages)
        assertEquals("a0", stepped.leafId)
    }

    @Test
    fun aToolCallReplayedAfterItsResultSettledIsSkipped() {
        val settled = earlier + stepOf("a1", "a0", callOf("c1")) + resultOf("t1", "a1", "c1")
        val atStep = watching(settled, "a1")
        val elsewhere = watching(settled + askOf("q9", "a1"), "q9")

        assertSame(atStep, atStep.after(sampleToolCallStarted(1, 0, "c1", "bash", "{}")))
        assertEquals(
            listOf("tool-call:c2"),
            atStep.after(sampleToolCallStarted(1, 0, "c2", "bash", "{}")).live.unsettled.map {
                it.id
            },
        )
        assertEquals(
            "tool-call:c1",
            elsewhere.after(sampleToolCallStarted(1, 0, "c1", "bash", "{}")).leafId,
        )
    }

    @Test
    fun aSettledToolResultReplacesItsRunningResultByCallId() {
        val running =
            runningToolResult(
                toolCallStarted {
                    callId = "c1"
                    name = "bash"
                },
                "a1",
                null,
            )
        val other =
            runningToolResult(
                toolCallStarted { callId = "c2" },
                "a1",
                null,
            )
        val step = assistantStep(stepStarted { messageId = "a2" }, null)
        val state = WatchState(earlier, "tool-call:c1", openLive(listOf(running, other, step)))

        val settled = state.after(sampleMessageSettled(1, resultOf("t1", "a1", "c1")))

        assertEquals(listOf("tool-call:c2", "a2"), settled.live.unsettled.map { it.id })
        assertEquals("t1", settled.leafId)
    }

    @Test
    fun queueUpdatesAndTurnOutcomesUpdateTheLiveState() {
        val queued = queuedInput {
            messageId = "q2"
            content = "Next"
            delivery = InputDelivery.INPUT_DELIVERY_FOLLOW_UP
        }
        val streamingStep = stepOf("a1", "q1", textOf("Hal"), status = streaming)
        val open = WatchState(earlier, "a1", openLive(listOf(streamingStep)))

        assertEquals(listOf(queued), open.after(sampleQueueUpdated(1, listOf(queued))).live.queued)
        assertEquals(
            listOf(MessageStatus.MESSAGE_STATUS_DONE, MessageStatus.MESSAGE_STATUS_ABORTED),
            listOf(sampleTurnDone(1), sampleTurnAborted(1)).map {
                open.after(it).messages.last().status
            },
        )
        val failed = open.after(sampleTurnError(1, generalFailure("boom")))
        assertEquals(
            listOf("a1", MessageStatus.MESSAGE_STATUS_ERROR, generalFailure("boom")),
            failed.messages.last().let { listOf(it.id, it.status, it.failure) },
        )
    }

    @Test
    fun theStreamingStepIsTheLastUnsettledAssistantMessage() {
        val user = userMessage("q1", "a0", "Hi", null)
        val first = stepOf("a1", "q1", status = streaming)
        val state = WatchState(earlier, "a1", openLive(listOf(user, first)))
        val event = sampleTextDelta(1, 0, "Hello").copy { occurredAt = epochTimestamp(5) }

        val next = state.after(event)

        assertSame(user, next.live.unsettled.first())
        assertEquals("Hello", next.live.unsettled.last().content)
        assertEquals(MessageRole.MESSAGE_ROLE_ASSISTANT, next.live.unsettled.last().role)
    }
}
