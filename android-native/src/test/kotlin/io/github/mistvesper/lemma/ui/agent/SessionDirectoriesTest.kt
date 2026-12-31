package io.github.mistvesper.lemma.ui.agent

import androidx.lifecycle.SavedStateHandle
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.FakeLemmaApi.Call
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.answeredFailure
import io.github.mistvesper.lemma.client.fieldFailure
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.client.sampleSession
import io.github.mistvesper.lemma.client.sampleWorkspace
import io.github.mistvesper.lemma.client.violation
import io.github.mistvesper.lemma.core.DirectoryEntry
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.FieldRule
import io.github.mistvesper.lemma.core.ListDirectoriesReply
import io.github.mistvesper.lemma.core.Workspace
import io.github.mistvesper.lemma.data.SettingsRepository
import io.github.mistvesper.lemma.data.inMemoryPreferences
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.i18n.fieldText
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain

@OptIn(ExperimentalCoroutinesApi::class)
class SessionDirectoriesTest {

    private val dispatcher = StandardTestDispatcher()
    private val api =
        FakeLemmaApi().apply { onListProviders = { listOf(sampleProvider("openai", "gpt-4o")) } }
    private val trip = sampleSession("trip", "Trip", directories = listOf("/a", "/b"))
    private val forbidden = answeredFailure(FailureReason.DataDirForbidden, "/data")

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
                settings = SettingsRepository(inMemoryPreferences()),
                savedState = state,
                defaultDispatcher = dispatcher,
            )
            .also {
                it.loadProviders()
                advanceUntilIdle()
            }

    private fun TestScope.send(viewModel: AgentViewModel, text: String) {
        viewModel.changeInput(text)
        viewModel.send(api::createSession)
        advanceUntilIdle()
    }

    private fun directoryCalls() =
        api.calls.filter { it.name == "createSession" || it.name == "setSessionDirectories" }

    private fun known(vararg paths: String) = BoundDirectories.Known(paths.toList())

    @Test
    fun theDirectoriesPickedForANewSessionAreUsedOnceItIsCreated() = runTest {
        val viewModel = viewModel()
        val directories = viewModel.directories
        assertEquals(known(), directories.bound)

        directories.add("/a")
        directories.add("/b")
        directories.add("/a")
        directories.remove("/b")
        directories.add("/c")
        assertEquals(known("/a", "/c"), directories.bound)
        send(viewModel, "Hello")

        assertEquals(listOf(Call("createSession", listOf("/a", "/c"))), directoryCalls())
        assertEquals(known("/a", "/c"), directories.bound)
        viewModel.newSession()
        assertEquals(known(), directories.bound)
    }

    @Test
    fun pickedDirectoriesOutliveARefusedCreationAndTheProcess() = runTest {
        api.onCreateSession = { _, _ -> throw ServiceException(forbidden) }
        val state = SavedStateHandle()
        val viewModel = viewModel(state)
        viewModel.directories.add("/data")

        send(viewModel, "Hello")

        assertEquals(failureNotice(forbidden), viewModel.error)
        assertEquals("Hello", viewModel.input)
        assertEquals(known("/data"), viewModel.directories.bound)
        val restored = viewModel(state).directories
        assertEquals(known("/data"), restored.bound)
        restored.clear()
        assertEquals(known(), restored.bound)
    }

    @Test
    fun changesOfAnOpenSessionEachStartFromTheOneBefore() = runTest {
        val first = CompletableDeferred<Unit>()
        api.onSetSessionDirectories = { id, directories ->
            first.await()
            sampleSession(id, directories = directories)
        }
        val viewModel = viewModel()
        viewModel.selectSession(trip)
        advanceUntilIdle()

        assertEquals(DirectoryChangeResult.Queued, viewModel.directories.remove("/a"))
        assertEquals(DirectoryChangeResult.Queued, viewModel.directories.add("/c"))
        advanceUntilIdle()
        assertEquals(known("/a", "/b"), viewModel.directories.bound)
        first.complete(Unit)
        advanceUntilIdle()

        assertEquals(
            listOf(
                Call("setSessionDirectories", "trip", listOf("/b")),
                Call("setSessionDirectories", "trip", listOf("/b", "/c")),
            ),
            directoryCalls(),
        )
        assertEquals(known("/b", "/c"), viewModel.directories.bound)
    }

    @Test
    fun aRefusedChangeKeepsTheDirectoriesAndShowsWhy() = runTest {
        val viewModel = viewModel()
        viewModel.selectSession(trip)
        advanceUntilIdle()

        for (refused in listOf(forbidden, answeredFailure(FailureReason.SessionBusy))) {
            api.onSetSessionDirectories = { _, _ -> throw ServiceException(refused) }
            viewModel.directories.add("/data")
            advanceUntilIdle()

            assertEquals(failureNotice(refused), viewModel.error)
            assertEquals(known("/a", "/b"), viewModel.directories.bound)
        }
    }

    @Test
    fun aRestoredSessionLearnsItsDirectoriesFromTheSessionList() = runTest {
        val state = SavedStateHandle()
        viewModel(state).selectSession(trip)
        advanceUntilIdle()
        val viewModel = viewModel(state)

        assertEquals(DirectoryChangeResult.RejectedUnknown, viewModel.directories.add("/c"))
        advanceUntilIdle()
        assertEquals(BoundDirectories.Unknown, viewModel.directories.bound)
        assertEquals(emptyList(), directoryCalls())

        viewModel.followListed(listOf(sampleSession("work", directories = listOf("/w")), trip))
        assertEquals(known("/a", "/b"), viewModel.directories.bound)
        viewModel.followListed(listOf(trip.copy(directories = listOf("/b"))))
        assertEquals(known("/b"), viewModel.directories.bound)
    }

    @Test
    fun onlyTheLatestPlaceShowsAndAFailedOneKeepsTheListBefore() = runTest {
        val home = placeOf("/home", parent = "/", "notes")
        val slow = CompletableDeferred<ListDirectoriesReply>()
        api.onListDirectories = { path -> if (path == null) slow.await() else home }
        val viewModel = viewModel()
        val directories = viewModel.directories

        directories.browse(null)
        advanceUntilIdle()
        directories.browse("/home")
        slow.complete(placeOf("/", parent = null))
        advanceUntilIdle()
        assertEquals(home, directories.listing)

        api.onListDirectories = { throw ServiceException(forbidden) }
        directories.browse("/data")
        advanceUntilIdle()
        assertEquals(home, directories.listing)
        assertEquals(failureNotice(forbidden), viewModel.error)
    }

    @Test
    fun aCreatedWorkspaceIsListedAndAddedToTheOpenSession() = runTest {
        val stored = mutableListOf(sampleWorkspace("a"))
        api.onListWorkspaces = { stored.toList() }
        api.onCreateWorkspace = { sampleWorkspace(it).also(stored::add) }
        val viewModel = viewModel()
        viewModel.selectSession(trip)
        viewModel.directories.load()
        advanceUntilIdle()
        assertEquals(listOf(sampleWorkspace("a")), viewModel.directories.workspaces)

        viewModel.directories.newWorkspaceName = "b"
        viewModel.directories.createWorkspace()
        viewModel.directories.createWorkspace()
        advanceUntilIdle()

        assertEquals(1, api.calls.count { it == Call("createWorkspace", "b") })
        assertEquals(stored.toList(), viewModel.directories.workspaces)
        assertEquals("", viewModel.directories.newWorkspaceName)
        assertEquals(
            known("/a", "/b", sampleWorkspace("b").path),
            viewModel.directories.bound,
        )
    }

    @Test
    fun aRefusedWorkspaceKeepsItsNameAndTellsNameViolationsApart() = runTest {
        val taken = fieldFailure(listOf(violation(Field.WorkspaceName, FieldRule.TAKEN)))
        val broken = answeredFailure(FailureReason.Internal, "disk full")
        val viewModel = viewModel()
        val directories = viewModel.directories
        directories.newWorkspaceName = "b"

        api.onCreateWorkspace = { throw ServiceException(taken) }
        directories.createWorkspace()
        advanceUntilIdle()
        assertEquals(fieldText(taken, Field.WorkspaceName), directories.newWorkspaceError)
        assertNull(viewModel.error)

        api.onCreateWorkspace = { throw ServiceException(broken) }
        directories.createWorkspace()
        advanceUntilIdle()
        assertNull(directories.newWorkspaceError)
        assertEquals(failureNotice(broken), viewModel.error)
        assertEquals("b", directories.newWorkspaceName)
        assertEquals(known(), directories.bound)
    }

    @Test
    fun onlyADeletedWorkspaceLeavesThePickedDirectories() = runTest {
        val inUse = answeredFailure(FailureReason.WorkspaceInUse)
        val workspace: Workspace = sampleWorkspace("a")
        val viewModel = viewModel()
        val directories = viewModel.directories
        directories.add("/home")
        directories.add(workspace.path)

        api.onListWorkspaces = { listOf(workspace) }
        api.onDeleteWorkspace = { throw ServiceException(inUse) }
        directories.deleteWorkspace(workspace)
        advanceUntilIdle()
        assertEquals(failureNotice(inUse), viewModel.error)
        assertEquals(listOf(workspace), directories.workspaces)
        assertEquals(known("/home", workspace.path), directories.bound)

        api.onListWorkspaces = { emptyList() }
        api.onDeleteWorkspace = {}
        directories.deleteWorkspace(workspace)
        advanceUntilIdle()
        assertEquals(Call("deleteWorkspace", "a"), api.calls.last { it.name == "deleteWorkspace" })
        assertEquals(emptyList(), directories.workspaces)
        assertEquals(known("/home"), directories.bound)
    }

    @Test
    fun aDirectoryIsNamedAfterItsLastComponent() {
        assertEquals(
            listOf("notes", "home", "/"),
            listOf("/home/me/notes", "/home", "/").map(::directoryName),
        )
    }
}

/** The place [path] below [parent] holding the directories [names]. */
internal fun placeOf(path: String, parent: String?, vararg names: String): ListDirectoriesReply =
    ListDirectoriesReply(
        current = path,
        parent = parent,
        entries = names.map { DirectoryEntry(name = it, path = "${path.trimEnd('/')}/$it") },
    )
