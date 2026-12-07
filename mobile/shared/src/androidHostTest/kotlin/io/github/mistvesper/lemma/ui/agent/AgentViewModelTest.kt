package io.github.mistvesper.lemma.ui.agent

import androidx.lifecycle.SavedStateHandle
import com.russhwolf.settings.MapSettings
import io.github.mistvesper.lemma.client.AgentStreamEvent
import io.github.mistvesper.lemma.client.ClientContentBlock
import io.github.mistvesper.lemma.client.ClientInputDelivery
import io.github.mistvesper.lemma.client.ClientInputDisposition
import io.github.mistvesper.lemma.client.ClientMessage
import io.github.mistvesper.lemma.client.ClientMessageTree
import io.github.mistvesper.lemma.client.ClientQueuedInput
import io.github.mistvesper.lemma.client.ClientSendInputResult
import io.github.mistvesper.lemma.client.ClientSession
import io.github.mistvesper.lemma.client.ClientToolResult
import io.github.mistvesper.lemma.client.FakeLemmaClient
import io.github.mistvesper.lemma.client.FakeLemmaClient.Call
import io.github.mistvesper.lemma.client.MessageStatus
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.ServiceFailure
import io.github.mistvesper.lemma.client.sampleMessage
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.client.sampleSession
import io.github.mistvesper.lemma.data.ModelSelection
import io.github.mistvesper.lemma.data.SettingsRepository
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.i18n.errorText
import io.github.mistvesper.lemma.ui.agent.MessageRole.Assistant
import io.github.mistvesper.lemma.ui.agent.MessageRole.User
import io.github.mistvesper.lemma.ui.session.SessionListViewModel
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.time.Clock
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.consumeAsFlow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.errors_model_required

@OptIn(ExperimentalCoroutinesApi::class)
class AgentViewModelTest {

    private val dispatcher = StandardTestDispatcher()
    private val openai = sampleProvider("openai", "gpt-4o", "gpt-4o-mini")
    private val client = FakeLemmaClient().apply { onListProviders = { listOf(openai) } }
    private val settings = SettingsRepository(MapSettings())
    private val trip = sampleSession("trip", "Trip")
    private val work = sampleSession("work", "Work")
    private lateinit var sessions: SessionListViewModel

    @BeforeTest
    fun setUp() {
        Dispatchers.setMain(dispatcher)
    }

    @AfterTest
    fun tearDown() {
        Dispatchers.resetMain()
    }

    private fun TestScope.viewModel(state: SavedStateHandle = SavedStateHandle()) =
        AgentViewModel(client, settings, state).also {
            sessions = SessionListViewModel(client, it)
            it.loadProviders()
            advanceUntilIdle()
        }

    private val AgentViewModel.shown
        get() = messages.map { Triple(it.role, it.content, it.status) }

    private fun TestScope.send(viewModel: AgentViewModel, text: String) {
        viewModel.changeInput(text)
        viewModel.send(sessions::createSession)
        advanceUntilIdle()
    }

    private fun TestScope.open(viewModel: AgentViewModel, session: ClientSession) {
        viewModel.selectSession(session)
        advanceUntilIdle()
    }

    @Test
    fun theSelectionStaysWhileItIsOfferedAndIsStoredAsTheDefault() = runTest {
        settings.setModelSelection(ModelSelection("openai", "gpt-4o-mini"))
        val viewModel = viewModel()
        assertEquals(ModelSelection("openai", "gpt-4o-mini"), viewModel.selection)

        viewModel.selectModel(ModelSelection("openai", "gpt-4o"))
        viewModel.loadProviders()
        advanceUntilIdle()
        assertEquals(ModelSelection("openai", "gpt-4o"), viewModel.selection)
        assertEquals(ModelSelection("openai", "gpt-4o"), settings.getModelSelection())

        client.onListProviders = { listOf(sampleProvider("openai", "gpt-4o-mini")) }
        viewModel.loadProviders()
        advanceUntilIdle()
        assertEquals(ModelSelection("openai", "gpt-4o-mini"), viewModel.selection)
    }

    @Test
    fun sendingWithoutAModelAsksForOne() = runTest {
        client.onListProviders = { emptyList() }
        val viewModel = viewModel()

        send(viewModel, "Hello")

        assertEquals(UiText.Resource(Res.string.errors_model_required), viewModel.error)
        assertEquals("Hello", viewModel.input)
        assertEquals(emptyList(), viewModel.messages)
        assertEquals(listOf(Call("listSessions"), Call("listProviders")), client.calls)
    }

    @Test
    fun theFirstTurnCreatesTheSessionAndStreamsIntoItsReply() = runTest {
        val creating = CompletableDeferred<ClientSession>()
        client.onCreateSession = { creating.await() }
        val events = Channel<AgentStreamEvent>(Channel.UNLIMITED)
        client.onWatchSession = { _, _ -> events.consumeAsFlow() }
        val viewModel = viewModel()

        viewModel.changeInput("  Hello  ")
        viewModel.send(sessions::createSession)
        assertEquals("  Hello  ", viewModel.input)
        assertTrue(viewModel.turnRunning)
        viewModel.send(sessions::createSession)
        creating.complete(ClientSession("session-1", "", updatedAt = 0))
        events.send(AgentStreamEvent.TurnStarted(1, "q1", null, "Hello", "openai", "gpt-4o"))
        advanceUntilIdle()
        assertEquals("", viewModel.input)
        assertEquals(sampleSession("session-1", ""), sessions.currentSession)
        assertEquals(listOf(sampleSession("session-1", "")), sessions.sessions)

        events.send(AgentStreamEvent.StepStarted(2, "a1", "q1", "openai", "gpt-4o"))
        events.send(AgentStreamEvent.TextDelta(3, 0, "Hi"))
        events.send(AgentStreamEvent.TextDelta(4, 0, " there"))
        advanceUntilIdle()
        assertEquals(
            listOf(
                Triple(User, "Hello", MessageStatus.Done),
                Triple(Assistant, "Hi there", MessageStatus.Streaming),
            ),
            viewModel.shown,
        )

        client.onListMessages = {
            ClientMessageTree(
                listOf(
                    sampleMessage("q1", "user"),
                    sampleMessage("a1", "assistant", parentId = "q1"),
                ),
                leafId = "a1",
            )
        }
        events.send(AgentStreamEvent.TurnDone(5))
        events.close()
        advanceUntilIdle()
        assertEquals(listOf("q1", "a1"), viewModel.messages.map { it.id })
        assertEquals(MessageStatus.Done, viewModel.messages.last().status)
        assertFalse(viewModel.turnRunning)
        assertEquals(
            listOf("sendInput", "watchSession", "listMessages"),
            client.calls.takeLast(3).map { it.name },
        )
    }

