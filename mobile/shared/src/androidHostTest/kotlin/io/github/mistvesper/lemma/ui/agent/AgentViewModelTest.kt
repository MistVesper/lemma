package io.github.mistvesper.lemma.ui.agent

import androidx.lifecycle.SavedStateHandle
import com.russhwolf.settings.MapSettings
import io.github.mistvesper.gen.lemma.v1.InputDelivery
import io.github.mistvesper.gen.lemma.v1.InputDisposition
import io.github.mistvesper.gen.lemma.v1.ListMessagesResponse
import io.github.mistvesper.gen.lemma.v1.MessageRole as ProtoMessageRole
import io.github.mistvesper.gen.lemma.v1.MessageStatus
import io.github.mistvesper.gen.lemma.v1.Provider
import io.github.mistvesper.gen.lemma.v1.SendInputRequest
import io.github.mistvesper.gen.lemma.v1.Session
import io.github.mistvesper.gen.lemma.v1.WatchSessionResponse
import io.github.mistvesper.gen.lemma.v1.contentBlock
import io.github.mistvesper.gen.lemma.v1.copy
import io.github.mistvesper.gen.lemma.v1.queuedInput
import io.github.mistvesper.gen.lemma.v1.sendInputResponse
import io.github.mistvesper.gen.lemma.v1.toolCallBlock
import io.github.mistvesper.gen.lemma.v1.turnAborted
import io.github.mistvesper.gen.lemma.v1.turnError
import io.github.mistvesper.gen.lemma.v1.turnOutcome
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.FakeLemmaApi.Call
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.ServiceFailure
import io.github.mistvesper.lemma.client.at
import io.github.mistvesper.lemma.client.epochTimestamp
import io.github.mistvesper.lemma.client.sampleMessage
import io.github.mistvesper.lemma.client.sampleMessageSettled
import io.github.mistvesper.lemma.client.sampleMessageTree
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.client.sampleQueueUpdated
import io.github.mistvesper.lemma.client.sampleSession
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
import io.github.mistvesper.lemma.client.sampleWatchFrame
import io.github.mistvesper.lemma.client.withText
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
import kotlin.test.assertSame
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
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.errors_model_required
import lemma.mobile.shared.generated.resources.session_draft_save_failed

@OptIn(ExperimentalCoroutinesApi::class)
class AgentViewModelTest {

    private val dispatcher = StandardTestDispatcher()
    private val openai = sampleProvider("openai", "gpt-4o", "gpt-4o-mini")
    private val api = FakeLemmaApi().apply { onListProviders = { listOf(openai) } }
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

    private fun TestScope.viewModel(
        state: SavedStateHandle = SavedStateHandle(),
        commitIntervalMillis: Long = 0L,
    ) =
        AgentViewModel(
                api = api,
                settings = settings,
                savedState = state,
                defaultDispatcher = dispatcher,
                resumeBackoffMillis = 1L,
                commitIntervalMillis = commitIntervalMillis,
            )
            .also {
                sessions = SessionListViewModel(api, it, statusRetryDelayMillis = 1L)
                it.loadProviders()
                advanceUntilIdle()
            }

    private val AgentViewModel.shown
        get() = messages.map { Triple(it.role, it.content, it.status) }

    private fun sendRequests(): List<SendInputRequest> =
        api.calls.filter { it.name == "sendInput" }.map { it.args.single() as SendInputRequest }

    private fun TestScope.send(viewModel: AgentViewModel, text: String) {
        viewModel.changeInput(text)
        viewModel.send(sessions::createSession)
        advanceUntilIdle()
    }

    private fun TestScope.open(viewModel: AgentViewModel, session: Session) {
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

        api.onListProviders = { listOf(sampleProvider("openai", "gpt-4o-mini")) }
        viewModel.loadProviders()
        advanceUntilIdle()
        assertEquals(ModelSelection("openai", "gpt-4o-mini"), viewModel.selection)
    }

    @Test
    fun openingASessionBeforeProvidersLoadPreservesItsLastUsedModel() = runTest {
        val providersDeferred = CompletableDeferred<List<Provider>>()
        api.onListProviders = { providersDeferred.await() }
        api.onListMessages = {
            sampleMessageTree(
                listOf(
                    sampleMessage("q1", ProtoMessageRole.MESSAGE_ROLE_USER),
                    sampleMessage(
                        "a1",
                        ProtoMessageRole.MESSAGE_ROLE_ASSISTANT,
                        providerId = "openai",
                        model = "gpt-4o-mini",
                        parentId = "q1",
                    ),
                ),
                leafId = "a1",
            )
        }
        val viewModel =
            AgentViewModel(
                api = api,
                settings = settings,
                savedState = SavedStateHandle(),
                defaultDispatcher = dispatcher,
                resumeBackoffMillis = 1L,
                commitIntervalMillis = 0L,
            )
        viewModel.loadProviders()
        open(viewModel, trip)
        assertNull(viewModel.selection)

        providersDeferred.complete(listOf(openai))
        advanceUntilIdle()

        assertEquals(ModelSelection("openai", "gpt-4o-mini"), viewModel.selection)
    }

    @Test
    fun sendingWithoutAModelAsksForOne() = runTest {
        api.onListProviders = { emptyList() }
        val viewModel = viewModel()

        send(viewModel, "Hello")

        assertEquals(UiText.Resource(Res.string.errors_model_required), viewModel.error)
        assertEquals("Hello", viewModel.input)
        assertEquals(emptyList(), viewModel.messages)
        assertEquals(listOf(Call("listSessions"), Call("listProviders")), api.calls)
    }

    @Test
    fun theFirstTurnCreatesTheSessionAndStreamsWithoutRedundantReload() = runTest {
        val creating = CompletableDeferred<Session>()
        api.onCreateSession = { creating.await() }
        val frames = Channel<WatchSessionResponse>(Channel.UNLIMITED)
        api.onWatchSession = { _, _, _ -> frames.consumeAsFlow() }
        val viewModel = viewModel()

        viewModel.changeInput("  Hello  ")
        viewModel.send(sessions::createSession)
        assertEquals("  Hello  ", viewModel.input)
        assertTrue(viewModel.turnRunning)
        viewModel.send(sessions::createSession)
        creating.complete(sampleSession("session-1", "", updatedAt = 0))
        frames.send(sampleWatchFrame(sampleTurnStarted(1, "q1", content = "Hello")))
        advanceUntilIdle()
        assertEquals("", viewModel.input)
        assertEquals(sampleSession("session-1", ""), sessions.currentSession)
        assertEquals(listOf(sampleSession("session-1", "")), sessions.sessions)

        frames.send(
            sampleWatchFrame(
                sampleStepStarted(2, "a1", "q1"),
                sampleTextDelta(3, 0, "Hi"),
                sampleTextDelta(4, 0, " there"),
            )
        )
        advanceUntilIdle()
        assertEquals(
            listOf(
                Triple(User, "Hello", UiMessageStatus.Done),
                Triple(Assistant, "Hi there", UiMessageStatus.Streaming),
            ),
            viewModel.shown,
        )

        frames.send(sampleWatchFrame(sampleTurnDone(5)))
        frames.close()
        advanceUntilIdle()
        assertEquals(listOf("q1", "a1"), viewModel.messages.map { it.id })
        assertEquals(UiMessageStatus.Done, viewModel.messages.last().status)
        assertFalse(viewModel.turnRunning)
        assertEquals(
            listOf("sendInput", "watchSession"),
            api.calls.takeLast(2).map { it.name },
        )
    }

