package io.github.mistvesper.lemma.ui.provider

import io.github.mistvesper.gen.lemma.v1.ApiFormat
import io.github.mistvesper.gen.lemma.v1.copy
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.SAMPLE_MODEL_TEMPLATE
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.sampleProvider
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
class ProviderViewModelTest {

    private val openai = sampleProvider("openai", name = "OpenAI")
    private val claude = sampleProvider("claude", enabled = false, name = "Claude")
    private val api = FakeLemmaApi().apply { onListProviders = { listOf(openai, claude) } }

    @BeforeTest
    fun setUp() {
        Dispatchers.setMain(StandardTestDispatcher())
    }

    @AfterTest
    fun tearDown() {
        Dispatchers.resetMain()
    }

    @Test
    fun theQueryMatchesNamesIgnoringCase() = runTest {
        val viewModel = ProviderViewModel(api)
        assertEquals(ProviderListState.Loading, viewModel.state)
        assertEquals(emptyList(), viewModel.providers)
        advanceUntilIdle()

        viewModel.query = " ope "

        assertEquals(
            ProviderListState.Ready(listOf(openai, claude), listOf(SAMPLE_MODEL_TEMPLATE)),
            viewModel.state,
        )
        assertEquals(listOf(openai), viewModel.matches)
    }

    @Test
    fun storedProvidersReplaceTheirOldVersionOrAreAppended() = runTest {
        val viewModel = ProviderViewModel(api)
        viewModel.store(openai)
        viewModel.remove("openai")
        advanceUntilIdle()
        val gemini = sampleProvider("gemini")
        val disabled = openai.copy { enabled = false }

        viewModel.store(disabled)
        viewModel.store(gemini)
        viewModel.remove("claude")

        assertEquals(
            ProviderListState.Ready(listOf(disabled, gemini), listOf(SAMPLE_MODEL_TEMPLATE)),
            viewModel.state,
        )
        assertEquals(gemini, viewModel.provider("gemini"))
        assertNull(viewModel.provider("missing"))
    }

    @Test
    fun aFailedLoadShowsItsReasonAndRetriesOnRequest() = runTest {
        api.onListProviders = { throw ServiceException(engineDisconnectedFailure()) }

        val viewModel = ProviderViewModel(api)
        advanceUntilIdle()

        assertEquals(
            ProviderListState.Error(failureNotice(engineDisconnectedFailure())),
            viewModel.state,
        )
        assertEquals(emptyList(), viewModel.providers)

        api.onListProviders = { listOf(openai) }
        viewModel.retry()
        advanceUntilIdle()

        assertEquals(
            ProviderListState.Ready(listOf(openai), listOf(SAMPLE_MODEL_TEMPLATE)),
            viewModel.state,
        )
        viewModel.retry()
        advanceUntilIdle()
        assertEquals(2, api.calls.count { it.name == "listProviders" })
    }

    @Test
    fun aModelTemplateIsFoundByTheApiFormatOfItsProvider() {
        val anthropic = SAMPLE_MODEL_TEMPLATE.copy { apiFormat = ApiFormat.API_FORMAT_ANTHROPIC }
        val ready = ProviderListState.Ready(emptyList(), listOf(SAMPLE_MODEL_TEMPLATE, anthropic))

        assertEquals(anthropic, ready.modelTemplate(ApiFormat.API_FORMAT_ANTHROPIC))
        assertNull(ready.modelTemplate(ApiFormat.API_FORMAT_GEMINI))
    }
}