    @Test
    fun aTurnWithToolsStreamsLiveToolOutputAndShowsEachStep() = runTest {
        val cmd = """{"cmd":"date"}"""
        val details = """{"stdout":"Fri"}"""
        client.onWatchSession = { _, _ ->
            flow {
                emit(AgentStreamEvent.TurnStarted(1, "q1", null, "Day?", "openai", "gpt-4o"))
                emit(AgentStreamEvent.StepStarted(2, "a1", "q1", "openai", "gpt-4o"))
                emit(AgentStreamEvent.ThinkingDelta(3, 0, "Need the date", occurredAt = 1_000))
                emit(AgentStreamEvent.ToolCallStarted(4, 1, "c1", "bash", cmd, 2_000))
                emit(AgentStreamEvent.ToolCallUpdated(5, "c1", "Fr", 2_200))
                emit(AgentStreamEvent.ToolCallFinished(6, "c1", "Fri", false, details, 2_500))
                emit(AgentStreamEvent.StepStarted(7, "a2", "t1", "openai", "gpt-4o"))
                emit(AgentStreamEvent.TextDelta(8, 0, "It is Friday", occurredAt = 3_000))
                awaitCancellation()
            }
        }
        val viewModel = viewModel()

        send(viewModel, "Day?")

        val (_, toolStep, answer) = viewModel.messages
        val expectedCall = UiToolCall("c1", "bash", cmd, false, "Fri", details, false, 2_000, 2_500)
        assertEquals(
            listOf(UiBlock.Thinking("Need the date", 1_000, 2_000), expectedCall),
            toolStep.blocks,
        )
        assertEquals(MessageStatus.Done, toolStep.status)
        assertEquals("It is Friday" to MessageStatus.Streaming, answer.content to answer.status)
    }

    @Test
    fun runningSessionQueuesFollowUpAndSteerAndTracksQueuedCount() = runTest {
        val events = Channel<AgentStreamEvent>(Channel.UNLIMITED)
        client.onWatchSession = { _, _ -> events.consumeAsFlow() }
        val viewModel = viewModel()

        send(viewModel, "  ")
        send(viewModel, "Hello")
        events.send(AgentStreamEvent.TurnStarted(1, "q1", null, "Hello", "openai", "gpt-4o"))
        advanceUntilIdle()

        send(viewModel, "Follow up question")
        assertEquals("", viewModel.input)

        viewModel.changeInput("Steer right now")
        viewModel.steer()
        advanceUntilIdle()
        assertEquals("", viewModel.input)

        val queuedItem =
            ClientQueuedInput("q2", "Follow", "openai", "gpt-4o", ClientInputDelivery.FollowUp)
        events.send(AgentStreamEvent.QueueUpdated(2, listOf(queuedItem)))
        advanceUntilIdle()
        assertEquals(1, viewModel.queuedCount)

        assertEquals(
            listOf(
                ClientInputDelivery.Start to "Hello",
                ClientInputDelivery.FollowUp to "Follow up question",
                ClientInputDelivery.Steer to "Steer right now",
            ),
            client.calls
                .filter { it.name == "sendInput" }
                .map { (it.args[4] as ClientInputDelivery) to (it.args[1] as String) },
        )

        events.send(AgentStreamEvent.TurnDone(3))
        events.close()
        advanceUntilIdle()
        assertEquals(0, viewModel.queuedCount)
    }

    @Test
    fun steerIgnoresInvalidStatesAndReportsServiceOrModelErrors() = runTest {
        val events = Channel<AgentStreamEvent>(Channel.UNLIMITED)
        client.onWatchSession = { _, _ -> events.consumeAsFlow() }
        val viewModel = viewModel()

        viewModel.changeInput("Before session")
        viewModel.steer()
        assertEquals("Before session", viewModel.input)

        send(viewModel, "Hello")
        events.send(AgentStreamEvent.TurnStarted(1, "q1", null, "Hello", "openai", "gpt-4o"))
        advanceUntilIdle()

        viewModel.changeInput("   ")
        viewModel.steer()
        assertEquals("   ", viewModel.input)

        client.onSendInput = { _, _, _, _, _, _ -> throw ServiceException(ServiceFailure.Network) }
        viewModel.changeInput("Failing steer")
        viewModel.steer()
        advanceUntilIdle()
        assertEquals(errorText(ServiceFailure.Network), viewModel.error)
        viewModel.dismissError()

        client.onListProviders = { emptyList() }
        viewModel.loadProviders()
        advanceUntilIdle()
        viewModel.changeInput("No model")
        viewModel.steer()
        assertEquals(UiText.Resource(Res.string.errors_model_required), viewModel.error)
        assertEquals("No model", viewModel.input)

        events.send(AgentStreamEvent.TurnDone(2))
        events.close()
        advanceUntilIdle()
        viewModel.changeInput("Idle steer")
        viewModel.steer()
        assertEquals("Idle steer", viewModel.input)
    }

    @Test
    fun followUpThatStartsOnRecentlyDrainedSessionOpensANewWatchStream() = runTest {
        val firstEvents = Channel<AgentStreamEvent>(Channel.UNLIMITED)
        val secondEvents = Channel<AgentStreamEvent>(Channel.UNLIMITED)
        var watchCalls = 0
        client.onWatchSession = { _, _ ->
            watchCalls++
            if (watchCalls == 1) firstEvents.consumeAsFlow() else secondEvents.consumeAsFlow()
        }
        val viewModel = viewModel()

        send(viewModel, "First")
        firstEvents.send(AgentStreamEvent.TurnStarted(1, "q1", null, "First", "openai", "gpt-4o"))
        advanceUntilIdle()

        client.onListMessages = {
            ClientMessageTree(
                listOf(
                    sampleMessage("q1", "user"),
                    sampleMessage("a1", "assistant", "openai", "gpt-4o", parentId = "q1"),
                ),
                leafId = "a1",
            )
        }
        client.onSendInput = { _, _, _, _, _, _ ->
            firstEvents.send(AgentStreamEvent.TurnDone(2))
            firstEvents.close()
            ClientSendInputResult("q2", ClientInputDisposition.Started)
        }

        viewModel.changeInput("Second")
        viewModel.send(sessions::createSession)
        advanceUntilIdle()

        assertEquals(2, watchCalls)
        assertTrue(viewModel.turnRunning)
        secondEvents.send(AgentStreamEvent.TurnStarted(1, "q2", "a1", "Second", "openai", "gpt-4o"))
        secondEvents.send(AgentStreamEvent.StepStarted(2, "a2", "q2", "openai", "gpt-4o"))
        secondEvents.send(AgentStreamEvent.TextDelta(3, 0, "Answered"))
        advanceUntilIdle()
        assertEquals(
            listOf("q1", "a1", "Second", "Answered"),
            viewModel.messages.map { it.content },
        )
        secondEvents.close()
        advanceUntilIdle()
    }

