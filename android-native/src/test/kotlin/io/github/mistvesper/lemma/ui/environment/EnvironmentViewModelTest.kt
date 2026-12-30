package io.github.mistvesper.lemma.ui.environment

import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.FakeLemmaApi.Call
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.fieldFailure
import io.github.mistvesper.lemma.client.sampleEnvironment
import io.github.mistvesper.lemma.client.violation
import io.github.mistvesper.lemma.core.EnvVar
import io.github.mistvesper.lemma.core.Environment
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.FieldRule
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.i18n.failureText
import io.github.mistvesper.lemma.ui.components.SaveStatus
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlin.test.assertTrue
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
class EnvironmentViewModelTest {

    private val stored =
        sampleEnvironment(listOf("/opt/bin", "/usr/games"), listOf(EnvVar("TOKEN", "a")))
    private val api = FakeLemmaApi().apply { onGetEnvironment = { stored } }

    @BeforeTest
    fun setUp() {
        Dispatchers.setMain(StandardTestDispatcher())
    }

    @AfterTest
    fun tearDown() {
        Dispatchers.resetMain()
    }

    private fun TestScope.loaded() = EnvironmentViewModel(api).also { advanceUntilIdle() }

    private fun updates() = api.calls.filter { it.name == "updateEnvironment" }

    @Test
    fun aFailedLoadShowsItsReasonAndRetriesOnRequest() = runTest {
        api.onGetEnvironment = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = EnvironmentViewModel(api)
        assertEquals(EnvironmentState.Loading, viewModel.state)
        advanceUntilIdle()
        assertEquals(
            EnvironmentState.Error(failureNotice(engineDisconnectedFailure())),
            viewModel.state,
        )
        assertFalse(viewModel.dirty)

        api.onGetEnvironment = { stored }
        viewModel.retry()
        advanceUntilIdle()
        viewModel.retry()
        advanceUntilIdle()

        assertEquals(stored, assertIs<EnvironmentState.Ready>(viewModel.state).saved)
        assertEquals(stored.extraPath, viewModel.draft.paths.map { it.path })
        assertEquals(stored.variables, viewModel.draft.variables.map { EnvVar(it.key, it.value) })
        assertEquals(2, api.calls.count { it.name == "getEnvironment" })
    }

    @Test
    fun editsBeforeTheEnvironmentLoadsAreIgnored() = runTest {
        val answer = CompletableDeferred<Environment>()
        api.onGetEnvironment = { answer.await() }
        val viewModel = EnvironmentViewModel(api)
        fun editEverything() {
            viewModel.selectShell("sh")
            viewModel.addPath()
            viewModel.changePath(1, "/a")
            viewModel.removePath(1)
            viewModel.addVariable()
            viewModel.changeVariableKey(1, "A")
            viewModel.changeVariableValue(1, "a")
            viewModel.removeVariable(1)
            viewModel.autoSave.commit()
            viewModel.autoSave.discard()
        }

        editEverything()
        advanceUntilIdle()
        assertEquals(EnvironmentState.Loading, viewModel.state)
        answer.completeExceptionally(ServiceException(engineDisconnectedFailure()))
        advanceUntilIdle()
        editEverything()
        advanceUntilIdle()
        assertIs<EnvironmentState.Error>(viewModel.state)
        assertFalse(viewModel.autoSave.hasUnsaved)
        assertEquals(emptyList(), updates())

        api.onGetEnvironment = { stored }
        viewModel.retry()
        advanceUntilIdle()
        assertFalse(viewModel.dirty)
        assertEquals(stored.shell, viewModel.draft.shell)
        assertEquals(stored.extraPath, viewModel.draft.paths.map { it.path })
    }

