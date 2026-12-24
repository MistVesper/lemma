package io.github.mistvesper.lemma.ui.session

import androidx.lifecycle.SavedStateHandle
import com.russhwolf.settings.MapSettings
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.FakeLemmaApi.Call
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.failure
import io.github.mistvesper.lemma.client.fieldFailure
import io.github.mistvesper.lemma.client.notFoundFailure
import io.github.mistvesper.lemma.client.sampleMessage
import io.github.mistvesper.lemma.client.sampleMessageTree
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.client.sampleSession
import io.github.mistvesper.lemma.client.violation
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.FieldRule
import io.github.mistvesper.lemma.core.MessageRole
import io.github.mistvesper.lemma.core.SessionStatus
import io.github.mistvesper.lemma.core.TurnOutcome
import io.github.mistvesper.lemma.data.SettingsRepository
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.i18n.failureText
import io.github.mistvesper.lemma.ui.agent.AgentViewModel
import io.github.mistvesper.lemma.ui.session.SessionMarker.Failed
import io.github.mistvesper.lemma.ui.session.SessionMarker.Finished
import io.github.mistvesper.lemma.ui.session.SessionMarker.Running
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.consumeAsFlow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.currentTime
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain

@OptIn(ExperimentalCoroutinesApi::class)
class SessionListViewModelTest {

    private val dispatcher = StandardTestDispatcher()
    private val openai = sampleProvider("openai", "gpt-4o", "gpt-4o-mini")
    private val api = FakeLemmaApi().apply { onListProviders = { listOf(openai) } }
    private val settings = SettingsRepository(MapSettings())
    private val trip = sampleSession("trip", "Trip", updatedAt = 10L)
    private val work = sampleSession("work", "Work", updatedAt = 10L)
    private val boom = TurnOutcome.Error(failure(FailureReason.Internal, "boom"))

    @BeforeTest
    fun setUp() {
        Dispatchers.setMain(dispatcher)
    }

    @AfterTest
    fun tearDown() {
        Dispatchers.resetMain()
    }

    private fun agent() =
        AgentViewModel(
            api = api,
            settings = settings,
            savedState = SavedStateHandle(),
            defaultDispatcher = dispatcher,
        )

    private fun TestScope.viewModel(agent: AgentViewModel) =
        SessionListViewModel(api, agent).also {
            agent.loadProviders()
            advanceUntilIdle()
        }

    private fun SessionListViewModel.markers(): List<SessionMarker?> = sessions.map(::markerOf)

    private fun statusOf(
        id: String,
        updatedAt: Long,
        activeMessageId: String? = null,
        outcome: TurnOutcome? = null,
    ) = SessionStatus(id, activeMessageId, outcome, updatedAt)

    /** The channel whose batches the status stream delivers. */
    private fun statusBatches(): Channel<List<SessionStatus>> {
        val batches = Channel<List<SessionStatus>>(Channel.UNLIMITED)
        api.onWatchSessionStatuses = { batches.consumeAsFlow() }
        return batches
    }

    @Test
    fun sessionsLoadWhenTheViewModelStartsAndRecoverFromError() = runTest {
        api.onListSessions = { throw ServiceException(engineDisconnectedFailure()) }
        val agent = agent()
        val viewModel = SessionListViewModel(api, agent)
        assertEquals(SessionListState.Loading, viewModel.state)
        advanceUntilIdle()
        val disconnected = failureNotice(engineDisconnectedFailure())
        assertEquals(SessionListState.Error(disconnected), viewModel.state)
        assertEquals(emptyList(), viewModel.sessions)

        api.onListSessions = { listOf(trip) }
        viewModel.refreshSessions()
        advanceUntilIdle()
        assertEquals(SessionListState.Ready(listOf(trip)), viewModel.state)

        api.onListSessions = { listOf(work, trip) }
        viewModel.refreshSessions()
        advanceUntilIdle()
        assertEquals(listOf(work, trip), viewModel.sessions)

        api.onListSessions = { throw ServiceException(engineDisconnectedFailure()) }
        viewModel.refreshSessions()
        advanceUntilIdle()
        assertEquals(listOf(work, trip), viewModel.sessions)
        assertEquals(disconnected, agent.error)
    }