    @Test
    fun regeneratingAReplyBranchesItsQuestionUnderTheSameParentOncePerTurn() = runTest {
        client.onListSessions = { listOf(trip) }
        client.onListMessages = {
            ClientMessageTree(
                listOf(
                    sampleMessage("q1", "user"),
                    sampleMessage("a1", "assistant", "openai", "gpt-4o", parentId = "q1"),
                    sampleMessage("q2", "user", parentId = "a1"),
                    sampleMessage("a2", "assistant", "openai", "gpt-4o", parentId = "q2"),
                ),
                leafId = "a2",
            )
        }
        client.onWatchSession = { _, _ ->
            flow {
                emit(AgentStreamEvent.TurnStarted(1, "q3", "a1", "q2", "openai", "gpt-4o"))
                emit(AgentStreamEvent.StepStarted(2, "a3", "q3", "openai", "gpt-4o"))
                emit(AgentStreamEvent.TextDelta(3, 0, "again"))
                awaitCancellation()
            }
        }
        val viewModel = viewModel()
        open(viewModel, trip)

        viewModel.regenerate("a2")
        advanceUntilIdle()
        viewModel.regenerate("a1")
        advanceUntilIdle()

        assertEquals(
            listOf(
                Call("sendInput", "trip", "q2", "openai", "gpt-4o", ClientInputDelivery.Start, "a1")
            ),
            client.calls.filter { it.name == "sendInput" },
        )
        assertEquals(listOf("q1", "a1", "q2", "again"), viewModel.messages.map { it.content })
    }

    @Test
    fun stoppingAbortsTheRunningSession() = runTest {
        val events = Channel<AgentStreamEvent>(Channel.UNLIMITED)
        client.onWatchSession = { _, _ -> events.consumeAsFlow() }
        val viewModel = viewModel()
        send(viewModel, "Hello")

        events.send(AgentStreamEvent.TurnStarted(1, "q1", null, "Hello", "openai", "gpt-4o"))
        advanceUntilIdle()
        viewModel.stop()
        advanceUntilIdle()
        assertEquals(Call("abortSession", "session-1"), client.calls.last())

        events.send(AgentStreamEvent.TurnAborted(2))
        advanceUntilIdle()
        assertEquals(MessageStatus.Aborted, viewModel.messages.last().status)
        events.close()
        advanceUntilIdle()
        assertFalse(viewModel.turnRunning)
    }

    @Test
    fun aFailedAbortShowsItsReason() = runTest {
        client.onWatchSession = { _, _ ->
            flow {
                emit(AgentStreamEvent.TurnStarted(1, "q1", null, "Hello", "openai", "gpt-4o"))
                awaitCancellation()
            }
        }
        client.onAbortSession = { throw ServiceException(ServiceFailure.SessionNotFound) }
        val viewModel = viewModel()
        send(viewModel, "Hello")

        viewModel.stop()
        advanceUntilIdle()

        assertEquals(errorText(ServiceFailure.SessionNotFound), viewModel.error)
    }

    @Test
    fun anErrorEventFailsTheReplyWithItsMessage() = runTest {
        client.onWatchSession = { _, _ ->
            flowOf(
                AgentStreamEvent.TurnStarted(1, "q1", null, "Hello", "openai", "gpt-4o"),
                AgentStreamEvent.TurnError(2, "upstream returned 500"),
            )
        }
        client.onListMessages = {
            ClientMessageTree(
                listOf(
                    ClientMessage("q1", "user", listOf(ClientContentBlock.Text("Hello"))),
                    ClientMessage(
                        "a1",
                        "assistant",
                        status = MessageStatus.Error,
                        error = "upstream returned 500",
                        parentId = "q1",
                    ),
                ),
                leafId = "a1",
            )
        }
        val viewModel = viewModel()

        send(viewModel, "Hello")

        val reply = viewModel.messages.last()
        assertEquals(MessageStatus.Error, reply.status)
        assertEquals(UiText.Raw("upstream returned 500"), reply.error)
        assertFalse(viewModel.turnRunning)
    }

    @Test
    fun aTurnThatFailsBeforeItStartsDocksItsFailureAndIsRetriedAsANewRootBranch() = runTest {
        client.onSendInput = { _, _, _, _, _, _ -> throw ServiceException(ServiceFailure.Network) }
        val viewModel = viewModel()

        send(viewModel, "Hello")

        val reply = viewModel.messages.last()
        assertEquals(MessageStatus.Error, reply.status)
        assertEquals(errorText(ServiceFailure.Network), reply.error)
        assertEquals(reply, viewModel.turnFailure)
        assertNull(viewModel.error)
        assertFalse(client.calls.any { it.name == "watchSession" })

        client.onSendInput = { _, _, _, _, _, _ ->
            ClientSendInputResult("q2", ClientInputDisposition.Started)
        }
        client.onWatchSession = { _, _ ->
            flowOf(
                AgentStreamEvent.TurnStarted(1, "q2", null, "Hello", "openai", "gpt-4o"),
                AgentStreamEvent.TurnDone(2),
            )
        }
        client.onListMessages = {
            ClientMessageTree(
                listOf(
                    ClientMessage("q2", "user", listOf(ClientContentBlock.Text("Hello"))),
                    ClientMessage("a2", "assistant", parentId = "q2"),
                ),
                leafId = "a2",
            )
        }
        viewModel.retry()
        assertNull(viewModel.turnFailure)
        advanceUntilIdle()

        assertEquals(
            Call(
                "sendInput",
                "session-1",
                "Hello",
                "openai",
                "gpt-4o",
                ClientInputDelivery.Start,
                "",
            ),
            client.calls.last { it.name == "sendInput" },
        )
        assertEquals(
            listOf(
                Triple(User, "Hello", MessageStatus.Done),
                Triple(Assistant, "", MessageStatus.Done),
            ),
            viewModel.shown,
        )
        assertNull(viewModel.turnFailure)
    }