    @Test
    fun aSaveSendsEveryFilledRowInOrderAndKeepsTheRowsItNormalizes() = runTest {
        api.onUpdateEnvironment = { shell, extraPath, variables ->
            sampleEnvironment(extraPath.map { it.trim() }, variables.trimmed(), shell)
        }
        val viewModel = loaded()

        viewModel.addPath()
        viewModel.addPath()
        val added = viewModel.draft.paths.last().id
        viewModel.changePath(added, " /new ")
        viewModel.addVariable()
        viewModel.changeVariableKey(viewModel.draft.variables.last().id, " HOST ")
        viewModel.changeVariableValue(viewModel.draft.variables.last().id, " b ")
        assertTrue(viewModel.dirty)
        viewModel.autoSave.commit()
        advanceUntilIdle()

        assertEquals(
            listOf(
                Call(
                    "updateEnvironment",
                    null,
                    stored.extraPath + " /new ",
                    stored.variables + EnvVar(" HOST ", " b "),
                )
            ),
            updates(),
        )
        assertEquals(stored.extraPath + "" + "/new", viewModel.draft.paths.map { it.path })
        assertEquals(added, viewModel.draft.paths.last().id)
        assertEquals("HOST" to " b ", viewModel.draft.variables.last().let { it.key to it.value })
        assertFalse(viewModel.dirty)
    }

    @Test
    fun removingARowSavesAtOnce() = runTest {
        api.onUpdateEnvironment = { shell, extraPath, variables ->
            sampleEnvironment(extraPath, variables, shell)
        }
        val viewModel = loaded()

        viewModel.removePath(viewModel.draft.paths.first().id)
        viewModel.removeVariable(viewModel.draft.variables.first().id)
        advanceUntilIdle()

        val expected = Call("updateEnvironment", null, listOf("/usr/games"), emptyList<EnvVar>())
        assertEquals(expected, updates().last())
        assertFalse(viewModel.autoSave.hasUnsaved)
    }

    @Test
    fun whatIsTypedWhileASaveRunsStays() = runTest {
        val answer = CompletableDeferred<Environment>()
        api.onUpdateEnvironment = { _, _, _ -> answer.await() }
        val viewModel = loaded()
        val id = viewModel.draft.paths.first().id
        viewModel.changePath(id, "/a ")
        viewModel.autoSave.commit()
        advanceUntilIdle()

        viewModel.changePath(id, "/a/b")
        answer.complete(sampleEnvironment(listOf("/a", "/usr/games"), stored.variables))
        advanceUntilIdle()

        assertEquals(listOf("/a/b", "/usr/games"), viewModel.draft.paths.map { it.path })
        assertTrue(viewModel.dirty)
    }

    @Test
    fun aStoredRowThatWasEmptiedIsSent() = runTest {
        val required = violation(Field.EnvironmentPath(0), FieldRule.REQUIRED)
        api.onUpdateEnvironment = { _, _, _ ->
            throw ServiceException(fieldFailure(listOf(required)))
        }
        val viewModel = loaded()

        viewModel.changePath(viewModel.draft.paths.first().id, "")
        viewModel.autoSave.commit()
        advanceUntilIdle()

        assertEquals(listOf("", "/usr/games"), updates().single().args[1])
        assertEquals(
            failureText(fieldFailure(listOf(required))),
            viewModel.draft.paths.first().error,
        )
    }

    @Test
    fun blankAndUnchangedRowsSendNothing() = runTest {
        val viewModel = loaded()

        viewModel.addPath()
        viewModel.addVariable()
        viewModel.autoSave.commit()
        viewModel.removePath(viewModel.draft.paths.last().id)
        advanceUntilIdle()

        assertEquals(emptyList(), updates())
        assertFalse(viewModel.autoSave.hasUnsaved)
    }

