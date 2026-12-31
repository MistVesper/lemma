package io.github.mistvesper.lemma.ui.agent

import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModelStore
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.FakeLemmaApi.Call
import io.github.mistvesper.lemma.client.OPENAI_ENDPOINT
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.answeredFailure
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.failure
import io.github.mistvesper.lemma.client.notFoundFailure
import io.github.mistvesper.lemma.client.requestTimeoutFailure
import io.github.mistvesper.lemma.client.sampleMessage
import io.github.mistvesper.lemma.client.sampleMessageSettled
import io.github.mistvesper.lemma.client.sampleMessageTree
import io.github.mistvesper.lemma.client.sampleModel
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.client.sampleQueueUpdated
import io.github.mistvesper.lemma.client.sampleResetFrame
import io.github.mistvesper.lemma.client.sampleSession
import io.github.mistvesper.lemma.client.sampleSessionListFrame
import io.github.mistvesper.lemma.client.sampleStepStarted
import io.github.mistvesper.lemma.client.sampleTextDelta
import io.github.mistvesper.lemma.client.sampleThinkingDelta
import io.github.mistvesper.lemma.client.sampleToolCallStarted
import io.github.mistvesper.lemma.client.sampleToolCallUpdated
import io.github.mistvesper.lemma.client.sampleToolMessage
import io.github.mistvesper.lemma.client.sampleTurnAborted
import io.github.mistvesper.lemma.client.sampleTurnDone
import io.github.mistvesper.lemma.client.sampleTurnFrame
import io.github.mistvesper.lemma.client.sampleTurnStarted
import io.github.mistvesper.lemma.client.sampleWatchFrame
import io.github.mistvesper.lemma.client.withEndpoints
import io.github.mistvesper.lemma.core.BranchTarget
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.InputDelivery
import io.github.mistvesper.lemma.core.InputDisposition
import io.github.mistvesper.lemma.core.ListMessagesReply
import io.github.mistvesper.lemma.core.MessageRole.ASSISTANT
import io.github.mistvesper.lemma.core.MessageRole.USER
import io.github.mistvesper.lemma.core.MessageStatus
import io.github.mistvesper.lemma.core.ModelChoice
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.QueueDelivery
import io.github.mistvesper.lemma.core.QueuedInput
import io.github.mistvesper.lemma.core.SendInputReply
import io.github.mistvesper.lemma.core.SendInputRequest
import io.github.mistvesper.lemma.core.Session
import io.github.mistvesper.lemma.core.SessionControl
import io.github.mistvesper.lemma.core.SessionFrame
import io.github.mistvesper.lemma.core.TurnParams
import io.github.mistvesper.lemma.core.WebSearchMode
import io.github.mistvesper.lemma.data.SettingsRepository
import io.github.mistvesper.lemma.data.inMemoryPreferences
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.i18n.failureText
import io.github.mistvesper.lemma.surface.ComposerControl
import io.github.mistvesper.lemma.surface.DockView
import io.github.mistvesper.lemma.surface.StepDetail
import io.github.mistvesper.lemma.surface.SurfaceInput
import io.github.mistvesper.lemma.surface.SurfacePhase
import io.github.mistvesper.lemma.surface.TurnState
import io.github.mistvesper.lemma.ui.session.SessionListViewModel
import io.github.mistvesper.lemma.ui.session.asSessionActions
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertIs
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
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain

@OptIn(ExperimentalCoroutinesApi::class)
class AgentViewModelTest {

    private val dispatcher = StandardTestDispatcher()
    private val openai = sampleProvider("openai", "gpt-4o", "gpt-4o-mini")
    private val api = FakeLemmaApi().apply { onListProviders = { listOf(openai) } }
    private val settings = SettingsRepository(inMemoryPreferences())
    private val trip = sampleSession("trip", "Trip")
    private val work = sampleSession("work", "Work")
    private val standard = ModelChoice(OPENAI_ENDPOINT, "gpt-4o")
    private val mini = ModelChoice(OPENAI_ENDPOINT, "gpt-4o-mini")
    private val gone = notFoundFailure(FailureReason.SessionNotFound)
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
        AgentViewModel(
                api = api,
                settings = settings,
                savedState = state,
                defaultDispatcher = dispatcher,
            )
            .also {
                sessions = SessionListViewModel(api, it.asSessionActions())
                it.loadProviders()
                advanceUntilIdle()
            }

    private val AgentViewModel.turns
        get() = openSession?.turns.orEmpty()

    /** Each shown question with the text of its reply. */
    private val AgentViewModel.shown
        get() = turns.map { it.question to it.reply?.text }

    private val AgentViewModel.rewinding
        get() = openSession?.status?.dock == DockView.Rewinding

    private suspend fun AgentViewModel.treeRows() = assertNotNull(openSession).tree()

    /** Answers each started turn with the next of [ids], as the engine names its question. */
    private fun startsAs(vararg ids: String) {
        val next = ArrayDeque(ids.toList())
        api.onSendInput = { req ->
            if (req.delivery == InputDelivery.START) {
                SendInputReply(next.removeFirst(), InputDisposition.STARTED)
            } else {
                SendInputReply("queued", InputDisposition.QUEUED_FOLLOW_UP)
            }
        }
    }

    /** The frames every watch delivers from now on. */
    private fun watchedFrames(): Channel<SessionFrame> {
        val frames = Channel<SessionFrame>(Channel.UNLIMITED)
        api.onWatchSession = { _, _, _ -> frames.consumeAsFlow() }
        return frames
    }