    @Test
    fun renamingTrimsTheTitleAndKeepsTheDialogOpenOnAViolation() = runTest {
        api.onListSessions = { listOf(trip, work) }
        val viewModel = viewModel(agent())

        viewModel.renameSession("Paris")
        advanceUntilIdle()
        assertEquals(emptyList(), api.calls.filter { it.name == "renameSession" })

        viewModel.openRename(trip)
        viewModel.renameSession("  Paris  ")
        advanceUntilIdle()

        assertEquals(
            listOf(Call("renameSession", "trip", "Paris")),
            api.calls.filter { it.name == "renameSession" },
        )
        assertEquals(listOf("Paris", "Work"), viewModel.sessions.map { it.title })
        assertNull(viewModel.renaming)

        val violation = fieldFailure(listOf(violation(Field.SessionTitle, FieldRule.REQUIRED)))
        api.onRenameSession = { _, _ -> throw ServiceException(violation) }
        viewModel.openRename(work)
        viewModel.renameSession("   ")
        advanceUntilIdle()

        assertEquals(
            listOf(Call("renameSession", "trip", "Paris"), Call("renameSession", "work", "")),
            api.calls.filter { it.name == "renameSession" },
        )
        assertEquals(work, viewModel.renaming)
        assertEquals(failureText(violation), viewModel.renameTitleError)
        assertNull(viewModel.renameError)
        assertEquals(listOf("Paris", "Work"), viewModel.sessions.map { it.title })
    }

    @Test
    fun aRenameTheEngineRefusedForAnotherReasonKeepsTheDialogOpenWithItsDetail() = runTest {
        api.onListSessions = { listOf(trip, work) }
        val viewModel = viewModel(agent())
        val gone = notFoundFailure(FailureReason.SessionNotFound, "no such session")
        api.onRenameSession = { _, _ -> throw ServiceException(gone) }

        viewModel.openRename(trip)
        viewModel.renameSession("Paris")
        advanceUntilIdle()

        assertEquals(trip, viewModel.renaming)
        assertNull(viewModel.renameTitleError)
        assertEquals(failureNotice(gone), viewModel.renameError)

        viewModel.closeRename()

        assertNull(viewModel.renaming)
        assertNull(viewModel.renameError)
    }

    @Test
    fun deletingTheOpenSessionClosesIt() = runTest {
        api.onListSessions = { listOf(trip, work) }
        api.onListMessages = {
            sampleMessageTree(listOf(sampleMessage("q1", MessageRole.USER)))
        }
        val agent = agent()
        val viewModel = viewModel(agent)
        viewModel.selectSession(trip)
        advanceUntilIdle()

        api.onDeleteSession = { throw ServiceException(engineDisconnectedFailure()) }
        viewModel.deleteSession(trip)
        advanceUntilIdle()
        assertEquals(failureNotice(engineDisconnectedFailure()), agent.error)
        assertEquals(trip, viewModel.currentSession)

        api.onDeleteSession = {}
        viewModel.deleteSession(trip)
        advanceUntilIdle()

        assertEquals(listOf(work), viewModel.sessions)
        assertNull(agent.openSession)
    }

    @Test
    fun theListIsTheBaselineOfTheRunningMarkers() = runTest {
        api.onListSessions = { listOf(trip.copy(activeMessageId = "q1"), work) }
        val viewModel = viewModel(agent())
        assertEquals(listOf(Running, null), viewModel.markers())

        api.onListSessions = { listOf(trip, work.copy(activeMessageId = "q2")) }
        viewModel.refreshSessions()
        advanceUntilIdle()
        assertEquals(listOf(null, Running), viewModel.markers())
    }

    @Test
    fun aTurnOfTheOpenSessionIsMarkedOnlyByTheStatusStream() = runTest {
        api.onListSessions = { listOf(trip) }
        api.onWatchSession = { _, _, _ -> flow { awaitCancellation() } }
        val batches = statusBatches()
        val agent = agent()
        val viewModel = viewModel(agent)
        viewModel.selectSession(trip)
        agent.changeInput("Hello")
        agent.send(viewModel::createSession)
        advanceUntilIdle()
        assertEquals(true, agent.turnRunning)
        assertEquals(listOf(null), viewModel.markers())

        batches.send(listOf(statusOf("trip", 20L, activeMessageId = "q1")))
        advanceUntilIdle()
        assertEquals(listOf(Running), viewModel.markers())
        assertEquals(20L, viewModel.sessions.single().updatedAt)
    }