    @Test
    fun streamingDeltasKeepSettledEntriesReferentiallyIdenticalAndConflateOnWindow() = runTest {
        api.onListMessages = {
            sampleMessageTree(
                listOf(
                    sampleMessage("q0", ProtoMessageRole.MESSAGE_ROLE_USER),
                    sampleMessage("a0", ProtoMessageRole.MESSAGE_ROLE_ASSISTANT, parentId = "q0"),
                ),
                leafId = "a0",
            )
        }
        val frames = Channel<WatchSessionResponse>(Channel.UNLIMITED)
        api.onWatchSession = { _, _, _ -> frames.consumeAsFlow() }
        val viewModel = viewModel(commitIntervalMillis = 16L)
        open(viewModel, trip)
        val settledBefore = assertNotNull(viewModel.openSession).settledEntries

        viewModel.changeInput("Stream")
        viewModel.send(sessions::createSession)
        advanceTimeBy(1L)
        frames.send(
            sampleWatchFrame(
                sampleTurnStarted(1, "q1", parentId = "a0", content = "Stream"),
                sampleStepStarted(2, "a1", "q1"),
                sampleTextDelta(3, 0, "A"),
            )
        )
        frames.send(sampleWatchFrame(sampleTextDelta(4, 0, "B")))
        frames.send(sampleWatchFrame(sampleTextDelta(5, 0, "C")))
        advanceTimeBy(20L)

        assertSame(settledBefore, assertNotNull(viewModel.openSession).settledEntries)
        assertEquals("ABC", viewModel.messages.last().content)

        frames.send(sampleWatchFrame(sampleTurnDone(6)))
        frames.close()
        advanceUntilIdle()
        assertEquals(listOf("q0", "a0", "q1", "a1"), viewModel.messages.map { it.id })
    }

