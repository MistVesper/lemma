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
import io.github.mistvesper.lemma.client.sampleTextDelta
import io.github.mistvesper.lemma.client.sampleTurnAborted
import io.github.mistvesper.lemma.client.sampleTurnDone
import io.github.mistvesper.lemma.client.sampleTurnError
import io.github.mistvesper.lemma.client.sampleTurnStarted
import io.github.mistvesper.lemma.client.sampleWatchFrame
import io.github.mistvesper.lemma.client.violation
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.FieldRule
import io.github.mistvesper.lemma.core.MessageRole
import io.github.mistvesper.lemma.core.Session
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
import kotlinx.coroutines.flow.Flow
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
    private val trip = sampleSession("trip", "Trip")
    private val work = sampleSession("work", "Work")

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
            resumeBackoffMillis = 1L,
            commitIntervalMillis = 0L,
        )

    private fun TestScope.viewModel(agent: AgentViewModel) =
        SessionListViewModel(api, agent, statusRetryDelayMillis = 1L).also {
            agent.loadProviders()
            advanceUntilIdle()
        }

    private fun TestScope.open(agent: AgentViewModel, session: Session) {
        agent.selectSession(session)
        advanceUntilIdle()
    }

    @Test
    fun sessionsLoadWhenTheViewModelStartsAndRecoverFromError() = runTest {
        api.onListSessions = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = SessionListViewModel(api, agent(), statusRetryDelayMillis = 1L)
        assertEquals(SessionListState.Loading, viewModel.state)
        advanceUntilIdle()
        assertEquals(
            SessionListState.Error(failureNotice(engineDisconnectedFailure())),
            viewModel.state,
        )
        assertEquals(emptyList(), viewModel.sessions)

        api.onListSessions = { listOf(trip) }
        viewModel.refreshSessions()
        advanceUntilIdle()
        assertEquals(SessionListState.Ready(listOf(trip)), viewModel.state)

        api.onListSessions = { listOf(work, trip) }
        viewModel.refreshSessions()
        advanceUntilIdle()
        assertEquals(listOf(work, trip), viewModel.sessions)
    }

    @Test
    fun renamingTrimsTheTitleAndKeepsTheDialogOpenOnAViolation() = runTest {
        api.onListSessions = { listOf(trip, work) }
        val agent = agent()
        val viewModel = viewModel(agent)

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

        val violation =
            fieldFailure(
                listOf(
                    violation(
                        Field.SessionTitle,
                        FieldRule.REQUIRED,
                    )
                )
            )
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
        val agent = agent()
        val viewModel = viewModel(agent)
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
        open(agent, trip)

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

    private fun TestScope.send(agent: AgentViewModel, viewModel: SessionListViewModel) {
        agent.changeInput("Hello")
        agent.send(viewModel::createSession)
        advanceUntilIdle()
    }

    private fun runningStatusThenFailure(id: String): Flow<List<SessionStatus>> = flow {
        emit(
            listOf(
                SessionStatus(
                    sessionId = id,
                    activeMessageId = "q1",
                    lastOutcome = null,
                    updatedAt = 0L,
                )
            )
        )
        throw ServiceException(engineDisconnectedFailure())
    }

    @Test
    fun runningMarkersComeFromEachLoadAndTheTurnsInBetween() = runTest {
        api.onListSessions = { listOf(trip.copy(activeMessageId = "q1"), work) }
        api.onWatchSession = { _, _, _ -> flow { awaitCancellation() } }
        val agent = agent()
        val viewModel = viewModel(agent)
        assertEquals(Running, viewModel.markerOf(trip))
        assertNull(viewModel.markerOf(work))

        viewModel.selectSession(work)
        advanceUntilIdle()
        send(agent, viewModel)
        assertEquals(Running, viewModel.markerOf(work))

        viewModel.selectSession(trip)
        advanceUntilIdle()
        assertEquals(Running, viewModel.markerOf(work))

        api.onListSessions = { listOf(trip, work) }
        viewModel.refreshSessions()
        advanceUntilIdle()
        assertNull(viewModel.markerOf(trip))
        assertNull(viewModel.markerOf(work))
    }

    @Test
    fun aFinishedTurnIsMarkedUntilOpenedUnlessItsSessionIsViewed() = runTest {
        api.onListSessions = { listOf(trip, work) }
        val agent = agent()
        val viewModel = viewModel(agent)
        viewModel.selectSession(trip)
        advanceUntilIdle()

        send(agent, viewModel)
        assertNull(viewModel.markerOf(trip))

        api.onWatchSession = { _, _, _ ->
            flow {
                emit(
                    sampleWatchFrame(
                        sampleTurnStarted(1, "q2", content = "Hello"),
                        sampleTurnDone(2),
                    )
                )
                agent.selectSession(work)
            }
        }
        send(agent, viewModel)
        assertEquals(Finished, viewModel.markerOf(trip))

        viewModel.selectSession(trip)
        advanceUntilIdle()
        assertNull(viewModel.markerOf(trip))

        api.onWatchSession = { _, _, _ ->
            flow {
                emit(
                    sampleWatchFrame(
                        sampleTurnStarted(1, "q3", content = "Hello"),
                        sampleTurnDone(2),
                    )
                )
                agent.newSession()
            }
        }
        send(agent, viewModel)
        assertEquals(Finished, viewModel.markerOf(trip))
    }

    @Test
    fun aFailedTurnIsMarkedUntilOpenedOrALaterTurnSucceeds() = runTest {
        api.onListSessions = { listOf(trip, work) }
        val agent = agent()
        val viewModel = viewModel(agent)
        viewModel.selectSession(trip)
        advanceUntilIdle()

        api.onWatchSession = { _, _, _ ->
            flowOf(
                sampleWatchFrame(
                    sampleTurnStarted(1, "q1", content = "Hello"),
                    sampleTurnError(2, failure(FailureReason.Internal, "boom")),
                )
            )
        }
        send(agent, viewModel)
        assertEquals(Failed, viewModel.markerOf(trip))

        api.onWatchSession = { _, _, _ ->
            flowOf(
                sampleWatchFrame(
                    sampleTurnStarted(1, "q2", content = "Hello"),
                    sampleTextDelta(2, 0, "Hi"),
                    sampleTurnDone(3),
                )
            )
        }
        send(agent, viewModel)
        assertNull(viewModel.markerOf(trip))

        api.onSendInput = { throw ServiceException(engineDisconnectedFailure()) }
        send(agent, viewModel)
        assertEquals(Failed, viewModel.markerOf(trip))

        viewModel.selectSession(trip)
        assertNull(viewModel.markerOf(trip))
    }

    @Test
    fun anAbortedTurnOnlyEndsTheRunningMarker() = runTest {
        api.onListSessions = { listOf(trip, work) }
        api.onWatchSession = { _, _, _ ->
            flowOf(
                sampleWatchFrame(
                    sampleTurnStarted(1, "q1", content = "Hello"),
                    sampleTurnAborted(2),
                )
            )
        }
        val agent = agent()
        val viewModel = viewModel(agent)
        viewModel.selectSession(trip)
        advanceUntilIdle()

        send(agent, viewModel)

        assertNull(viewModel.markerOf(trip))
    }

    @Test
    fun statusStreamUpdatesMarkersAndRetriesAfterAFailure() = runTest {
        api.onListSessions = { listOf(trip, work) }
        var attempts = 0
        api.onWatchSessionStatuses = {
            attempts++
            if (attempts == 1) {
                flow { throw ServiceException(engineDisconnectedFailure()) }
            } else {
                flowOf(
                    emptyList<SessionStatus>(),
                    listOf(
                        SessionStatus(
                            sessionId = "trip",
                            activeMessageId = "q1",
                            lastOutcome = null,
                            updatedAt = 1_000L,
                        )
                    ),
                    listOf(
                        SessionStatus(
                            sessionId = "trip",
                            activeMessageId = null,
                            lastOutcome = TurnOutcome.Done,
                            updatedAt = 0L,
                        ),
                        SessionStatus(
                            sessionId = "work",
                            activeMessageId = null,
                            lastOutcome =
                                TurnOutcome.Error(failure(FailureReason.Internal, "boom")),
                            updatedAt = 0L,
                        ),
                        SessionStatus(
                            sessionId = "other",
                            activeMessageId = null,
                            lastOutcome = TurnOutcome.Aborted,
                            updatedAt = 0L,
                        ),
                        SessionStatus(
                            sessionId = "empty-outcome",
                            activeMessageId = null,
                            lastOutcome = null,
                            updatedAt = 0L,
                        ),
                        SessionStatus(
                            sessionId = "no-outcome",
                            activeMessageId = null,
                            lastOutcome = null,
                            updatedAt = 0L,
                        ),
                    ),
                )
            }
        }
        val agent = agent()
        val pendingSessions = kotlinx.coroutines.CompletableDeferred<List<Session>>()
        api.onListSessions = { pendingSessions.await() }
        val viewModel = SessionListViewModel(api, agent, statusRetryDelayMillis = 1L)
        assertEquals(emptyList(), viewModel.sessions)
        agent.selectSession(sampleSession("open-done", "Open"))
        advanceUntilIdle()
        pendingSessions.complete(listOf(trip, work, sampleSession("open-done", "Open")))
        advanceUntilIdle()

        assertEquals(2, attempts)
        assertEquals(Finished, viewModel.markerOf(trip))
        assertEquals(Failed, viewModel.markerOf(work))
        assertNull(viewModel.markerOf(sampleSession("open-done", "Open")))
        assertEquals(0L, viewModel.sessions.first { it.id == "trip" }.updatedAt)
    }

    @Test
    fun statusStreamUpdatesReadyListAndIgnoresOpenSessionDoneMarker() = runTest {
        val openSession = sampleSession("open", "Open")
        api.onListSessions = { listOf(trip, work, openSession) }
        val statusChannel =
            kotlinx.coroutines.channels.Channel<List<SessionStatus>>(
                kotlinx.coroutines.channels.Channel.UNLIMITED
            )
        api.onWatchSessionStatuses = {
            kotlinx.coroutines.flow.flow { for (item in statusChannel) emit(item) }
        }
        val agent = agent()
        val viewModel = viewModel(agent)

        statusChannel.send(
            listOf(
                SessionStatus(
                    sessionId = "trip",
                    activeMessageId = null,
                    lastOutcome = TurnOutcome.Done,
                    updatedAt = 0L,
                )
            )
        )
        advanceUntilIdle()
        assertEquals(Finished, viewModel.markerOf(trip))

        open(agent, openSession)

        statusChannel.send(
            listOf(
                SessionStatus(
                    sessionId = "trip",
                    activeMessageId = "q1",
                    lastOutcome = null,
                    updatedAt = 1_000L,
                ),
                SessionStatus(
                    sessionId = "open",
                    activeMessageId = null,
                    lastOutcome = TurnOutcome.Done,
                    updatedAt = 0L,
                ),
            )
        )
        statusChannel.close()
        advanceUntilIdle()

        assertEquals(Running, viewModel.markerOf(trip))
        assertNull(viewModel.markerOf(work))
        assertNull(viewModel.markerOf(openSession))
        assertEquals(
            1_000L,
            viewModel.sessions.first { it.id == "trip" }.updatedAt,
        )
    }

    @Test
    fun statusStreamRetriesWithAWaitThatDoublesUntilAFrameArrives() = runTest {
        api.onListSessions = { listOf(trip) }
        val streams: List<Flow<List<SessionStatus>>> =
            listOf(
                flow { throw ServiceException(engineDisconnectedFailure()) },
                flow { throw ServiceException(engineDisconnectedFailure()) },
                runningStatusThenFailure("trip"),
                flow { throw ServiceException(engineDisconnectedFailure()) },
                flowOf(emptyList<SessionStatus>()),
            )
        var attempts = 0
        api.onWatchSessionStatuses = { streams[attempts++] }
        val viewModel = SessionListViewModel(api, agent(), statusRetryDelayMillis = 100L)
        advanceUntilIdle()

        assertEquals(5, attempts)
        assertEquals(Running, viewModel.markerOf(trip))
        assertEquals(600, currentTime)
    }
}
