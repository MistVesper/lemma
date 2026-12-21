package io.github.mistvesper.lemma.ui.agent

import androidx.lifecycle.SavedStateHandle
import com.russhwolf.settings.MapSettings
import io.github.mistvesper.gen.lemma.v1.FieldViolation
import io.github.mistvesper.gen.lemma.v1.InputDelivery
import io.github.mistvesper.gen.lemma.v1.InputDisposition
import io.github.mistvesper.gen.lemma.v1.ListMessagesResponse
import io.github.mistvesper.gen.lemma.v1.MessageRole as ProtoMessageRole
import io.github.mistvesper.gen.lemma.v1.MessageRole.MESSAGE_ROLE_ASSISTANT as Assistant
import io.github.mistvesper.gen.lemma.v1.MessageRole.MESSAGE_ROLE_USER as User
import io.github.mistvesper.gen.lemma.v1.MessageStatus
import io.github.mistvesper.gen.lemma.v1.MessageStatus.MESSAGE_STATUS_DONE as Done
import io.github.mistvesper.gen.lemma.v1.MessageStatus.MESSAGE_STATUS_UNSPECIFIED as Streaming
import io.github.mistvesper.gen.lemma.v1.NotFound
import io.github.mistvesper.gen.lemma.v1.Provider
import io.github.mistvesper.gen.lemma.v1.SendInputRequest
import io.github.mistvesper.gen.lemma.v1.Session
import io.github.mistvesper.gen.lemma.v1.Unavailable
import io.github.mistvesper.gen.lemma.v1.WatchSessionResponse
import io.github.mistvesper.gen.lemma.v1.copy
import io.github.mistvesper.gen.lemma.v1.queuedInput
import io.github.mistvesper.gen.lemma.v1.sendInputResponse
import io.github.mistvesper.gen.lemma.v1.turnAborted
import io.github.mistvesper.gen.lemma.v1.turnDone
import io.github.mistvesper.gen.lemma.v1.turnError
import io.github.mistvesper.gen.lemma.v1.turnOutcome
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.FakeLemmaApi.Call
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.at
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.epochTimestamp
import io.github.mistvesper.lemma.client.fieldFailure
import io.github.mistvesper.lemma.client.generalFailure
import io.github.mistvesper.lemma.client.notFoundFailure
import io.github.mistvesper.lemma.client.requestTimeoutFailure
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
import io.github.mistvesper.lemma.client.unavailableFailure
import io.github.mistvesper.lemma.client.violation
import io.github.mistvesper.lemma.client.withText
import io.github.mistvesper.lemma.data.ModelSelection
import io.github.mistvesper.lemma.data.SettingsRepository
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.i18n.failureText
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
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import lemma.mobile.shared.generated.resources.Res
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

    private val AgentViewModel.messages
        get() = path.filter { it.role != ProtoMessageRole.MESSAGE_ROLE_TOOL }

    private val AgentViewModel.shown
        get() = messages.map { Triple(it.role, it.content, it.status) }

    private val AgentViewModel.shownIds
        get() = messages.map { it.id }

    /** Answers each started turn with the next of [ids], as the engine names its question. */
    private fun startsAs(vararg ids: String) {
        val next = ArrayDeque(ids.toList())
        api.onSendInput = { req ->
            sendInputResponse {
                if (req.delivery == InputDelivery.INPUT_DELIVERY_START) {
                    messageId = next.removeFirst()
                    disposition = InputDisposition.INPUT_DISPOSITION_STARTED
                } else {
                    messageId = "queued"
                    disposition = InputDisposition.INPUT_DISPOSITION_QUEUED_FOLLOW_UP
                }
            }
        }
    }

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
                    sampleMessage("q1", User),
                    sampleMessage(
                        "a1",
                        Assistant,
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
    fun sendingWithoutAModelShowsTheViolationTheEngineReports() = runTest {
        val missingModel =
            fieldFailure(
                listOf(
                    violation(FieldViolation.Field.FIELD_MODEL, FieldViolation.Rule.RULE_REQUIRED)
                )
            )
        api.onListProviders = { emptyList() }
        api.onSendInput = { throw ServiceException(missingModel) }
        val viewModel = viewModel()

        send(viewModel, "Hello")

        assertEquals(missingModel, viewModel.turnFailure?.failure)
        assertNull(viewModel.error)
        assertEquals("", viewModel.input)
        val request = sendRequests().single()
        assertEquals("", request.providerId)
        assertEquals("", request.model)
    }

    @Test
    fun theFirstTurnCreatesTheSessionAndStreamsWithoutRedundantReload() = runTest {
        startsAs("q1")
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
        frames.send(
            sampleWatchFrame(
                sampleTurnStarted(1, "q1", content = "Hello"),
                sampleMessageSettled(2, askOf("q1", text = "Hello")),
            )
        )
        advanceUntilIdle()
        assertEquals("", viewModel.input)
        assertEquals(sampleSession("session-1", ""), sessions.currentSession)
        assertEquals(listOf(sampleSession("session-1", "")), sessions.sessions)

        frames.send(
            sampleWatchFrame(
                sampleStepStarted(3, "a1", "q1"),
                sampleTextDelta(4, 0, "Hi"),
                sampleTextDelta(5, 0, " there"),
            )
        )
        advanceUntilIdle()
        assertEquals(
            listOf(Triple(User, "Hello", Done), Triple(Assistant, "Hi there", Streaming)),
            viewModel.shown,
        )

        frames.send(sampleWatchFrame(sampleTurnDone(6)))
        frames.close()
        advanceUntilIdle()
        assertEquals(listOf("q1", "a1"), viewModel.shownIds)
        assertEquals(Done, viewModel.messages.last().status)
        assertFalse(viewModel.turnRunning)
        assertEquals(
            listOf("sendInput", "watchSession"),
            api.calls.takeLast(2).map { it.name },
        )
    }

    @Test
    fun streamingDeltasKeepSettledEntriesReferentiallyIdenticalAndConflateOnWindow() = runTest {
        startsAs("q1")
        api.onListMessages = {
            sampleMessageTree(
                listOf(sampleMessage("q0", User), sampleMessage("a0", Assistant, parentId = "q0")),
                leafId = "a0",
            )
        }
        val frames = Channel<WatchSessionResponse>(Channel.UNLIMITED)
        api.onWatchSession = { _, _, _ -> frames.consumeAsFlow() }
        val viewModel = viewModel(commitIntervalMillis = 16L)
        open(viewModel, trip)
        val settledBefore = assertNotNull(viewModel.openSession).conversation.settled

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

        assertSame(settledBefore, assertNotNull(viewModel.openSession).conversation.settled)
        assertEquals("ABC", viewModel.messages.last().content)

        frames.send(sampleWatchFrame(sampleTurnDone(6)))
        frames.close()
        advanceUntilIdle()
        assertEquals(listOf("q0", "a0", "q1", "a1"), viewModel.shownIds)
    }

    @Test
    fun aTurnWithToolsStreamsLiveToolOutputAndShowsEachStep() = runTest {
        startsAs("q1")
        val cmd = """{"cmd":"date"}"""
        val details = """{"stdout":"Fri"}"""
        val frames = Channel<WatchSessionResponse>(Channel.UNLIMITED)
        api.onWatchSession = { _, _, _ -> frames.consumeAsFlow() }
        val step =
            stepOf("a1", "q1", thinkingOf("Need the date", 1_000, 2_000), callOf("c1", "bash", cmd))
        val viewModel = viewModel()
        send(viewModel, "Day?")
        val askedAt = assertNotNull(viewModel.turnStartedAt)

        frames.send(
            sampleWatchFrame(
                sampleTurnStarted(1, "q1", content = "Day?"),
                sampleStepStarted(2, "a1", "q1"),
                sampleThinkingDelta(3, 0, "Need the date", at = 1_000),
                sampleMessageSettled(4, step),
                sampleToolCallStarted(5, 1, "c1", "bash", cmd).at(2_000),
            )
        )
        frames.send(sampleWatchFrame(sampleToolCallUpdated(6, "c1", "Fr", at = 2_200)))
        advanceUntilIdle()

        assertEquals(askedAt, viewModel.turnStartedAt)
        assertEquals(
            listOf(
                Triple("a1:thinking:0", false, StepDetail.Prose("Need the date")),
                Triple("c1", true, StepDetail.Output("Fr")),
            ),
            viewModel.liveSteps.map { Triple(it.id, it.running, it.detail) },
        )

        frames.send(
            sampleWatchFrame(
                sampleMessageSettled(
                    7,
                    sampleToolMessage("t1", "a1", "c1", content = "Fri") {
                        toolName = "bash"
                        this.details = details
                        startedAt = epochTimestamp(2_000)
                        finishedAt = epochTimestamp(2_500)
                    },
                    at = 2_500,
                ),
                sampleStepStarted(8, "a2", "t1"),
                sampleTextDelta(9, 0, "It is Friday", at = 3_000),
            )
        )
        advanceUntilIdle()

        assertEquals(listOf("q1", "a1", "a2"), viewModel.shownIds)
        val call = viewModel.liveSteps.single { it.id == "c1" }
        assertEquals(
            listOf(false, StepDetail.Output("Fri"), 2_000L, 2_500L),
            listOf(call.running, call.detail, call.startedAt, call.finishedAt),
        )
        assertEquals(Triple(Assistant, "It is Friday", Streaming), viewModel.shown.last())
        assertSame(viewModel.entries.findStep("c1"), call)
        frames.close()
    }

    @Test
    fun runningSessionQueuesFollowUpAndSteerAndTracksQueuedInputs() = runTest {
        startsAs("q1")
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
        assertEquals(listOf(queuedItem), viewModel.live?.queued)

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
        assertNull(viewModel.live)
    }

    @Test
    fun steerIgnoresInvalidStatesAndReportsServiceOrModelErrors() = runTest {
        startsAs("q1")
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

        api.onSendInput = { throw ServiceException(engineDisconnectedFailure()) }
        viewModel.changeInput("Failing steer")
        viewModel.steer()
        advanceUntilIdle()
        assertEquals(failureNotice(engineDisconnectedFailure()), viewModel.error)
        viewModel.dismissError()

        api.onListProviders = { emptyList() }
        viewModel.loadProviders()
        advanceUntilIdle()
        val missingModel =
            fieldFailure(
                listOf(
                    violation(FieldViolation.Field.FIELD_MODEL, FieldViolation.Rule.RULE_REQUIRED)
                )
            )
        api.onSendInput = { throw ServiceException(missingModel) }
        viewModel.changeInput("No model")
        viewModel.steer()
        advanceUntilIdle()
        assertEquals(failureNotice(missingModel), viewModel.error)
        assertEquals("", viewModel.input)

        frames.send(sampleWatchFrame(sampleTurnDone(2)))
        frames.close()
        advanceUntilIdle()
        viewModel.changeInput("Idle steer")
        viewModel.steer()
        assertEquals("Idle steer", viewModel.input)
    }

    @Test
    fun followUpThatStartsOnRecentlyDrainedSessionOpensANewWatchStream() = runTest {
        startsAs("q1")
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
        startsAs("q3")
        api.onListSessions = { listOf(trip) }
        api.onListMessages = {
            sampleMessageTree(
                listOf(
                    sampleMessage("q1", User),
                    sampleMessage("a1", Assistant, "openai", "gpt-4o", parentId = "q1"),
                    sampleMessage("q2", User, parentId = "a1"),
                    sampleMessage("a2", Assistant, "openai", "gpt-4o", parentId = "q2"),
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
        startsAs("q1")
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
        assertEquals(MessageStatus.MESSAGE_STATUS_ABORTED, viewModel.messages.last().status)
        frames.close()
        advanceUntilIdle()
        assertFalse(viewModel.turnRunning)
    }

    @Test
    fun aFailedAbortShowsItsReason() = runTest {
        startsAs("q1")
        api.onWatchSession = { _, _, _ ->
            flow {
                emit(sampleWatchFrame(sampleTurnStarted(1, "q1", content = "Hello")))
                awaitCancellation()
            }
        }
        api.onAbortSession = {
            throw ServiceException(notFoundFailure(NotFound.Resource.RESOURCE_SESSION))
        }
        val viewModel = viewModel()
        send(viewModel, "Hello")

        viewModel.stop()
        advanceUntilIdle()

        assertEquals(
            failureNotice(notFoundFailure(NotFound.Resource.RESOURCE_SESSION)),
            viewModel.error,
        )
    }

    @Test
    fun anErrorEventFailsTheTurnWithItsFailure() = runTest {
        startsAs("q1")
        val failure = unavailableFailure(Unavailable.Reason.REASON_PROVIDER_FAILURE, "upstream 500")
        api.onWatchSession = { _, _, _ ->
            flowOf(
                sampleWatchFrame(
                    sampleTurnStarted(1, "q1", content = "Hello"),
                    sampleTurnError(2, failure),
                )
            )
        }
        val viewModel = viewModel()

        send(viewModel, "Hello")

        val reply = viewModel.messages.last()
        assertEquals(MessageStatus.MESSAGE_STATUS_ERROR to failure, reply.status to reply.failure)
        assertEquals(TurnFailure("q1:outcome", failure, "", ""), viewModel.turnFailure)
        assertFalse(viewModel.turnRunning)
    }

    @Test
    fun aTurnThatFailsBeforeItStartsDocksItsFailureAndIsRetriedAsANewRootBranch() = runTest {
        api.onSendInput = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = viewModel()

        send(viewModel, "Hello")

        assertEquals(MessageStatus.MESSAGE_STATUS_ERROR, viewModel.messages.last().status)
        assertEquals(
            TurnFailure("local-0:outcome", engineDisconnectedFailure(), "", ""),
            viewModel.turnFailure,
        )
        assertNull(viewModel.error)
        assertFalse(api.calls.any { it.name == "watchSession" })

        startsAs("q2")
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
            listOf(Triple(User, "Hello", Done), Triple(Assistant, "", Done)),
            viewModel.shown,
        )
        assertNull(viewModel.turnFailure)
    }

    @Test
    fun aFailedReplyIsRetriedWithTheSelectedModelAsASiblingOfItsQuestion() = runTest {
        val replyFailure = generalFailure("upstream returned 500")
        api.onListMessages = {
            sampleMessageTree(
                listOf(
                    sampleMessage("q1", User),
                    sampleMessage("a1", Assistant, "openai", "gpt-4o", parentId = "q1"),
                    sampleMessage("q2", User, parentId = "a1"),
                    sampleMessage("a2", Assistant, "openai", "gpt-4o", "q2").withText("").copy {
                        status = MessageStatus.MESSAGE_STATUS_ERROR
                        failure = replyFailure
                    },
                ),
                leafId = "a2",
            )
        }
        api.onWatchSession = { _, _, _ -> flow { awaitCancellation() } }
        val viewModel = viewModel()
        open(viewModel, trip)
        assertEquals(TurnFailure("a2", replyFailure, "openai", "gpt-4o"), viewModel.turnFailure)

        viewModel.selectModel(ModelSelection("openai", "gpt-4o-mini"))
        viewModel.retry()
        advanceUntilIdle()

        val req = sendRequests().first()
        assertEquals("trip", req.sessionId)
        assertEquals("q2", req.content)
        assertEquals("gpt-4o-mini", req.model)
        assertEquals("a1", req.parentMessageId)
        assertEquals(listOf("q1", "a1", "q2"), viewModel.messages.map { it.content })
        assertNull(viewModel.turnFailure)
    }

    @Test
    fun aFailedReplyKeepsItsOwnFailureWhenThePathLeavesAndReturns() = runTest {
        val stored = generalFailure("upstream returned 500")
        api.onListMessages = {
            sampleMessageTree(
                listOf(
                    sampleMessage("q1", User),
                    sampleMessage("a1", Assistant, "openai", "gpt-4o", "q1").copy {
                        status = MessageStatus.MESSAGE_STATUS_ERROR
                        failure = stored
                    },
                ),
                leafId = "a1",
            )
        }
        api.onSendInput = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = viewModel()
        open(viewModel, trip)
        assertEquals(TurnFailure("a1", stored, "openai", "gpt-4o"), viewModel.turnFailure)

        send(viewModel, "Again")
        assertEquals(
            TurnFailure("local-0:outcome", engineDisconnectedFailure(), "", ""),
            viewModel.turnFailure,
        )

        viewModel.rewind("local-0")
        assertEquals(TurnFailure("a1", stored, "openai", "gpt-4o"), viewModel.turnFailure)
    }

    @Test
    fun aReplyWithoutAStepOrAFailureOffersNoRetry() = runTest {
        api.onListMessages = {
            sampleMessageTree(listOf(sampleToolMessage("t0", null, "c0")), leafId = "t0")
        }
        val viewModel = viewModel()
        open(viewModel, trip)

        assertNull(viewModel.turnFailure)
        viewModel.retry()
        assertEquals(listOf("t0"), viewModel.path.map { it.id })
    }

    @Test
    fun aBrokenStreamReconnectsWithAfterSeqAndEpoch() = runTest {
        startsAs("q1")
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
                    throw ServiceException(engineDisconnectedFailure())
                }
            } else {
                resumed.consumeAsFlow()
            }
        }
        val viewModel = viewModel()

        send(viewModel, "Hello")
        assertEquals(true, viewModel.live?.reconnecting)
        resumed.send(sampleWatchFrame(sampleTextDelta(4, 0, " there"), epoch = 7L))
        advanceUntilIdle()
        assertEquals(false, viewModel.live?.reconnecting)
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
            listOf(Triple(User, "Hello", Done), Triple(Assistant, "Hi there", Done)),
            viewModel.shown,
        )
        assertNull(viewModel.error)
    }

    @Test
    fun aResetReloadsTheSessionAndAnEndedStreamSettlesByItsLastOutcome() = runTest {
        api.onListMessages = {
            sampleMessageTree(
                listOf(
                    sampleMessage("q1", User).withText("Hello"),
                    sampleMessage("a1", Assistant, parentId = "q1").withText("Recovered"),
                ),
                leafId = "a1",
            )
        }
        api.onWatchSession = { _, _, _ ->
            flowOf(
                sampleWatchFrame(epoch = 2L, reset = true, lastOutcome = turnOutcome {}),
                sampleWatchFrame(sampleTextDelta(1, 0, "ignored-after-reset"), epoch = 0L),
            )
        }
        val viewModel = viewModel()

        send(viewModel, "Hello")

        assertEquals(listOf("Hello", "Recovered"), viewModel.messages.map { it.content })
        assertFalse(viewModel.turnRunning)

        startsAs("q2", "q3")
        api.onWatchSession = { _, _, _ ->
            flowOf(
                sampleWatchFrame(
                    sampleTurnStarted(1, "q2", parentId = "a1", content = "Outcome"),
                    sampleStepStarted(2, "a2", "q2"),
                    sampleTextDelta(3, 0, "Partial"),
                    epoch = 0L,
                    lastOutcome = turnOutcome { done = turnDone {} },
                )
            )
        }
        send(viewModel, "Outcome")
        assertEquals(Triple(Assistant, "Partial", Done), viewModel.shown.last())

        api.onWatchSession = { _, _, _ ->
            flowOf(
                sampleWatchFrame(
                    sampleTurnStarted(1, "q3", parentId = "a2", content = "Fail"),
                    sampleStepStarted(2, "a3", "q3"),
                    sampleTextDelta(3, 0, "Partial"),
                    lastOutcome =
                        turnOutcome { error = turnError { failure = generalFailure("tail-fail") } },
                )
            )
        }
        send(viewModel, "Fail")

        val failed = viewModel.messages.last()
        assertEquals(
            listOf("a3", MessageStatus.MESSAGE_STATUS_ERROR, generalFailure("tail-fail")),
            listOf(failed.id, failed.status, failed.failure),
        )
        assertEquals(
            TurnFailure("a3", generalFailure("tail-fail"), "openai", "gpt-4o"),
            viewModel.turnFailure,
        )
    }

    @Test
    fun aResetDuringARunReplaysTheRunOverTheReloadedSession() = runTest {
        api.onListMessages = {
            sampleMessageTree(
                listOf(sampleMessage("q1", User).withText("Hello")),
                leafId = "q1",
                activeMessageId = "q1",
            )
        }
        var watches = 0
        api.onWatchSession = { _, _, _ ->
            watches++
            if (watches == 1) {
                flowOf(sampleWatchFrame(epoch = 3L, reset = true))
            } else {
                flowOf(
                    sampleWatchFrame(
                        sampleTurnStarted(1, "q1", content = "Hello"),
                        sampleStepStarted(2, "a1", "q1"),
                        sampleTextDelta(3, 0, "After reset"),
                        lastOutcome = turnOutcome { aborted = turnAborted {} },
                    )
                )
            }
        }
        val viewModel = viewModel()

        send(viewModel, "Hello")

        assertEquals(
            listOf(
                Triple(User, "Hello", Done),
                Triple(Assistant, "After reset", MessageStatus.MESSAGE_STATUS_ABORTED),
            ),
            viewModel.shown,
        )
        assertEquals(listOf("q1", "q1:reply"), viewModel.entries.map { it.key })
        assertEquals(
            listOf(
                Call("watchSession", "session-1", 0L, 0L),
                Call("watchSession", "session-1", 0L, 0L),
            ),
            api.calls.filter { it.name == "watchSession" },
        )
    }

    @Test
    fun aStreamThatKeepsBreakingReconnectsPastTheThirdResume() = runTest {
        startsAs("q1")
        var breaks = 0
        api.onWatchSession = { _, _, _ ->
            if (breaks++ < 6) {
                flow { throw ServiceException(requestTimeoutFailure()) }
            } else {
                flowOf(
                    sampleWatchFrame(
                        sampleTurnStarted(1, "q1", content = "Hello"),
                        sampleTurnDone(2),
                    )
                )
            }
        }
        val viewModel = viewModel()

        send(viewModel, "Hello")

        assertEquals(7, api.calls.count { it.name == "watchSession" })
        assertNull(viewModel.live)
        assertNull(viewModel.turnFailure)
        assertNull(viewModel.error)
        assertFalse(viewModel.turnRunning)
    }

    @Test
    fun aStreamThatBreaksAfterItsTurnEndedKeepsTheOutcome() = runTest {
        startsAs("q1")
        api.onWatchSession = { _, afterSeq, _ ->
            if (afterSeq == 0L) {
                flow {
                    emit(
                        sampleWatchFrame(
                            sampleTurnStarted(1, "q1", content = "Hello"),
                            sampleStepStarted(2, "a1", "q1"),
                            sampleTextDelta(3, 0, "Hi"),
                            sampleTurnDone(4),
                        )
                    )
                    throw ServiceException(engineDisconnectedFailure())
                }
            } else {
                flowOf(sampleWatchFrame(epoch = 0L))
            }
        }
        val viewModel = viewModel()
        val turns = mutableListOf<SessionTurn>()
        backgroundScope.launch { viewModel.turns.collect(turns::add) }
        advanceUntilIdle()

        send(viewModel, "Hello")
        runCurrent()

        assertEquals(Triple(Assistant, "Hi", Done), viewModel.shown.last())
        assertNull(viewModel.turnFailure)
        assertEquals(
            listOf(
                SessionTurn("session-1", TurnState.Running),
                SessionTurn("session-1", TurnState.Done),
            ),
            turns,
        )
    }

    @Test
    fun anEmptyStreamReloadsTheSessionAndAFailingReloadKeepsReconnecting() = runTest {
        api.onWatchSession = { _, _, _ -> flowOf() }
        val settled =
            listOf(sampleMessage("q1", User), sampleMessage("a1", Assistant, parentId = "q1"))
        api.onListMessages = { sampleMessageTree(settled, leafId = "a1") }
        val viewModel = viewModel()

        send(viewModel, "Hello")

        assertEquals(listOf("q1", "a1"), viewModel.shownIds)
        assertNull(viewModel.error)
        assertFalse(viewModel.turnRunning)

        api.onListMessages = { throw ServiceException(requestTimeoutFailure()) }
        viewModel.changeInput("Retry")
        viewModel.send(sessions::createSession)
        advanceTimeBy(5_000)

        assertTrue(viewModel.turnRunning)
        assertEquals(true, viewModel.live?.reconnecting)
        assertNull(viewModel.turnFailure)

        api.onListMessages = { sampleMessageTree(settled, leafId = "a1") }
        advanceUntilIdle()

        assertFalse(viewModel.turnRunning)
        assertNull(viewModel.turnFailure)
        assertNull(viewModel.error)
    }

    @Test
    fun aSessionThatDisappearsEndsTheTurnWithItsReason() = runTest {
        startsAs("q1")
        api.onWatchSession = { _, _, _ ->
            flow { throw ServiceException(notFoundFailure(NotFound.Resource.RESOURCE_SESSION)) }
        }
        val viewModel = viewModel()

        send(viewModel, "Hello")

        assertEquals(1, api.calls.count { it.name == "watchSession" })
        assertEquals(
            notFoundFailure(NotFound.Resource.RESOURCE_SESSION),
            viewModel.turnFailure?.failure,
        )
        assertNull(viewModel.error)
        assertNull(viewModel.live)
        assertFalse(viewModel.turnRunning)
    }

    @Test
    fun aSessionThatDisappearsAfterItsTurnEndedKeepsTheOutcome() = runTest {
        startsAs("q1")
        api.onWatchSession = { _, _, _ ->
            flow {
                emit(
                    sampleWatchFrame(
                        sampleTurnStarted(1, "q1", content = "Hello"),
                        sampleStepStarted(2, "a1", "q1"),
                        sampleTextDelta(3, 0, "Hi"),
                        sampleTurnDone(4),
                    )
                )
                throw ServiceException(notFoundFailure(NotFound.Resource.RESOURCE_SESSION))
            }
        }
        val viewModel = viewModel()

        send(viewModel, "Hello")

        assertEquals(1, api.calls.count { it.name == "watchSession" })
        assertEquals(Triple(Assistant, "Hi", Done), viewModel.shown.last())
        assertNull(viewModel.turnFailure)
        assertNull(viewModel.error)
        assertFalse(viewModel.turnRunning)
    }

    private fun runningMultiStepTree(): ListMessagesResponse =
        sampleMessageTree(
            listOf(
                sampleMessage("q0", User),
                sampleMessage("a0", Assistant, parentId = "q0"),
                sampleMessage("q1", User, parentId = "a0"),
                stepOf("a05", "q1", callOf("c1")),
                sampleToolMessage("t1", "a05", "c1", content = "ok") { toolName = "bash" },
            ),
            leafId = "t1",
            activeMessageId = "q1",
        )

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
                Triple(User, "q0", Done),
                Triple(Assistant, "a0", Done),
                Triple(User, "q1", Done),
                Triple(Assistant, "", Done),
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
        assertEquals(listOf("q0", "a0", "q1", "a05", "a1"), viewModel.shownIds)

        frames.send(sampleWatchFrame(sampleTurnDone(7)))
        frames.close()
        advanceUntilIdle()

        assertEquals(listOf("q0", "a0", "q1", "a05", "a1"), viewModel.shownIds)
        assertEquals(Triple(Assistant, "Sunny", Done), viewModel.shown.last())
        val call = assertNotNull(viewModel.entries.findStep("c1"))
        assertEquals(false to StepDetail.Output("ok"), call.running to call.detail)
        assertFalse(viewModel.turnRunning)
    }

    @Test
    fun aRunningTurnBetweenToolAndReplyShowsItsLastStep() = runTest {
        api.onListMessages = { runningMultiStepTree() }
        api.onWatchSession = { _, _, _ -> flow { awaitCancellation() } }
        val viewModel = viewModel()

        open(viewModel, trip)

        assertEquals(Call("watchSession", "trip", 0L, 0L), api.calls.last())
        val reply = viewModel.entries.last() as MessageEntry.Reply
        assertTrue(reply.open)
        assertEquals("a05" to "gpt-4o", reply.finalReply?.id to reply.finalReply?.model)
    }

    @Test
    fun leavingASessionStopsFollowingItsTurn() = runTest {
        startsAs("q1", "w1")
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
                flowOf(sampleWatchFrame(sampleTurnStarted(1, "w1"), sampleTurnDone(2)))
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
            sampleMessageTree(listOf(sampleMessage("$sessionId-q", User)))
        }
        val state = SavedStateHandle()
        val first = viewModel(state)
        first.changeInput("new-session draft")
        open(first, work)
        first.changeInput("work draft")
        first.flushDrafts()

        val recreated = viewModel(state)

        assertEquals(work, sessions.currentSession)
        assertEquals(listOf("work-q"), recreated.shownIds)
        assertEquals("work draft", recreated.input)
        assertNull(recreated.turnFailure)
        assertNull(recreated.turnStartedAt)

        recreated.newSession()
        advanceUntilIdle()
        assertEquals("new-session draft", recreated.input)
        assertNull(viewModel(state).openSession)
        assertEquals(mapOf("work" to "work draft", null to "new-session draft"), api.drafts)
    }

    @Test
    fun aFailingDraftLoadShowsItsReasonAndLeavesTheInputEmpty() = runTest {
        api.drafts[null] = "unreachable"
        api.onGetDraft = { throw ServiceException(engineDisconnectedFailure()) }

        val viewModel = viewModel()

        assertEquals(failureNotice(engineDisconnectedFailure()), viewModel.error)
        assertEquals("", viewModel.input)
    }

    @Test
    fun aFailingDraftSaveShowsItsReasonOnceUntilASaveSucceeds() = runTest {
        var failing = true
        api.onSetDraft = { _, _ ->
            if (failing) throw ServiceException(engineDisconnectedFailure())
        }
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
            FailureNotice(
                UiText.Resource(
                    Res.string.session_draft_save_failed,
                    listOf(failureText(engineDisconnectedFailure())),
                ),
                engineDisconnectedFailure().detail,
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
                sampleMessage("q1", User),
                sampleMessage("a1", Assistant, "openai", "gpt-4o-mini", parentId = "q1"),
                sampleMessage("a2", Assistant, "openai", "gpt-4o", parentId = "q1"),
            )
        tree.complete(sampleMessageTree(messages, leafId = "a1"))
        advanceUntilIdle()

        assertEquals(listOf("q1", "a1"), viewModel.messages.map { it.content })
        assertEquals(ModelSelection("openai", "gpt-4o-mini"), viewModel.selection)
    }

    @Test
    fun toolMessagesStayOutOfTheTextAndTheirResultsShowInTheSteps() = runTest {
        val q1 = sampleMessage("q1", User)
        val a1 = stepOf("a1", "q1", callOf("c1", "bash", """{"cmd":"date"}"""))
        val result =
            sampleToolMessage("t1", "a1", "c1", content = "Fri") {
                toolName = "bash"
                isError = true
            }
        val a2 = sampleMessage("a2", Assistant, parentId = "t1")
        api.onListMessages = { sampleMessageTree(listOf(q1, a1, result, a2), leafId = "a2") }
        val viewModel = viewModel()
        open(viewModel, trip)

        assertEquals(listOf("q1", "a1", "a2"), viewModel.shownIds)
        val call = assertNotNull(viewModel.entries.findStep("c1"))
        assertEquals(
            listOf("""{"cmd":"date"}""", false, true, StepDetail.Output("Fri")),
            listOf(call.argument, call.running, call.isError, call.detail),
        )
    }

    @Test
    fun anActiveQuestionIsWatchedBeforeItsReplyOrItsRecordExists() = runTest {
        val q1 = sampleMessage("q1", User)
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
        assertEquals(listOf("q1", "Pending"), viewModel.messages.map { it.content })
        assertEquals(listOf("q1", "q2", "q2:reply"), viewModel.entries.map { it.key })

        api.onListMessages = {
            sampleMessageTree(listOf(q1), leafId = "q1", activeMessageId = "q1")
        }
        api.onWatchSession = { _, _, _ -> flow { awaitCancellation() } }
        open(viewModel, work)

        assertEquals(Call("watchSession", "work", 0L, 0L), api.calls.last())
        assertTrue(viewModel.turnRunning)
        val reply = viewModel.entries.last() as MessageEntry.Reply
        assertEquals(
            Triple("q1:reply", true, null),
            Triple(reply.key, reply.open, reply.finalReply),
        )
    }

    @Test
    fun switchingSessionsDropsTheEarlierLoad() = runTest {
        api.onListSessions = { listOf(trip, work) }
        val tripTree = CompletableDeferred<ListMessagesResponse>()
        api.onListMessages = { sessionId ->
            if (sessionId == "trip") {
                tripTree.await()
            } else {
                sampleMessageTree(listOf(sampleMessage("w1", User)))
            }
        }
        val viewModel = viewModel()

        open(viewModel, trip)
        open(viewModel, work)
        tripTree.complete(sampleMessageTree(listOf(sampleMessage("t1", User))))
        advanceUntilIdle()
        open(viewModel, work)

        assertEquals(work, sessions.currentSession)
        assertEquals(listOf("w1"), viewModel.shownIds)
        assertEquals(2, api.calls.count { it.name == "listMessages" })
    }

    @Test
    fun aNewSessionWaitsForItsFirstTurnWithTheDefaultModel() = runTest {
        settings.setModelSelection(ModelSelection("openai", "gpt-4o"))
        api.onListSessions = { listOf(trip, work) }
        api.onListMessages = {
            sampleMessageTree(listOf(sampleMessage("a1", Assistant, "openai", "gpt-4o-mini")))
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

        api.onListProviders = { throw ServiceException(engineDisconnectedFailure()) }
        viewModel.loadProviders()
        advanceUntilIdle()
        assertEquals(failureNotice(engineDisconnectedFailure()), viewModel.error)
        viewModel.dismissError()
        assertNull(viewModel.error)

        api.onListSessions = { throw ServiceException(requestTimeoutFailure()) }
        sessions.refreshSessions()
        advanceUntilIdle()
        assertEquals(failureNotice(requestTimeoutFailure()), viewModel.error)

        api.onCreateSession = {
            throw ServiceException(notFoundFailure(NotFound.Resource.RESOURCE_SESSION))
        }
        send(viewModel, "Hello")
        assertEquals(
            failureNotice(notFoundFailure(NotFound.Resource.RESOURCE_SESSION)),
            viewModel.error,
        )
        assertEquals("Hello", viewModel.input)
        assertFalse(viewModel.turnRunning)

        api.onListMessages = {
            throw ServiceException(notFoundFailure(NotFound.Resource.RESOURCE_SESSION))
        }
        open(viewModel, trip)
        assertEquals(
            failureNotice(notFoundFailure(NotFound.Resource.RESOURCE_SESSION)),
            viewModel.error,
        )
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
        assertNull(sessions.currentSession)
        assertNull(viewModel.turnFailure)
        assertNull(viewModel.live)
        assertNull(viewModel.turnStartedAt)
        assertEquals(emptyList(), viewModel.liveSteps)
        assertEquals(emptyList(), viewModel.entries)
        assertEquals(emptyList(), viewModel.path)
    }

    @Test
    fun regeneratingNeedsAModelAndAnEarlierQuestion() = runTest {
        api.onListProviders = { emptyList() }
        api.onListMessages = { sampleMessageTree(listOf(sampleMessage("a1", Assistant))) }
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
                    sampleMessage("q1", User),
                    sampleMessage("a1", Assistant, "openai", "gpt-4o", parentId = "q1"),
                    sampleMessage("a2", Assistant, "openai", "gpt-4o", parentId = "a1"),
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
        assertEquals(listOf(Triple(User, "q1", Streaming)), viewModel.shown)
        assertEquals(listOf("message-1", "message-1:reply"), viewModel.entries.map { it.key })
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
                listOf(sampleMessage("q0", User), sampleMessage("a0", Assistant, parentId = "q0")),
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
        idleTree.complete(sampleMessageTree(listOf(sampleMessage("w0", User)), leafId = "w0"))
        advanceUntilIdle()
        assertEquals("Idle send", sendRequests().last().content)
        assertEquals(InputDelivery.INPUT_DELIVERY_START, sendRequests().last().delivery)
    }

    @Test
    fun aFollowedTurnCountsFromWhenTheServiceRecordedItsQuestion() = runTest {
        api.onListMessages = {
            sampleMessageTree(
                listOf(
                    sampleMessage("q1", User).copy { createdAt = epochTimestamp(1_000L) },
                    sampleMessage("a1", Assistant, parentId = "q1"),
                ),
                leafId = "a1",
                activeMessageId = "q1",
            )
        }
        api.onWatchSession = { _, _, _ -> flow { awaitCancellation() } }
        val viewModel = viewModel()

        open(viewModel, trip)

        assertEquals(1_000L, viewModel.turnStartedAt)

        api.onListMessages = {
            sampleMessageTree(listOf(sampleMessage("w1", User)), activeMessageId = "w1")
        }
        open(viewModel, work)

        assertTrue(viewModel.turnRunning)
        assertNull(viewModel.turnStartedAt)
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
        runCurrent()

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
                sampleMessage("q1", User),
                sampleMessage("a1", Assistant, parentId = "q1"),
                sampleMessage("q2", User, parentId = "a1"),
                sampleMessage("a2", Assistant, parentId = "q2"),
                sampleMessage("q3", User, parentId = "a1"),
                sampleMessage("a3", Assistant, parentId = "q3"),
            ),
            leafId = "a3",
        )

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

        api.onSetSessionLeaf = { _, _ ->
            throw ServiceException(notFoundFailure(NotFound.Resource.RESOURCE_SESSION))
        }
        viewModel.switchLeaf("a3")
        advanceUntilIdle()

        assertEquals(
            failureNotice(notFoundFailure(NotFound.Resource.RESOURCE_SESSION)),
            viewModel.error,
        )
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
        assertNull(viewModel.turnFailure)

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
        assertEquals(listOf("q1", "a1", "q3 again"), viewModel.messages.map { it.content })
        assertEquals(2, viewModel.buildSessionTree()?.pathCount)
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
        assertEquals(listOf("fresh"), viewModel.messages.map { it.content })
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

        api.onSetMessageLabel = { _, _, _ -> throw ServiceException(engineDisconnectedFailure()) }
        viewModel.labelMessage("q2", "Plan")
        advanceUntilIdle()

        assertEquals(failureNotice(engineDisconnectedFailure()), viewModel.error)
    }

    @Test
    fun theTreeShowsSettledMessagesOfARunAndKeepsLabelsSavedWhileItStreams() = runTest {
        startsAs("q4")
        api.onListMessages = { forkedTree() }
        val frames = Channel<WatchSessionResponse>(Channel.UNLIMITED)
        api.onWatchSession = { _, _, _ -> frames.consumeAsFlow() }
        val viewModel = viewModel()
        open(viewModel, trip)

        send(viewModel, "Again")
        frames.send(
            sampleWatchFrame(
                sampleTurnStarted(1, "q4", parentId = "a3", content = "Again"),
                sampleMessageSettled(2, askOf("q4", "a3", "Again")),
                sampleStepStarted(3, "a4", "q4"),
                sampleTextDelta(4, 0, "Sure"),
            )
        )
        advanceUntilIdle()

        val rows = assertNotNull(viewModel.buildSessionTree()).rows
        assertEquals(listOf("q1", "a1", "q3", "a3", "q4", "q2", "a2"), rows.map { it.id })
        assertTrue(rows.single { it.id == "q4" }.let { it.onPath && it.isLeaf })

        viewModel.changeInput("draft")
        viewModel.switchLeaf("a2")
        viewModel.rewind("q2")
        viewModel.labelMessage("q4", "Live")
        advanceUntilIdle()

        assertFalse(api.calls.any { it.name == "setSessionLeaf" })
        assertFalse(viewModel.rewinding)
        assertEquals("draft", viewModel.input)
        assertEquals("Live", viewModel.messages.first { it.id == "q4" }.labelOrNull)

        frames.send(
            sampleWatchFrame(
                sampleTextDelta(5, 0, "!"),
                sampleToolCallStarted(6, 1, "c1", "bash", "{}"),
                sampleMessageSettled(
                    7,
                    sampleToolMessage("t4", "a4", "c1", content = "ok") { toolName = "bash" },
                ),
                sampleStepStarted(8, "a5", "t4"),
                sampleTurnDone(9),
                sampleTurnStarted(10, "q5", parentId = "a5", content = "Follow-up"),
                sampleStepStarted(11, "a6", "q5"),
                sampleTextDelta(12, 0, "Done 2"),
                sampleTurnDone(13),
            )
        )
        frames.close()
        advanceUntilIdle()

        val settled = assertNotNull(viewModel.buildSessionTree()).rows
        assertEquals(
            listOf("q1", "a1", "q3", "a3", "q4", "a5", "q5", "a6", "q2", "a2"),
            settled.map { it.id },
        )
        assertEquals("Live", settled.single { it.id == "q4" }.label)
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
    fun closingARunningSessionReportsOnlyTheTurnsThatEnded() = runTest {
        startsAs("q1", "q2")
        val first = Channel<WatchSessionResponse>(Channel.UNLIMITED)
        val second = Channel<WatchSessionResponse>(Channel.UNLIMITED)
        api.onWatchSession = { _, _, _ -> first.consumeAsFlow() }
        val viewModel = viewModel()
        val emitted = mutableListOf<SessionTurn>()
        backgroundScope.launch { viewModel.turns.collect { emitted += it } }

        open(viewModel, trip)
        send(viewModel, "Hello")
        first.trySend(
            sampleWatchFrame(
                sampleTurnStarted(1, "q1", content = "Hello"),
                sampleStepStarted(2, "a1", "q1"),
            )
        )
        advanceUntilIdle()
        viewModel.closeSession("trip")
        advanceUntilIdle()
        runCurrent()
        assertEquals(listOf(SessionTurn("trip", TurnState.Running)), emitted)

        api.onWatchSession = { _, _, _ -> second.consumeAsFlow() }
        open(viewModel, trip)
        send(viewModel, "Again")
        second.trySend(
            sampleWatchFrame(sampleTurnStarted(1, "q2", content = "Again"), sampleTurnDone(2))
        )
        advanceUntilIdle()
        viewModel.closeSession("trip")
        advanceUntilIdle()
        runCurrent()

        assertEquals(
            listOf(
                SessionTurn("trip", TurnState.Running),
                SessionTurn("trip", TurnState.Running),
                SessionTurn("trip", TurnState.Done),
            ),
            emitted,
        )
    }
}