    @Test
    fun aTurnWithToolsStreamsLiveToolOutputAndShowsEachStep() = runTest {
        val cmd = """{"cmd":"date"}"""
        val details = """{"stdout":"Fri"}"""
        api.onWatchSession = { _, _, _ ->
            flow {
                emit(
                    sampleWatchFrame(
                        sampleTurnStarted(1, "q1", content = "Day?"),
                        sampleStepStarted(2, "a1", "q1"),
                        sampleThinkingDelta(3, 0, "Need the date", at = 1_000),
                        sampleToolCallStarted(4, 1, "c1", "bash", cmd).at(2_000),
                        sampleToolCallUpdated(5, "c1", "Fr", at = 2_200),
                        sampleMessageSettled(
                            6,
                            sampleToolMessage("t1", "a1", "c1", content = "Fri") {
                                toolName = "bash"
                                this.details = details
                                startedAt = epochTimestamp(2_000)
                                finishedAt = epochTimestamp(2_500)
                            },
                            at = 2_500,
                        ),
                        sampleStepStarted(7, "a2", "t1"),
                        sampleTextDelta(8, 0, "It is Friday", at = 3_000),
                    )
                )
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
        assertEquals(UiMessageStatus.Done, toolStep.status)
        assertEquals("It is Friday" to UiMessageStatus.Streaming, answer.content to answer.status)
    }

    @Test
    fun runningSessionQueuesFollowUpAndSteerAndTracksQueuedCount() = runTest {
        val frames = Channel<WatchSessionResponse>(Channel.UNLIMITED)
        api.onWatchSession = { _, _, _ -> frames.consumeAsFlow() }
        val viewModel = viewModel()

        send(viewModel, "  ")
        send(viewModel, "Hello")
        frames.send(sampleWatchFrame(sampleTurnStarted(1, "q1", content = "Hello")))
        advanceUntilIdle()

        send(viewModel, "Follow up question")
        assertEquals("", viewModel.input)

        viewModel.changeInput("Steer right now")
        viewModel.steer()
        advanceUntilIdle()
        assertEquals("", viewModel.input)

        val queuedItem = queuedInput {
            messageId = "q2"
            content = "Follow"
            providerId = "openai"
            model = "gpt-4o"
            delivery = InputDelivery.INPUT_DELIVERY_FOLLOW_UP
        }
        frames.send(sampleWatchFrame(sampleQueueUpdated(2, listOf(queuedItem))))
        advanceUntilIdle()
        assertEquals(1, viewModel.queuedCount)

        assertEquals(
            listOf(
                InputDelivery.INPUT_DELIVERY_START to "Hello",
                InputDelivery.INPUT_DELIVERY_FOLLOW_UP to "Follow up question",
                InputDelivery.INPUT_DELIVERY_STEER to "Steer right now",
            ),
            sendRequests().map { it.delivery to it.content },
        )

        frames.send(sampleWatchFrame(sampleTurnDone(3)))
        frames.close()
        advanceUntilIdle()
        assertEquals(0, viewModel.queuedCount)
    }

    @Test
    fun steerIgnoresInvalidStatesAndReportsServiceOrModelErrors() = runTest {
        val frames = Channel<WatchSessionResponse>(Channel.UNLIMITED)
        api.onWatchSession = { _, _, _ -> frames.consumeAsFlow() }
        val viewModel = viewModel()

        viewModel.changeInput("Before session")
        viewModel.steer()
        assertEquals("Before session", viewModel.input)

        send(viewModel, "Hello")
        frames.send(sampleWatchFrame(sampleTurnStarted(1, "q1", content = "Hello")))
        advanceUntilIdle()

        viewModel.changeInput("   ")
        viewModel.steer()
        assertEquals("   ", viewModel.input)

        api.onSendInput = { throw ServiceException(ServiceFailure.Network) }
        viewModel.changeInput("Failing steer")
        viewModel.steer()
        advanceUntilIdle()
        assertEquals(errorText(ServiceFailure.Network), viewModel.error)
        viewModel.dismissError()

        api.onListProviders = { emptyList() }
        viewModel.loadProviders()
        advanceUntilIdle()
        viewModel.changeInput("No model")
        viewModel.steer()
        assertEquals(UiText.Resource(Res.string.errors_model_required), viewModel.error)
        assertEquals("No model", viewModel.input)

        frames.send(sampleWatchFrame(sampleTurnDone(2)))
        frames.close()
        advanceUntilIdle()
        viewModel.changeInput("Idle steer")
        viewModel.steer()
        assertEquals("Idle steer", viewModel.input)
    }

    @Test
    fun followUpThatStartsOnRecentlyDrainedSessionOpensANewWatchStream() = runTest {
        val firstFrames = Channel<WatchSessionResponse>(Channel.UNLIMITED)
        val secondFrames = Channel<WatchSessionResponse>(Channel.UNLIMITED)
        var watchCalls = 0
        api.onWatchSession = { _, _, _ ->
            watchCalls++
            if (watchCalls == 1) firstFrames.consumeAsFlow() else secondFrames.consumeAsFlow()
        }
        val viewModel = viewModel()

        send(viewModel, "First")
        firstFrames.send(
            sampleWatchFrame(
                sampleTurnStarted(1, "q1", content = "First"),
                sampleStepStarted(2, "a1", "q1"),
                sampleTextDelta(3, 0, "a1"),
            )
        )
        advanceUntilIdle()

        api.onSendInput = {
            firstFrames.send(sampleWatchFrame(sampleTurnDone(4)))
            firstFrames.close()
            sendInputResponse {
                messageId = "q2"
                disposition = InputDisposition.INPUT_DISPOSITION_STARTED
            }
        }

        viewModel.changeInput("Second")
        viewModel.send(sessions::createSession)
        advanceUntilIdle()

        assertEquals(2, watchCalls)
        assertTrue(viewModel.turnRunning)
        secondFrames.send(
            sampleWatchFrame(
                sampleTurnStarted(1, "q2", parentId = "a1", content = "Second"),
                sampleStepStarted(2, "a2", "q2"),
                sampleTextDelta(3, 0, "Answered"),
            )
        )
        advanceUntilIdle()
        assertEquals(
            listOf("First", "a1", "Second", "Answered"),
            viewModel.messages.map { it.content },
        )
        secondFrames.close()
        advanceUntilIdle()
    }

    @Test
    fun regeneratingAReplyBranchesItsQuestionUnderTheSameParentOncePerTurn() = runTest {
        api.onListSessions = { listOf(trip) }
        api.onListMessages = {
            sampleMessageTree(
                listOf(
                    sampleMessage("q1", ProtoMessageRole.MESSAGE_ROLE_USER),
                    sampleMessage(
                        "a1",
                        ProtoMessageRole.MESSAGE_ROLE_ASSISTANT,
                        "openai",
                        "gpt-4o",
                        parentId = "q1",
                    ),
                    sampleMessage("q2", ProtoMessageRole.MESSAGE_ROLE_USER, parentId = "a1"),
                    sampleMessage(
                        "a2",
                        ProtoMessageRole.MESSAGE_ROLE_ASSISTANT,
                        "openai",
                        "gpt-4o",
                        parentId = "q2",
                    ),
                ),
                leafId = "a2",
            )
        }
        api.onWatchSession = { _, _, _ ->
            flow {
                emit(
                    sampleWatchFrame(
                        sampleTurnStarted(1, "q3", parentId = "a1", content = "q2"),
                        sampleStepStarted(2, "a3", "q3"),
                        sampleTextDelta(3, 0, "again"),
                    )
                )
                awaitCancellation()
            }
        }
        val viewModel = viewModel()
        open(viewModel, trip)

        viewModel.regenerate("a2")
        advanceUntilIdle()
        viewModel.regenerate("a1")
        advanceUntilIdle()

        val req = sendRequests().single()
        assertEquals("trip", req.sessionId)
        assertEquals("q2", req.content)
        assertEquals("a1", req.parentMessageId)
        assertEquals(listOf("q1", "a1", "q2", "again"), viewModel.messages.map { it.content })
    }

    @Test
    fun stoppingAbortsTheRunningSession() = runTest {
        val frames = Channel<WatchSessionResponse>(Channel.UNLIMITED)
        api.onWatchSession = { _, _, _ -> frames.consumeAsFlow() }
        val viewModel = viewModel()
        send(viewModel, "Hello")

        frames.send(sampleWatchFrame(sampleTurnStarted(1, "q1", content = "Hello")))
        advanceUntilIdle()
        viewModel.stop()
        advanceUntilIdle()
        assertEquals(Call("abortSession", "session-1"), api.calls.last())

        frames.send(sampleWatchFrame(sampleTurnAborted(2)))
        advanceUntilIdle()
        assertEquals(UiMessageStatus.Aborted, viewModel.messages.last().status)
        frames.close()
        advanceUntilIdle()
        assertFalse(viewModel.turnRunning)
    }

    @Test
    fun aFailedAbortShowsItsReason() = runTest {
        api.onWatchSession = { _, _, _ ->
            flow {
                emit(sampleWatchFrame(sampleTurnStarted(1, "q1", content = "Hello")))
                awaitCancellation()
            }
        }
        api.onAbortSession = { throw ServiceException(ServiceFailure.SessionNotFound) }
        val viewModel = viewModel()
        send(viewModel, "Hello")

        viewModel.stop()
        advanceUntilIdle()

        assertEquals(errorText(ServiceFailure.SessionNotFound), viewModel.error)
    }

    @Test
    fun anErrorEventFailsTheReplyWithItsMessage() = runTest {
        api.onWatchSession = { _, _, _ ->
            flowOf(
                sampleWatchFrame(
                    sampleTurnStarted(1, "q1", content = "Hello"),
                    sampleTurnError(2, "upstream returned 500"),
                )
            )
        }
        val viewModel = viewModel()

        send(viewModel, "Hello")

        val reply = viewModel.messages.last()
        assertEquals(UiMessageStatus.Error, reply.status)
        assertEquals(UiText.Raw("upstream returned 500"), reply.error)
        assertFalse(viewModel.turnRunning)
    }

    @Test
    fun aTurnThatFailsBeforeItStartsDocksItsFailureAndIsRetriedAsANewRootBranch() = runTest {
        api.onSendInput = { throw ServiceException(ServiceFailure.Network) }
        val viewModel = viewModel()

        send(viewModel, "Hello")

        val reply = viewModel.messages.last()
        assertEquals(UiMessageStatus.Error, reply.status)
        assertEquals(errorText(ServiceFailure.Network), reply.error)
        assertEquals(reply, viewModel.turnFailure)
        assertNull(viewModel.error)
        assertFalse(api.calls.any { it.name == "watchSession" })

        api.onSendInput = {
            sendInputResponse {
                messageId = "q2"
                disposition = InputDisposition.INPUT_DISPOSITION_STARTED
            }
        }
        api.onWatchSession = { _, _, _ ->
            flowOf(
                sampleWatchFrame(
                    sampleTurnStarted(1, "q2", content = "Hello"),
                    sampleStepStarted(2, "a2", "q2"),
                    sampleTurnDone(3),
                )
            )
        }
        viewModel.retry()
        assertNull(viewModel.turnFailure)
        advanceUntilIdle()

        val req = sendRequests().last()
        assertEquals("session-1", req.sessionId)
        assertEquals("Hello", req.content)
        assertTrue(req.fromRoot)
        assertEquals(
            listOf(
                Triple(User, "Hello", UiMessageStatus.Done),
                Triple(Assistant, "", UiMessageStatus.Done),
            ),
            viewModel.shown,
        )
        assertNull(viewModel.turnFailure)
    }

    @Test
    fun aFailedReplyIsRetriedWithTheSelectedModelAsASiblingOfItsQuestion() = runTest {
        api.onListMessages = {
            sampleMessageTree(
                listOf(
                    sampleMessage("q1", ProtoMessageRole.MESSAGE_ROLE_USER),
                    sampleMessage(
                        "a1",
                        ProtoMessageRole.MESSAGE_ROLE_ASSISTANT,
                        "openai",
                        "gpt-4o",
                        parentId = "q1",
                    ),
                    sampleMessage("q2", ProtoMessageRole.MESSAGE_ROLE_USER, parentId = "a1"),
                    sampleMessage(
                            "a2",
                            ProtoMessageRole.MESSAGE_ROLE_ASSISTANT,
                            "openai",
                            "gpt-4o",
                            "q2",
                        )
                        .withText("")
                        .copy {
                            status = MessageStatus.MESSAGE_STATUS_ERROR
                            error = "upstream returned 500"
                        },
                ),
                leafId = "a2",
            )
        }
        api.onWatchSession = { _, _, _ -> flow { awaitCancellation() } }
        val viewModel = viewModel()
        open(viewModel, trip)
        assertEquals(UiText.Raw("upstream returned 500"), viewModel.turnFailure?.error)

        viewModel.selectModel(ModelSelection("openai", "gpt-4o-mini"))
        viewModel.retry()
        advanceUntilIdle()

        val req = sendRequests().first()
        assertEquals("trip", req.sessionId)
        assertEquals("q2", req.content)
        assertEquals("gpt-4o-mini", req.model)
        assertEquals("a1", req.parentMessageId)
        assertEquals(listOf("q1", "a1", "q2", ""), viewModel.messages.map { it.content })
        assertNull(viewModel.turnFailure)
    }

    @Test
    fun aBrokenStreamReconnectsWithAfterSeqAndEpoch() = runTest {
        val resumed = Channel<WatchSessionResponse>(Channel.UNLIMITED)
        api.onWatchSession = { _, afterSeq, _ ->
            if (afterSeq == 0L) {
                flow {
                    emit(
                        sampleWatchFrame(
                            sampleTurnStarted(1, "q1", content = "Hello"),
                            sampleStepStarted(2, "a1", "q1"),
                            sampleTextDelta(3, 0, "Hi"),
                            epoch = 7L,
                        )
                    )
                    throw ServiceException(ServiceFailure.Network)
                }
            } else {
                resumed.consumeAsFlow()
            }
        }
        val viewModel = viewModel()

        send(viewModel, "Hello")
        assertTrue(viewModel.reconnecting)
        resumed.send(sampleWatchFrame(sampleTextDelta(4, 0, " there"), epoch = 7L))
        advanceUntilIdle()
        assertFalse(viewModel.reconnecting)
        assertEquals("Hi there", viewModel.messages.last().content)

        resumed.send(sampleWatchFrame(sampleTurnDone(5), epoch = 7L))
        resumed.close()
        advanceUntilIdle()

        assertEquals(
            listOf(
                Call("watchSession", "session-1", 0L, 0L),
                Call("watchSession", "session-1", 3L, 7L),
            ),
            api.calls.filter { it.name == "watchSession" },
        )
        assertEquals(
            listOf(
                Triple(User, "Hello", UiMessageStatus.Done),
                Triple(Assistant, "Hi there", UiMessageStatus.Done),
            ),
            viewModel.shown,
        )
        assertNull(viewModel.error)
    }

    @Test
    fun resetFrameAndLastOutcomeReloadOrSettleCleanly() = runTest {
        api.onListMessages = {
            sampleMessageTree(
                listOf(
                    sampleMessage("q1", ProtoMessageRole.MESSAGE_ROLE_USER).withText("Hello"),
                    sampleMessage("a1", ProtoMessageRole.MESSAGE_ROLE_ASSISTANT, parentId = "q1")
                        .withText("Recovered"),
                ),
                leafId = "a1",
            )
        }
        api.onWatchSession = { _, _, _ ->
            flowOf(
                sampleWatchFrame(epoch = 2L, reset = true),
                sampleWatchFrame(
                    sampleTextDelta(1, 0, "ignored-after-settled"),
                    epoch = 0L,
                    lastOutcome =
                        turnOutcome { done = io.github.mistvesper.gen.lemma.v1.turnDone {} },
                ),
            )
        }
        val viewModel = viewModel()

        send(viewModel, "Hello")

        assertEquals(listOf("Hello", "Recovered"), viewModel.messages.map { it.content })
        assertFalse(viewModel.turnRunning)

        api.onWatchSession = { _, _, _ ->
            flowOf(
                sampleWatchFrame(
                    sampleTurnStarted(1, "q2", parentId = "a1", content = "Outcome"),
                    sampleStepStarted(2, "a2", "q2"),
                    sampleTextDelta(0, 0, "Partial"),
                    epoch = 0L,
                    lastOutcome =
                        turnOutcome { done = io.github.mistvesper.gen.lemma.v1.turnDone {} },
                )
            )
        }
        send(viewModel, "Outcome")
        assertEquals(UiMessageStatus.Done, viewModel.messages.last().status)

        api.onWatchSession = { _, _, _ ->
            flowOf(
                sampleWatchFrame(
                    sampleTurnStarted(1, "q3", parentId = "a2", content = "Fail"),
                    sampleStepStarted(2, "a3", "q3"),
                    sampleTextDelta(3, 0, "Partial"),
                    lastOutcome = turnOutcome { error = turnError { message = "tail-fail" } },
                )
            )
        }
        send(viewModel, "Fail")

        assertEquals(UiMessageStatus.Error, viewModel.messages.last().status)
        assertEquals(UiText.Raw("tail-fail"), viewModel.messages.last().error)
    }

    @Test
    fun resetFrameWithActiveTurnRebindsReducerAndContinuesStreaming() = runTest {
        api.onListMessages = {
            sampleMessageTree(
                listOf(
                    sampleMessage("q1", ProtoMessageRole.MESSAGE_ROLE_USER).withText("Hello"),
                    sampleMessage("a1", ProtoMessageRole.MESSAGE_ROLE_ASSISTANT, parentId = "q1")
                        .withText(""),
                ),
                leafId = "a1",
                activeMessageId = "q1",
            )
        }
        api.onWatchSession = { _, _, _ ->
            flowOf(
                sampleWatchFrame(epoch = 3L, reset = true),
                sampleWatchFrame(
                    sampleStepStarted(1, "a1", "q1"),
                    sampleTextDelta(2, 0, "After reset"),
                    lastOutcome = turnOutcome { aborted = turnAborted {} },
                ),
            )
        }
        val viewModel = viewModel()

        send(viewModel, "Hello")

        assertEquals("After reset", viewModel.messages.last().content)
        assertEquals(UiMessageStatus.Aborted, viewModel.messages.last().status)
    }

    @Test
    fun reconnectingStopsAfterThreeBrokenStreams() = runTest {
        api.onWatchSession = { _, afterSeq, _ ->
            if (afterSeq == 0L) {
                flow {
                    emit(sampleWatchFrame(sampleTurnStarted(1, "q1", content = "Hello")))
                    throw ServiceException(ServiceFailure.Network)
                }
            } else {
                flow { throw ServiceException(ServiceFailure.Timeout) }
            }
        }
        val viewModel = viewModel()

        send(viewModel, "Hello")

        assertEquals(4, api.calls.count { it.name == "watchSession" })
        assertEquals(errorText(ServiceFailure.Timeout), viewModel.turnFailure?.error)
        assertNull(viewModel.error)
        assertFalse(viewModel.reconnecting)
        assertFalse(viewModel.turnRunning)
    }

    @Test
    fun anEmptyStreamReloadsTheTreeAndToleratesReloadFailure() = runTest {
        api.onWatchSession = { _, _, _ -> flowOf() }
        val settled =
            listOf(
                sampleMessage("q1", ProtoMessageRole.MESSAGE_ROLE_USER),
                sampleMessage("a1", ProtoMessageRole.MESSAGE_ROLE_ASSISTANT, parentId = "q1"),
            )
        api.onListMessages = { sampleMessageTree(settled, leafId = "a1") }
        val viewModel = viewModel()

        send(viewModel, "Hello")

        assertEquals(listOf("q1", "a1"), viewModel.messages.map { it.id })
        assertNull(viewModel.error)
        assertFalse(viewModel.turnRunning)

        api.onListMessages = { throw ServiceException(ServiceFailure.Timeout) }
        send(viewModel, "Retry")
        assertFalse(viewModel.turnRunning)
    }

    @Test
    fun openingASessionFollowsTheTurnItIsRunning() = runTest {
        api.onListMessages = { runningMultiStepTree() }
        val frames = Channel<WatchSessionResponse>(Channel.UNLIMITED)
        api.onWatchSession = { _, _, _ -> frames.consumeAsFlow() }
        val viewModel = viewModel()

        open(viewModel, trip)

        assertEquals(Call("watchSession", "trip", 0L, 0L), api.calls.last())
        assertTrue(viewModel.turnRunning)
        assertEquals(
            listOf(
                Triple(User, "q0", UiMessageStatus.Done),
                Triple(Assistant, "a0", UiMessageStatus.Done),
                Triple(User, "q1", UiMessageStatus.Done),
                Triple(Assistant, "", UiMessageStatus.Streaming),
            ),
            viewModel.shown,
        )

        frames.send(
            sampleWatchFrame(
                sampleTurnStarted(1, "q1", parentId = "a0", content = "q1"),
                sampleStepStarted(2, "a05", "q1"),
                sampleToolCallStarted(3, 0, "c1", "bash", "{}"),
                sampleMessageSettled(
                    4,
                    sampleToolMessage("t1", "a05", "c1", content = "ok") { toolName = "bash" },
                ),
                sampleStepStarted(5, "a1", "t1"),
                sampleTextDelta(6, 0, "Sunny"),
            )
        )
        advanceUntilIdle()
        assertEquals(listOf("q0", "a0", "q1", "a05", "a1"), viewModel.messages.map { it.id })

        frames.send(sampleWatchFrame(sampleTurnDone(7)))
        frames.close()
        advanceUntilIdle()

        assertEquals(listOf("q0", "a0", "q1", "a05", "a1"), viewModel.messages.map { it.id })
        assertEquals(Triple(Assistant, "Sunny", UiMessageStatus.Done), viewModel.shown.last())
        assertEquals(
            listOf(UiToolCall("c1", "bash", "{}", running = false, output = "ok")),
            viewModel.messages[3].toolCalls,
        )
        assertFalse(viewModel.turnRunning)
    }

    private fun runningMultiStepTree(): ListMessagesResponse {
        val toolStep =
            sampleMessage("a05", ProtoMessageRole.MESSAGE_ROLE_ASSISTANT, "openai", "gpt-4o", "q1")
                .copy {
                    blocks.clear()
                    blocks += contentBlock {
                        toolCall = toolCallBlock {
                            id = "c1"
                            name = "bash"
                            arguments = "{}"
                        }
                    }
                }
        val toolOut = sampleToolMessage("t1", "a05", "c1", content = "ok") { toolName = "bash" }
        val running =
            sampleMessage("a1", ProtoMessageRole.MESSAGE_ROLE_ASSISTANT, "openai", "gpt-4o", "t1")
                .withText("")
        return sampleMessageTree(
            listOf(
                sampleMessage("q0", ProtoMessageRole.MESSAGE_ROLE_USER),
                sampleMessage("a0", ProtoMessageRole.MESSAGE_ROLE_ASSISTANT, parentId = "q0"),
                sampleMessage("q1", ProtoMessageRole.MESSAGE_ROLE_USER, parentId = "a0"),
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
        api.onListMessages = { _ ->
            val full = runningMultiStepTree()
            sampleMessageTree(
                full.messagesList.filter { it.id != "a1" },
                leafId = "t1",
                activeMessageId = "q1",
            )
        }
        api.onWatchSession = { _, _, _ -> flow { awaitCancellation() } }
        val viewModel = viewModel()

        open(viewModel, trip)

        assertEquals(Call("watchSession", "trip", 0L, 0L), api.calls.last())
        val reply = viewModel.messages.last()
        assertEquals(UiMessageStatus.Streaming, reply.status)
        assertEquals("openai" to "gpt-4o", reply.providerId to reply.model)
    }

    @Test
    fun leavingASessionStopsFollowingItsTurn() = runTest {
        var following = false
        api.onWatchSession = { sessionId, _, _ ->
            if (sessionId == "trip") {
                flow {
                    emit(sampleWatchFrame(sampleTurnStarted(1, "q1", content = "Hello")))
                    following = true
                    try {
                        awaitCancellation()
                    } finally {
                        following = false
                    }
                }
            } else {
                flowOf(sampleWatchFrame(sampleTurnDone(1)))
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
        val req = sendRequests().last()
        assertEquals("work", req.sessionId)
        assertEquals("Again", req.content)
        assertEquals(SendInputRequest.BranchCase.BRANCH_NOT_SET, req.branchCase)
    }

    @Test
    fun aRecreatedViewModelReopensTheSessionAndRestoresTheDraftsSavedWhenItStopped() = runTest {
        api.onListSessions = { listOf(trip, work) }
        api.onListMessages = { sessionId ->
            sampleMessageTree(
                listOf(sampleMessage("$sessionId-q", ProtoMessageRole.MESSAGE_ROLE_USER))
            )
        }
        val state = SavedStateHandle()
        val first = viewModel(state)
        first.changeInput("new-session draft")
        open(first, work)
        first.changeInput("work draft")
        first.flushDrafts()

        val recreated = viewModel(state)

        assertEquals(work, sessions.currentSession)
        assertEquals(listOf("work-q"), recreated.messages.map { it.id })
        assertEquals("work draft", recreated.input)

        recreated.newSession()
        advanceUntilIdle()
        assertEquals("new-session draft", recreated.input)
        assertNull(viewModel(state).openSession)
        assertEquals(mapOf("work" to "work draft", null to "new-session draft"), api.drafts)
    }

    @Test
    fun aFailingDraftLoadShowsItsReasonAndLeavesTheInputEmpty() = runTest {
        api.drafts[null] = "unreachable"
        api.onGetDraft = { throw ServiceException(ServiceFailure.Network) }

        val viewModel = viewModel()

        assertEquals(errorText(ServiceFailure.Network), viewModel.error)
        assertEquals("", viewModel.input)
    }

    @Test
    fun aFailingDraftSaveShowsItsReasonOnceUntilASaveSucceeds() = runTest {
        var failing = true
        api.onSetDraft = { _, _ -> if (failing) throw ServiceException(ServiceFailure.Network) }
        val viewModel = viewModel()

        viewModel.changeInput("a")
        advanceUntilIdle()
        val first = viewModel.error
        viewModel.dismissError()
        viewModel.changeInput("ab")
        advanceUntilIdle()
        val repeated = viewModel.error
        failing = false
        viewModel.changeInput("abc")
        advanceUntilIdle()
        failing = true
        viewModel.changeInput("")
        advanceUntilIdle()

        val failed =
            UiText.Resource(
                Res.string.session_draft_save_failed,
                listOf(errorText(ServiceFailure.Network)),
            )
        assertEquals(failed, first)
        assertNull(repeated)
        assertEquals(failed, viewModel.error)
        assertEquals(
            listOf<Pair<String?, String>>(null to "a", null to "ab", null to "abc", null to ""),
            api.draftWrites,
        )
    }

    @Test
    fun openingASessionSelectsItsLastUsedModelFromTheActivePath() = runTest {
        val tree = CompletableDeferred<ListMessagesResponse>()
        api.onListMessages = { tree.await() }
        val viewModel = viewModel()

        open(viewModel, trip)
        assertEquals(emptyList(), viewModel.shown)

        val messages =
            listOf(
                sampleMessage("q1", ProtoMessageRole.MESSAGE_ROLE_USER),
                sampleMessage(
                    "a1",
                    ProtoMessageRole.MESSAGE_ROLE_ASSISTANT,
                    "openai",
                    "gpt-4o-mini",
                    parentId = "q1",
                ),
                sampleMessage(
                    "a2",
                    ProtoMessageRole.MESSAGE_ROLE_ASSISTANT,
                    "openai",
                    "gpt-4o",
                    parentId = "q1",
                ),
            )
        tree.complete(sampleMessageTree(messages, leafId = "a1"))
        advanceUntilIdle()

        assertEquals(listOf("q1", "a1"), viewModel.messages.map { it.content })
        assertEquals(ModelSelection("openai", "gpt-4o-mini"), viewModel.selection)
    }

    @Test
    fun toolMessagesAreHiddenAndTheirResultsJoinTheCallsAlongTheActivePath() = runTest {
        val call = contentBlock {
            toolCall = toolCallBlock {
                id = "c1"
                name = "bash"
                arguments = """{"cmd":"date"}"""
            }
        }
        val q1 = sampleMessage("q1", ProtoMessageRole.MESSAGE_ROLE_USER)
        val a1 =
            sampleMessage("a1", ProtoMessageRole.MESSAGE_ROLE_ASSISTANT, parentId = "q1").copy {
                blocks.clear()
                blocks += call
            }
        val result =
            sampleToolMessage("t1", "a1", "c1", content = "Fri") {
                toolName = "bash"
                isError = true
            }
        val a2 = sampleMessage("a2", ProtoMessageRole.MESSAGE_ROLE_ASSISTANT, parentId = "t1")
        api.onListMessages = { sampleMessageTree(listOf(q1, a1, result, a2), leafId = "a2") }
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
        val q1 = sampleMessage("q1", ProtoMessageRole.MESSAGE_ROLE_USER)
        val frames = Channel<WatchSessionResponse>(Channel.UNLIMITED)
        api.onWatchSession = { _, _, _ -> frames.consumeAsFlow() }
        api.onListMessages = {
            sampleMessageTree(listOf(q1), leafId = "q1", activeMessageId = "q2")
        }
        val viewModel = viewModel()
        open(viewModel, trip)
        assertTrue(viewModel.turnRunning)
        frames.send(
            sampleWatchFrame(sampleTurnStarted(1, "q2", parentId = "q1", content = "Pending"))
        )
        advanceUntilIdle()
        assertEquals(listOf("q1", "Pending", ""), viewModel.messages.map { it.content })

        api.onListMessages = {
            sampleMessageTree(listOf(q1), leafId = "q1", activeMessageId = "q1")
        }
        api.onWatchSession = { _, _, _ -> flow { awaitCancellation() } }
        open(viewModel, work)

        assertEquals(Call("watchSession", "work", 0L, 0L), api.calls.last())
        assertTrue(viewModel.turnRunning)
        assertEquals(Triple(Assistant, "", UiMessageStatus.Streaming), viewModel.shown.last())
    }

    @Test
    fun switchingSessionsDropsTheEarlierLoad() = runTest {
        api.onListSessions = { listOf(trip, work) }
        val tripTree = CompletableDeferred<ListMessagesResponse>()
        api.onListMessages = { sessionId ->
            if (sessionId == "trip") {
                tripTree.await()
            } else {
                sampleMessageTree(listOf(sampleMessage("w1", ProtoMessageRole.MESSAGE_ROLE_USER)))
            }
        }
        val viewModel = viewModel()

        open(viewModel, trip)
        open(viewModel, work)
        tripTree.complete(
            sampleMessageTree(listOf(sampleMessage("t1", ProtoMessageRole.MESSAGE_ROLE_USER)))
        )
        advanceUntilIdle()
        open(viewModel, work)

        assertEquals(work, sessions.currentSession)
        assertEquals(listOf("w1"), viewModel.messages.map { it.id })
        assertEquals(2, api.calls.count { it.name == "listMessages" })
    }

    @Test
    fun aNewSessionWaitsForItsFirstTurnWithTheDefaultModel() = runTest {
        settings.setModelSelection(ModelSelection("openai", "gpt-4o"))
        api.onListSessions = { listOf(trip, work) }
        api.onListMessages = {
            sampleMessageTree(
                listOf(
                    sampleMessage(
                        "a1",
                        ProtoMessageRole.MESSAGE_ROLE_ASSISTANT,
                        "openai",
                        "gpt-4o-mini",
                    )
                )
            )
        }
        val viewModel = viewModel()
        open(viewModel, trip)

        viewModel.newSession()

        assertNull(viewModel.openSession)
        assertEquals(emptyList(), viewModel.messages)
        assertEquals(ModelSelection("openai", "gpt-4o"), viewModel.selection)
        assertFalse(api.calls.any { it.name == "createSession" })
    }

    @Test
    fun failedCallsShowTheirReason() = runTest {
        val viewModel = viewModel()

        api.onListProviders = { throw ServiceException(ServiceFailure.Network) }
        viewModel.loadProviders()
        advanceUntilIdle()
        assertEquals(errorText(ServiceFailure.Network), viewModel.error)
        viewModel.dismissError()
        assertNull(viewModel.error)

        api.onListSessions = { throw ServiceException(ServiceFailure.Timeout) }
        sessions.refreshSessions()
        advanceUntilIdle()
        assertEquals(errorText(ServiceFailure.Timeout), viewModel.error)

        api.onCreateSession = { throw ServiceException(ServiceFailure.SessionNotFound) }
        send(viewModel, "Hello")
        assertEquals(errorText(ServiceFailure.SessionNotFound), viewModel.error)
        assertEquals("Hello", viewModel.input)
        assertFalse(viewModel.turnRunning)

        api.onListMessages = { throw ServiceException(ServiceFailure.SessionNotFound) }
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

        assertEquals(listOf(Call("listSessions"), Call("listProviders")), api.calls)
        assertEquals("", viewModel.input)
        assertEquals(0, viewModel.queuedCount)
        assertNull(sessions.currentSession)
        assertNull(viewModel.turnFailure)
        assertFalse(viewModel.reconnecting)
        assertNull(viewModel.turnStartedAt)
    }

    @Test
    fun regeneratingNeedsAModelAndAnEarlierQuestion() = runTest {
        api.onListProviders = { emptyList() }
        api.onListMessages = {
            sampleMessageTree(listOf(sampleMessage("a1", ProtoMessageRole.MESSAGE_ROLE_ASSISTANT)))
        }
        val viewModel = viewModel()
        open(viewModel, trip)

        viewModel.regenerate("a1")
        viewModel.selectModel(ModelSelection("openai", "gpt-4o"))
        viewModel.regenerate("a1")
        viewModel.stop()
        advanceUntilIdle()

        assertNull(sessions.currentSession)
        assertFalse(api.calls.any { it.name == "sendInput" || it.name == "abortSession" })
    }

    @Test
    fun regeneratingALaterStepBranchesTheQuestionOfItsTurn() = runTest {
        api.onListMessages = {
            sampleMessageTree(
                listOf(
                    sampleMessage("q1", ProtoMessageRole.MESSAGE_ROLE_USER),
                    sampleMessage(
                        "a1",
                        ProtoMessageRole.MESSAGE_ROLE_ASSISTANT,
                        "openai",
                        "gpt-4o",
                        parentId = "q1",
                    ),
                    sampleMessage(
                        "a2",
                        ProtoMessageRole.MESSAGE_ROLE_ASSISTANT,
                        "openai",
                        "gpt-4o",
                        parentId = "a1",
                    ),
                ),
                leafId = "a2",
            )
        }
        api.onWatchSession = { _, _, _ -> flow { awaitCancellation() } }
        val viewModel = viewModel()
        open(viewModel, trip)

        viewModel.regenerate("a2")
        advanceUntilIdle()

        val req = sendRequests().first()
        assertEquals("trip", req.sessionId)
        assertEquals("q1", req.content)
        assertTrue(req.fromRoot)
        assertEquals(listOf(User, Assistant), viewModel.messages.map { it.role })
        assertEquals("q1", viewModel.messages.first().content)
    }

    @Test
    fun aTurnSentWhileTheSessionLoadsWaitsForLoadAndFollowsUpActiveTurn() = runTest {
        val tree = CompletableDeferred<ListMessagesResponse>()
        api.onListMessages = { tree.await() }
        api.onWatchSession = { _, _, _ -> flow { awaitCancellation() } }
        val viewModel = viewModel()
        open(viewModel, trip)

        viewModel.changeInput("Hello")
        viewModel.send(sessions::createSession)
        advanceUntilIdle()
        assertTrue(sendRequests().isEmpty())

        tree.complete(
            sampleMessageTree(
                listOf(
                    sampleMessage("q0", ProtoMessageRole.MESSAGE_ROLE_USER),
                    sampleMessage("a0", ProtoMessageRole.MESSAGE_ROLE_ASSISTANT, parentId = "q0")
                        .withText(""),
                ),
                leafId = "a0",
                activeMessageId = "q0",
            )
        )
        advanceUntilIdle()

        assertEquals(1, api.calls.count { it.name == "watchSession" })
        val req = sendRequests().single()
        assertEquals("Hello", req.content)
        assertEquals(InputDelivery.INPUT_DELIVERY_FOLLOW_UP, req.delivery)

        val idleTree = CompletableDeferred<ListMessagesResponse>()
        api.onListMessages = { idleTree.await() }
        open(viewModel, work)
        viewModel.changeInput("Idle send")
        viewModel.send(sessions::createSession)
        advanceUntilIdle()
        idleTree.complete(
            sampleMessageTree(
                listOf(sampleMessage("w0", ProtoMessageRole.MESSAGE_ROLE_USER)),
                leafId = "w0",
            )
        )
        advanceUntilIdle()
        assertEquals("Idle send", sendRequests().last().content)
        assertEquals(InputDelivery.INPUT_DELIVERY_START, sendRequests().last().delivery)
    }

    @Test
    fun aRunningTurnWithoutItsModelIsFollowed() = runTest {
        api.onListMessages = {
            sampleMessageTree(
                listOf(
                    sampleMessage("q1", ProtoMessageRole.MESSAGE_ROLE_USER),
                    sampleMessage("a1", ProtoMessageRole.MESSAGE_ROLE_ASSISTANT, parentId = "q1")
                        .withText(""),
                ),
                leafId = "a1",
                activeMessageId = "q1",
            )
        }
        api.onWatchSession = { _, _, _ -> flow { awaitCancellation() } }
        val viewModel = viewModel()
        val before = Clock.System.now().toEpochMilliseconds()

        open(viewModel, trip)

        assertEquals(Call("watchSession", "trip", 0L, 0L), api.calls.last())
        assertTrue(viewModel.turnRunning)
        assertEquals(Triple(Assistant, "", UiMessageStatus.Streaming), viewModel.shown.last())
        val startedAt = assertNotNull(viewModel.turnStartedAt)
        assertTrue(startedAt in before..Clock.System.now().toEpochMilliseconds())
    }

    @Test
    fun aFollowedTurnStartsWhenTheServiceRecordedItsQuestion() = runTest {
        api.onListMessages = {
            sampleMessageTree(
                listOf(
                    sampleMessage("q1", ProtoMessageRole.MESSAGE_ROLE_USER).copy {
                        createdAt = epochTimestamp(1_000L)
                    },
                    sampleMessage("a1", ProtoMessageRole.MESSAGE_ROLE_ASSISTANT, parentId = "q1")
                        .withText(""),
                ),
                leafId = "a1",
                activeMessageId = "q1",
            )
        }
        api.onWatchSession = { _, _, _ -> flow { awaitCancellation() } }
        val viewModel = viewModel()

        open(viewModel, trip)

        assertEquals(1_000L, viewModel.turnStartedAt)
    }

    @Test
    fun turnsReportTheirStartAndEndButNoEndOnceTheirSessionCloses() = runTest {
        val viewModel = viewModel()
        val turns = mutableListOf<SessionTurn>()
        backgroundScope.launch { viewModel.turns.collect(turns::add) }
        advanceUntilIdle()

        send(viewModel, "Hello")
        api.onWatchSession = { _, _, _ -> flow { awaitCancellation() } }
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

    private fun forkedTree(): ListMessagesResponse =
        sampleMessageTree(
            listOf(
                sampleMessage("q1", ProtoMessageRole.MESSAGE_ROLE_USER),
                sampleMessage("a1", ProtoMessageRole.MESSAGE_ROLE_ASSISTANT, parentId = "q1"),
                sampleMessage("q2", ProtoMessageRole.MESSAGE_ROLE_USER, parentId = "a1"),
                sampleMessage("a2", ProtoMessageRole.MESSAGE_ROLE_ASSISTANT, parentId = "q2"),
                sampleMessage("q3", ProtoMessageRole.MESSAGE_ROLE_USER, parentId = "a1"),
                sampleMessage("a3", ProtoMessageRole.MESSAGE_ROLE_ASSISTANT, parentId = "q3"),
            ),
            leafId = "a3",
        )

    private val AgentViewModel.shownIds
        get() = messages.map { it.id }

    @Test
    fun theTreeListsEveryBranchAndSwitchingShowsAPathOnceTheServiceMovedIt() = runTest {
        api.onListMessages = { forkedTree() }
        val viewModel = viewModel()
        open(viewModel, trip)

        val tree = assertNotNull(viewModel.buildSessionTree())
        assertEquals(2, tree.pathCount)
        assertEquals(listOf("q1", "a1", "q3", "a3", "q2", "a2"), tree.rows.map { it.id })

        viewModel.switchLeaf("a2")
        advanceUntilIdle()

        assertEquals(Call("setSessionLeaf", "trip", "a2"), api.calls.last())
        assertEquals(listOf("q1", "a1", "q2", "a2"), viewModel.shownIds)
        assertEquals(
            listOf("q1", "a1", "q2", "a2", "q3", "a3"),
            viewModel.buildSessionTree()?.rows?.map { it.id },
        )

        api.onSetSessionLeaf = { _, _ -> throw ServiceException(ServiceFailure.SessionNotFound) }
        viewModel.switchLeaf("a3")
        advanceUntilIdle()

        assertEquals(errorText(ServiceFailure.SessionNotFound), viewModel.error)
        assertEquals(listOf("q1", "a1", "q2", "a2"), viewModel.shownIds)
    }

    @Test
    fun rewindingShowsThePathBeforeTheQuestionAndRestoringBringsBackThePathAndDraft() = runTest {
        api.onListMessages = { forkedTree() }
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
        assertFalse(api.calls.any { it.name == "setSessionLeaf" })
    }

    @Test
    fun aTurnSentDuringARewindBranchesBesideTheRewoundQuestion() = runTest {
        api.onListMessages = { forkedTree() }
        api.onWatchSession = { _, _, _ -> flow { awaitCancellation() } }
        val viewModel = viewModel()
        open(viewModel, trip)

        viewModel.rewind("q3")
        viewModel.changeInput("q3 again")
        viewModel.send(sessions::createSession)
        assertFalse(viewModel.rewinding)
        advanceUntilIdle()

        val req = sendRequests().first()
        assertEquals("q3 again", req.content)
        assertEquals("a1", req.parentMessageId)
        assertEquals(listOf("q1", "a1", "q3 again", ""), viewModel.messages.map { it.content })
        assertEquals(3, viewModel.buildSessionTree()?.pathCount)
    }

    @Test
    fun aTurnSentDuringARewindOfARootQuestionStartsANewRootBranch() = runTest {
        api.onListMessages = { forkedTree() }
        api.onWatchSession = { _, _, _ -> flow { awaitCancellation() } }
        val viewModel = viewModel()
        open(viewModel, trip)

        viewModel.rewind("q1")
        send(viewModel, "fresh")

        val req = sendRequests().first()
        assertEquals("fresh", req.content)
        assertTrue(req.fromRoot)
        assertEquals(listOf("fresh", ""), viewModel.messages.map { it.content })
    }

    @Test
    fun switchingThePathEndsARewindWithoutRestoringTheDraft() = runTest {
        api.onListMessages = { forkedTree() }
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
        api.onListMessages = { forkedTree() }
        val viewModel = viewModel()
        open(viewModel, trip)

        viewModel.labelMessage("q2", "  Plan ")
        advanceUntilIdle()

        assertEquals(Call("setMessageLabel", "trip", "q2", "Plan"), api.calls.last())
        assertEquals("Plan", viewModel.buildSessionTree()?.rows?.single { it.id == "q2" }?.label)

        viewModel.labelMessage("q2", "  ")
        advanceUntilIdle()

        assertEquals(Call("setMessageLabel", "trip", "q2", ""), api.calls.last())
        assertNull(viewModel.buildSessionTree()?.rows?.single { it.id == "q2" }?.label)

        api.onSetMessageLabel = { _, _, _ -> throw ServiceException(ServiceFailure.Network) }
        viewModel.labelMessage("q2", "Plan")
        advanceUntilIdle()

        assertEquals(errorText(ServiceFailure.Network), viewModel.error)
    }

    @Test
    fun theTreeFollowsAStreamingTurnAndNavigationWaitsForItToEnd() = runTest {
        api.onListMessages = { forkedTree() }
        val frames = Channel<WatchSessionResponse>(Channel.UNLIMITED)
        api.onWatchSession = { _, _, _ -> frames.consumeAsFlow() }
        val viewModel = viewModel()
        open(viewModel, trip)

        send(viewModel, "Again")
        frames.send(
            sampleWatchFrame(
                sampleTurnStarted(1, "q4", parentId = "a3", content = "Again"),
                sampleStepStarted(2, "a4", "q4"),
                sampleTextDelta(3, 0, "Sure"),
            )
        )
        advanceUntilIdle()

        val rows = assertNotNull(viewModel.buildSessionTree()).rows
        assertEquals(listOf("q1", "a1", "q3", "a3", "q4", "a4", "q2", "a2"), rows.map { it.id })
        assertTrue(rows.single { it.id == "a4" }.let { it.onPath && it.isLeaf })

        viewModel.changeInput("draft")
        viewModel.switchLeaf("a2")
        viewModel.rewind("q2")
        viewModel.labelMessage("q4", "Live")
        advanceUntilIdle()

        assertFalse(api.calls.any { it.name == "setSessionLeaf" })
        assertFalse(viewModel.rewinding)
        assertEquals("draft", viewModel.input)
        assertEquals("Live", viewModel.messages.first { it.id == "q4" }.label)

        frames.send(
            sampleWatchFrame(
                sampleToolCallStarted(4, 1, "c1", "bash", "{}"),
                sampleMessageSettled(
                    5,
                    sampleToolMessage("t4", "a4", "c1", content = "ok") { toolName = "bash" },
                ),
                sampleStepStarted(6, "a5", "t4"),
                sampleTurnStarted(7, "q5", parentId = "a5", content = "Follow-up"),
                sampleStepStarted(8, "a6", "q5"),
                sampleTextDelta(9, 0, "Done 2"),
                sampleTurnDone(10),
            )
        )
        frames.close()
        advanceUntilIdle()

        assertEquals(
            listOf("q1", "a1", "q3", "a3", "q4", "a5", "q5", "a6", "q2", "a2"),
            viewModel.buildSessionTree()?.rows?.map { it.id },
        )
        viewModel.rewind("q4")

        assertEquals(listOf("q1", "a1", "q3", "a3"), viewModel.shownIds)
        assertEquals("Again", viewModel.input)
    }

    @Test
    fun leavingASessionDuringARewindRestoresThatSessionsDraft() = runTest {
        api.onListMessages = { forkedTree() }
        val viewModel = viewModel()
        open(viewModel, trip)
        viewModel.changeInput("draft")

        viewModel.rewind("q3")
        open(viewModel, work)

        assertFalse(viewModel.rewinding)
        assertEquals("", viewModel.input)

        open(viewModel, trip)
        assertEquals("draft", viewModel.input)

        viewModel.rewind("q2")
        viewModel.newSession()
        assertEquals("", viewModel.input)

        open(viewModel, trip)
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

        assertNull(viewModel.buildSessionTree())
        assertFalse(viewModel.rewinding)
        assertEquals("draft", viewModel.input)
        assertEquals(listOf(Call("listSessions"), Call("listProviders")), api.calls)
    }

    @Test
    fun closingARunningSessionBeforeTerminalEventDoesNotEmitTerminalTurn() = runTest {
        val frames = Channel<WatchSessionResponse>(Channel.UNLIMITED)
        api.onWatchSession = { _, _, _ -> frames.consumeAsFlow() }
        val viewModel = viewModel()
        val emitted = mutableListOf<SessionTurn>()
        val collector = launch(dispatcher) { viewModel.turns.collect { emitted += it } }

        open(viewModel, trip)
        viewModel.changeInput("Hello")
        viewModel.send(api::createSession)
        advanceUntilIdle()
        frames.trySend(
            sampleWatchFrame(
                sampleTurnStarted(1, "q1", content = "Hello"),
                sampleStepStarted(2, "a1", "q1"),
            )
        )
        advanceUntilIdle()
        viewModel.closeSession("trip")
        advanceUntilIdle()
        collector.cancel()

        assertEquals(listOf(SessionTurn("trip", TurnState.Running)), emitted)
    }
}
