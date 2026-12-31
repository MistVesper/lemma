package io.github.mistvesper.lemma.ui.provider

import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.sampleEndpoint
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.client.withEndpoints
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.i18n.failureNotice
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.completeWith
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
    fun theQueryMatchesNamesAndIdsIgnoringCase() = runTest {
        val viewModel = ProviderViewModel(api)
        assertEquals(ProviderListState.Loading, viewModel.state)
        assertEquals(emptyList(), viewModel.providers)
        advanceUntilIdle()

        viewModel.query = " ope "

        assertEquals(
            ProviderListState.Ready(listOf(openai, claude), emptyList(), emptyList()),
            viewModel.state,
        )
        assertEquals(listOf(openai), viewModel.matches)

        val relay = sampleProvider("my-relay", name = "Work")
        viewModel.store(relay)
        viewModel.query = "RELAY"
        assertEquals(listOf(relay), viewModel.matches)
    }

    @Test
    fun storedProvidersReplaceTheirOldVersionOrAreAppended() = runTest {
        val viewModel = ProviderViewModel(api)
        viewModel.store(openai)
        viewModel.remove("openai")
        advanceUntilIdle()
        val gemini = sampleProvider("gemini")
        val disabled = openai.withEndpoints { copy(enabled = false) }

        viewModel.store(disabled)
        viewModel.store(gemini)
        viewModel.remove("claude")

        assertEquals(
            ProviderListState.Ready(listOf(disabled, gemini), emptyList(), emptyList()),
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
            ProviderListState.Ready(listOf(openai), emptyList(), emptyList()),
            viewModel.state,
        )
        viewModel.retry()
        advanceUntilIdle()
        assertEquals(2, api.calls.count { it.name == "listProviders" })
    }

    @Test
    fun aFormatAddedAfterItsSheetClosedLeavesTheNextSheetAsItIs() = runTest {
        val messages = sampleEndpoint("openai", apiFormat = ApiFormat.ANTHROPIC_MESSAGES)
        val changed = openai.copy(endpoints = openai.endpoints + messages)
        val outcomes =
            listOf(
                Result.success(changed),
                Result.failure(ServiceException(engineDisconnectedFailure())),
            )
        for (outcome in outcomes) {
            val answer = CompletableDeferred<Provider>()
            api.onAddProviderEndpoint = { answer.await() }
            val viewModel = ProviderViewModel(api)
            advanceUntilIdle()
            viewModel.formats.open(openai, "https://a.dev")
            viewModel.formats.add(ApiFormat.ANTHROPIC_MESSAGES)
            advanceUntilIdle()

            viewModel.formats.close()
            viewModel.formats.open(claude, "https://b.dev")
            val reopened = assertIs<FormatAdditionState.Choosing>(viewModel.formats.state)
            answer.completeWith(outcome)
            advanceUntilIdle()

            assertEquals(reopened, viewModel.formats.state)
            assertEquals(claude, reopened.provider)
            assertNull(reopened.error)
            assertEquals(outcome.getOrDefault(openai), viewModel.provider("openai"))
        }
    }

    @Test
    fun aFormatAddedAfterItsSheetClosedStaysClosed() = runTest {
        val messages = sampleEndpoint("openai", apiFormat = ApiFormat.ANTHROPIC_MESSAGES)
        val changed = openai.copy(endpoints = openai.endpoints + messages)
        val answer = CompletableDeferred<Provider>()
        api.onAddProviderEndpoint = { answer.await() }
        val viewModel = ProviderViewModel(api)
        advanceUntilIdle()
        viewModel.formats.open(openai, "https://a.dev")
        viewModel.formats.add(ApiFormat.ANTHROPIC_MESSAGES)
        advanceUntilIdle()

        viewModel.formats.close()
        answer.complete(changed)
        advanceUntilIdle()

        assertEquals(FormatAdditionState.Closed, viewModel.formats.state)
        assertEquals(changed, viewModel.provider("openai"))
    }

    @Test
    fun aRefusedFormatShowsItsReasonAndCanBeAddedAgain() = runTest {
        api.onAddProviderEndpoint = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = ProviderViewModel(api)
        advanceUntilIdle()
        viewModel.formats.open(openai, "https://a.dev")

        viewModel.formats.add(ApiFormat.ANTHROPIC_MESSAGES)
        advanceUntilIdle()
        val refused = assertIs<FormatAdditionState.Choosing>(viewModel.formats.state)
        assertEquals(failureNotice(engineDisconnectedFailure()), refused.error)

        val messages = sampleEndpoint("openai", apiFormat = ApiFormat.ANTHROPIC_MESSAGES)
        api.onAddProviderEndpoint = { openai.copy(endpoints = openai.endpoints + messages) }
        viewModel.formats.finish()
        assertEquals(refused, viewModel.formats.state)
        viewModel.formats.add(ApiFormat.ANTHROPIC_MESSAGES)
        advanceUntilIdle()
        assertEquals(FormatAdditionState.Added(messages.id), viewModel.formats.state)
        viewModel.formats.finish()
        assertEquals(FormatAdditionState.Closed, viewModel.formats.state)
    }
}