    @Test
    fun aFailedReplyIsRetriedWithTheSelectedModelAsASiblingOfItsQuestion() = runTest {
        client.onListMessages = {
            ClientMessageTree(
                listOf(
                    sampleMessage("q1", "user"),
                    sampleMessage("a1", "assistant", "openai", "gpt-4o", parentId = "q1"),
                    sampleMessage("q2", "user", parentId = "a1"),
                    ClientMessage(
                        "a2",
                        "assistant",
                        status = MessageStatus.Error,
                        error = "upstream returned 500",
                        providerId = "openai",
                        model = "gpt-4o",
                        parentId = "q2",
                    ),
                ),
                leafId = "a2",
            )
        }
        client.onWatchSession = { _, _ -> flow { awaitCancellation() } }
        val viewModel = viewModel()
        open(viewModel, trip)
        assertEquals(UiText.Raw("upstream returned 500"), viewModel.turnFailure?.error)

        viewModel.selectModel(ModelSelection("openai", "gpt-4o-mini"))
        viewModel.retry()
        advanceUntilIdle()

        assertEquals(
            Call(
                "sendInput",
                "trip",
                "q2",
                "openai",
                "gpt-4o-mini",
                ClientInputDelivery.Start,
                "a1",
            ),
            client.calls.first { it.name == "sendInput" },
        )
        assertEquals(listOf("q1", "a1", "q2", ""), viewModel.messages.map { it.content })
        assertNull(viewModel.turnFailure)
    }

    @Test
    fun aBrokenStreamReconnectsAfterLastSeq() = runTest {
        val resumed = Channel<AgentStreamEvent>(Channel.UNLIMITED)
        client.onWatchSession = { _, afterSeq ->
            if (afterSeq == 0L) {
                flow {
                    emit(AgentStreamEvent.TurnStarted(1, "q1", null, "Hello", "openai", "gpt-4o"))
                    emit(AgentStreamEvent.StepStarted(2, "a1", "q1", "openai", "gpt-4o"))
                    emit(AgentStreamEvent.TextDelta(3, 0, "Hi"))
                    throw ServiceException(ServiceFailure.Network)
                }
            } else {
                resumed.consumeAsFlow()
            }
        }
        val viewModel = viewModel()

        send(viewModel, "Hello")
        assertEquals(3L, viewModel.reconnectOffset)
        resumed.send(AgentStreamEvent.TextDelta(4, 0, " there"))
        advanceUntilIdle()
        assertNull(viewModel.reconnectOffset)
        assertEquals("Hi there", viewModel.messages.last().content)
        client.onListMessages = {
            ClientMessageTree(
                listOf(
                    ClientMessage("q1", "user", listOf(ClientContentBlock.Text("Hello"))),
                    ClientMessage(
                        "a1",
                        "assistant",
                        listOf(ClientContentBlock.Text("Hi there")),
                        parentId = "q1",
                    ),
                ),
                leafId = "a1",
            )
        }
        resumed.send(AgentStreamEvent.TurnDone(5))
        resumed.close()
        advanceUntilIdle()

        assertEquals(
            listOf(Call("watchSession", "session-1", 0L), Call("watchSession", "session-1", 3L)),
            client.calls.filter { it.name == "watchSession" },
        )
        assertEquals(
            listOf(
                Triple(User, "Hello", MessageStatus.Done),
                Triple(Assistant, "Hi there", MessageStatus.Done),
            ),
            viewModel.shown,
        )
        assertNull(viewModel.error)
    }

    @Test
    fun reconnectingStopsAfterThreeBrokenStreams() = runTest {
        client.onWatchSession = { _, afterSeq ->
            if (afterSeq == 0L) {
                flow {
                    emit(AgentStreamEvent.TurnStarted(1, "q1", null, "Hello", "openai", "gpt-4o"))
                    throw ServiceException(ServiceFailure.Network)
                }
            } else {
                flow { throw ServiceException(ServiceFailure.Timeout) }
            }
        }
        val viewModel = viewModel()

        send(viewModel, "Hello")

        assertEquals(4, client.calls.count { it.name == "watchSession" })
        assertEquals(errorText(ServiceFailure.Timeout), viewModel.turnFailure?.error)
        assertNull(viewModel.error)
        assertNull(viewModel.reconnectOffset)
        assertFalse(viewModel.turnRunning)
    }

    @Test
    fun aTurnThatEndedWhileTheStreamWasBrokenDrainsAndReloadsTheTree() = runTest {
        client.onWatchSession = { _, afterSeq ->
            if (afterSeq == 0L) {
                flow {
                    emit(AgentStreamEvent.TurnStarted(1, "q1", null, "Hello", "openai", "gpt-4o"))
                    throw ServiceException(ServiceFailure.Network)
                }
            } else {
                flowOf()
            }
        }
        val settled =
            listOf(sampleMessage("q1", "user"), sampleMessage("a1", "assistant", parentId = "q1"))
        client.onListMessages = { ClientMessageTree(settled, leafId = "a1") }
        val viewModel = viewModel()

        send(viewModel, "Hello")

        assertEquals(listOf("q1", "a1"), viewModel.messages.map { it.id })
        assertNull(viewModel.error)
        assertFalse(viewModel.turnRunning)
    }

    @Test
    fun openingASessionFollowsTheTurnItIsRunning() = runTest {
        client.onListMessages = { runningMultiStepTree() }
        val events = Channel<AgentStreamEvent>(Channel.UNLIMITED)
        client.onWatchSession = { _, _ -> events.consumeAsFlow() }
        val viewModel = viewModel()

        open(viewModel, trip)

        assertEquals(Call("watchSession", "trip", 0L), client.calls.last())
        assertTrue(viewModel.turnRunning)
        assertEquals(
            listOf(
                Triple(User, "q0", MessageStatus.Done),
                Triple(Assistant, "a0", MessageStatus.Done),
                Triple(User, "q1", MessageStatus.Done),
                Triple(Assistant, "", MessageStatus.Streaming),
            ),
            viewModel.shown,
        )

        events.send(AgentStreamEvent.TurnStarted(1, "q1", "a0", "q1", "openai", "gpt-4o"))
        events.send(AgentStreamEvent.StepStarted(2, "a05", "q1", "openai", "gpt-4o"))
        events.send(AgentStreamEvent.ToolCallStarted(3, 0, "c1", "bash", "{}"))
        events.send(AgentStreamEvent.ToolCallFinished(4, "c1", "ok", isError = false))
        events.send(AgentStreamEvent.StepStarted(5, "a1", "t1", "openai", "gpt-4o"))
        events.send(AgentStreamEvent.TextDelta(6, 0, "Sunny"))
        advanceUntilIdle()
        assertEquals(listOf("q0", "a0", "q1", "a05", "a1"), viewModel.messages.map { it.id })

        client.onListMessages = {
            runningMultiStepTree().let { tree ->
                tree.copy(
                    messages =
                        tree.messages.map {
                            if (it.id == "a1") {
                                it.copy(
                                    blocks = listOf(ClientContentBlock.Text("Sunny")),
                                    status = MessageStatus.Done,
                                )
                            } else {
                                it
                            }
                        },
                    activeMessageId = null,
                )
            }
        }
        events.send(AgentStreamEvent.TurnDone(7))
        events.close()
        advanceUntilIdle()

        assertEquals(listOf("q0", "a0", "q1", "a05", "a1"), viewModel.messages.map { it.id })
        assertEquals(Triple(Assistant, "Sunny", MessageStatus.Done), viewModel.shown.last())
        assertEquals(
            listOf(UiToolCall("c1", "bash", "{}", running = false, output = "ok")),
            viewModel.messages[3].toolCalls,
        )
        assertFalse(viewModel.turnRunning)
    }

