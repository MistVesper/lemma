package io.github.mistvesper.lemma.ui.model

import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.FakeLemmaApi.Call
import io.github.mistvesper.lemma.client.OPENAI_ENDPOINT
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.core.ModelChoice
import io.github.mistvesper.lemma.i18n.failureNotice
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain

@OptIn(ExperimentalCoroutinesApi::class)
class ModelsViewModelTest {

    private val api = FakeLemmaApi()
    private val openai = sampleProvider("openai", "gpt-4o", "gpt-4o-mini")
    private val mini = ModelChoice(OPENAI_ENDPOINT, "gpt-4o-mini")

    @BeforeTest
    fun setUp() {
        Dispatchers.setMain(StandardTestDispatcher())
        api.onListProviders = { listOf(openai) }
    }

    @AfterTest
    fun tearDown() {
        Dispatchers.resetMain()
    }

    @Test
    fun loadsProvidersRecoversOnRetryAndRefreshesWhenStale() = runTest {
        api.onListProviders = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = ModelsViewModel(api)
        assertEquals(ModelsState.Loading, viewModel.state)
        advanceUntilIdle()
        assertEquals(ModelsState.Error(failureNotice(engineDisconnectedFailure())), viewModel.state)

        api.onListProviders = { listOf(openai) }
        api.defaultModel = mini
        viewModel.retry()
        advanceUntilIdle()
        assertEquals(
            ModelsState.Ready(listOf(openai), defaultModel = mini, saving = false),
            viewModel.state,
        )

        viewModel.refreshIfStale()
        advanceUntilIdle()
        assertEquals(2, api.calls.count { it.name == "listProviders" })

        api.defaultModel = null
        viewModel.markStale()
        viewModel.refreshIfStale()
        advanceUntilIdle()
        assertEquals(3, api.calls.count { it.name == "listProviders" })
        assertEquals(
            ModelsState.Ready(listOf(openai), defaultModel = null, saving = false),
            viewModel.state,
        )
    }

    @Test
    fun savesClearsAndRetainsPreviousDefaultOnFailure() = runTest {
        val viewModel = ModelsViewModel(api)
        advanceUntilIdle()

        viewModel.selectDefault(mini)
        advanceUntilIdle()
        assertEquals(
            ModelsState.Ready(listOf(openai), defaultModel = mini, saving = false),
            viewModel.state,
        )
        assertEquals(Call("setDefaultModel", mini), api.calls.last())

        api.onSetDefaultModel = { throw ServiceException(engineDisconnectedFailure()) }
        viewModel.selectDefault(null)
        advanceUntilIdle()
        assertEquals(
            ModelsState.Ready(listOf(openai), defaultModel = mini, saving = false),
            viewModel.state,
        )
        assertEquals(failureNotice(engineDisconnectedFailure()), viewModel.error)

        viewModel.dismissError()
        assertNull(viewModel.error)

        api.onSetDefaultModel = { api.defaultModel = it }
        viewModel.selectDefault(null)
        advanceUntilIdle()
        assertEquals(
            ModelsState.Ready(listOf(openai), defaultModel = null, saving = false),
            viewModel.state,
        )
        assertNull(api.defaultModel)
    }
}
