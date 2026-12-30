package io.github.mistvesper.lemma.ui.session

import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModelStore
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.FakeLemmaApi.Call
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.ended
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.failure
import io.github.mistvesper.lemma.client.fieldFailure
import io.github.mistvesper.lemma.client.notFoundFailure
import io.github.mistvesper.lemma.client.sampleMessage
import io.github.mistvesper.lemma.client.sampleMessageTree
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.client.sampleSession
import io.github.mistvesper.lemma.client.sampleSessionListFrame
import io.github.mistvesper.lemma.client.violation
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.FieldRule
import io.github.mistvesper.lemma.core.MessageRole
import io.github.mistvesper.lemma.core.Session
import io.github.mistvesper.lemma.core.SessionControl
import io.github.mistvesper.lemma.core.SessionListFrame
import io.github.mistvesper.lemma.core.TurnOutcome
import io.github.mistvesper.lemma.data.SettingsRepository
import io.github.mistvesper.lemma.data.inMemoryPreferences
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.i18n.failureText
import io.github.mistvesper.lemma.surface.ComposerControl
import io.github.mistvesper.lemma.surface.ListedSession
import io.github.mistvesper.lemma.surface.SessionMarker.FAILED
import io.github.mistvesper.lemma.surface.SessionMarker.FINISHED
import io.github.mistvesper.lemma.surface.SessionMarker.RUNNING
import io.github.mistvesper.lemma.ui.agent.AgentViewModel
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlinx.coroutines.CompletableDeferred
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
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain

@OptIn(ExperimentalCoroutinesApi::class)
class SessionListViewModelTest {

    private val dispatcher = StandardTestDispatcher()
    private val openai = sampleProvider("openai", "gpt-4o", "gpt-4o-mini")
    private val api = FakeLemmaApi().apply { onListProviders = { listOf(openai) } }
    private val settings = SettingsRepository(inMemoryPreferences())
    private val trip = sampleSession("trip", "Trip", updatedAt = 20L)
    private val work = sampleSession("work", "Work", updatedAt = 10L)
    private val boom = TurnOutcome.Error(failure(FailureReason.Internal, "boom"))
    private val broken: Flow<SessionListFrame> = flow {
        throw ServiceException(engineDisconnectedFailure())
    }
    private val store = ViewModelStore()

    @BeforeTest
    fun setUp() {
        Dispatchers.setMain(dispatcher)
    }

    @AfterTest
    fun tearDown() {
        store.clear()
        Dispatchers.resetMain()
    }

    private fun agent() =
        AgentViewModel(
                api = api,
                settings = settings,
                savedState = SavedStateHandle(),
                defaultDispatcher = dispatcher,
            )
            .also { store.put("agent", it) }

    private fun TestScope.viewModel(agent: AgentViewModel, vararg listed: Session) =
        SessionListViewModel(api, agent.asSessionActions()).also {
            store.put("sessions", it)
            agent.loadProviders()
            list(*listed, reset = true)
        }

    /** Delivers a frame with the changed [sessions] and the [deleted] ones. */
    private fun TestScope.list(
        vararg sessions: Session,
        reset: Boolean = false,
        deleted: List<String> = emptyList(),
    ) {
        api.sessionFrames.trySend(
            sampleSessionListFrame(*sessions, reset = reset, deleted = deleted)
        )
        advanceUntilIdle()
    }

    private fun SessionListViewModel.markers() = sessions.map { it.session.id to it.marker }

    private fun SessionListViewModel.titles() = sessions.map { it.session.title }

    private fun calls(vararg names: String) = api.calls.filter { it.name in names }

    @Test
    fun theFirstFrameListsTheSessionsAndLaterFramesChangeThem() = runTest {
        val viewModel = SessionListViewModel(api, agent().asSessionActions())
        assertEquals(SessionListState.Loading, viewModel.state)
        assertEquals(emptyList(), viewModel.sessions)

        list(work.copy(activeMessageId = "q1"), trip, reset = true)
        assertEquals(
            SessionListState.Ready(
                listOf(
                    ListedSession(trip, null),
                    ListedSession(work.copy(activeMessageId = "q1"), RUNNING),
                )
            ),
            viewModel.state,
        )

        list(sampleSession("new", "New", updatedAt = 30L), deleted = listOf("trip"))
        assertEquals(listOf("New", "Work"), viewModel.titles())
    }

