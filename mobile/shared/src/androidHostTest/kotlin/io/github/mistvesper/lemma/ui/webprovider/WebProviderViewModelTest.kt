package io.github.mistvesper.lemma.ui.webprovider

import io.github.mistvesper.gen.lemma.v1.SetWebProviderOrderRequest
import io.github.mistvesper.gen.lemma.v1.UpdateWebProviderRequest
import io.github.mistvesper.gen.lemma.v1.WebProvider
import io.github.mistvesper.gen.lemma.v1.copy
import io.github.mistvesper.gen.lemma.v1.updateWebProviderRequest
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.FakeLemmaApi.Call
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.sampleWebProvider
import io.github.mistvesper.lemma.i18n.failureNotice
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
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain

@OptIn(ExperimentalCoroutinesApi::class)
class WebProviderViewModelTest {

    private val api = FakeLemmaApi()
    private val stored = mutableListOf(native(), exa(), deepSeek())

    @BeforeTest
    fun setUp() {
        Dispatchers.setMain(StandardTestDispatcher())
        api.onListWebProviders = { stored.toList() }
        api.onUpdateWebProvider = { req ->
            val index = stored.indexOfFirst { it.id == req.id }
            stored[index].patched(req).also { stored[index] = it }
        }
        api.onSetWebProviderOrder = { _, _ -> stored.toList() }
    }

    @AfterTest
    fun tearDown() {
        Dispatchers.resetMain()
    }

    private fun viewModel() = WebProviderViewModel(api)

    @Test
    fun loadsAndSortsEachFunctionByItsOwnRank() = runTest {
        val viewModel = viewModel()
        assertEquals(WebProviderState.Loading, viewModel.state)
        advanceUntilIdle()

        assertEquals(WebProviderState.Ready(stored.toList()), viewModel.state)
        assertNull(viewModel.actionError)
        assertEquals(stored, viewModel.providers)
        assertEquals(listOf("deepseek", "exa"), viewModel.searchProviders.map { it.id })
        assertEquals(listOf("deepseek", "exa", "native"), viewModel.fetchProviders.map { it.id })
        assertEquals(listOf(Call("listWebProviders")), api.calls)
    }

    @Test
    fun aFailedLoadShowsItsReasonAndRetriesOnRequest() = runTest {
        api.onListWebProviders = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = viewModel()
        advanceUntilIdle()

        assertEquals(
            WebProviderState.Error(failureNotice(engineDisconnectedFailure())),
            viewModel.state,
        )
        assertTrue(viewModel.providers.isEmpty())

        api.onListWebProviders = { stored.toList() }
        viewModel.retry()
        advanceUntilIdle()
        assertEquals(WebProviderState.Ready(stored.toList()), viewModel.state)

        viewModel.retry()
        advanceUntilIdle()
        assertEquals(2, api.calls.count { it.name == "listWebProviders" })
    }

    @Test
    fun savingTrimsAndClearsTheKeyAndUpdatesTheStoredValue() = runTest {
        val viewModel = viewModel()
        advanceUntilIdle()
        assertEquals("sk-exa", viewModel.apiKey("exa"))
        assertFalse(viewModel.hasUnsavedKey("exa"))

        viewModel.setApiKey("exa", "  sk-exa  ")
        assertFalse(viewModel.hasUnsavedKey("exa"))

        viewModel.setApiKey("exa", "  sk-new  ")
        assertEquals("  sk-new  ", viewModel.apiKey("exa"))
        assertTrue(viewModel.hasUnsavedKey("exa"))
        viewModel.saveApiKey("exa")
        advanceUntilIdle()

        assertEquals("sk-new", viewModel.apiKey("exa"))
        assertFalse(viewModel.hasUnsavedKey("exa"))
        assertFalse(viewModel.isSaving("exa"))
        assertEquals(
            Call(
                "updateWebProvider",
                updateWebProviderRequest {
                    id = "exa"
                    apiKey = "sk-new"
                },
            ),
            api.calls.last(),
        )
        assertEquals("sk-new", viewModel.providers.single { it.id == "exa" }.apiKey)

        viewModel.setApiKey("exa", "")
        assertTrue(viewModel.hasUnsavedKey("exa"))
        viewModel.saveApiKey("exa")
        advanceUntilIdle()

        assertEquals("", viewModel.apiKey("exa"))
        assertEquals("", viewModel.providers.single { it.id == "exa" }.apiKey)
        assertEquals(
            Call(
                "updateWebProvider",
                updateWebProviderRequest {
                    id = "exa"
                    apiKey = ""
                },
            ),
            api.calls.last(),
        )
    }