    private fun runningMultiStepTree(): ClientMessageTree {
        val toolStep =
            ClientMessage(
                "a05",
                "assistant",
                blocks = listOf(ClientContentBlock.ToolCall("c1", "bash", "{}")),
                providerId = "openai",
                model = "gpt-4o",
                parentId = "q1",
            )
        val toolOut =
            ClientMessage(
                "t1",
                "tool",
                blocks = listOf(ClientContentBlock.Text("ok")),
                toolResult = ClientToolResult("c1", "bash", isError = false),
                parentId = "a05",
            )
        val running =
            ClientMessage(
                "a1",
                "assistant",
                providerId = "openai",
                model = "gpt-4o",
                parentId = "t1",
            )
        return ClientMessageTree(
            listOf(
                sampleMessage("q0", "user"),
                sampleMessage("a0", "assistant", parentId = "q0"),
                sampleMessage("q1", "user", parentId = "a0"),
                toolStep,
                toolOut,
                running,
            ),
            leafId = "a1",
            activeMessageId = "q1",
        )
    }

    @Test
    fun aRunningTurnBetweenToolAndReplyKeepsTheModelOfItsLastStep() = runTest {
        client.onListMessages = {
            runningMultiStepTree().let { tree ->
                tree.copy(messages = tree.messages.filter { it.id != "a1" }, leafId = "t1")
            }
        }
        client.onWatchSession = { _, _ -> flow { awaitCancellation() } }
        val viewModel = viewModel()

        open(viewModel, trip)

        assertEquals(Call("watchSession", "trip", 0L), client.calls.last())
        val reply = viewModel.messages.last()
        assertEquals(MessageStatus.Streaming, reply.status)
        assertEquals("openai" to "gpt-4o", reply.providerId to reply.model)
    }

    @Test
    fun leavingASessionStopsFollowingItsTurn() = runTest {
        var following = false
        client.onWatchSession = { sessionId, _ ->
            if (sessionId == "trip") {
                flow {
                    emit(AgentStreamEvent.TurnStarted(1, "q1", null, "Hello", "openai", "gpt-4o"))
                    following = true
                    try {
                        awaitCancellation()
                    } finally {
                        following = false
                    }
                }
            } else {
                flowOf(AgentStreamEvent.TurnDone(1))
            }
        }
        val viewModel = viewModel()
        open(viewModel, trip)
        send(viewModel, "Hello")
        assertTrue(following)

        open(viewModel, work)

        assertFalse(following)
        assertFalse(viewModel.turnRunning)
        assertEquals(emptyList(), viewModel.messages)
        send(viewModel, "Again")
        assertEquals(
            Call("sendInput", "work", "Again", "openai", "gpt-4o", ClientInputDelivery.Start, null),
            client.calls.last { it.name == "sendInput" },
        )
    }

    @Test
    fun aRecreatedViewModelReopensTheSessionThatWasOpen() = runTest {
        client.onListSessions = { listOf(trip, work) }
        client.onListMessages = { sessionId ->
            ClientMessageTree(
                listOf(sampleMessage("$sessionId-q", "user")),
                leafId = "$sessionId-q",
            )
        }
        val state = SavedStateHandle()
        open(viewModel(state), work)

        val recreated = viewModel(state)

        assertEquals(work, sessions.currentSession)
        assertEquals(listOf("work-q"), recreated.messages.map { it.id })

        recreated.newSession()
        assertNull(viewModel(state).openSession)
    }

    @Test
    fun openingASessionSelectsItsLastUsedModelFromTheActivePath() = runTest {
        val tree = CompletableDeferred<ClientMessageTree>()
        client.onListMessages = { tree.await() }
        val viewModel = viewModel()

        open(viewModel, trip)
        assertEquals(emptyList(), viewModel.shown)

        val messages =
            listOf(
                sampleMessage("q1", "user"),
                sampleMessage(
                    "a1",
                    "assistant",
                    providerId = "openai",
                    model = "gpt-4o-mini",
                    parentId = "q1",
                ),
                sampleMessage(
                    "a2",
                    "assistant",
                    providerId = "openai",
                    model = "gpt-4o",
                    parentId = "q1",
                ),
            )
        tree.complete(ClientMessageTree(messages, leafId = "a1"))
        advanceUntilIdle()

        assertEquals(listOf("q1", "a1"), viewModel.messages.map { it.content })
        assertEquals(ModelSelection("openai", "gpt-4o-mini"), viewModel.selection)
    }

    @Test
    fun toolMessagesAreHiddenAndTheirResultsJoinTheCallsAlongTheActivePath() = runTest {
        val call = ClientContentBlock.ToolCall("c1", "bash", """{"cmd":"date"}""")
        val q1 = sampleMessage("q1", "user")
        val a1 = ClientMessage("a1", "assistant", blocks = listOf(call), parentId = "q1")
        val result =
            ClientMessage(
                "t1",
                "tool",
                blocks = listOf(ClientContentBlock.Text("Fri")),
                toolResult = ClientToolResult("c1", "bash", isError = true),
                parentId = "a1",
            )
        val a2 = sampleMessage("a2", "assistant", parentId = "t1")
        client.onListMessages = { ClientMessageTree(listOf(q1, a1, result, a2), leafId = "a2") }
        val viewModel = viewModel()
        open(viewModel, trip)

        assertEquals(listOf("q1", "a1", "a2"), viewModel.messages.map { it.id })
        assertEquals(
            listOf(
                UiToolCall(
                    "c1",
                    "bash",
                    """{"cmd":"date"}""",
                    running = false,
                    output = "Fri",
                    isError = true,
                )
            ),
            viewModel.messages[1].toolCalls,
        )
    }