    @Test
    fun violationsStayWithTheirRowsUntilThoseAreEdited() = runTest {
        val path = violation(Field.EnvironmentPath(2), FieldRule.MALFORMED)
        val key = violation(Field.EnvironmentVariableKey(1), FieldRule.TAKEN)
        val value = violation(Field.EnvironmentVariableValue(1), FieldRule.MALFORMED)
        val unknown = violation(Field.EnvironmentPath(9), FieldRule.REQUIRED)
        val refused = fieldFailure(listOf(path, key, value, unknown), "4 rows")
        api.onUpdateEnvironment = { _, _, _ -> throw ServiceException(refused) }
        val viewModel = loaded()
        viewModel.addPath()
        viewModel.addPath()
        viewModel.changePath(viewModel.draft.paths.last().id, "/bad")
        viewModel.addVariable()
        viewModel.changeVariableKey(viewModel.draft.variables.last().id, "TOKEN")

        viewModel.autoSave.commit()
        advanceUntilIdle()

        assertEquals(
            listOf(null, null, null, failureText(fieldFailure(listOf(path)))),
            viewModel.draft.paths.map { it.error },
        )
        assertEquals(
            listOf(null, failureText(fieldFailure(listOf(key)))),
            viewModel.draft.variables.map { it.keyError },
        )
        assertEquals(
            listOf(null, failureText(fieldFailure(listOf(value)))),
            viewModel.draft.variables.map { it.valueError },
        )
        assertEquals(
            SaveStatus.Failed(mapOf("environment" to refused)),
            viewModel.autoSave.queue.status,
        )
        assertEquals(listOf("TOKEN", "TOKEN"), viewModel.draft.variables.map { it.key })
        assertTrue(viewModel.dirty)

        viewModel.removePath(viewModel.draft.paths.first().id)
        assertEquals(failureText(fieldFailure(listOf(path))), viewModel.draft.paths.last().error)
        viewModel.changePath(viewModel.draft.paths.last().id, "/games")
        viewModel.changeVariableKey(viewModel.draft.variables.last().id, "HOST")
        viewModel.changeVariableValue(viewModel.draft.variables.last().id, "b")
        assertNull(viewModel.draft.paths.last().error)
        assertNull(viewModel.draft.variables.last().keyError)
        assertNull(viewModel.draft.variables.last().valueError)
    }

    @Test
    fun aRefusedFormIsSentAgainOnlyOnceItIsEditedOrLeft() = runTest {
        api.onUpdateEnvironment = { _, _, _ -> throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = loaded()
        val id = viewModel.draft.paths.first().id
        viewModel.changePath(id, "/changed")
        viewModel.autoSave.commit()
        advanceUntilIdle()

        viewModel.autoSave.commit()
        advanceUntilIdle()
        assertEquals(1, updates().size)

        viewModel.changePath(id, "/again")
        viewModel.autoSave.commit()
        advanceUntilIdle()
        assertEquals(2, updates().size)

        assertFalse(viewModel.autoSave.flush())
        assertEquals(3, updates().size)
    }

    @Test
    fun aFailedSaveKeepsTheEditsUntilTheyAreDiscarded() = runTest {
        api.onUpdateEnvironment = { _, _, _ -> throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = loaded()
        viewModel.changePath(viewModel.draft.paths.first().id, "/changed")

        viewModel.autoSave.commit()
        advanceUntilIdle()
        assertEquals(
            SaveStatus.Failed(mapOf("environment" to engineDisconnectedFailure())),
            viewModel.autoSave.queue.status,
        )
        assertEquals("/changed", viewModel.draft.paths.first().path)

        viewModel.autoSave.discard()
        advanceUntilIdle()
        assertEquals(SaveStatus.Idle, viewModel.autoSave.queue.status)
        assertEquals(stored.extraPath, viewModel.draft.paths.map { it.path })
        assertFalse(viewModel.dirty)
    }

    @Test
    fun aRefusedShellShowsItsReasonUntilAnotherOneIsChosen() = runTest {
        val shell = violation(Field.EnvironmentShell, FieldRule.MALFORMED)
        val refused = fieldFailure(listOf(shell))
        api.onUpdateEnvironment = { _, _, _ -> throw ServiceException(refused) }
        val viewModel = loaded()

        viewModel.selectShell("sh")
        advanceUntilIdle()

        assertEquals(
            Call("updateEnvironment", "sh", stored.extraPath, stored.variables),
            updates().single(),
        )
        assertEquals(failureText(refused), viewModel.draft.shellError)

        viewModel.selectShell(null)
        assertNull(viewModel.draft.shellError)
        assertFalse(viewModel.dirty)
    }
}

/** The form of the loaded page. */
private val EnvironmentViewModel.draft: EnvironmentDraft
    get() = assertIs<EnvironmentState.Ready>(state).draft

/** These variables with trimmed names, as the engine stores them. */
private fun List<EnvVar>.trimmed() = map { it.copy(key = it.key.trim()) }