    private fun keepRunning() {
        api.onWatchSession = { _, _, _ -> flow { awaitCancellation() } }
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

    /** Two answers to one question: `q1`, `a1`, then `q2`, `a2` beside the shown `q3`, `a3`. */
    private fun forkedTree(): ListMessagesReply =
        sampleMessageTree(
            listOf(
                sampleMessage("q1", USER),
                sampleMessage("a1", ASSISTANT, OPENAI_ENDPOINT, "gpt-4o", "q1"),
                sampleMessage("q2", USER, parentId = "a1"),
                sampleMessage("a2", ASSISTANT, OPENAI_ENDPOINT, "gpt-4o-mini", "q2"),
                sampleMessage("q3", USER, parentId = "a1"),
                sampleMessage("a3", ASSISTANT, OPENAI_ENDPOINT, "gpt-4o", "q3"),
            ),
            leafId = "a3",
        )

    @Test
    fun coldStartResolvesFromEngineDefaultAndDraftPickBeatsCarriedModel() = runTest {
        api.defaultModel = mini
        val viewModel = viewModel()
        assertEquals(mini, viewModel.selection)

        viewModel.selectModel(standard)
        assertEquals(standard, viewModel.selection)
        assertEquals(mini, api.defaultModel)
        advanceUntilIdle()
        assertEquals(standard, api.sessionSettings[null]?.model)

        open(viewModel, work)
        assertEquals(mini, viewModel.selection)
        viewModel.newSession()
        assertEquals(standard, viewModel.selection)

        api.onListProviders = { listOf(sampleProvider("openai", "gpt-4o-mini")) }
        viewModel.loadProviders()
        advanceUntilIdle()
        assertEquals(mini, viewModel.selection)
    }

    @Test
    fun theSelectionFollowsTheLatestReplyOfThePathAndCarriesOnExplicitNewSession() = runTest {
        val providers = CompletableDeferred<List<Provider>>()
        api.defaultModel = mini
        api.onListProviders = { providers.await() }
        api.onListMessages = { sessionId ->
            forkedTree().copy(leafId = if (sessionId == "trip") "a2" else "a3")
        }
        val viewModel = viewModel()
        open(viewModel, trip)
        assertNull(viewModel.selection)

        providers.complete(listOf(openai))
        advanceUntilIdle()
        assertEquals(mini, viewModel.selection)

        viewModel.switchLeaf("a3")
        advanceUntilIdle()
        assertEquals(standard, viewModel.selection)

        viewModel.selectModel(mini)
        assertEquals(mini, viewModel.selection)
        assertEquals(mini, api.defaultModel)

        open(viewModel, work)
        assertEquals(standard, viewModel.selection)
        viewModel.newSession()
        assertEquals(standard, viewModel.selection)

        viewModel.newSession()
        assertEquals(standard, viewModel.selection)

        open(viewModel, work)
        assertEquals(standard, viewModel.selection)
        viewModel.closeSession(work.id)
        assertEquals(mini, viewModel.selection)

        open(viewModel, trip)
        assertEquals(mini, viewModel.selection)
        viewModel.switchLeaf("a3")
        advanceUntilIdle()
        assertEquals(mini, viewModel.selection)
    }

    @Test
    fun selectedModelsAreStoredPerSessionAndSurviveARelaunch() = runTest {
        val first = viewModel()
        first.selectModel(mini)
        open(first, trip)
        first.selectModel(mini)
        first.selectModel(standard)
        advanceUntilIdle()

        val relaunched = viewModel()
        assertEquals(trip.id, relaunched.openSession?.id)
        assertEquals(standard, relaunched.selection)
        relaunched.closeSession(trip.id)
        advanceUntilIdle()
        assertEquals(mini, relaunched.selection)
        assertNull(api.defaultModel)
    }

    @Test
    fun aFailedFirstTurnKeepsItsModelOnTheCreatedSession() = runTest {
        val viewModel = viewModel()
        viewModel.selectModel(mini)
        api.onSendInput = { throw ServiceException(gone) }

        send(viewModel, "Hello")

        assertEquals(mini, api.createdSessionSettings.single()?.model)
        assertNull(api.sessionSettings[null])
    }

    @Test
    fun sessionCreationClearsNewSessionPickAndCarriedModelUnlessChangedInFlight() = runTest {
        api.defaultModel = mini
        val viewModel = viewModel()
        viewModel.selectModel(standard)
        assertEquals(standard, viewModel.selection)

        send(viewModel, "Hello")
        advanceUntilIdle()
        viewModel.closeSession(assertNotNull(viewModel.openSession).id)
        assertEquals(mini, viewModel.selection)

        viewModel.selectModel(standard)
        val creating = sendSlowly(viewModel, "Slow")
        viewModel.stop()
        viewModel.selectModel(mini)
        finish(creating, "late")
        assertEquals(mini, viewModel.selection)
    }

    @Test
    fun aDisabledModelIsNeverSelected() = runTest {
        val models = listOf(sampleModel("off").copy(enabled = false), sampleModel("on"))
        api.defaultModel = ModelChoice(OPENAI_ENDPOINT, "off")
        api.onListProviders = { listOf(openai.withEndpoints { copy(models = models) }) }

        assertEquals(ModelChoice(OPENAI_ENDPOINT, "on"), viewModel().selection)
    }

    @Test
    fun withoutAModelNothingIsSentAndTheTextStays() = runTest {
        api.onListProviders = { emptyList() }
        api.onListMessages = { forkedTree() }
        val viewModel = viewModel()

        send(viewModel, "Hello")
        assertEquals("Hello", viewModel.input)
        assertNull(viewModel.openSession)

        open(viewModel, trip)
        send(viewModel, "Again")
        viewModel.regenerate("q1")
        advanceUntilIdle()

        assertEquals("Again", viewModel.input)
        assertFalse(api.calls.any { it.name == "createSession" || it.name == "sendInput" })
    }

    @Test
    fun aTurnSearchesTheWebWithToolsWhenItsModelCallsTools() = runTest {
        val models = listOf(sampleModel("tools"), sampleModel("plain", tools = false))
        api.onListProviders = { listOf(openai.withEndpoints { copy(models = models) }) }
        val viewModel = viewModel()

        send(viewModel, "First")
        viewModel.newSession()
        viewModel.selectModel(ModelChoice(OPENAI_ENDPOINT, "plain"))
        send(viewModel, "Second")

        val streamOn =
            TurnParams.Explicit(
                mapOf("stream" to io.github.mistvesper.lemma.core.ParamValue.Bool(true))
            )
        assertEquals(
            listOf(
                Triple("tools", WebSearchMode.TOOL, streamOn),
                Triple("plain", WebSearchMode.OFF, streamOn),
            ),
            sendRequests().map { Triple(it.model, it.webSearchMode, it.params) },
        )
    }

    @Test
    fun theFirstTurnCreatesTheSessionAndStreams() = runTest {
        startsAs("q1")
        val creating = CompletableDeferred<Session>()
        api.onCreateSession = { _, _ -> creating.await() }
        val frames = watchedFrames()
        val viewModel = viewModel()

        viewModel.changeInput("  Hello  ")
        viewModel.send(sessions::createSession)
        advanceUntilIdle()
        assertEquals("  Hello  ", viewModel.input)
        assertTrue(viewModel.turnRunning)
        viewModel.send(sessions::createSession)
        creating.complete(sampleSession("session-1", ""))
        advanceUntilIdle()
        assertEquals("", viewModel.input)
        assertEquals(sampleSession("session-1", ""), sessions.currentSession)
        val asked = viewModel.turns.single()
        assertEquals(listOf("Hello", true), listOf(asked.question, asked.pending))

        frames.send(
            sampleWatchFrame(
                sampleTurnStarted(1, "q1", content = "Hello"),
                sampleMessageSettled(2, askOf("q1", text = "Hello")),
                sampleStepStarted(3, "a1", "q1"),
                sampleTextDelta(4, 0, "Hi"),
            )
        )
        frames.send(sampleWatchFrame(sampleTextDelta(5, 0, " there")))
        advanceUntilIdle()
        assertEquals(listOf<Pair<String, String?>>("Hello" to "Hi there"), viewModel.shown)

        val reply = stepOf("a1", "q1", textOf("Hi there"))
        frames.send(sampleWatchFrame(sampleMessageSettled(6, reply), sampleTurnDone(7)))
        advanceUntilIdle()
        val settled = viewModel.turns.single()
        assertEquals(asked.key, settled.key)
        assertEquals("q1", settled.questionId)
        assertEquals(TurnState.Done, settled.state)
        assertFalse(viewModel.turnRunning)
        assertEquals(
            listOf("createSession", "listMessages", "sendInput", "watchSession"),
            api.calls.takeLast(4).map { it.name },
        )
    }

    @Test
    fun streamedFramesKeepTheObjectsOfClosedTurns() = runTest {
        startsAs("q4")
        api.onListMessages = { forkedTree() }
        val frames = watchedFrames()
        val viewModel = viewModel()
        open(viewModel, trip)
        val closed = viewModel.turns

        send(viewModel, "Stream")
        frames.send(
            sampleWatchFrame(
                sampleTurnStarted(1, "q4", parentId = "a3", content = "Stream"),
                sampleMessageSettled(2, askOf("q4", "a3", "Stream")),
                sampleStepStarted(3, "a4", "q4"),
                sampleTextDelta(4, 0, "A"),
            )
        )
        frames.send(sampleWatchFrame(sampleTextDelta(5, 0, "B")))
        advanceUntilIdle()

        assertEquals("AB", viewModel.turns.last().reply?.text)
        assertEquals(3, viewModel.turns.size)
        closed.forEachIndexed { index, turn -> assertSame(turn, viewModel.turns[index]) }
    }

    @Test
    fun anInspectedStepStreamsItsDetailUntilItCloses() = runTest {
        startsAs("q1")
        val frames = watchedFrames()
        val viewModel = viewModel()
        send(viewModel, "Day?")
        val session = assertNotNull(viewModel.openSession)
        frames.send(
            sampleWatchFrame(
                sampleTurnStarted(1, "q1", content = "Day?"),
                sampleMessageSettled(2, askOf("q1", text = "Day?")),
                sampleStepStarted(3, "a1", "q1"),
                sampleThinkingDelta(4, 0, "Need the date"),
            )
        )
        session.apply(SurfaceInput.Inspect("a1:0"))
        advanceUntilIdle()
        assertEquals(StepDetail.Prose("Need the date"), session.detail)

        frames.send(sampleWatchFrame(sampleThinkingDelta(5, 0, " now")))
        advanceUntilIdle()
        assertEquals(StepDetail.Prose("Need the date now"), session.detail)

        val step = stepOf("a1", "q1", thinkingOf("Need the date now"), callOf("c1"))
        frames.send(
            sampleWatchFrame(
                sampleMessageSettled(6, step),
                sampleToolCallStarted(7, 1, "c1", "shell", "{}"),
            )
        )
        session.apply(SurfaceInput.Inspect("a1:1"))
        frames.send(sampleWatchFrame(sampleToolCallUpdated(8, "c1", "Fr")))
        frames.send(sampleWatchFrame(sampleToolCallUpdated(9, "c1", "i")))
        advanceUntilIdle()
        assertEquals(StepDetail.Output("Fri"), session.detail)
        assertEquals("shell", session.status.run?.runningTool)

        val result = sampleToolMessage("t1", "a1", "c1", content = "Friday")
        frames.send(sampleWatchFrame(sampleMessageSettled(10, result)))
        advanceUntilIdle()
        assertEquals(StepDetail.Output("Friday"), session.detail)

        session.apply(SurfaceInput.Inspect(null))
        advanceUntilIdle()
        assertNull(session.detail)
    }

    @Test
    fun aRunningSessionQueuesFollowUpsAndSteers() = runTest {
        startsAs("q1")
        val frames = watchedFrames()
        val viewModel = viewModel()

        send(viewModel, "  ")
        send(viewModel, "Hello")
        send(viewModel, "Follow up question")
        assertEquals("", viewModel.input)
        viewModel.changeInput("Steer right now")
        viewModel.steer()
        advanceUntilIdle()
        assertEquals("", viewModel.input)

        val queued = QueuedInput("q2", "Follow", OPENAI_ENDPOINT, "gpt-4o", QueueDelivery.FOLLOW_UP)
        frames.send(
            sampleWatchFrame(
                sampleTurnStarted(1, "q1", content = "Hello"),
                sampleMessageSettled(2, askOf("q1", text = "Hello")),
                sampleQueueUpdated(3, listOf(queued)),
            )
        )
        advanceUntilIdle()

        assertEquals(1, viewModel.openSession?.status?.run?.queuedCount)
        assertEquals(
            listOf(
                InputDelivery.START to "Hello",
                InputDelivery.FOLLOW_UP to "Follow up question",
                InputDelivery.STEER to "Steer right now",
            ),
            sendRequests().map { it.delivery to it.content },
        )
    }

    @Test
    fun steeringNeedsARunningTurnAndText() = runTest {
        keepRunning()
        val viewModel = viewModel()

        viewModel.changeInput("Before session")
        viewModel.steer()
        assertEquals("Before session", viewModel.input)

        open(viewModel, trip)
        viewModel.changeInput("Idle")
        viewModel.steer()
        assertEquals("Idle", viewModel.input)

        send(viewModel, "Hello")
        viewModel.changeInput("   ")
        viewModel.steer()
        advanceUntilIdle()
        assertEquals("   ", viewModel.input)
        assertEquals(listOf("Hello"), sendRequests().map { it.content })
    }

    @Test
    fun aFailedMessageReturnsToTheComposerUnlessOtherTextWasTyped() = runTest {
        val sending = CompletableDeferred<Unit>()
        api.onSendInput = {
            sending.await()
            throw ServiceException(engineDisconnectedFailure())
        }
        val viewModel = viewModel()

        send(viewModel, "Hello")
        assertEquals(listOf<Pair<String, String?>>("Hello" to null), viewModel.shown)
        assertEquals("", viewModel.input)
        sending.complete(Unit)
        advanceUntilIdle()

        assertEquals("Hello", viewModel.input)
        assertEquals("Hello", api.drafts["session-1"])
        assertEquals(emptyList(), viewModel.turns)
        assertEquals(failureNotice(engineDisconnectedFailure()), viewModel.error)
        assertFalse(viewModel.turnRunning)

        val again = CompletableDeferred<Unit>()
        api.onSendInput = {
            again.await()
            throw ServiceException(gone)
        }
        send(viewModel, "Hello")
        viewModel.changeInput("typed since")
        again.complete(Unit)
        advanceUntilIdle()

        assertEquals("typed since", viewModel.input)
        assertEquals(failureNotice(gone), viewModel.error)
    }

    @Test
    fun aFailedSteerReturnsToTheComposerAndTheTurnRunsOn() = runTest {
        startsAs("q1")
        keepRunning()
        val viewModel = viewModel()
        send(viewModel, "Hello")

        api.onSendInput = { throw ServiceException(requestTimeoutFailure()) }
        viewModel.changeInput("Pivot")
        viewModel.steer()
        advanceUntilIdle()

        assertEquals("Pivot", viewModel.input)
        assertEquals(failureNotice(requestTimeoutFailure()), viewModel.error)
        assertTrue(viewModel.turnRunning)
    }

    @Test
    fun aFollowUpThatStartsATurnAfterTheRunEndedIsWatched() = runTest {
        startsAs("q1")
        val first = watchedFrames()
        val viewModel = viewModel()
        send(viewModel, "First")

        val second = Channel<SessionFrame>(Channel.UNLIMITED)
        api.onWatchSession = { _, _, _ -> second.consumeAsFlow() }
        api.onSendInput = {
            first.send(
                sampleTurnFrame(askOf("q1", text = "First"), stepOf("a1", "q1", textOf("1")))
            )
            SendInputReply("q2", InputDisposition.STARTED)
        }
        send(viewModel, "Second")
        assertTrue(viewModel.turnRunning)
        second.send(sampleTurnFrame(askOf("q2", "a1", "Second"), stepOf("a2", "q2", textOf("2"))))
        advanceUntilIdle()

        assertEquals(2, api.calls.count { it.name == "watchSession" })
        assertEquals(
            listOf<Pair<String, String?>>("First" to "1", "Second" to "2"),
            viewModel.shown,
        )
        assertFalse(viewModel.turnRunning)
    }

    @Test
    fun anyQuestionIsAskedAgainUnderItsParentWhileNoTurnRuns() = runTest {
        startsAs("q4")
        api.onListMessages = { forkedTree() }
        keepRunning()
        val viewModel = viewModel()
        open(viewModel, trip)

        viewModel.regenerate("q1")
        advanceUntilIdle()
        viewModel.regenerate("q3")
        advanceUntilIdle()

        val request = sendRequests().single()
        assertEquals("trip" to "q1", request.sessionId to request.content)
        assertEquals(BranchTarget.Root, request.branch)
        assertEquals(listOf<Pair<String, String?>>("q1" to null), viewModel.shown)
    }

    @Test
    fun aStoppedTurnRunsUntilTheEngineEndsIt() = runTest {
        startsAs("q1")
        val frames = watchedFrames()
        val viewModel = viewModel()
        send(viewModel, "Hello")

        viewModel.stop()
        advanceUntilIdle()
        assertEquals(Call("abortSession", "session-1"), api.calls.last())
        assertTrue(viewModel.turnRunning)

        frames.send(
            sampleWatchFrame(
                sampleTurnStarted(1, "q1", content = "Hello"),
                sampleMessageSettled(2, askOf("q1", text = "Hello")),
                sampleStepStarted(3, "a1", "q1"),
                sampleMessageSettled(4, stepOf("a1", "q1", status = MessageStatus.ABORTED)),
                sampleTurnAborted(5),
            )
        )
        advanceUntilIdle()
        assertEquals(TurnState.Aborted, viewModel.turns.single().state)
        assertFalse(viewModel.turnRunning)
    }

    @Test
    fun aFailedAbortShowsItsReason() = runTest {
        startsAs("q1")
        keepRunning()
        api.onAbortSession = { throw ServiceException(gone) }
        val viewModel = viewModel()
        send(viewModel, "Hello")

        viewModel.stop()
        advanceUntilIdle()

        assertEquals(failureNotice(gone), viewModel.error)
    }

    @Test
    fun aFailedReplyIsDockedAndAskedAgainWithTheSelectedModel() = runTest {
        val reason = failure(FailureReason.ProviderFailure, "upstream 500")
        val failed = stepOf("a1", "q1", status = MessageStatus.ERROR).copy(failure = reason)
        api.onListMessages = { sampleMessageTree(listOf(askOf("q1"), failed)) }
        keepRunning()
        val viewModel = viewModel()
        open(viewModel, trip)

        val dock = assertIs<DockView.TurnFailed>(viewModel.openSession?.status?.dock).v1
        assertEquals("q1" to standard, dock.questionId to dock.model)
        val failure = answeredFailure(reason.reason, reason.detail)
        assertEquals(TurnState.Failed(failure), viewModel.turns.single().state)

        viewModel.selectModel(mini)
        viewModel.regenerate("q1")
        advanceUntilIdle()

        val request = sendRequests().single()
        assertEquals("q1" to "gpt-4o-mini", request.content to request.model)
        assertNull(viewModel.openSession?.status?.dock)
    }

    @Test
    fun aBrokenStreamResumesFromTheLastEvent() = runTest {
        startsAs("q1")
        val resumed = Channel<SessionFrame>(Channel.UNLIMITED)
        api.onWatchSession = { _, afterSeq, _ ->
            if (afterSeq == 0L) {
                flow {
                    emit(
                        sampleWatchFrame(
                            sampleTurnStarted(1, "q1", content = "Hello"),
                            sampleMessageSettled(2, askOf("q1", text = "Hello")),
                            sampleStepStarted(3, "a1", "q1"),
                            sampleTextDelta(4, 0, "Hi"),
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
        assertEquals(true, viewModel.openSession?.status?.run?.reconnecting)
        resumed.send(sampleWatchFrame(sampleTextDelta(5, 0, " there"), epoch = 7L))
        advanceUntilIdle()

        assertEquals(false, viewModel.openSession?.status?.run?.reconnecting)
        assertEquals("Hi there", viewModel.turns.single().reply?.text)
        assertEquals(
            listOf(
                Call("watchSession", "session-1", 0L, 0L),
                Call("watchSession", "session-1", 4L, 7L),
            ),
            api.calls.filter { it.name == "watchSession" },
        )
        assertNull(viewModel.error)
    }

    @Test
    fun aResetReloadsTheSession() = runTest {
        startsAs("q1")
        val frames = watchedFrames()
        val viewModel = viewModel()
        send(viewModel, "Hello")

        api.onListMessages = {
            val reply = stepOf("a1", "q1", textOf("Recovered"))
            sampleMessageTree(listOf(askOf("q1", text = "Hello"), reply))
        }
        frames.send(sampleResetFrame(epoch = 2L))
        advanceUntilIdle()

        assertEquals(listOf<Pair<String, String?>>("Hello" to "Recovered"), viewModel.shown)
        assertFalse(viewModel.turnRunning)
    }

    @Test
    fun aSessionThatDisappearsEndsTheTurnWithItsReason() = runTest {
        startsAs("q1")
        api.onWatchSession = { _, _, _ -> flow { throw ServiceException(gone) } }
        val viewModel = viewModel()

        send(viewModel, "Hello")

        assertEquals(1, api.calls.count { it.name == "watchSession" })
        assertEquals(TurnState.Failed(gone), viewModel.turns.single().state)
        assertNull(viewModel.error)
        assertFalse(viewModel.turnRunning)
    }

    @Test
    fun openingASessionFollowsTheTurnItIsRunning() = runTest {
        val call = stepOf("a0", "q1", callOf("c1"))
        api.onListMessages = {
            sampleMessageTree(
                listOf(askOf("q1").copy(createdAt = 1_000L), call),
                activeMessageId = "q1",
            )
        }
        val frames = watchedFrames()
        val viewModel = viewModel()

        open(viewModel, trip)
        assertEquals(Call("watchSession", "trip", 0L, 0L), api.calls.last())
        assertTrue(viewModel.turnRunning)
        assertEquals(1_000L, viewModel.openSession?.status?.run?.startedAt)

        val result = sampleToolMessage("t1", "a0", "c1", content = "ok")
        frames.send(sampleTurnFrame(askOf("q1"), call, result, stepOf("a1", "t1", textOf("Sunny"))))
        advanceUntilIdle()

        assertEquals(listOf<Pair<String, String?>>("q1" to "Sunny"), viewModel.shown)
        assertEquals(listOf("a0:0"), viewModel.turns.single().steps.map { it.id })
        assertFalse(viewModel.turnRunning)
    }

    @Test
    fun leavingASessionStopsFollowingItsTurn() = runTest {
        var following = false
        api.onWatchSession = { _, _, _ ->
            flow {
                following = true
                try {
                    awaitCancellation()
                } finally {
                    following = false
                }
            }
        }
        val viewModel = viewModel()
        open(viewModel, trip)
        send(viewModel, "Hello")
        assertTrue(following)

        api.onWatchSession = { _, _, _ -> flowOf(sampleTurnFrame(askOf("message-1"))) }
        open(viewModel, work)

        assertFalse(following)
        assertFalse(viewModel.turnRunning)
        assertEquals(emptyList(), viewModel.turns)
        send(viewModel, "Again")
        val request = sendRequests().last()
        assertEquals("work" to "Again", request.sessionId to request.content)
        assertEquals(BranchTarget.ActiveLeaf, request.branch)
    }

    @Test
    fun switchingSessionsDropsTheEarlierLoad() = runTest {
        api.sessionFrames.trySend(sampleSessionListFrame(trip, work, reset = true))
        val tripTree = CompletableDeferred<ListMessagesReply>()
        api.onListMessages = { sessionId ->
            if (sessionId == "trip") tripTree.await()
            else sampleMessageTree(listOf(sampleMessage("w1", USER)))
        }
        val viewModel = viewModel()

        open(viewModel, trip)
        open(viewModel, work)
        tripTree.complete(sampleMessageTree(listOf(sampleMessage("t1", USER))))
        advanceUntilIdle()
        open(viewModel, work)

        assertEquals(work, sessions.currentSession)
        assertEquals(listOf("w1"), viewModel.turns.map { it.question })
        assertEquals(2, api.calls.count { it.name == "listMessages" })
    }

    @Test
    fun aMessageSentWhileTheSessionLoadsFollowsUpTheRunItFinds() = runTest {
        val tree = CompletableDeferred<ListMessagesReply>()
        api.onListMessages = { tree.await() }
        keepRunning()
        val viewModel = viewModel()
        open(viewModel, trip)

        send(viewModel, "Hello")
        assertEquals(emptyList(), sendRequests())

        tree.complete(sampleMessageTree(listOf(askOf("q0")), activeMessageId = "q0"))
        advanceUntilIdle()

        val request = sendRequests().single()
        assertEquals(InputDelivery.FOLLOW_UP to "Hello", request.delivery to request.content)
    }

    @Test
    fun aMessageHeldByALoadThatIsLeftReturnsToTheDraftOfItsSession() = runTest {
        api.onListMessages = { awaitCancellation() }
        val viewModel = viewModel()
        open(viewModel, trip)
        send(viewModel, "Hello")

        open(viewModel, work)

        assertEquals("", viewModel.input)
        assertEquals("Hello", api.drafts["trip"])
        assertEquals(emptyList(), sendRequests())
    }

    @Test
    fun aSessionThatCannotLoadSaysWhyUntilItIsLoadedAgain() = runTest {
        api.onListMessages = { throw ServiceException(gone) }
        val viewModel = viewModel()
        open(viewModel, trip)
        assertEquals(SurfacePhase.LoadFailed(gone), viewModel.openSession?.status?.phase)
        assertNull(viewModel.error)

        send(viewModel, "Hello")
        assertEquals("Hello", viewModel.input)

        api.onListMessages = { forkedTree() }
        viewModel.reload()
        advanceUntilIdle()
        assertEquals(SurfacePhase.Ready, viewModel.openSession?.status?.phase)
        assertEquals(listOf("q1", "q3"), viewModel.turns.map { it.question })
    }

    @Test
    fun aRecreatedViewModelReopensTheSessionAndRestoresTheDraftsSavedWhenItStopped() = runTest {
        api.onWatchSessions = {
            flow {
                emit(sampleSessionListFrame(trip, work, reset = true))
                awaitCancellation()
            }
        }
        api.onListMessages = { sessionId ->
            sampleMessageTree(listOf(sampleMessage("$sessionId-q", USER)))
        }
        val state = SavedStateHandle()
        val first = viewModel(state)
        first.changeInput("new-session draft")
        open(first, work)
        first.changeInput("work draft")
        first.flushDrafts()

        val recreated = viewModel(state)

        assertEquals(work, sessions.currentSession)
        assertEquals(listOf("work-q"), recreated.turns.map { it.question })
        assertEquals("work draft", recreated.input)

        recreated.newSession()
        advanceUntilIdle()
        assertEquals("new-session draft", recreated.input)
        assertNull(viewModel(state).openSession)
        assertEquals(mapOf("work" to "work draft", null to "new-session draft"), api.drafts)
    }

    @Test
    fun aLaterLaunchReopensTheSessionLastOpen() = runTest {
        api.onListMessages = { forkedTree() }
        open(viewModel(), trip)

        val launched = viewModel()
        assertEquals("trip", launched.openSession?.id)
        assertEquals(listOf("q1", "q3"), launched.turns.map { it.question })

        launched.newSession()
        assertNull(settings.getOpenSessionId())
        assertNull(viewModel().openSession)
    }

    @Test
    fun aSessionCreatedOnSendIsReopenedUntilItIsDeleted() = runTest {
        val viewModel = viewModel()
        send(viewModel, "Hello")
        assertEquals("session-1", settings.getOpenSessionId())

        sessions.deleteSession(work)
        advanceUntilIdle()
        assertEquals("session-1", settings.getOpenSessionId())

        sessions.deleteSession(sampleSession("session-1"))
        advanceUntilIdle()
        assertNull(settings.getOpenSessionId())
        assertNull(viewModel.openSession)
    }

    @Test
    fun aRestoredSessionThatIsGoneGivesWayToANewOneWithoutAnError() = runTest {
        settings.setOpenSessionId("trip")
        api.drafts[null] = "new-session draft"
        api.onListMessages = { throw ServiceException(gone) }

        val viewModel = viewModel()

        assertNull(viewModel.openSession)
        assertNull(viewModel.error)
        assertNull(settings.getOpenSessionId())
        assertEquals("new-session draft", viewModel.input)
    }

    @Test
    fun aRestoredSessionThatFailsToLoadOtherwiseStaysOpen() = runTest {
        settings.setOpenSessionId("trip")
        api.onListMessages = { throw ServiceException(engineDisconnectedFailure()) }

        val viewModel = viewModel()

        val unreachable = SurfacePhase.LoadFailed(engineDisconnectedFailure())
        assertEquals(unreachable, viewModel.openSession?.status?.phase)
        assertEquals("trip", settings.getOpenSessionId())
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
    fun aFailingDraftSaveShowsItsReason() = runTest {
        val refused = notFoundFailure(FailureReason.SessionNotFound, "no such session")
        api.onSetDraft = { _, _ -> throw ServiceException(refused) }
        val viewModel = viewModel()

        viewModel.changeInput("a")
        advanceUntilIdle()

        val text = UiText.Resource(R.string.session_draft_save_failed, listOf(failureText(refused)))
        assertEquals(FailureNotice(text, "no such session"), viewModel.error)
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

        api.onCreateSession = { _, _ -> throw ServiceException(gone) }
        send(viewModel, "Hello")
        assertEquals(failureNotice(gone), viewModel.error)
        assertEquals("Hello", viewModel.input)
        assertFalse(viewModel.turnRunning)
    }

    @Test
    fun providersThatFailedToLoadAreLoadedOnceAtATimeOnRetry() = runTest {
        val refused = ProvidersState.Failed(failureNotice(engineDisconnectedFailure()))
        api.onListProviders = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = viewModel()
        assertEquals(refused, viewModel.providersState)
        assertNull(viewModel.error)

        val loading = CompletableDeferred<List<Provider>>()
        api.onListProviders = { loading.await() }
        viewModel.retryProviders()
        viewModel.retryProviders()
        viewModel.loadProviders()
        advanceUntilIdle()
        assertEquals(ProvidersState.Loading, viewModel.providersState)
        assertEquals(2, api.calls.count { it.name == "listProviders" })
        loading.complete(listOf(openai))
        advanceUntilIdle()

        assertEquals(
            ProvidersState.Ready(listOf(openai), defaultModel = null),
            viewModel.providersState,
        )
        api.onListProviders = { throw ServiceException(engineDisconnectedFailure()) }
        viewModel.loadProviders()
        advanceUntilIdle()
        assertEquals(
            ProvidersState.Ready(listOf(openai), defaultModel = null),
            viewModel.providersState,
        )
        assertEquals(failureNotice(engineDisconnectedFailure()), viewModel.error)
    }

    /** Sends [text], whose session is created once the returned deferred completes. */
    private fun TestScope.sendSlowly(
        viewModel: AgentViewModel,
        text: String,
    ): CompletableDeferred<Session> {
        val creating = CompletableDeferred<Session>()
        api.onCreateSession = { _, _ -> creating.await() }
        send(viewModel, text)
        return creating
    }

    private fun TestScope.finish(creating: CompletableDeferred<Session>, id: String) {
        creating.complete(sampleSession(id, ""))
        advanceUntilIdle()
    }

    @Test
    fun aSessionCreatedAfterAnotherOpenedAsksItsQuestionInTheBackground() = runTest {
        api.drafts["work"] = "work draft"
        val viewModel = viewModel()
        viewModel.directories.add("/a")
        val creating = sendSlowly(viewModel, "Hello")
        open(viewModel, work)
        api.calls.clear()

        finish(creating, "session-1")

        assertEquals("work", viewModel.openSession?.id)
        assertEquals("work", settings.getOpenSessionId())
        assertEquals("work draft", viewModel.input)
        assertFalse(viewModel.turnRunning)
        val request = sendRequests().single()
        assertEquals("session-1" to "Hello", request.sessionId to request.content)
        assertEquals(standard, ModelChoice(request.endpointId, request.model))
        assertEquals(
            listOf(Call("sendInput", request), Call("releaseControl", "session-1")),
            api.calls,
        )

        viewModel.newSession()
        advanceUntilIdle()
        assertEquals("", viewModel.input)
        assertEquals(BoundDirectories.Known(emptyList()), viewModel.directories.bound)
        assertEquals(mapOf<String?, String>("work" to "work draft"), api.drafts)
    }

    @Test
    fun aQuestionTypedWhileTheSessionBeforeItIsCreatedStaysInTheComposer() = runTest {
        val viewModel = viewModel()
        val creating = sendSlowly(viewModel, "Hello")
        viewModel.newSession()
        advanceUntilIdle()
        viewModel.changeInput("second question")

        finish(creating, "session-1")

        assertEquals(StageState.NewSession, viewModel.stage)
        assertEquals("second question", viewModel.input)
        assertEquals("second question", api.drafts[null])
        assertEquals(listOf("Hello"), sendRequests().map { it.content })
        assertTrue(Call("releaseControl", "session-1") in api.calls)
    }

    @Test
    fun aSentQuestionLeavesTheComposerOfTheNewSessionOpenedMeanwhile() = runTest {
        val viewModel = viewModel()
        val creating = sendSlowly(viewModel, "Hello")
        viewModel.newSession()
        advanceUntilIdle()
        assertEquals("Hello", viewModel.input)

        finish(creating, "session-1")

        assertEquals("", viewModel.input)
        assertNull(api.drafts[null])
    }

    @Test
    fun anEarlierCreationLeavesTheLaterOneRunning() = runTest {
        val viewModel = viewModel()
        val first = sendSlowly(viewModel, "Hello")
        viewModel.newSession()
        advanceUntilIdle()
        val second = sendSlowly(viewModel, "Hello")

        finish(first, "session-1")
        assertTrue(viewModel.turnRunning)
        assertFalse(viewModel.canEditSession)
        assertEquals("Hello", viewModel.input)
        assertEquals("Hello", api.drafts[null])
        finish(second, "session-2")

        assertEquals("session-2", viewModel.openSession?.id)
        assertEquals("", viewModel.input)
        assertEquals(listOf("session-1", "session-2"), sendRequests().map { it.sessionId })
    }

    @Test
    fun stoppingACreationKeepsTheDraftAndAsksNothing() = runTest {
        val viewModel = viewModel()
        val creating = sendSlowly(viewModel, "Hello")
        assertTrue(viewModel.turnRunning)

        viewModel.stop()
        assertFalse(viewModel.turnRunning)
        finish(creating, "session-1")

        assertEquals(StageState.NewSession, viewModel.stage)
        assertEquals("Hello", viewModel.input)
        assertEquals("Hello", api.drafts[null])
        assertEquals(emptyList(), sendRequests())
        assertEquals(Call("releaseControl", "session-1"), api.calls.last())
    }

    @Test
    fun aQuestionRefusedInTheBackgroundBecomesTheDraftOfItsSession() = runTest {
        val viewModel = viewModel()
        val creating = sendSlowly(viewModel, "Hello")
        open(viewModel, work)
        val saving = CompletableDeferred<Unit>()
        api.onSendInput = { throw ServiceException(engineDisconnectedFailure()) }
        api.onSetDraft = { sessionId, _ -> if (sessionId == "session-1") saving.await() }

        finish(creating, "session-1")
        assertEquals(failureNotice(engineDisconnectedFailure()), viewModel.error)
        assertFalse(Call("releaseControl", "session-1") in api.calls)
        saving.complete(Unit)
        advanceUntilIdle()

        assertEquals("Hello", api.drafts["session-1"])
        assertEquals(Call("releaseControl", "session-1"), api.calls.last())
        assertEquals("", viewModel.input)
    }

    @Test
    fun sessionActionsWithoutAnOpenSessionDoNothing() = runTest {
        val viewModel = viewModel()
        viewModel.changeInput("draft")

        viewModel.stop()
        viewModel.reload()
        viewModel.regenerate("q1")
        viewModel.switchLeaf("a1")
        viewModel.rewind("q1")
        viewModel.cancelRewind()
        viewModel.labelMessage("q1", "Plan")
        advanceUntilIdle()

        assertEquals(listOf(Call("listProviders")), api.calls)
        assertEquals("draft", viewModel.input)
        assertNull(sessions.currentSession)
        assertFalse(viewModel.turnRunning)
    }

    @Test
    fun theTreeListsEveryBranchAndSwitchingShowsAPathOnceTheServiceMovedIt() = runTest {
        api.onListMessages = { forkedTree() }
        val viewModel = viewModel()
        open(viewModel, trip)

        assertEquals(2, viewModel.openSession?.status?.pathCount)
        val before = viewModel.treeRows()
        assertEquals(listOf("q1", "a1", "q3", "a3", "q2", "a2"), before.map { it.id })
        assertEquals(listOf(0, 0, 1, 1, 1, 1), before.map { it.rails.size })

        viewModel.switchLeaf("a2")
        advanceUntilIdle()
        assertEquals(Call("setSessionLeaf", "trip", "a2"), api.calls.last())
        assertEquals(listOf("q1", "q2"), viewModel.turns.map { it.question })
        assertEquals(
            listOf("q1", "a1", "q2", "a2", "q3", "a3"),
            viewModel.treeRows().map { it.id },
        )

        api.onSetSessionLeaf = { _, _ -> throw ServiceException(gone) }
        viewModel.switchLeaf("a3")
        advanceUntilIdle()
        assertEquals(failureNotice(gone), viewModel.error)
        assertEquals(listOf("q1", "q2"), viewModel.turns.map { it.question })
    }

    @Test
    fun rewindingShowsThePathBeforeTheQuestionAndRestoringBringsBackThePathAndDraft() = runTest {
        api.onListMessages = { forkedTree() }
        val viewModel = viewModel()
        open(viewModel, trip)
        viewModel.changeInput("draft")

        viewModel.rewind("q3")
        advanceUntilIdle()
        assertTrue(viewModel.rewinding)
        assertEquals("q3", viewModel.input)
        assertEquals(listOf("q1"), viewModel.turns.map { it.question })

        viewModel.changeInput("edited")
        viewModel.rewind("q1")
        advanceUntilIdle()
        assertEquals("q1", viewModel.input)
        assertEquals(emptyList(), viewModel.turns)

        viewModel.cancelRewind()
        advanceUntilIdle()
        assertFalse(viewModel.rewinding)
        assertEquals("draft", viewModel.input)
        assertEquals(listOf("q1", "q3"), viewModel.turns.map { it.question })
    }

    @Test
    fun aTurnSentDuringARewindBranchesBesideTheRewoundQuestion() = runTest {
        api.onListMessages = { forkedTree() }
        keepRunning()
        val viewModel = viewModel()
        open(viewModel, trip)

        viewModel.rewind("q3")
        advanceUntilIdle()
        send(viewModel, "q3 again")

        assertFalse(viewModel.rewinding)
        assertEquals(BranchTarget.Message("a1"), sendRequests().single().branch)
        assertEquals(listOf("q1", "q3 again"), viewModel.turns.map { it.question })
    }

    @Test
    fun leavingASessionDuringARewindRestoresThatSessionsDraft() = runTest {
        api.onListMessages = { forkedTree() }
        val viewModel = viewModel()
        open(viewModel, trip)
        viewModel.changeInput("draft")

        viewModel.rewind("q3")
        advanceUntilIdle()
        open(viewModel, work)
        assertFalse(viewModel.rewinding)
        assertEquals("", viewModel.input)

        open(viewModel, trip)
        assertEquals("draft", viewModel.input)

        viewModel.rewind("q3")
        advanceUntilIdle()
        viewModel.newSession()
        advanceUntilIdle()
        assertEquals("", viewModel.input)
        assertEquals("draft", api.drafts["trip"])
    }

    @Test
    fun clearingTheViewModelDuringARewindStoresTheDraftFromBeforeIt() = runTest {
        api.onListMessages = { forkedTree() }
        val viewModel = viewModel()
        val store = ViewModelStore().apply { put("agent", viewModel) }
        open(viewModel, trip)
        viewModel.changeInput("draft")
        viewModel.rewind("q3")
        advanceUntilIdle()

        store.clear()
        advanceUntilIdle()

        assertEquals("draft", api.drafts["trip"])
    }

    @Test
    fun deletingASessionDuringARewindDropsItsDraft() = runTest {
        api.onListMessages = { forkedTree() }
        val viewModel = viewModel()
        open(viewModel, trip)
        viewModel.changeInput("draft")
        viewModel.rewind("q3")
        advanceUntilIdle()

        sessions.deleteSession(trip)
        advanceUntilIdle()

        assertNull(viewModel.openSession)
        assertEquals("", viewModel.input)
        assertEquals(emptyMap(), api.drafts)
    }

    @Test
    fun labelsAreTrimmedStoredAndClearedWhenBlank() = runTest {
        api.onListMessages = { forkedTree() }
        val viewModel = viewModel()
        open(viewModel, trip)

        viewModel.labelMessage("q2", "  Plan ")
        advanceUntilIdle()
        assertEquals(Call("setMessageLabel", "trip", "q2", "Plan"), api.calls.last())
        assertEquals("Plan", viewModel.treeRows().single { it.id == "q2" }.label)

        viewModel.labelMessage("q2", "  ")
        advanceUntilIdle()
        assertEquals(Call("setMessageLabel", "trip", "q2", ""), api.calls.last())
        assertNull(viewModel.treeRows().single { it.id == "q2" }.label)

        api.onSetMessageLabel = { _, _, _ -> throw ServiceException(gone) }
        viewModel.labelMessage("q2", "Plan")
        advanceUntilIdle()
        assertEquals(failureNotice(gone), viewModel.error)
    }

    @Test
    fun aSessionTakesNoEditsUntilItIsLoadedNorWhileALeafSwitchIsOnItsWay() = runTest {
        val loading = CompletableDeferred<ListMessagesReply>()
        api.onListMessages = { loading.await() }
        val viewModel = viewModel()
        assertTrue(viewModel.canEditSession, "the directories of a new session can change")
        open(viewModel, trip)
        assertFalse(viewModel.canEditSession)
        loading.complete(forkedTree())
        advanceUntilIdle()
        assertTrue(viewModel.canEditSession)

        val switching = CompletableDeferred<Unit>()
        api.onSetSessionLeaf = { _, _ -> switching.await() }
        viewModel.switchLeaf("a2")
        advanceUntilIdle()
        assertFalse(viewModel.canEditSession)
        assertFalse(viewModel.turnRunning)
        switching.complete(Unit)
        advanceUntilIdle()

        assertTrue(viewModel.canEditSession)
    }

    @Test
    fun aLabelSavedAfterAnotherClientTookOverIsRefusedWithItsReason() = runTest {
        api.onListMessages = { forkedTree() }
        val viewModel = viewModel()
        open(viewModel, trip)
        viewModel.followListed(listOf(trip.copy(leafId = "a3", control = SessionControl.ELSEWHERE)))
        advanceUntilIdle()

        viewModel.labelMessage("q2", "Plan")
        advanceUntilIdle()

        val refusal = answeredFailure(FailureReason.SessionControlledElsewhere)
        assertEquals(failureNotice(refusal), viewModel.error)
        assertEquals(0, api.calls.count { it.name == "setMessageLabel" })
    }

    private fun TestScope.listElsewhere(draft: String) {
        val row = trip.copy(control = SessionControl.ELSEWHERE, draft = draft)
        api.sessionFrames.trySend(sampleSessionListFrame(row))
        advanceUntilIdle()
    }

    @Test
    fun theDraftOfAnotherClientIsMirroredWithoutASaveUntilThisOneTakesOver() = runTest {
        api.onListMessages = {
            sampleMessageTree(emptyList(), control = SessionControl.ELSEWHERE, draft = "theirs")
        }
        val viewModel = viewModel()
        open(viewModel, trip)
        assertEquals(ComposerControl.OBSERVING, viewModel.control)
        assertFalse(viewModel.canEditSession)
        assertEquals("theirs", viewModel.input)
        listElsewhere("theirs, longer")
        assertEquals("theirs, longer", viewModel.input)

        val taking = CompletableDeferred<Session>()
        api.onTakeControl = { taking.await() }
        viewModel.takeControl()
        advanceUntilIdle()
        assertEquals(ComposerControl.TAKING_CONTROL, viewModel.control)
        taking.complete(trip.copy(draft = "theirs, done"))
        advanceUntilIdle()
        assertEquals(ComposerControl.ACTIVE, viewModel.control)
        assertEquals("theirs, done", viewModel.input)
        viewModel.changeInput("mine")
        advanceUntilIdle()

        assertEquals("trip" to "mine", api.draftWrites.last())
        assertFalse(("trip" to "theirs") in api.draftWrites)
    }

    @Test
    fun anotherClientTakingOverDropsTheUnsavedInputAndHidesTheRefusedSave() = runTest {
        val viewModel = viewModel()
        open(viewModel, trip)
        val refused = CompletableDeferred<Unit>()
        api.onSetDraft = { _, _ ->
            refused.await()
            throw ServiceException(answeredFailure(FailureReason.SessionControlledElsewhere))
        }
        viewModel.changeInput("mine")
        viewModel.flushDrafts()
        viewModel.changeInput("mine, longer")

        api.sessionFrames.trySend(
            sampleSessionListFrame(trip.copy(control = SessionControl.ELSEWHERE, draft = "theirs"))
        )
        runCurrent()
        refused.complete(Unit)
        advanceUntilIdle()

        assertEquals("theirs", viewModel.input)
        assertEquals(listOf<Pair<String?, String>>("trip" to "mine"), api.draftWrites)
        assertNull(viewModel.error)
    }

    @Test
    fun aLeftSessionIsFreedBehindItsLastDraftAndLoadsAgainBehindThat() = runTest {
        val viewModel = viewModel()
        open(viewModel, trip)
        val saving = CompletableDeferred<Unit>()
        api.onSetDraft = { _, _ -> saving.await() }
        api.calls.clear()

        viewModel.changeInput("last words")
        open(viewModel, work)
        open(viewModel, trip)
        assertEquals(
            listOf(Call("listMessages", "work"), Call("releaseControl", "work")),
            api.calls,
        )
        saving.complete(Unit)
        advanceUntilIdle()

        assertEquals(
            listOf(Call("releaseControl", "trip"), Call("listMessages", "trip")),
            api.calls.drop(2),
        )
        assertEquals("last words", viewModel.input)
    }

    @Test
    fun anObserverStopsTheRunAndLeavesTheSessionToItsWriter() = runTest {
        keepRunning()
        api.onListMessages = {
            sampleMessageTree(
                listOf(sampleMessage("q1", USER)),
                activeMessageId = "q1",
                control = SessionControl.ELSEWHERE,
            )
        }
        val viewModel = viewModel()
        open(viewModel, trip)

        viewModel.stop()
        advanceUntilIdle()
        viewModel.newSession()
        advanceUntilIdle()

        assertEquals(1, api.calls.count { it.name == "abortSession" })
        assertEquals(0, api.calls.count { it.name == "releaseControl" })
    }

    @Test
    fun requestSettingsPinAndAdoptOnNewSessionCreate() = runTest {
        val model = modelWithTemperature("gpt-5")
        api.onListProviders = { listOf(openai.withEndpoints { copy(models = listOf(model)) }) }
        val viewModel = viewModel()
        viewModel.requestSettings.setWebSearchMode(WebSearchMode.OFF)
        viewModel.requestSettings.setParamState(
            "temperature",
            io.github.mistvesper.lemma.core.ParamState.Float(on = true, value = 0.7),
        )
        advanceUntilIdle()

        keepRunning()
        send(viewModel, "First")
        advanceUntilIdle()

        val createdSettings = api.createdSessionSettings.single()
        assertEquals(WebSearchMode.OFF, createdSettings?.webSearchMode)
        val modelKey = "$OPENAI_ENDPOINT/gpt-5"
        assertEquals(
            io.github.mistvesper.lemma.core.ParamState.Float(on = true, value = 0.7),
            createdSettings?.params?.get(modelKey)?.get("temperature"),
        )
        assertNull(api.sessionSettings[null])
        val firstSend = sendRequests().single()
        assertEquals(WebSearchMode.OFF, firstSend.webSearchMode)
        assertEquals(
            TurnParams.Explicit(
                mapOf(
                    "stream" to io.github.mistvesper.lemma.core.ParamValue.Bool(true),
                    "temperature" to io.github.mistvesper.lemma.core.ParamValue.Float(0.7),
                )
            ),
            firstSend.params,
        )
    }

    @Test
    fun requestSettingsDeliverOnSteerFollowUpAndRegenerate() = runTest {
        val model = modelWithTemperature("gpt-5")
        api.onListProviders = { listOf(openai.withEndpoints { copy(models = listOf(model)) }) }
        val viewModel = viewModel()
        keepRunning()
        send(viewModel, "First")
        advanceUntilIdle()

        viewModel.requestSettings.setWebSearchMode(WebSearchMode.TOOL)
        viewModel.changeInput("Steer now")
        viewModel.steer()
        viewModel.changeInput("Follow up")
        viewModel.send(sessions::createSession)
        advanceUntilIdle()

        val later = sendRequests().drop(1)
        assertEquals(2, later.size)
        assertTrue(later.all { it.webSearchMode == WebSearchMode.TOOL })

        api.onWatchSession = { _, _, _ ->
            kotlinx.coroutines.flow.flowOf(io.github.mistvesper.lemma.client.defaultDoneFrame())
        }
        api.onListMessages = {
            sampleMessageTree(
                listOf(
                    sampleMessage("q1", USER),
                    sampleMessage("a1", ASSISTANT).copy(parentId = "q1"),
                ),
                activeMessageId = "a1",
            )
        }
        open(viewModel, trip)
        viewModel.requestSettings.setWebSearchMode(WebSearchMode.OFF)
        viewModel.regenerate("q1")
        advanceUntilIdle()
        assertEquals(WebSearchMode.OFF, sendRequests().last().webSearchMode)
    }

    private fun modelWithTemperature(id: String) =
        sampleModel(id).let { base ->
            base.copy(
                params =
                    base.params +
                        io.github.mistvesper.lemma.core.ParamSpec(
                            "temperature",
                            io.github.mistvesper.lemma.core.ParamDomain.FloatRange(0.0, 2.0, null),
                        )
            )
        }
}