    @Test
    fun activeMessageIdWatchesSessionEvenBeforeAssistantReplyOrBeforePersistedOnPath() = runTest {
        val q1 = sampleMessage("q1", "user")
        val events = Channel<AgentStreamEvent>(Channel.UNLIMITED)
        client.onWatchSession = { _, _ -> events.consumeAsFlow() }
        client.onListMessages = {
            ClientMessageTree(listOf(q1), leafId = "q1", activeMessageId = "q2")
        }
        val viewModel = viewModel()
        open(viewModel, trip)
        assertTrue(viewModel.turnRunning)
        events.send(AgentStreamEvent.TurnStarted(1, "q2", "q1", "Pending", "openai", "gpt-4o"))
        advanceUntilIdle()
        assertEquals(listOf("q1", "Pending", ""), viewModel.messages.map { it.content })

        client.onListMessages = {
            ClientMessageTree(listOf(q1), leafId = "q1", activeMessageId = "q1")
        }
        client.onWatchSession = { _, _ -> flow { awaitCancellation() } }
        open(viewModel, work)

        assertEquals(Call("watchSession", "work", 0L), client.calls.last())
        assertTrue(viewModel.turnRunning)
        assertEquals(Triple(Assistant, "", MessageStatus.Streaming), viewModel.shown.last())
    }

    @Test
    fun switchingSessionsDropsTheEarlierLoad() = runTest {
        client.onListSessions = { listOf(trip, work) }
        val tripTree = CompletableDeferred<ClientMessageTree>()
        client.onListMessages = { sessionId ->
            if (sessionId == "trip") {
                tripTree.await()
            } else {
                ClientMessageTree(listOf(sampleMessage("w1", "user")), leafId = "w1")
            }
        }
        val viewModel = viewModel()

        open(viewModel, trip)
        open(viewModel, work)
        tripTree.complete(ClientMessageTree(listOf(sampleMessage("t1", "user")), leafId = "t1"))
        advanceUntilIdle()
        open(viewModel, work)

        assertEquals(work, sessions.currentSession)
        assertEquals(listOf("w1"), viewModel.messages.map { it.id })
        assertEquals(2, client.calls.count { it.name == "listMessages" })
    }

    @Test
    fun aNewSessionWaitsForItsFirstTurnWithTheDefaultModel() = runTest {
        settings.setModelSelection(ModelSelection("openai", "gpt-4o"))
        client.onListSessions = { listOf(trip, work) }
        client.onListMessages = {
            ClientMessageTree(
                listOf(
                    sampleMessage("a1", "assistant", providerId = "openai", model = "gpt-4o-mini")
                ),
                leafId = "a1",
            )
        }
        val viewModel = viewModel()
        open(viewModel, trip)

        viewModel.newSession()

        assertNull(viewModel.openSession)
        assertEquals(emptyList(), viewModel.messages)
        assertEquals(ModelSelection("openai", "gpt-4o"), viewModel.selection)
        assertFalse(client.calls.any { it.name == "createSession" })
    }

    @Test
    fun failedCallsShowTheirReason() = runTest {
        val viewModel = viewModel()

        client.onListProviders = { throw ServiceException(ServiceFailure.Network) }
        viewModel.loadProviders()
        advanceUntilIdle()
        assertEquals(errorText(ServiceFailure.Network), viewModel.error)
        viewModel.dismissError()
        assertNull(viewModel.error)

        client.onListSessions = { throw ServiceException(ServiceFailure.Timeout) }
        sessions.refreshSessions()
        advanceUntilIdle()
        assertEquals(errorText(ServiceFailure.Timeout), viewModel.error)

        client.onCreateSession = { throw ServiceException(ServiceFailure.SessionNotFound) }
        send(viewModel, "Hello")
        assertEquals(errorText(ServiceFailure.SessionNotFound), viewModel.error)
        assertEquals("Hello", viewModel.input)
        assertFalse(viewModel.turnRunning)

        client.onListMessages = { throw ServiceException(ServiceFailure.SessionNotFound) }
        open(viewModel, trip)
        assertEquals(errorText(ServiceFailure.SessionNotFound), viewModel.error)
    }

    @Test
    fun sessionActionsWithoutAnOpenSessionDoNothing() = runTest {
        val viewModel = viewModel()

        viewModel.stop()
        viewModel.regenerate("a1")
        viewModel.newSession()
        viewModel.retry()
        advanceUntilIdle()

        assertEquals(listOf(Call("listSessions"), Call("listProviders")), client.calls)
        assertEquals("", viewModel.input)
        assertEquals(0, viewModel.queuedCount)
        assertNull(sessions.currentSession)
        assertNull(viewModel.turnFailure)
        assertNull(viewModel.reconnectOffset)
        assertNull(viewModel.turnStartedAt)
    }

    @Test
    fun regeneratingNeedsAModelAndAnEarlierQuestion() = runTest {
        client.onListProviders = { emptyList() }
        client.onListMessages = {
            ClientMessageTree(listOf(sampleMessage("a1", "assistant")), leafId = "a1")
        }
        val viewModel = viewModel()
        open(viewModel, trip)

        viewModel.regenerate("a1")
        viewModel.selectModel(ModelSelection("openai", "gpt-4o"))
        viewModel.regenerate("a1")
        viewModel.stop()
        advanceUntilIdle()

        assertNull(sessions.currentSession)
        assertFalse(client.calls.any { it.name == "sendInput" || it.name == "abortSession" })
    }

    @Test
    fun regeneratingALaterStepBranchesTheQuestionOfItsTurn() = runTest {
        client.onListMessages = {
            ClientMessageTree(
                listOf(
                    sampleMessage("q1", "user"),
                    sampleMessage("a1", "assistant", "openai", "gpt-4o", parentId = "q1"),
                    sampleMessage("a2", "assistant", "openai", "gpt-4o", parentId = "a1"),
                ),
                leafId = "a2",
            )
        }
        client.onWatchSession = { _, _ -> flow { awaitCancellation() } }
        val viewModel = viewModel()
        open(viewModel, trip)

        viewModel.regenerate("a2")
        advanceUntilIdle()

        assertEquals(
            Call("sendInput", "trip", "q1", "openai", "gpt-4o", ClientInputDelivery.Start, ""),
            client.calls.first { it.name == "sendInput" },
        )
        assertEquals(listOf(User, Assistant), viewModel.messages.map { it.role })
        assertEquals("q1", viewModel.messages.first().content)
    }

    @Test
    fun aTurnSentWhileTheSessionLoadsFollowsOnlyItsOwnStream() = runTest {
        val tree = CompletableDeferred<ClientMessageTree>()
        client.onListMessages = { tree.await() }
        val viewModel = viewModel()
        open(viewModel, trip)

        send(viewModel, "Hello")
        tree.complete(
            ClientMessageTree(
                listOf(
                    sampleMessage("q0", "user"),
                    ClientMessage("a0", "assistant", parentId = "q0"),
                ),
                leafId = "a0",
                activeMessageId = "q0",
            )
        )
        advanceUntilIdle()

        assertEquals(1, client.calls.count { it.name == "watchSession" })
        assertEquals(
            Call("sendInput", "trip", "Hello", "openai", "gpt-4o", ClientInputDelivery.Start, null),
            client.calls.last { it.name == "sendInput" },
        )
    }