    @Test
    fun aListThatCannotLoadShowsWhyAndRetryListsAtOnce() = runTest {
        api.onWatchSessions = { broken }
        val viewModel = SessionListViewModel(api, agent().asSessionActions())
        runCurrent()
        val disconnected = failureNotice(engineDisconnectedFailure())
        assertEquals(SessionListState.Error(disconnected), viewModel.state)

        api.onWatchSessions = {
            flow {
                emit(sampleSessionListFrame(trip, reset = true))
                awaitCancellation()
            }
        }
        viewModel.retry()
        assertEquals(SessionListState.Loading, viewModel.state)
        runCurrent()
        assertEquals(0L, currentTime)
        assertEquals(listOf("Trip"), viewModel.titles())

        viewModel.retry()
        runCurrent()
        assertEquals(listOf("Trip"), viewModel.titles())
    }

    @Test
    fun aBrokenStreamReconnectsWithAWaitThatDoublesUntilAFrameArrives() = runTest {
        val running = flowOf(sampleSessionListFrame(trip.copy(activeMessageId = "q1")))
        val streams =
            ArrayDeque(listOf(broken, broken, running, broken, flow { awaitCancellation() }))
        val attempts = mutableListOf<Long>()
        api.onWatchSessions = {
            attempts += currentTime
            streams.removeFirst()
        }
        val viewModel = SessionListViewModel(api, agent().asSessionActions())
        advanceUntilIdle()

        assertEquals(listOf(0L, 500L, 1_500L, 2_000L, 3_000L), attempts)
        assertEquals(listOf("trip" to RUNNING), viewModel.markers())
    }

    @Test
    fun endedRunsMarkSessionsUntilTheyAreOpenedOrRunAgain() = runTest {
        val viewModel = viewModel(agent(), trip, work)

        list(trip.ended(TurnOutcome.Done, 40L), work.ended(boom, 30L))
        assertEquals(listOf("trip" to FINISHED, "work" to FAILED), viewModel.markers())

        viewModel.selectSession(viewModel.sessions.first().session)
        assertEquals(listOf("trip" to null, "work" to FAILED), viewModel.markers())

        list(work.copy(activeMessageId = "q2", updatedAt = 50L))
        assertEquals(listOf("work" to RUNNING, "trip" to null), viewModel.markers())

        list(work.ended(TurnOutcome.Aborted, 60L), trip.ended(boom, 70L))
        assertEquals(listOf("trip" to null, "work" to null), viewModel.markers())
    }

    @Test
    fun aRunThatEndsAfterItsSessionWasLeftIsMarked() = runTest {
        val agent = agent()
        val viewModel = viewModel(agent, trip.copy(activeMessageId = "q1"))
        viewModel.selectSession(trip)
        agent.newSession()

        list(trip.ended(TurnOutcome.Done, 40L))

        assertEquals(listOf("trip" to FINISHED), viewModel.markers())
    }

    @Test
    fun renamingTrimsTheTitleAndKeepsTheDialogOpenOnAViolation() = runTest {
        val viewModel = viewModel(agent(), trip, work)

        viewModel.renameSession("Paris")
        advanceUntilIdle()
        assertEquals(emptyList(), calls("renameSession"))

        viewModel.openRename(trip)
        viewModel.renameSession("  Paris  ")
        advanceUntilIdle()
        assertEquals(listOf(Call("renameSession", "trip", "Paris")), calls("renameSession"))
        assertNull(viewModel.renaming)

        val violation = fieldFailure(listOf(violation(Field.SessionTitle, FieldRule.REQUIRED)))
        api.onRenameSession = { _, _ -> throw ServiceException(violation) }
        viewModel.openRename(work)
        viewModel.renameSession("   ")
        advanceUntilIdle()

        assertEquals(Call("renameSession", "work", ""), calls("renameSession").last())
        val dialog = assertNotNull(viewModel.renaming)
        assertEquals(work, dialog.session)
        assertFalse(dialog.saving)
        assertEquals(failureText(violation), dialog.titleError)
        assertNull(dialog.error)
    }

    @Test
    fun aSessionNobodyControlledStaysFreeAfterItsRename() = runTest {
        val viewModel = viewModel(agent(), trip, work.copy(control = SessionControl.FREE))

        for (listed in viewModel.sessions) {
            viewModel.openRename(listed.session)
            viewModel.renameSession("Paris")
            advanceUntilIdle()
        }

        assertEquals(
            listOf(
                Call("renameSession", "trip", "Paris"),
                Call("renameSession", "work", "Paris"),
                Call("releaseControl", "work"),
            ),
            calls("renameSession", "releaseControl"),
        )
    }

