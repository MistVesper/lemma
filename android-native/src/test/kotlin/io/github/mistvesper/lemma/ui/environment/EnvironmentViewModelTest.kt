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
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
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

        assertEquals(EnvironmentState.Ready(stored), viewModel.state)
        assertEquals(stored.extraPath, viewModel.paths.map { it.path })
        assertEquals(stored.variables, viewModel.variables.map { EnvVar(it.key, it.value) })
        assertEquals(2, api.calls.count { it.name == "getEnvironment" })
    }

    @Test
    fun savingSendsEveryRowInOrderAndShowsTheStoredValues() = runTest {
        val normalized =
            sampleEnvironment(listOf("/usr/games", "/new"), listOf(EnvVar("HOST", " b ")))
        api.onUpdateEnvironment = { _, _, _ -> normalized }
        val viewModel = loaded()

        viewModel.removePath(viewModel.paths.first().id)
        viewModel.addPath()
        viewModel.changePath(viewModel.paths.last().id, " /new ")
        viewModel.addVariable()
        viewModel.changeVariableKey(viewModel.variables.last().id, " HOST ")
        viewModel.changeVariableValue(viewModel.variables.last().id, " b ")
        viewModel.removeVariable(viewModel.variables.first().id)
        assertTrue(viewModel.dirty)
        viewModel.save()
        advanceUntilIdle()

        assertEquals(
            listOf(
                Call(
                    "updateEnvironment",
                    null,
                    listOf("/usr/games", " /new "),
                    listOf(EnvVar(" HOST ", " b ")),
                )
            ),
            updates(),
        )
        assertEquals(EnvironmentState.Ready(normalized), viewModel.state)
        assertEquals(normalized.extraPath, viewModel.paths.map { it.path })
        assertEquals(normalized.variables, viewModel.variables.map { EnvVar(it.key, it.value) })
        assertFalse(viewModel.dirty)
        assertTrue(viewModel.justSaved)
        viewModel.dismissSaved()
        assertFalse(viewModel.justSaved)
    }

    @Test
    fun unchangedRowsAndASaveInProgressSendNothing() = runTest {
        val answer = CompletableDeferred<Environment>()
        api.onUpdateEnvironment = { _, _, _ -> answer.await() }
        val viewModel = loaded()

        viewModel.addPath()
        viewModel.removePath(viewModel.paths.last().id)
        viewModel.save()
        advanceUntilIdle()
        assertEquals(emptyList(), updates())

        viewModel.addPath()
        viewModel.save()
        advanceUntilIdle()
        viewModel.save()
        advanceUntilIdle()
        assertTrue(viewModel.saving)
        assertEquals(1, updates().size)
        answer.complete(stored)
        advanceUntilIdle()
        assertFalse(viewModel.saving)
    }

    @Test
    fun violationsStayWithTheirRowsUntilThoseAreEdited() = runTest {
        val path = violation(Field.EnvironmentPath(1), FieldRule.MALFORMED)
        val key = violation(Field.EnvironmentVariableKey(1), FieldRule.TAKEN)
        val value = violation(Field.EnvironmentVariableValue(1), FieldRule.MALFORMED)
        val unknown = violation(Field.EnvironmentPath(9), FieldRule.REQUIRED)
        val refused = fieldFailure(listOf(path, key, value, unknown), "4 rows")
        api.onUpdateEnvironment = { _, _, _ -> throw ServiceException(refused) }
        val viewModel = loaded()
        viewModel.addVariable()
        viewModel.changeVariableKey(viewModel.variables.last().id, "TOKEN")

        viewModel.save()
        advanceUntilIdle()

        assertEquals(
            listOf(null, failureText(fieldFailure(listOf(path)))),
            viewModel.paths.map { it.error },
        )
        assertEquals(
            listOf(null, failureText(fieldFailure(listOf(key)))),
            viewModel.variables.map { it.keyError },
        )
        assertEquals(
            listOf(null, failureText(fieldFailure(listOf(value)))),
            viewModel.variables.map { it.valueError },
        )
        assertEquals(
            failureNotice(fieldFailure(listOf(unknown), "4 rows")),
            viewModel.actionError,
        )
        assertEquals(listOf("TOKEN", "TOKEN"), viewModel.variables.map { it.key })
        assertTrue(viewModel.dirty)
        assertFalse(viewModel.justSaved)

        viewModel.removePath(viewModel.paths.first().id)
        assertEquals(failureText(fieldFailure(listOf(path))), viewModel.paths.single().error)
        viewModel.changePath(viewModel.paths.single().id, "/games")
        viewModel.changeVariableKey(viewModel.variables.last().id, "HOST")
        viewModel.changeVariableValue(viewModel.variables.last().id, "b")
        assertNull(viewModel.paths.single().error)
        assertNull(viewModel.variables.last().keyError)
        assertNull(viewModel.variables.last().valueError)
    }

    @Test
    fun aFailedSaveKeepsTheEditsUntilTheyAreDiscarded() = runTest {
        api.onUpdateEnvironment = { _, _, _ -> throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = loaded()
        viewModel.changePath(viewModel.paths.first().id, "/changed")

        viewModel.save()
        advanceUntilIdle()
        assertEquals(failureNotice(engineDisconnectedFailure()), viewModel.actionError)
        assertEquals("/changed", viewModel.paths.first().path)

        viewModel.discardEdits()
        assertNull(viewModel.actionError)
        assertEquals(stored.extraPath, viewModel.paths.map { it.path })
        assertFalse(viewModel.dirty)
    }

    @Test
    fun aRefusedShellShowsItsReasonUntilAnotherOneIsChosen() = runTest {
        val shell = violation(Field.EnvironmentShell, FieldRule.MALFORMED)
        val refused = fieldFailure(listOf(shell))
        api.onUpdateEnvironment = { _, _, _ -> throw ServiceException(refused) }
        val viewModel = loaded()

        viewModel.selectShell("sh")
        assertTrue(viewModel.dirty)
        viewModel.save()
        advanceUntilIdle()

        assertEquals(
            Call("updateEnvironment", "sh", stored.extraPath, stored.variables),
            updates().single(),
        )
        assertEquals(failureText(refused), viewModel.shellError)
        assertNull(viewModel.actionError)

        viewModel.selectShell(null)
        assertNull(viewModel.shellError)
        assertFalse(viewModel.dirty)
    }
}