    @Test
    fun aRunningTurnWithoutItsModelIsFollowed() = runTest {
        client.onListMessages = {
            ClientMessageTree(
                listOf(
                    sampleMessage("q1", "user"),
                    ClientMessage("a1", "assistant", parentId = "q1"),
                ),
                leafId = "a1",
                activeMessageId = "q1",
            )
        }
        client.onWatchSession = { _, _ -> flow { awaitCancellation() } }
        val viewModel = viewModel()
        val before = Clock.System.now().toEpochMilliseconds()

        open(viewModel, trip)

        assertEquals(Call("watchSession", "trip", 0L), client.calls.last())
        assertTrue(viewModel.turnRunning)
        assertEquals(Triple(Assistant, "", MessageStatus.Streaming), viewModel.shown.last())
        val startedAt = assertNotNull(viewModel.turnStartedAt)
        assertTrue(startedAt in before..Clock.System.now().toEpochMilliseconds())
    }

    @Test
    fun aFollowedTurnStartsWhenTheServiceRecordedItsQuestion() = runTest {
        client.onListMessages = {
            ClientMessageTree(
                listOf(
                    sampleMessage("q1", "user").copy(createdAt = 1_000L),
                    ClientMessage("a1", "assistant", parentId = "q1"),
                ),
                leafId = "a1",
                activeMessageId = "q1",
            )
        }
        client.onWatchSession = { _, _ -> flow { awaitCancellation() } }
        val viewModel = viewModel()

        open(viewModel, trip)

        assertEquals(1_000L, viewModel.turnStartedAt)
    }

    @Test
    fun aFailedReloadAfterAnEndedTurnShowsItsReason() = runTest {
        client.onWatchSession = { _, _ ->
            flowOf(
                AgentStreamEvent.TurnStarted(1, "q1", null, "Hello", "openai", "gpt-4o"),
                AgentStreamEvent.TurnDone(2),
            )
        }
        client.onListMessages = { throw ServiceException(ServiceFailure.Timeout) }
        val viewModel = viewModel()

        send(viewModel, "Hello")

        assertEquals(errorText(ServiceFailure.Timeout), viewModel.error)
        assertFalse(viewModel.turnRunning)
    }

    @Test
    fun turnsReportTheirStartAndEndButNoEndOnceTheirSessionCloses() = runTest {
        val viewModel = viewModel()
        val turns = mutableListOf<SessionTurn>()
        backgroundScope.launch { viewModel.turns.collect(turns::add) }
        advanceUntilIdle()

        send(viewModel, "Hello")
        client.onWatchSession = { _, _ -> flow { awaitCancellation() } }
        send(viewModel, "Again")
        viewModel.newSession()
        advanceUntilIdle()

        assertEquals(
            listOf(
                SessionTurn("session-1", TurnState.Running),
                SessionTurn("session-1", TurnState.Done),
                SessionTurn("session-1", TurnState.Running),
            ),
            turns,
        )
    }

    private fun forkedTree() =
        ClientMessageTree(
            listOf(
                sampleMessage("q1", "user"),
                sampleMessage("a1", "assistant", parentId = "q1"),
                sampleMessage("q2", "user", parentId = "a1"),
                sampleMessage("a2", "assistant", parentId = "q2"),
                sampleMessage("q3", "user", parentId = "a1"),
                sampleMessage("a3", "assistant", parentId = "q3"),
            ),
            leafId = "a3",
        )

    private val AgentViewModel.shownIds
        get() = messages.map { it.id }

    @Test
    fun theTreeListsEveryBranchAndSwitchingShowsAPathOnceTheServiceMovedIt() = runTest {
        client.onListMessages = { forkedTree() }
        val viewModel = viewModel()
        open(viewModel, trip)

        val tree = assertNotNull(viewModel.sessionTree)
        assertEquals(2, tree.pathCount)
        assertEquals(listOf("q1", "a1", "q3", "a3", "q2", "a2"), tree.rows.map { it.id })

        viewModel.switchLeaf("a2")
        advanceUntilIdle()

        assertEquals(Call("setSessionLeaf", "trip", "a2"), client.calls.last())
        assertEquals(listOf("q1", "a1", "q2", "a2"), viewModel.shownIds)
        assertEquals(
            listOf("q1", "a1", "q2", "a2", "q3", "a3"),
            viewModel.sessionTree?.rows?.map { it.id },
        )

        client.onSetSessionLeaf = { _, _ -> throw ServiceException(ServiceFailure.SessionNotFound) }
        viewModel.switchLeaf("a3")
        advanceUntilIdle()

        assertEquals(errorText(ServiceFailure.SessionNotFound), viewModel.error)
        assertEquals(listOf("q1", "a1", "q2", "a2"), viewModel.shownIds)
    }

    @Test
    fun rewindingShowsThePathBeforeTheQuestionAndRestoringBringsBackThePathAndDraft() = runTest {
        client.onListMessages = { forkedTree() }
        val viewModel = viewModel()
        open(viewModel, trip)
        viewModel.changeInput("draft")

        viewModel.rewind("unknown")
        assertFalse(viewModel.rewinding)
        assertEquals("draft", viewModel.input)

        viewModel.rewind("q3")
        assertTrue(viewModel.rewinding)
        assertEquals("q3", viewModel.input)
        assertEquals(listOf("q1", "a1"), viewModel.shownIds)

        viewModel.changeInput("edited")
        viewModel.rewind("q1")
        assertEquals("q1", viewModel.input)
        assertEquals(emptyList(), viewModel.shownIds)

        viewModel.cancelRewind()
        assertFalse(viewModel.rewinding)
        assertEquals("draft", viewModel.input)
        assertEquals(listOf("q1", "a1", "q3", "a3"), viewModel.shownIds)

        viewModel.changeInput("later")
        viewModel.cancelRewind()
        assertEquals("later", viewModel.input)
        assertFalse(client.calls.any { it.name == "setSessionLeaf" })
    }