    @Test
    fun unchangedKeysAndDuplicateSavesDoNotCallTheService() = runTest {
        val viewModel = viewModel()
        advanceUntilIdle()
        viewModel.saveApiKey("native")
        viewModel.saveApiKey("missing")
        viewModel.setApiKey("deepseek", "   ")
        viewModel.saveApiKey("deepseek")
        advanceUntilIdle()
        assertEquals(0, api.calls.count { it.name == "updateWebProvider" })
        assertFalse(viewModel.hasUnsavedKey("deepseek"))
        assertFalse(viewModel.hasUnsavedKey("missing"))

        val answer = CompletableDeferred<WebProvider>()
        api.onUpdateWebProvider = { answer.await() }
        viewModel.setApiKey("exa", "sk-new")
        viewModel.saveApiKey("exa")
        advanceUntilIdle()
        assertTrue(viewModel.isSaving("exa"))
        viewModel.saveApiKey("exa")
        advanceUntilIdle()
        assertEquals(1, api.calls.count { it.name == "updateWebProvider" })

        answer.complete(exa().copy { apiKey = "sk-new" })
        advanceUntilIdle()
        assertFalse(viewModel.isSaving("exa"))
    }

    @Test
    fun aFailedKeySaveKeepsTheDraftAndCanBeDiscarded() = runTest {
        api.onUpdateWebProvider = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = viewModel()
        advanceUntilIdle()
        viewModel.setApiKey("deepseek", "sk-new")
        viewModel.saveApiKey("deepseek")
        advanceUntilIdle()

        assertEquals("sk-new", viewModel.apiKey("deepseek"))
        assertEquals(failureNotice(engineDisconnectedFailure()), viewModel.actionError)
        assertFalse(viewModel.isSaving("deepseek"))
        viewModel.discardApiKey("deepseek")
        assertFalse(viewModel.hasUnsavedKey("deepseek"))
        assertEquals("", viewModel.apiKey("missing"))
    }

    @Test
    fun enablingRequiresASavedKeyExceptForNative() = runTest {
        val viewModel = viewModel()
        advanceUntilIdle()

        viewModel.setEnabled("deepseek", true)
        viewModel.setEnabled("missing", true)
        advanceUntilIdle()
        assertEquals(0, api.calls.count { it.name == "updateWebProvider" })
        assertFalse(viewModel.providers.single { it.id == "deepseek" }.enabled)

        viewModel.setEnabled("exa", true)
        viewModel.setEnabled("native", false)
        viewModel.setEnabled("native", true)
        advanceUntilIdle()
        assertTrue(viewModel.providers.single { it.id == "exa" }.enabled)
        assertTrue(viewModel.providers.single { it.id == "native" }.enabled)
        assertEquals(
            listOf(
                Call(
                    "updateWebProvider",
                    updateWebProviderRequest {
                        id = "exa"
                        enabled = true
                    },
                ),
                Call(
                    "updateWebProvider",
                    updateWebProviderRequest {
                        id = "native"
                        enabled = false
                    },
                ),
                Call(
                    "updateWebProvider",
                    updateWebProviderRequest {
                        id = "native"
                        enabled = true
                    },
                ),
            ),
            api.calls.filter { it.name == "updateWebProvider" },
        )
    }