    @Test
    fun outcomesMarkSessionsUntilTheyAreOpenedOrRunAgain() = runTest {
        api.onListSessions = { listOf(trip, work) }
        val batches = statusBatches()
        val viewModel = viewModel(agent())

        batches.send(
            listOf(
                statusOf("trip", 20L, outcome = TurnOutcome.Done),
                statusOf("work", 20L, outcome = boom),
                statusOf("unlisted", 20L),
            )
        )
        advanceUntilIdle()
        assertEquals(listOf(Finished, Failed), viewModel.markers())

        viewModel.selectSession(viewModel.sessions.first())
        batches.send(listOf(statusOf("work", 30L, activeMessageId = "q2")))
        advanceUntilIdle()
        assertEquals(listOf(null, Running), viewModel.markers())

        batches.send(listOf(statusOf("work", 40L, outcome = TurnOutcome.Aborted)))
        advanceUntilIdle()
        assertEquals(listOf(null, null), viewModel.markers())
    }

    @Test
    fun theOpenSessionIsMarkedWhenItFailsButNotWhenItFinishes() = runTest {
        api.onListSessions = { listOf(trip) }
        val batches = statusBatches()
        val viewModel = viewModel(agent())
        viewModel.selectSession(trip)

        batches.send(listOf(statusOf("trip", 20L, outcome = boom)))
        advanceUntilIdle()
        assertEquals(listOf(Failed), viewModel.markers())

        batches.send(listOf(statusOf("trip", 30L, outcome = TurnOutcome.Done)))
        advanceUntilIdle()
        assertEquals(listOf(null), viewModel.markers())
    }

    @Test
    fun onlyTheFirstBatchAfterAReconnectSkipsStatusesThatDidNotAdvance() = runTest {
        api.onListSessions = { listOf(trip, work) }
        val done = TurnOutcome.Done
        val first = Channel<List<SessionStatus>>(Channel.UNLIMITED)
        val second = Channel<List<SessionStatus>>(Channel.UNLIMITED)
        val streams = ArrayDeque(listOf(first, second))
        api.onWatchSessionStatuses = { streams.removeFirst().consumeAsFlow() }
        val viewModel = viewModel(agent())

        first.send(listOf(statusOf("trip", 10L, outcome = done), statusOf("work", 10L)))
        advanceUntilIdle()
        assertEquals(listOf(Finished, null), viewModel.markers())
        viewModel.selectSession(viewModel.sessions.first())
        first.close()
        viewModel.selectSession(work)
        advanceUntilIdle()

        second.send(listOf(statusOf("trip", 10L, outcome = done), statusOf("work", 20L, "q2")))
        advanceUntilIdle()
        assertEquals(listOf(null, Running), viewModel.markers())

        second.send(listOf(statusOf("trip", 10L, outcome = done)))
        advanceUntilIdle()
        assertEquals(listOf(Finished, Running), viewModel.markers())
    }

    @Test
    fun theStatusStreamReconnectsWithAWaitThatDoublesUntilABatchArrives() = runTest {
        api.onListSessions = { listOf(trip) }
        val broken: Flow<List<SessionStatus>> = flow {
            throw ServiceException(engineDisconnectedFailure())
        }
        val running = listOf(statusOf("trip", 20L, activeMessageId = "q1"))
        val streams =
            ArrayDeque(
                listOf(broken, broken, flowOf(running), broken, flow { awaitCancellation() })
            )
        val attempts = mutableListOf<Long>()
        api.onWatchSessionStatuses = {
            attempts += currentTime
            streams.removeFirst()
        }
        val viewModel = viewModel(agent())

        assertEquals(listOf(0L, 500L, 1_500L, 2_000L, 3_000L), attempts)
        assertEquals(listOf(Running), viewModel.markers())
    }
}