    @Test
    fun aTurnSentDuringARewindBranchesBesideTheRewoundQuestion() = runTest {
        client.onListMessages = { forkedTree() }
        client.onWatchSession = { _, _ -> flow { awaitCancellation() } }
        val viewModel = viewModel()
        open(viewModel, trip)

        viewModel.rewind("q3")
        viewModel.changeInput("q3 again")
        viewModel.send(sessions::createSession)
        assertFalse(viewModel.rewinding)
        advanceUntilIdle()

        assertEquals(
            Call(
                "sendInput",
                "trip",
                "q3 again",
                "openai",
                "gpt-4o",
                ClientInputDelivery.Start,
                "a1",
            ),
            client.calls.first { it.name == "sendInput" },
        )
        assertEquals(listOf("q1", "a1", "q3 again", ""), viewModel.messages.map { it.content })
        assertEquals(3, viewModel.sessionTree?.pathCount)
    }

    @Test
    fun aTurnSentDuringARewindOfARootQuestionStartsANewRootBranch() = runTest {
        client.onListMessages = { forkedTree() }
        client.onWatchSession = { _, _ -> flow { awaitCancellation() } }
        val viewModel = viewModel()
        open(viewModel, trip)

        viewModel.rewind("q1")
        send(viewModel, "fresh")

        assertEquals(
            Call("sendInput", "trip", "fresh", "openai", "gpt-4o", ClientInputDelivery.Start, ""),
            client.calls.first { it.name == "sendInput" },
        )
        assertEquals(listOf("fresh", ""), viewModel.messages.map { it.content })
    }

    @Test
    fun switchingThePathEndsARewindWithoutRestoringTheDraft() = runTest {
        client.onListMessages = { forkedTree() }
        val viewModel = viewModel()
        open(viewModel, trip)
        viewModel.changeInput("draft")

        viewModel.rewind("q3")
        viewModel.switchLeaf("a2")
        advanceUntilIdle()

        assertFalse(viewModel.rewinding)
        assertEquals("q3", viewModel.input)
        assertEquals(listOf("q1", "a1", "q2", "a2"), viewModel.shownIds)
    }

    @Test
    fun labelsAreTrimmedStoredAndClearedWhenBlank() = runTest {
        client.onListMessages = { forkedTree() }
        val viewModel = viewModel()
        open(viewModel, trip)

        viewModel.labelMessage("q2", "  Plan ")
        advanceUntilIdle()

        assertEquals(Call("setMessageLabel", "trip", "q2", "Plan"), client.calls.last())
        assertEquals("Plan", viewModel.sessionTree?.rows?.single { it.id == "q2" }?.label)

        viewModel.labelMessage("q2", "  ")
        advanceUntilIdle()

        assertEquals(Call("setMessageLabel", "trip", "q2", null), client.calls.last())
        assertNull(viewModel.sessionTree?.rows?.single { it.id == "q2" }?.label)

        client.onSetMessageLabel = { _, _, _ -> throw ServiceException(ServiceFailure.Network) }
        viewModel.labelMessage("q2", "Plan")
        advanceUntilIdle()

        assertEquals(errorText(ServiceFailure.Network), viewModel.error)
    }

    @Test
    fun theTreeFollowsAStreamingTurnAndNavigationWaitsForItToEnd() = runTest {
        client.onListMessages = { forkedTree() }
        val events = Channel<AgentStreamEvent>(Channel.UNLIMITED)
        client.onWatchSession = { _, _ -> events.consumeAsFlow() }
        val viewModel = viewModel()
        open(viewModel, trip)

        send(viewModel, "Again")
        events.send(AgentStreamEvent.TurnStarted(1, "q4", "a3", "Again", "openai", "gpt-4o"))
        events.send(AgentStreamEvent.StepStarted(2, "a4", "q4", "openai", "gpt-4o"))
        events.send(AgentStreamEvent.TextDelta(3, 0, "Sure"))
        advanceUntilIdle()

        val rows = assertNotNull(viewModel.sessionTree).rows
        assertEquals(listOf("q1", "a1", "q3", "a3", "q4", "a4", "q2", "a2"), rows.map { it.id })
        assertTrue(rows.single { it.id == "a4" }.let { it.onPath && it.isLeaf })

        viewModel.changeInput("draft")
        viewModel.switchLeaf("a2")
        viewModel.rewind("q2")
        advanceUntilIdle()

        assertFalse(client.calls.any { it.name == "setSessionLeaf" })
        assertFalse(viewModel.rewinding)
        assertEquals("draft", viewModel.input)

        client.onListMessages = { forkedTreeWithToolStep() }
        events.send(AgentStreamEvent.TurnDone(4))
        events.close()
        advanceUntilIdle()

        assertEquals(
            listOf("q1", "a1", "q3", "a3", "q4", "a5", "q2", "a2"),
            viewModel.sessionTree?.rows?.map { it.id },
        )
        viewModel.rewind("q4")

        assertEquals(listOf("q1", "a1", "q3", "a3"), viewModel.shownIds)
        assertEquals("Again", viewModel.input)
    }

    private fun forkedTreeWithToolStep(): ClientMessageTree {
        val stored = forkedTree()
        val appended =
            listOf(
                ClientMessage(
                    "q4",
                    "user",
                    listOf(ClientContentBlock.Text("Again")),
                    parentId = "a3",
                ),
                ClientMessage(
                    "a4",
                    "assistant",
                    listOf(ClientContentBlock.ToolCall("c1", "bash", "{}")),
                    parentId = "q4",
                ),
                ClientMessage(
                    "t4",
                    "tool",
                    listOf(ClientContentBlock.Text("ok")),
                    toolResult = ClientToolResult("c1", "bash", false),
                    parentId = "a4",
                ),
                sampleMessage("a5", "assistant", parentId = "t4"),
            )
        return stored.copy(messages = stored.messages + appended, leafId = "a5")
    }

    @Test
    fun leavingASessionDuringARewindRestoresTheDraftInsteadOfTheQuestion() = runTest {
        client.onListMessages = { forkedTree() }
        val viewModel = viewModel()
        open(viewModel, trip)
        viewModel.changeInput("draft")

        viewModel.rewind("q3")
        open(viewModel, work)

        assertFalse(viewModel.rewinding)
        assertEquals("draft", viewModel.input)

        viewModel.rewind("q2")
        viewModel.newSession()

        assertEquals("draft", viewModel.input)
    }

    @Test
    fun treeActionsWithoutAnOpenSessionDoNothing() = runTest {
        val viewModel = viewModel()
        viewModel.changeInput("draft")

        viewModel.switchLeaf("a1")
        viewModel.rewind("q1")
        viewModel.cancelRewind()
        viewModel.labelMessage("q1", "Plan")
        advanceUntilIdle()

        assertNull(viewModel.sessionTree)
        assertFalse(viewModel.rewinding)
        assertEquals("draft", viewModel.input)
        assertEquals(listOf(Call("listSessions"), Call("listProviders")), client.calls)
    }
}