    @Test
    fun aRenameTheEngineRefusedForAnotherReasonKeepsTheDialogOpenWithItsDetail() = runTest {
        val viewModel = viewModel(agent(), trip, work)
        val gone = notFoundFailure(FailureReason.SessionNotFound, "no such session")
        api.onRenameSession = { _, _ -> throw ServiceException(gone) }

        viewModel.openRename(trip)
        viewModel.renameSession("Paris")
        advanceUntilIdle()

        val dialog = assertNotNull(viewModel.renaming)
        assertEquals(trip, dialog.session)
        assertNull(dialog.titleError)
        assertEquals(failureNotice(gone), dialog.error)

        viewModel.closeRename()

        assertNull(viewModel.renaming)
    }

    @Test
    fun theOutcomeOfARenameReachesOnlyTheDialogThatStartedIt() = runTest {
        val viewModel = viewModel(agent(), trip, work)
        val gone = notFoundFailure(FailureReason.SessionNotFound)

        for (refused in listOf(false, true)) {
            api.calls.clear()
            val answered = CompletableDeferred<Unit>()
            api.onRenameSession = { id, title ->
                answered.await()
                if (refused) throw ServiceException(gone)
                sampleSession(id, title)
            }
            viewModel.openRename(trip)
            viewModel.renameSession("Paris")
            viewModel.renameSession("Paris")
            advanceUntilIdle()
            assertEquals(true, viewModel.renaming?.saving)
            assertEquals(listOf(Call("renameSession", "trip", "Paris")), calls("renameSession"))

            viewModel.closeRename()
            viewModel.openRename(work)
            val opened = assertNotNull(viewModel.renaming)
            answered.complete(Unit)
            advanceUntilIdle()

            assertEquals(opened, viewModel.renaming)
            assertEquals(RenameDialogState(opened.attemptId, work), opened)
        }
    }

    @Test
    fun aSessionDeletedElsewhereIsLeftWithItsRenameDialogAndDraft() = runTest {
        val agent = agent()
        val viewModel = viewModel(agent, trip, work)
        val frames =
            listOf(
                trip to sampleSessionListFrame(deleted = listOf("trip")),
                work to sampleSessionListFrame(reset = true),
            )

        for ((session, frame) in frames) {
            viewModel.selectSession(session)
            advanceUntilIdle()
            viewModel.openRename(session)
            agent.changeInput("typed")

            api.sessionFrames.trySend(frame)
            advanceUntilIdle()

            assertNull(agent.openSession)
            assertNull(settings.getOpenSessionId())
            assertEquals("", agent.input)
            assertNull(viewModel.renaming)
            assertEquals(emptyList(), api.draftWrites)
            assertNull(agent.error)
        }
    }

    @Test
    fun aDeletedSessionLeavesTheOpenOneAndItsRenameDialogAlone() = runTest {
        val agent = agent()
        val viewModel = viewModel(agent, trip, work)
        viewModel.selectSession(work)
        advanceUntilIdle()
        viewModel.openRename(work)

        list(deleted = listOf("trip"))

        assertEquals("work", agent.openSession?.id)
        assertEquals(work, viewModel.renaming?.session)
    }

    @Test
    fun deletingTheOpenSessionClosesIt() = runTest {
        api.onListMessages = {
            sampleMessageTree(listOf(sampleMessage("q1", MessageRole.USER)))
        }
        val agent = agent()
        val viewModel = viewModel(agent, trip, work)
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

        assertNull(agent.openSession)
        assertNull(viewModel.currentSession)
    }

    @Test
    fun rowsOfTheOpenSessionReachItsComposer() = runTest {
        val agent = agent()
        val viewModel = viewModel(agent, trip, work)
        viewModel.selectSession(trip)
        advanceUntilIdle()

        list(
            work.copy(control = SessionControl.ELSEWHERE, draft = "other"),
            trip.copy(control = SessionControl.ELSEWHERE, draft = "typed elsewhere"),
        )

        assertEquals(ComposerControl.OBSERVING, agent.control)
        assertEquals("typed elsewhere", agent.input)
    }
}

internal fun AgentViewModel.asSessionActions(): SessionAgentActions =
    object : SessionAgentActions {
        override fun openSessionId(): String? = openSession?.id

        override fun selectSession(session: Session) = this@asSessionActions.selectSession(session)

        override fun followListed(sessions: List<Session>) =
            this@asSessionActions.followListed(sessions)

        override fun closeSession(sessionId: String) = this@asSessionActions.closeSession(sessionId)

        override fun showError(notice: FailureNotice) = this@asSessionActions.showError(notice)
    }