    @Test
    fun aRejectedEnableRollsBackAndShowsItsReason() = runTest {
        val gate = CompletableDeferred<Unit>()
        api.onUpdateWebProvider = {
            gate.await()
            throw ServiceException(engineDisconnectedFailure())
        }
        val viewModel = viewModel()
        advanceUntilIdle()

        viewModel.setEnabled("exa", true)
        advanceUntilIdle()
        assertTrue(viewModel.providers.single { it.id == "exa" }.enabled)
        gate.complete(Unit)
        advanceUntilIdle()

        assertFalse(viewModel.providers.single { it.id == "exa" }.enabled)
        assertEquals(failureNotice(engineDisconnectedFailure()), viewModel.actionError)
    }

    @Test
    fun movesSendTheCompleteOrderAndStoreTheReturnedProviders() = runTest {
        api.onSetWebProviderOrder = { function, ids ->
            stored.map {
                when (function) {
                    SetWebProviderOrderRequest.Function.FUNCTION_SEARCH ->
                        it.copy { searchRank = ids.indexOf(id) }
                    else -> it.copy { fetchRank = ids.indexOf(id) }
                }
            }
        }
        val viewModel = viewModel()
        advanceUntilIdle()

        viewModel.move(SetWebProviderOrderRequest.Function.FUNCTION_SEARCH, "exa", -1)
        advanceUntilIdle()
        assertEquals(
            Call(
                "setWebProviderOrder",
                SetWebProviderOrderRequest.Function.FUNCTION_SEARCH,
                listOf("exa", "deepseek"),
            ),
            api.calls.last(),
        )
        assertEquals(listOf("exa", "deepseek"), viewModel.searchProviders.map { it.id })

        viewModel.move(SetWebProviderOrderRequest.Function.FUNCTION_FETCH, "native", -1)
        advanceUntilIdle()
        assertEquals(
            Call(
                "setWebProviderOrder",
                SetWebProviderOrderRequest.Function.FUNCTION_FETCH,
                listOf("deepseek", "native", "exa"),
            ),
            api.calls.last(),
        )
        assertEquals(listOf("deepseek", "native", "exa"), viewModel.fetchProviders.map { it.id })
    }

    @Test
    fun unknownAndBoundaryMovesAreIgnored() = runTest {
        val viewModel = viewModel()
        advanceUntilIdle()

        viewModel.move(SetWebProviderOrderRequest.Function.FUNCTION_SEARCH, "missing", 1)
        viewModel.move(SetWebProviderOrderRequest.Function.FUNCTION_SEARCH, "deepseek", -1)
        viewModel.move(SetWebProviderOrderRequest.Function.FUNCTION_FETCH, "native", 1)
        advanceUntilIdle()

        assertEquals(0, api.calls.count { it.name == "setWebProviderOrder" })
    }

    @Test
    fun aFailedMoveShowsItsReasonWithoutChangingTheOrder() = runTest {
        api.onSetWebProviderOrder = { _, _ -> throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = viewModel()
        advanceUntilIdle()
        val before = viewModel.providers

        viewModel.move(SetWebProviderOrderRequest.Function.FUNCTION_SEARCH, "exa", -1)
        advanceUntilIdle()

        assertEquals(before, viewModel.providers)
        assertEquals(failureNotice(engineDisconnectedFailure()), viewModel.actionError)
    }
}

private fun native() =
    sampleWebProvider("native", WebProvider.Kind.KIND_NATIVE, "Native", enabled = true) {
        fetchRank = 2
    }

private fun exa() =
    sampleWebProvider("exa", WebProvider.Kind.KIND_EXA, "Exa", enabled = false) {
        apiKey = "sk-exa"
        searchRank = 1
        fetchRank = 1
    }

private fun deepSeek() =
    sampleWebProvider("deepseek", WebProvider.Kind.KIND_DEEPSEEK, "DeepSeek", enabled = false)

private fun WebProvider.patched(req: UpdateWebProviderRequest) = copy {
    if (req.hasApiKey()) {
        apiKey = req.apiKey
        if (req.apiKey.isEmpty()) enabled = false
    }
    if (req.hasEnabled()) enabled = req.enabled
}
